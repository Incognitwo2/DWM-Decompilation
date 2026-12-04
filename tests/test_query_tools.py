"""Unit tests for read-only repo query, code index, and ROM summary tools."""

from __future__ import annotations

import json
import signal
import subprocess
import sys
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parent.parent
ROM_PATH = ROOT / "Dragon_Warrior_Monsters.gbc"
DATA_DIR = ROOT / "data"


def run_tool(script: str, *args: str, check: bool = True) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, str(ROOT / "tools" / script), *args],
        cwd=ROOT,
        text=True,
        capture_output=True,
        check=check,
    )


class QueryToolsTests(unittest.TestCase):
    def test_query_errors_name_malformed_table_arrays_and_rows(self) -> None:
        with TemporaryDirectory() as directory:
            root = Path(directory)
            for name, table, command, field in (
                ("skills.json", {"skills": None}, ["--summary"], "skills"),
                ("monster_species.json", {"species": [None]}, ["--species", "1"], "species[0]"),
            ):
                path = root / name
                path.write_text(json.dumps(table), encoding="utf-8")
                result = run_tool("query_data.py", "--data-dir", directory, *command, check=False)
                self.assertEqual(result.returncode, 1)
                error = json.loads(result.stdout)["error"]
                self.assertIn(str(path), error)
                self.assertIn(field, error)
                self.assertEqual(result.stderr, "")

    def test_query_errors_name_an_invalid_json_table(self) -> None:
        with TemporaryDirectory() as directory:
            path = Path(directory) / "monster_species.json"
            path.write_text("[]", encoding="utf-8")
            for args in (("--summary",), ("--species", "0")):
                result = run_tool("query_data.py", "--data-dir", directory, *args, check=False)
                self.assertEqual(result.returncode, 1)
                self.assertIn(str(path), json.loads(result.stdout)["error"])
                self.assertEqual(result.stderr, "")

            path.unlink()
            path.mkdir()
            for args in (("--summary",), ("--species", "0")):
                result = run_tool("query_data.py", "--data-dir", directory, *args, check=False)
                self.assertEqual(result.returncode, 1)
                error = json.loads(result.stdout)["error"]
                self.assertIn(str(path), error)
                self.assertIn("regular JSON file", error)

    def test_gate_pools_follow_depth_bands(self) -> None:
        with TemporaryDirectory() as directory:
            path = Path(directory) / "gate_generation.json"
            pools = [{"rate_code": value} for value in range(5)]
            tables = {
                "gate_floor_data": {"values": [[0, 1, 1, 7, 0, 0, 0, 0]]},
                "encounter_pools": {"values": pools},
                "encounter_pool_selection": {
                    "base_pools": [2],
                    "depth_thresholds": [[3, 7, 255]],
                },
            }
            path.write_text(json.dumps({"tables": tables}), encoding="utf-8")
            command = ("query_data.py", "--data-dir", directory, "--gate", "0")
            gate = json.loads(run_tool(*command).stdout)
            self.assertEqual(gate["encounter_bands"], [
                {"first_floor": 1, "pool": 2},
                {"first_floor": 3, "pool": 3},
            ])
            self.assertEqual(gate["referenced_pools"], {"2": pools[2], "3": pools[3]})

            for pool in (-1, len(pools)):
                tables["encounter_pool_selection"]["base_pools"] = [pool]
                path.write_text(json.dumps({"tables": tables}), encoding="utf-8")
                result = run_tool(*command, check=False)
                self.assertEqual(result.returncode, 1)
                self.assertEqual(result.stderr, "")
                self.assertIn(f"encounter pool {pool}", json.loads(result.stdout)["error"])

            del tables["encounter_pool_selection"]
            path.write_text(json.dumps({"tables": tables}), encoding="utf-8")
            older_gate = json.loads(run_tool(*command).stdout)
            self.assertIsNone(older_gate["encounter_bands"])
            self.assertEqual(older_gate["referenced_pools"], {})

    def test_gate_query_names_incomplete_floor_rows_and_band_tables(self) -> None:
        with TemporaryDirectory() as directory:
            path = Path(directory) / "gate_generation.json"
            tables = {"gate_floor_data": {"values": [[0, 1, 1]]}}
            path.write_text(json.dumps({"tables": tables}), encoding="utf-8")
            command = ("query_data.py", "--data-dir", directory, "--gate", "0")

            result = run_tool(*command, check=False)
            self.assertEqual(result.returncode, 1)
            self.assertEqual(result.stderr, "")
            self.assertIn(f"gate_floor_data row for gate 0 in {path}", json.loads(result.stdout)["error"])

            tables["gate_floor_data"]["values"] = [[0, 1, 1, 6, 0, 0, 0, 0]]
            tables["encounter_pool_selection"] = {"base_pools": [], "depth_thresholds": []}
            path.write_text(json.dumps({"tables": tables}), encoding="utf-8")

            result = run_tool(*command, check=False)
            self.assertEqual(result.returncode, 1)
            self.assertEqual(result.stderr, "")
            self.assertIn(f"Missing encounter bands for gate 0 in {path}", json.loads(result.stdout)["error"])

    def test_numeric_id_formats_and_exact_text_limit(self) -> None:
        with TemporaryDirectory() as directory:
            path = Path(directory)
            rows = {"enemies": [{"enemy_id": 8, "species_id": 9}]}
            (path / "enemy_stats.json").write_text(json.dumps(rows), encoding="utf-8")
            messages = {
                "messages": ["Search result" for _ in range(9)],
                "loose_results": {"97": "Example notice"},
            }
            (path / "battle_text.json").write_text(json.dumps(messages), encoding="utf-8")

            def query(*args: str) -> dict:
                return json.loads(run_tool("query_data.py", "--data-dir", directory, *args).stdout)

            self.assertEqual(query("--enemy", "0x08")["matches"], rows["enemies"])
            self.assertEqual(query("--enemy-species", "09")["matches"], rows["enemies"])
            self.assertEqual(query("--enemy", "0x08", "--limit", "0"),
                             {"enemy_id": 8, "total_matches": 1, "matches": []})
            self.assertEqual(query("--battle-text", "08")["index"], 8)
            self.assertFalse(query("--battle-text", "result", "--limit", "9")["truncated"])
            truncated = query("--battle-text", "result", "--limit", "8")
            self.assertTrue(truncated["truncated"])
            self.assertEqual(len(truncated["matches"]), 8)
            notice = query("--battle-text", "notice")
            self.assertEqual(notice["matches"], [
                {"bucket": "loose_results", "index": 0x97, "text": "Example notice"},
            ])

    def test_breeding_queries_a_family_recipe_by_its_result_name(self) -> None:
        with TemporaryDirectory() as directory:
            path = Path(directory)
            recipe = {"result": 8, "parent1": 1, "parent2": 2}
            (path / "breeding.json").write_text(json.dumps({
                "source_rom_md5": "fixture", "family_recipes": [recipe],
            }), encoding="utf-8")
            species = path / "monster_species.json"
            species.write_text(json.dumps({
                "source_rom_md5": "fixture", "species": [{"id": 8, "name": "Example"}],
            }), encoding="utf-8")

            command = ("query_data.py", "--data-dir", directory, "--breeding", "example")
            result = json.loads(run_tool(*command).stdout)
            self.assertEqual(result["family_matches"], [{**recipe, "result_name": "Example"}])

            species.write_text(json.dumps({
                "source_rom_md5": "other fixture", "species": [{"id": 8, "name": "Example"}],
            }), encoding="utf-8")
            self.assertEqual(json.loads(run_tool(*command).stdout)["family_matches"], [])

            species.unlink()
            result = json.loads(run_tool(*command).stdout)
            self.assertEqual(result["family_matches"], [])

    @unittest.skipUnless((DATA_DIR / "monster_species.json").is_file(), "data/*.json not generated")
    def test_query_data_commands(self) -> None:
        summary = json.loads(run_tool("query_data.py", "--summary").stdout)
        self.assertIn("files", summary)
        self.assertTrue(summary["files"]["monster_species.json"]["exists"])

        species = json.loads(run_tool("query_data.py", "--species", "Slime").stdout)
        self.assertGreaterEqual(species["total_matches"], 1)
        self.assertEqual(species["matches"][0]["name"], "Slime")

        skill = json.loads(run_tool("query_data.py", "--skill", "Heal").stdout)
        self.assertGreaterEqual(skill["total_matches"], 1)
        self.assertEqual(skill["matches"][0]["name"], "Heal")

        enemy = json.loads(run_tool("query_data.py", "--enemy", "1").stdout)
        self.assertEqual(enemy["total_matches"], 1)
        self.assertEqual(enemy["matches"][0]["enemy_id"], 1)

        item = json.loads(run_tool("query_data.py", "--item", "Herb").stdout)
        self.assertGreaterEqual(item["total_matches"], 1)
        self.assertEqual(item["matches"][0]["name"], "Herb")

        gate = json.loads(run_tool("query_data.py", "--gate", "0").stdout)
        self.assertEqual(gate["gate_id"], 0)
        self.assertIn("gate_floor_data", gate)
        self.assertIn("boss_gate_encounter", gate)

        breeding = json.loads(run_tool("query_data.py", "--breeding", "Slime", "--limit", "5").stdout)
        self.assertLessEqual(len(breeding["special_matches"]), 5)
        self.assertGreater(breeding["special_total"], 0)

        text = json.loads(run_tool("query_data.py", "--battle-text", "0").stdout)
        self.assertEqual(text["index"], 0)
        self.assertIn("message", text)

        prog = json.loads(run_tool("query_data.py", "--progression", "0").stdout)
        self.assertEqual(prog["curve_id"], 0)
        self.assertEqual(prog["exp_len"], 99)
        self.assertIn("99", prog["samples"])

    def test_code_index_commands(self) -> None:
        out = run_tool("code_index.py", "src/combat_rules.rs", "--filter", "damage").stdout
        self.assertIn("fn ", out)
        self.assertIn("damage", out.lower())

        large = run_tool("code_index.py", "--large", "1000").stdout
        self.assertIn("src/battle.rs", large)
        self.assertIn("src/story.rs", large)

    def test_build_helper_keeps_wrapper_messages_off_the_executable_path(self) -> None:
        executable = "/build with spaces/example"
        artifact = {
            "reason": "compiler-artifact",
            "target": {"name": "example", "kind": ["bin"]},
            "executable": executable,
        }
        notices = [json.dumps("wrapper started"), "not JSON"]
        cargo_output = "\n".join([*notices, json.dumps(artifact)])
        result = run_tool(
            "cargo_binary.py", "example", sys.executable, "-c", f"print({cargo_output!r})",
        )
        self.assertEqual(result.stdout.strip(), executable)
        self.assertEqual(result.stderr.splitlines(), notices)

    def test_build_helper_reports_when_cargo_is_terminated(self) -> None:
        result = run_tool(
            "cargo_binary.py", "example", sys.executable, "-c",
            "import os, signal\nos.kill(os.getpid(), signal.SIGTERM)", check=False,
        )
        self.assertEqual(result.returncode, 128 + signal.SIGTERM)
        self.assertEqual(result.stdout, "")

    def test_code_index_filters_the_complete_declaration(self) -> None:
        with TemporaryDirectory() as directory:
            path = Path(directory) / "source.rs"
            signature = "pub fn index(" + "value: VeryLongType, " * 8 + "item: Needle) {}\n"
            path.write_text(signature, encoding="utf-8")
            out = run_tool("code_index.py", str(path), "--filter", "needle").stdout
            self.assertTrue(out.startswith("L1: pub fn index("))
            self.assertTrue(out.rstrip().endswith("..."))

    def test_code_index_lists_union_and_extern_declarations(self) -> None:
        with TemporaryDirectory() as directory:
            path = Path(directory) / "source.rs"
            path.write_text(
                'union Payload { number: u32 }\n'
                'pub unsafe extern "C" fn handle() {}\n'
                'const VALUE: usize = 1;\n',
                encoding="utf-8",
            )
            out = run_tool("code_index.py", str(path)).stdout
            self.assertIn("L1: union Payload", out)
            self.assertIn('L2: pub unsafe extern "C" fn handle', out)
            self.assertIn("L3: const VALUE", out)
            count = run_tool("code_index.py", str(path), "--limit", "0").stdout
            self.assertEqual(count.strip(), "... truncated (3 more symbols)")

    def test_workspace_defaults_work_from_another_directory(self) -> None:
        with TemporaryDirectory() as directory:
            def query(script: str, *args: str) -> str:
                result = subprocess.run(
                    [sys.executable, str(ROOT / "tools" / script), *args],
                    cwd=directory,
                    text=True,
                    capture_output=True,
                    check=True,
                )
                return result.stdout

            summary = json.loads(query("query_data.py", "--summary"))
            self.assertEqual(Path(summary["data_dir"]), DATA_DIR)
            self.assertIn("src/battle.rs", query("code_index.py", "--large", "1000"))

    def test_rom_report_explains_a_missing_file_without_a_traceback(self) -> None:
        with TemporaryDirectory() as directory:
            missing = Path(directory) / "missing.gbc"
            result = subprocess.run(
                [sys.executable, str(ROOT / "tools" / "rom_report.py"), str(missing), "--summary"],
                text=True,
                capture_output=True,
                check=False,
            )
            self.assertEqual(result.returncode, 2)
            self.assertIn(str(missing), result.stderr)
            self.assertNotIn("Traceback", result.stderr)

    def test_rom_report_preserves_the_title_and_checks_header_sizes(self) -> None:
        with TemporaryDirectory() as directory:
            path = Path(directory) / "header-fixture.gb"
            image = bytearray(32 * 1024)
            image[0x134:0x139] = b"DEMO."
            image[0x147:0x14A] = bytes([0x03, 0x01, 0x01])
            path.write_bytes(image)

            summary = run_tool("rom_report.py", str(path), "--summary").stdout
            self.assertIn("Title field: 'DEMO.'", summary)
            self.assertIn("Mapper: 0x03 (MBC1+RAM+battery)", summary)
            self.assertIn("Header ROM size code: 0x01 (64 KiB, MISMATCH)", summary)
            self.assertIn("Header RAM size code: 0x01 (unused)", summary)

    @unittest.skipUnless(ROM_PATH.is_file(), "ROM file not present")
    def test_rom_report_summary_and_bank(self) -> None:
        summary = run_tool("rom_report.py", str(ROM_PATH), "--summary").stdout.splitlines()
        self.assertEqual(len(summary), 8)
        self.assertIn("Header checksum:", summary[-1])

        bank = run_tool("rom_report.py", str(ROM_PATH), "--bank", "0x03").stdout.splitlines()
        self.assertEqual(len(bank), 11)
        self.assertTrue(bank[-1].startswith("0003  0000C000"))
        decimal_bank = run_tool("rom_report.py", str(ROM_PATH), "--bank", "03").stdout.splitlines()
        self.assertEqual(decimal_bank, bank)


if __name__ == "__main__":
    unittest.main()
