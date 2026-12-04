"""Check that generated files are published without exposing partial output."""

import json
import os
import stat
import subprocess
import sys
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import effect_recorder
import emit_audio
import emit_rust_data
import sound_driver
from atomic_output import write_text_atomic
from extract_breeding import SPECIES_COUNT, read_species_names


class AtomicOutputTests(unittest.TestCase):
    def test_breeding_looks_up_names_by_species_id(self) -> None:
        with TemporaryDirectory() as directory:
            path = Path(directory) / "species.json"
            names = [f"Species {index}" for index in range(SPECIES_COUNT)]
            rows = [{"id": index, "name": name} for index, name in enumerate(names)]
            document = {"source_rom_md5": "fixture", "species": rows[::-1]}
            path.write_text(json.dumps(document), encoding="utf-8")
            self.assertEqual(read_species_names(path, "fixture"), names)
            with self.assertRaisesRegex(ValueError, "does not match the ROM"):
                read_species_names(path, "different fixture")

            document["species"][0]["id"] = document["species"][1]["id"]
            path.write_text(json.dumps(document), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "Duplicate species ID"):
                read_species_names(path, "fixture")

    def test_failed_publication_preserves_previous_output(self) -> None:
        with TemporaryDirectory() as directory:
            path = Path(directory) / "table.json"
            path.write_text("previous output", encoding="utf-8")
            with patch.object(Path, "replace", side_effect=PermissionError("blocked")):
                with self.assertRaises(PermissionError):
                    write_text_atomic(path, "complete replacement")

            self.assertEqual(path.read_text(encoding="utf-8"), "previous output")
            self.assertEqual(list(path.parent.iterdir()), [path])

    def test_publication_creates_new_directories_and_replaces_files(self) -> None:
        with TemporaryDirectory() as directory:
            path = Path(directory) / "tables" / "table.json"
            write_text_atomic(path, "first output")
            path.chmod(0o640)
            write_text_atomic(path, "résultat\n")
            self.assertEqual(path.read_bytes(), "résultat\n".encode())
            self.assertEqual(stat.S_IMODE(path.stat().st_mode), 0o640)
            self.assertEqual(list(path.parent.iterdir()), [path])

    def test_publication_updates_an_output_symlink_destination(self) -> None:
        with TemporaryDirectory() as directory:
            path = Path(directory)
            target = path / "tables" / "table.json"
            target.parent.mkdir()
            link = path / "linked.json"
            link.symlink_to(target.relative_to(path))

            write_text_atomic(link, "first output")
            target.chmod(0o640)
            write_text_atomic(link, "complete replacement")

            self.assertTrue(link.is_symlink())
            self.assertEqual(target.read_text(encoding="utf-8"), "complete replacement")
            self.assertEqual(stat.S_IMODE(target.stat().st_mode), 0o640)
            self.assertEqual(list(target.parent.iterdir()), [target])

    def test_extractor_rejects_a_circular_output_symlink(self) -> None:
        with TemporaryDirectory() as directory:
            path = Path(directory)
            link = path / "linked.json"
            link.symlink_to(link.name)
            tool = Path(__file__).resolve().parents[1] / "tools" / "extract_monsters.py"

            result = subprocess.run(
                [sys.executable, tool, path / "missing.gbc", "--output", link],
                capture_output=True, text=True, check=False,
            )

            self.assertEqual(result.returncode, 2)
            self.assertIn("Could not resolve output or input paths", result.stderr)
            self.assertTrue(link.is_symlink())

    def test_publication_keeps_a_named_pipe_at_the_output_path(self) -> None:
        with TemporaryDirectory() as directory:
            path = Path(directory) / "table.json"
            os.mkfifo(path)

            with self.assertRaisesRegex(ValueError, "regular file"):
                write_text_atomic(path, "complete output")

            self.assertTrue(path.is_fifo())
            self.assertEqual(list(path.parent.iterdir()), [path])

    def test_extractors_reject_an_output_that_points_to_an_input(self) -> None:
        with TemporaryDirectory() as directory:
            path = Path(directory)
            rom = path / "input.gbc"
            rom.write_bytes(b"disposable ROM")
            alias = path / "rom-alias.json"
            alias.symlink_to(rom)
            species = path / "species.json"
            species.write_bytes(b"disposable input table")
            tools_dir = Path(__file__).resolve().parents[1] / "tools"

            for name, inputs, output in [
                ("extract_battle_text.py", [rom], alias),
                ("extract_breeding.py", [rom, species], species),
            ]:
                with self.subTest(script=name):
                    result = subprocess.run(
                        [sys.executable, tools_dir / name, *inputs, "--output", output],
                        capture_output=True, text=True, check=False,
                    )
                    self.assertEqual(result.returncode, 2)
                    self.assertIn("--output points to an input file", result.stderr)

            self.assertTrue(alias.is_symlink())
            self.assertEqual(rom.read_bytes(), b"disposable ROM")
            self.assertEqual(species.read_bytes(), b"disposable input table")

    def test_extractor_rejects_an_existing_output_directory_before_reading_input(self) -> None:
        with TemporaryDirectory() as directory:
            path = Path(directory)
            tool = Path(__file__).resolve().parents[1] / "tools" / "extract_monsters.py"
            result = subprocess.run(
                [sys.executable, tool, path / "missing.gbc", "--output", path],
                capture_output=True, text=True, check=False,
            )
            self.assertEqual(result.returncode, 2)
            self.assertIn("--output must be a regular file", result.stderr)
            self.assertEqual(list(path.iterdir()), [])

    def test_a_truncated_build_cache_is_regenerated_and_reused(self) -> None:
        with TemporaryDirectory() as directory:
            path = Path(directory) / "effects.json"
            path.write_text('{"key":', encoding="utf-8")
            rom = b"test input"
            records = ([[0]], [[0]], [b"fixture"])

            with patch.object(effect_recorder, "record_all", return_value=records) as generate:
                self.assertEqual(effect_recorder.recorded(rom, path), records)
                self.assertEqual(effect_recorder.recorded(rom, path), records)
                generate.assert_called_once_with(rom)

            self.assertEqual(list(path.parent.iterdir()), [path])

    def test_incomplete_or_invalid_audio_lengths_are_remeasured(self) -> None:
        with TemporaryDirectory() as directory:
            path = Path(directory) / "audio-lengths.json"
            rom, version = b"fixture", b"test version"
            decoder = Mock()
            decoder.gme_open_data.return_value = None
            with (
                patch.object(emit_audio.ctypes.util, "find_library", return_value="fixture"),
                patch.object(emit_audio.ctypes, "CDLL", return_value=decoder),
            ):
                emit_audio.measured_lengths(rom, b"", [], path, version)
            key = json.loads(path.read_text(encoding="utf-8"))["key"]

            for invalid in ([0], [-1] + [0] * 159):
                path.write_text(json.dumps({"key": key, "lengths": invalid}), encoding="utf-8")
                with (
                    patch.object(emit_audio.ctypes.util, "find_library", return_value="fixture"),
                    patch.object(emit_audio.ctypes, "CDLL", return_value=decoder) as load,
                ):
                    for _ in range(2):
                        self.assertEqual(
                            emit_audio.measured_lengths(rom, b"", [], path, version), [0] * 160,
                        )
                    load.assert_called_once()

    def test_audio_timing_cache_distinguishes_assets_and_measurement_windows(self) -> None:
        with TemporaryDirectory() as directory:
            path = Path(directory) / "audio-lengths.json"
            decoder = Mock()
            decoder.gme_open_data.return_value = None
            with (
                patch.object(emit_audio.ctypes.util, "find_library", return_value="fixture"),
                patch.object(emit_audio.ctypes, "CDLL", return_value=decoder) as load,
            ):
                for asset, seconds in ((b"first", 2), (b"second", 2), (b"second", 3)):
                    for _ in range(2):
                        emit_audio.measured_lengths(b"fixture", asset, [], path, b"version", seconds)
                self.assertEqual(load.call_count, 3)

    def test_partial_music_slot_timings_are_regenerated(self) -> None:
        with TemporaryDirectory() as directory:
            path = Path(directory) / "slot-frames.json"
            rom, ids = b"fixture", [3, 5]
            with patch.object(sound_driver, "free_frames", return_value=(1, 2)):
                sound_driver.slot_frames(rom, ids, path)
            key = json.loads(path.read_text(encoding="utf-8"))["key"]
            for invalid in ({"3": [1, 2]}, {"3": [1, 2], "5": [-1, 0]}):
                path.write_text(json.dumps({"key": key, "frames": invalid}), encoding="utf-8")
                with patch.object(sound_driver, "free_frames", return_value=(1, 2)) as measure:
                    for _ in range(2):
                        self.assertEqual(sound_driver.slot_frames(rom, ids, path), {3: (1, 2), 5: (1, 2)})
                    self.assertEqual(measure.call_count, len(ids))

    def test_changing_the_timing_interpreter_invalidates_its_cache(self) -> None:
        with TemporaryDirectory() as directory:
            path = Path(directory)
            source = path / "cpu.py"
            source.write_text("first interpreter", encoding="utf-8")
            cache = path / "slot-frames.json"
            with (
                patch.object(sound_driver, "CPU_SOURCE", source),
                patch.object(sound_driver, "free_frames", side_effect=[(1, 2), (3, 4)]) as measure,
            ):
                self.assertEqual(sound_driver.slot_frames(b"fixture", [3], cache), {3: (1, 2)})
                source.write_text("updated interpreter", encoding="utf-8")
                for _ in range(2):
                    self.assertEqual(sound_driver.slot_frames(b"fixture", [3], cache), {3: (3, 4)})
                self.assertEqual(measure.call_count, 2)

    def test_a_recent_but_invalid_data_table_is_regenerated(self) -> None:
        with TemporaryDirectory() as directory:
            root = Path(directory)
            rom = root / "input.gbc"
            rom.touch()
            tools = root / "tools"
            tools.mkdir()
            for name in ("extract_table.py", *emit_rust_data.EXTRACTOR_COMMON_INPUTS):
                (tools / name).touch()
            path = root / "data" / "table.json"
            write_text_atomic(path, '{"records":')
            document = {"source_rom_md5": emit_rust_data.ROM_MD5, "records": [1]}

            def generate(*_args: object, **_kwargs: object) -> None:
                write_text_atomic(path, json.dumps(document))

            with patch.object(emit_rust_data, "ROOT", root), patch.object(
                emit_rust_data.subprocess, "run", side_effect=generate,
            ) as subprocess_run:
                for _ in range(2):
                    result = emit_rust_data.load_data_table(rom, "table", "extract_table.py", [])
                    self.assertEqual(result, document)
                subprocess_run.assert_called_once()

    def test_a_shared_story_tool_invalidates_tables_that_read_it(self) -> None:
        with TemporaryDirectory() as directory:
            root = Path(directory)
            rom = root / "input.gbc"
            rom.touch()
            tools = root / "tools"
            tools.mkdir()
            script = "extract_gate_data.py"
            for name in (script, *emit_rust_data.EXTRACTOR_COMMON_INPUTS, *emit_rust_data.EXTRACTOR_INPUTS[script]):
                (tools / name).touch()
            path = root / "data" / "gate_generation.json"
            document = {
                "source_rom_md5": emit_rust_data.ROM_MD5,
                "tables": {"encounter_pool_selection": {
                    "base_pools": [0] * 32,
                    "depth_thresholds": [[255]] * 32,
                }},
            }
            write_text_atomic(path, json.dumps({**document, "old": True}))
            newer = path.stat().st_mtime_ns + 1_000_000
            os.utime(tools / "extract_story.py", ns=(newer, newer))

            def generate(*_args: object, **_kwargs: object) -> None:
                write_text_atomic(path, json.dumps(document))

            with patch.object(emit_rust_data, "ROOT", root), patch.object(
                emit_rust_data.subprocess, "run", side_effect=generate,
            ) as subprocess_run:
                self.assertEqual(emit_rust_data.load_data_table(rom, "gate_generation", script, []),
                                 document)
                subprocess_run.assert_called_once()

    def test_tables_need_current_rom_metadata_and_the_gate_schedule(self) -> None:
        with TemporaryDirectory() as directory:
            path = Path(directory) / "table.json"
            current = emit_rust_data.ROM_MD5
            write_text_atomic(path, json.dumps({"source_rom_md5": "wrong"}))
            self.assertIsNone(emit_rust_data.read_current_table(path, "skills"))
            write_text_atomic(path, json.dumps({"source_rom_md5": current, "tables": {}}))
            self.assertIsNone(emit_rust_data.read_current_table(path, "gate_generation"))
            for selection in ({}, {"base_pools": [0] * 32, "depth_thresholds": [[255]]}):
                write_text_atomic(path, json.dumps({
                    "source_rom_md5": current,
                    "tables": {"encounter_pool_selection": selection},
                }))
                self.assertIsNone(emit_rust_data.read_current_table(path, "gate_generation"))

    def test_an_incomplete_or_reordered_skill_table_is_regenerated(self) -> None:
        with TemporaryDirectory() as directory:
            root = Path(directory)
            rom = root / "input.gbc"
            rom.touch()
            tools = root / "tools"
            tools.mkdir()
            script = "extract_skills.py"
            for name in (script, *emit_rust_data.EXTRACTOR_COMMON_INPUTS):
                (tools / name).touch()
            path = root / "data" / "skills.json"
            header = {"source_rom_md5": emit_rust_data.ROM_MD5}
            document = {**header, "skills": [{"id": index} for index in range(222)]}

            def generate(*_args: object, **_kwargs: object) -> None:
                write_text_atomic(path, json.dumps(document))

            cases = {
                "missing": header,
                "truncated": {**header, "skills": document["skills"][:-1]},
                "reordered": {**header, "skills": document["skills"][::-1]},
            }
            for label, invalid in cases.items():
                with self.subTest(label=label):
                    write_text_atomic(path, json.dumps(invalid))
                    with patch.object(emit_rust_data, "ROOT", root), patch.object(
                        emit_rust_data.subprocess, "run", side_effect=generate,
                    ) as subprocess_run:
                        result = emit_rust_data.load_data_table(rom, "skills", script, [])
                        self.assertEqual(len(result.get("skills", [])), 222)
                        subprocess_run.assert_called_once()
