#!/usr/bin/env python3
"""Query generated data/*.json tables and print compact JSON summaries."""

from __future__ import annotations

import argparse
import json
from pathlib import Path
from stat import S_ISREG
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
TABLE_ARRAYS = {
    "monster_species.json": {"species": dict},
    "skills.json": {"skills": dict},
    "enemy_stats.json": {"enemies": dict},
    "items.json": {"items": dict},
    "breeding.json": {"special_recipes": dict, "family_recipes": dict},
    "gate_generation.json": {},
    "progression.json": {"experience_curves": list, "stat_growth_curves": list},
    "battle_text.json": {
        "messages": str, "page1": str, "page2": str, "results": str,
        "field": str, "announcements": int,
    },
}
SAMPLE_LEVELS = (1, 10, 20, 50, 99)


def load_json(data_dir: Path, filename: str) -> dict[str, Any]:
    path = data_dir / filename
    try:
        mode = path.stat().st_mode
    except FileNotFoundError as error:
        if data_dir.absolute() == ROOT / "data":
            hint = f"Run `make data/{filename}` in the repository to generate the table."
        else:
            hint = "Pass --data-dir with a directory containing the generated tables."
        raise FileNotFoundError(f"Missing {path}. {hint}") from error
    if not S_ISREG(mode):
        raise ValueError(f"Expected a regular JSON file at {path}")
    try:
        value = json.loads(path.read_text(encoding="utf-8"))
    except (ValueError, RecursionError) as error:
        raise ValueError(f"Invalid JSON in {path}: {error}") from error
    if not isinstance(value, dict):
        raise ValueError(f"Expected a JSON object in {path}")
    for key, kind in TABLE_ARRAYS[filename].items():
        rows = value.get(key, [])
        if not isinstance(rows, list):
            raise ValueError(f"Expected an array at {key} in {path}")
        for index, row in enumerate(rows):
            if not isinstance(row, kind):
                raise ValueError(f"Invalid entry at {key}[{index}] in {path}")
    if filename == "gate_generation.json":
        tables = value.get("tables", {})
        if not isinstance(tables, dict):
            raise ValueError(f"Expected a tables object in {path}")
        for key in ("gate_floor_data", "boss_gate_encounters", "encounter_pools"):
            table = tables.get(key, {})
            if not isinstance(table, dict) or not isinstance(table.get("values", []), list):
                raise ValueError(f"Invalid table at {key} in {path}")
    return value


def parse_int(value: str) -> int | None:
    for base in (10, 0):
        try:
            return int(value, base)
        except ValueError:
            continue
    return None


def required_int(value: str) -> int:
    number = parse_int(value)
    if number is None:
        raise argparse.ArgumentTypeError(f"Expected a decimal or prefixed integer: {value}")
    return number


def cmd_summary(data_dir: Path) -> dict[str, Any]:
    files: dict[str, Any] = {}
    for name in TABLE_ARRAYS:
        path = data_dir / name
        try:
            data = load_json(data_dir, name)
        except FileNotFoundError:
            files[name] = {"exists": False}
            continue
        entry: dict[str, Any] = {"exists": True, "bytes": path.stat().st_size}
        if "source_rom_md5" in data:
            entry["rom_md5"] = data["source_rom_md5"]
        if name == "monster_species.json":
            entry["species"] = len(data.get("species", []))
        elif name == "skills.json":
            entry["skills"] = len(data.get("skills", []))
        elif name == "enemy_stats.json":
            entry["enemies"] = len(data.get("enemies", []))
        elif name == "items.json":
            entry["items"] = len(data.get("items", []))
        elif name == "breeding.json":
            entry["special_recipes"] = len(data.get("special_recipes", []))
            entry["family_recipes"] = len(data.get("family_recipes", []))
        elif name == "gate_generation.json":
            tables = data.get("tables", {})
            entry["gates"] = len(tables.get("gate_floor_data", {}).get("values", []))
            entry["encounter_pools"] = len(tables.get("encounter_pools", {}).get("values", []))
            entry["decoded_maze_screens"] = data.get("decoded_maze_screen_count")
        elif name == "progression.json":
            entry["experience_curves"] = len(data.get("experience_curves", []))
            entry["stat_growth_curves"] = len(data.get("stat_growth_curves", []))
        elif name == "battle_text.json":
            entry["messages"] = len(data.get("messages", []))
            entry["results"] = len(data.get("results", []))
            entry["field"] = len(data.get("field", []))
        files[name] = entry
    return {"data_dir": str(data_dir), "files": files}


def lookup_by_id_or_name(
    records: list[dict[str, Any]],
    query: str,
    id_key: str,
    name_key: str,
    limit: int,
) -> dict[str, Any]:
    num = parse_int(query)
    if num is not None:
        matches = [row for row in records if row.get(id_key) == num]
    else:
        needle = query.lower()
        exact = [row for row in records if str(row.get(name_key, "")).lower() == needle]
        matches = exact if exact else [
            row for row in records if needle in str(row.get(name_key, "")).lower()
        ]
    return {
        "query": query,
        "total_matches": len(matches),
        "matches": matches[:limit],
    }


