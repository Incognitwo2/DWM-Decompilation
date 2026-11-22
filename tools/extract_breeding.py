#!/usr/bin/env python3
"""Extract the USA ROM's special and family breeding recipe tables."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

ROM_MD5 = "1ca6579359f21d8e27b446f865bf6b83"
SPECIAL_COUNT = 825
SPECIES_COUNT = 221
SPECIAL_OFFSET = 0x16 * 0x4000 + 0x4B30 - 0x4000
FAMILY_OFFSET = 0x16 * 0x4000 + 0x4974 - 0x4000
# $16:$44A3/$4838 map a skill to the first skill of its line before adding it to
# an offspring's 25 candidates; $14:$47C7 reads the identical table at $491D.
SKILL_LINE_OFFSET = 0x16 * 0x4000 + 0x4874 - 0x4000
SKILL_LINE_MIRROR = 0x14 * 0x4000 + 0x491D - 0x4000
# $16:$414D: an offspring is female when the RNG byte is below this entry.
GENDER_OFFSET = 0x16 * 0x4000 + 0x44CC - 0x4000
GENDER_THRESHOLDS = (0x00, 0x1A, 0x80, 0xD6)
# $14:$42BB: a created monster's gender byte per enemy id ($FF rolls with
# the identical thresholds at $14:$459E).
CREATED_GENDER_OFFSET = 0x14 * 0x4000 + 0x4A1D - 0x4000
CREATED_THRESHOLDS_OFFSET = 0x14 * 0x4000 + 0x459E - 0x4000
ENEMY_COUNT = 487
FAMILY_NAMES = ("Slime", "Dragon", "Beast", "Flying", "Plant", "Bug", "Devil", "Zombie", "Material", "Boss")


def matcher_name(value: int, names: list[str]) -> str:
    if value < len(names):
        return names[value]
    if 0xF0 <= value <= 0xF9:
        return f"{FAMILY_NAMES[value - 0xF0]} family"
    return f"0x{value:02X}"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rom", type=Path)
    parser.add_argument("species", type=Path, help="JSON emitted by extract_monsters.py")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    rom = args.rom.read_bytes()
    md5 = hashlib.md5(rom).hexdigest()
    if md5 != ROM_MD5:
        parser.error(f"expected canonical USA ROM MD5 {ROM_MD5}, got {md5}")
    names = [row["name"] for row in json.loads(args.species.read_text(encoding="utf-8"))["species"]]

    special: list[dict[str, int | str]] = []
    for i in range(SPECIAL_COUNT + 1):
        at = SPECIAL_OFFSET + i * 5
        row = rom[at:at + 5]
        if len(row) != 5:
            raise ValueError("special recipe table extends beyond the ROM")
        if row[0] == 0xFF:
            break
        p1, p2, minimum_plus, result, plus_modifier = row
        special.append({
            "index": i,
            "parent1": p1,
            "parent1_name": matcher_name(p1, names),
            "parent2": p2,
            "parent2_name": matcher_name(p2, names),
            "minimum_plus": minimum_plus,
            "result": result,
            "result_name": names[result] if result < len(names) else f"ID {result}",
            "plus_modifier": plus_modifier,
        })
    if len(special) != SPECIAL_COUNT:
        raise ValueError(f"expected {SPECIAL_COUNT} special recipes before terminator, found {len(special)}")
    if rom[SPECIAL_OFFSET + SPECIAL_COUNT * 5] != 0xFF:
        raise ValueError("special recipe terminator is not at the expected offset")
    special_bytes = b"".join(bytes((row["parent1"], row["parent2"], row["minimum_plus"],
                                    row["result"], row["plus_modifier"])) for row in special)
    special_bytes += b"\xff"
    if rom[SPECIAL_OFFSET:SPECIAL_OFFSET + len(special_bytes)] != special_bytes:
        raise ValueError("special recipe decode does not round-trip to the ROM bytes")

    family: list[dict[str, int | str | None]] = []
    for species_id in range(SPECIES_COUNT + 1):
        at = FAMILY_OFFSET + species_id * 2
        p1, p2 = rom[at], rom[at + 1]
        if p1 == 0 and p2 == 0:
            family.append({"result": None, "parent1": None, "parent2": None})
            break
        if p1 == 0xFF and p2 == 0xFF:
            family.append({"result": species_id, "parent1": None, "parent2": None})
        else:
            family.append({
                "result": species_id,
                "parent1": p1,
                "parent1_name": matcher_name(p1, names),
                "parent2": p2,
                "parent2_name": matcher_name(p2, names),
            })
    if len(family) != SPECIES_COUNT + 1 or family[-1]["result"] is not None:
        raise ValueError("family recipe terminator is missing or at the wrong position")
    family_bytes = b"".join(
        b"\xff\xff" if row["parent1"] is None else bytes((row["parent1"], row["parent2"]))
        for row in family[:-1]
    ) + b"\x00\x00"
    if rom[FAMILY_OFFSET:FAMILY_OFFSET + len(family_bytes)] != family_bytes:
        raise ValueError("family recipe decode does not round-trip to the ROM bytes")
    recipe_count = sum(row["parent1"] is not None for row in family[:-1])
    separator_count = len(family) - 1 - recipe_count
    if (recipe_count, separator_count) != (197, 24):
        raise ValueError(f"unexpected family table shape: {recipe_count} recipes, "
                         f"{separator_count} separators")

    skill_lines = list(rom[SKILL_LINE_OFFSET:SKILL_LINE_OFFSET + 256])
    if bytes(skill_lines) != rom[SKILL_LINE_MIRROR:SKILL_LINE_MIRROR + 256]:
        raise ValueError("skill line tables at $16:$4874 and $14:$491D differ")
    if any(base != 0xFF and skill_lines[base] != base for base in skill_lines):
        raise ValueError("a skill line base does not map to itself")
    if tuple(rom[GENDER_OFFSET:GENDER_OFFSET + 4]) != GENDER_THRESHOLDS:
        raise ValueError("offspring gender thresholds differ from $16:$44CC")
    if tuple(rom[CREATED_THRESHOLDS_OFFSET:CREATED_THRESHOLDS_OFFSET + 4]) != GENDER_THRESHOLDS:
        raise ValueError("creation gender thresholds differ from $14:$459E")
    created_gender = list(rom[CREATED_GENDER_OFFSET:CREATED_GENDER_OFFSET + ENEMY_COUNT])
    if any(g not in (0, 1, 0xFF) for g in created_gender):
        raise ValueError("unexpected created-gender byte at $14:$4A1D")

    document = {
        "source_rom_md5": md5,
        "tables": {
            "special": {"bank": 0x16, "address": "0x4B30", "entry_size": 5, "count": len(special)},
            "family": {"bank": 0x16, "address": "0x4974", "entry_size": 2, "slots_including_terminator": len(family)},
            "skill_line_base": {"bank": 0x16, "address": "0x4874", "entry_size": 1, "count": 256},
            "gender_thresholds": {"bank": 0x16, "address": "0x44CC", "entry_size": 1, "count": 4},
            "created_gender": {"bank": 0x14, "address": "0x4A1D", "entry_size": 1, "count": ENEMY_COUNT},
        },
        "skill_line_base": skill_lines,
        "gender_thresholds": list(GENDER_THRESHOLDS),
        "created_gender": created_gender,
        "special_recipes": special,
        "family_recipes": family,
    }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(document, indent=2) + "\n", encoding="utf-8")
    print(f"Decoded and round-trip checked {len(special)} special recipes and "
          f"{recipe_count} family recipes/{separator_count} separators to {args.output}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
