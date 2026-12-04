#!/usr/bin/env python3
"""Extract the USA ROM's special and family breeding recipe tables."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

from atomic_output import read_json_object, validate_output_path, write_text_atomic
from extract_monsters import CHARMAP, RECORD_COUNT as SPECIES_COUNT, ROM_MD5, read_rom_input

SPECIAL_COUNT = 825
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
BANK14 = 0x14 * 0x4000 - 0x4000


def created_names(rom: bytes) -> tuple[list[dict[str, int | str]], list[int]]:
    """$14:$4308-$4459: fixed nicknames by enemy id ($4469 copies 8 bytes to
    roster +$01) and ids created as eggs ($4586 sets +$63). Names with
    glyphs outside the known character map are skipped."""
    def name(address: int) -> str | None:
        out = ""
        for value in rom[BANK14 + address:BANK14 + address + 8]:
            if value == 0xF0:
                break
            if value not in CHARMAP or not CHARMAP[value].isalpha():
                return None
            out += CHARMAP[value]
        return out or None

    def word(address: int) -> int:
        return rom[BANK14 + address] | rom[BANK14 + address + 1] << 8

    names: list[dict[str, int | str]] = []
    # Low ids: `cp n; ld de,name; jp z,$4469`.
    at = 0x4308
    while at < 0x4413:
        if (rom[BANK14 + at] == 0xFE and rom[BANK14 + at + 2] == 0x11
                and rom[BANK14 + at + 5] == 0xCA and word(at + 6) == 0x4469):
            text = name(word(at + 3))
            if text:
                names.append({"eid": rom[BANK14 + at + 1], "nickname": text})
            at += 8
        else:
            at += 1
    # High ids ($DA13 != 0): `cp n; jr/jp z,case` from $4413.
    eggs = []
    at = 0x4413 + 3
    while rom[BANK14 + at] == 0xFE:
        value = rom[BANK14 + at + 1]
        if rom[BANK14 + at + 2] == 0x11:  # ld de,name; jr z,$4469
            target, nick = 0x4469, word(at + 3)
            at += 7
        elif rom[BANK14 + at + 2] == 0x28:  # jr z,case
            target = at + 4 + rom[BANK14 + at + 3]
            at += 4
        else:  # jp z,case
            target = word(at + 3)
            at += 5
        if target != 0x4469:
            code = rom[BANK14 + target:BANK14 + target + 24]
            if code[:3] == bytes((0x21, 0x24, 0xCB)):
                eggs.append(0x100 + value)
                continue
            at_nick = code.find(bytes((0x21, 0xC2, 0xCA, 0x11)))
            if at_nick < 0:
                raise ValueError(f"unexpected creation case at $14:${target:04X}")
            nick = code[at_nick + 4] | code[at_nick + 5] << 8
        text = name(nick)
        if text:
            names.append({"eid": 0x100 + value, "nickname": text})
    return names, eggs
FAMILY_NAMES = ("Slime", "Dragon", "Beast", "Flying", "Plant", "Bug", "Devil", "Zombie", "Material", "Boss")


def matcher_name(value: int, names: list[str]) -> str:
    if value < len(names):
        return names[value]
    if 0xF0 <= value <= 0xF9:
        return f"{FAMILY_NAMES[value - 0xF0]} family"
    return f"0x{value:02X}"


def read_species_names(path: Path, rom_md5: str) -> list[str]:
    document = read_json_object(path)
    if document is None:
        raise ValueError(f"Expected a species JSON object in {path}")
    if document.get("source_rom_md5") != rom_md5:
        raise ValueError(f"Species table {path} does not match the ROM")
    rows = document.get("species")
    if not isinstance(rows, list) or len(rows) != SPECIES_COUNT:
        raise ValueError(f"Expected {SPECIES_COUNT} species in {path}")

    names: dict[int, str] = {}
    for row in rows:
        if not isinstance(row, dict):
            raise ValueError(f"Invalid species row in {path}")
        species_id, name = row.get("id"), row.get("name")
        if type(species_id) is not int or not 0 <= species_id < SPECIES_COUNT:
            raise ValueError(f"Invalid species ID in {path}: {species_id!r}")
        if species_id in names:
            raise ValueError(f"Duplicate species ID in {path}: {species_id}")
        if not isinstance(name, str):
            raise ValueError(f"Invalid name for species {species_id} in {path}")
        names[species_id] = name
    return [names[species_id] for species_id in range(SPECIES_COUNT)]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rom", type=Path)
    parser.add_argument("species", type=Path, help="JSON emitted by extract_monsters.py")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    validate_output_path(parser, args.output, args.rom, args.species)
    rom = read_rom_input(parser, args.rom)
    md5 = hashlib.md5(rom).hexdigest()
    if md5 != ROM_MD5:
        parser.error(f"expected canonical USA ROM MD5 {ROM_MD5}, got {md5}")
    try:
        names = read_species_names(args.species, md5)
    except (OSError, ValueError) as error:
        parser.error(str(error))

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
    fixed_names, created_eggs = created_names(rom)
    if {"eid": 1, "nickname": "Slib"} not in fixed_names or created_eggs != [0x15E]:
        raise ValueError("unexpected fixed creation names or eggs at $14:$4308")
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
        "created_names": fixed_names,
        "created_eggs": created_eggs,
        "special_recipes": special,
        "family_recipes": family,
    }
    write_text_atomic(args.output, json.dumps(document, indent=2) + "\n")
    print(f"Decoded and round-trip checked {len(special)} special recipes and "
          f"{recipe_count} family recipes/{separator_count} separators to {args.output}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