def cmd_enemy(data_dir: Path, eid: int | None, species_id: int | None, limit: int) -> dict[str, Any]:
    data = load_json(data_dir, "enemy_stats.json")
    enemies = data.get("enemies", [])
    if eid is not None:
        matches = [row for row in enemies if row.get("enemy_id") == eid]
        return {"enemy_id": eid, "total_matches": len(matches), "matches": matches[:limit]}
    matches = [row for row in enemies if row.get("species_id") == species_id]
    return {
        "species_id": species_id,
        "total_matches": len(matches),
        "matches": matches[:limit],
    }


def cmd_gate(data_dir: Path, gate_id: int) -> dict[str, Any]:
    filename = "gate_generation.json"
    path = data_dir / filename
    data = load_json(data_dir, filename)
    tables = data.get("tables", {})
    gate_rows = tables.get("gate_floor_data", {}).get("values", [])
    if not (0 <= gate_id < len(gate_rows)):
        raise ValueError(f"Gate ID {gate_id} out of range 0..{len(gate_rows) - 1}")
    row = gate_rows[gate_id]
    if not isinstance(row, list) or len(row) != 8 or any(type(field) is not int for field in row):
        raise ValueError(f"Invalid gate_floor_data row for gate {gate_id} in {path}")
    boss_rows = tables.get("boss_gate_encounters", {}).get("values", [])
    pools = tables.get("encounter_pools", {}).get("values", [])
    selection = tables.get("encounter_pool_selection")
    bands = []
    if selection is not None:
        try:
            base = selection["base_pools"][gate_id]
            thresholds = selection["depth_thresholds"][gate_id]
        except (IndexError, KeyError, TypeError) as error:
            raise ValueError(f"Missing encounter bands for gate {gate_id} in {path}") from error
        if type(base) is not int or not isinstance(thresholds, list) or any(
            type(depth) is not int for depth in thresholds
        ):
            raise ValueError(f"Invalid encounter bands for gate {gate_id} in {path}")
        bands = [
            {"first_floor": depth, "pool": base + index}
            for index, depth in enumerate([1, *thresholds])
            if depth < row[3]
        ]
    pool_summaries = {}
    for band in bands:
        pool = band["pool"]
        if not 0 <= pool < len(pools):
            raise ValueError(f"Gate {gate_id} references encounter pool {pool} outside "
                             f"0..{len(pools) - 1} in {path}")
        pool_summaries[str(pool)] = pools[pool]
    return {
        "gate_id": gate_id,
        "gate_floor_data": {
            "floor_type_1": row[0],
            "floor_type_2": row[1],
            "floor_type_3": row[2],
            "last_floor": row[3],
            "boss_map_type": row[4],
            "boss_x": row[5],
            "boss_y": row[6],
            "boss_depth_tier": row[7],
        },
        "boss_gate_encounter": boss_rows[gate_id] if gate_id < len(boss_rows) else None,
        "encounter_bands": bands if selection is not None else None,
        "referenced_pools": pool_summaries,
        "total_encounter_pools": len(pools),
    }


def cmd_breeding(data_dir: Path, query: str, limit: int) -> dict[str, Any]:
    data = load_json(data_dir, "breeding.json")
    num = parse_int(query)
    needle = query.lower()
    family_recipes = data.get("family_recipes", [])
    result_names: dict[int, str] = {}
    if num is None and family_recipes:
        try:
            species = load_json(data_dir, "monster_species.json")
        except FileNotFoundError:
            pass
        else:
            rows = species.get("species")
            if isinstance(rows, list) and species.get("source_rom_md5") == data.get("source_rom_md5"):
                result_names = {
                    row["id"]: row["name"]
                    for row in rows
                    if isinstance(row, dict) and type(row.get("id")) is int
                    and isinstance(row.get("name"), str)
                }

    def matches_recipe(row: dict[str, Any]) -> bool:
        if num is not None:
            return num in (row.get("result"), row.get("parent1"), row.get("parent2"))
        return any(
            needle in str(row.get(key, "")).lower()
            for key in ("result_name", "parent1_name", "parent2_name")
        )

    special = [row for row in data.get("special_recipes", []) if matches_recipe(row)]
    family = []
    for row in family_recipes:
        name = result_names.get(row.get("result"))
        if name is not None and "result_name" not in row:
            row = {**row, "result_name": name}
        if matches_recipe(row):
            family.append(row)
    return {
        "query": query,
        "special_total": len(special),
        "special_matches": special[:limit],
        "family_total": len(family),
        "family_matches": family[:limit],
    }


def cmd_battle_text(data_dir: Path, query: str, limit: int) -> dict[str, Any]:
    data = load_json(data_dir, "battle_text.json")
    num = parse_int(query)
    messages = data.get("messages", [])
    if num is not None:
        if not (0 <= num < len(messages)):
            raise ValueError(f"Message index {num} out of range 0..{len(messages) - 1}")
        announcements = data.get("announcements", [])
        return {
            "index": num,
            "hex": f"0x{num:02X}",
            "message": messages[num],
            "announcement": announcements[num] if num < len(announcements) else None,
        }
    needle = query.lower()
    hits: list[dict[str, Any]] = []
    buckets = {
        bucket: enumerate(data.get(bucket, []))
        for bucket in ("messages", "page1", "page2", "results", "field")
    }
    buckets["loose_results"] = (
        (int(index, 16), text) for index, text in data.get("loose_results", {}).items()
    )
    for bucket, rows in buckets.items():
        for idx, text in rows:
            if needle in text.lower():
                if len(hits) == limit:
                    return {"query": query, "truncated": True, "matches": hits}
                hits.append({"bucket": bucket, "index": idx, "text": text})
    return {"query": query, "truncated": False, "matches": hits}


def cmd_progression(data_dir: Path, curve_id: int) -> dict[str, Any]:
    data = load_json(data_dir, "progression.json")
    exp_curves = data.get("experience_curves", [])
    stat_curves = data.get("stat_growth_curves", [])
    if not (0 <= curve_id < len(exp_curves)):
        raise ValueError(f"Curve ID {curve_id} out of range 0..{len(exp_curves) - 1}")
    exp = exp_curves[curve_id]
    stat = stat_curves[curve_id] if curve_id < len(stat_curves) else []
    samples = {
        str(lvl): {
            "exp": exp[lvl - 1] if lvl - 1 < len(exp) else None,
            "stat_delta": stat[lvl - 1] if lvl - 1 < len(stat) else None,
        }
        for lvl in SAMPLE_LEVELS
    }
    return {
        "curve_id": curve_id,
        "exp_len": len(exp),
        "exp_min": min(exp) if exp else None,
        "exp_max": max(exp) if exp else None,
        "stat_len": len(stat),
        "stat_sum": sum(stat) if stat else None,
        "stat_min": min(stat) if stat else None,
        "stat_max": max(stat) if stat else None,
        "samples": samples,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--data-dir", type=Path, default=ROOT / "data")
    parser.add_argument("--limit", type=int, default=15, help="Maximum matches to include")
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--summary", action="store_true", help="Summarize all data/*.json tables")
    group.add_argument("--species", metavar="ID_OR_NAME", help="Query monster_species.json")
    group.add_argument("--skill", metavar="ID_OR_NAME", help="Query skills.json")
    group.add_argument("--enemy", type=required_int, metavar="EID", help="Query enemy_stats.json by enemy_id")
    group.add_argument(
        "--enemy-species", type=required_int, metavar="SPECIES_ID", help="List enemy rows for species_id"
    )
    group.add_argument("--item", metavar="ID_OR_NAME", help="Query items.json")
    group.add_argument("--gate", type=required_int, metavar="GATE_ID", help="Query gate_generation.json (0..31)")
    group.add_argument("--breeding", metavar="ID_OR_NAME", help="Query breeding.json recipes")
    group.add_argument(
        "--battle-text", metavar="ID_OR_QUERY", help="Query battle_text.json by index or substring"
    )
    group.add_argument(
        "--progression", type=required_int, metavar="CURVE_ID", help="Summarize progression.json curve (0..31)"
    )
    args = parser.parse_args()

    limit = args.limit
    if limit < 0:
        parser.error("--limit must be non-negative")
    try:
        if args.summary:
            result = cmd_summary(args.data_dir)
        elif args.species is not None:
            data = load_json(args.data_dir, "monster_species.json")
            result = lookup_by_id_or_name(data.get("species", []), args.species, "id", "name", limit)
        elif args.skill is not None:
            data = load_json(args.data_dir, "skills.json")
            result = lookup_by_id_or_name(data.get("skills", []), args.skill, "id", "name", limit)
        elif args.enemy is not None:
            result = cmd_enemy(args.data_dir, args.enemy, None, limit)
        elif args.enemy_species is not None:
            result = cmd_enemy(args.data_dir, None, args.enemy_species, limit)
        elif args.item is not None:
            data = load_json(args.data_dir, "items.json")
            result = lookup_by_id_or_name(data.get("items", []), args.item, "id", "name", limit)
        elif args.gate is not None:
            result = cmd_gate(args.data_dir, args.gate)
        elif args.breeding is not None:
            result = cmd_breeding(args.data_dir, args.breeding, limit)
        elif args.battle_text is not None:
            result = cmd_battle_text(args.data_dir, args.battle_text, limit)
        else:
            result = cmd_progression(args.data_dir, args.progression)
    except (OSError, ValueError) as exc:
        print(json.dumps({"error": str(exc)}, indent=2))
        return 1

    print(json.dumps(result, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
