#!/usr/bin/env python3
"""Extract Dragon Warrior Monsters' species records as native-friendly JSON."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

from atomic_output import validate_output_path, write_text_atomic

ROM_MD5 = "1ca6579359f21d8e27b446f865bf6b83"
ROM_SIZE = 2 * 1024 * 1024
TABLE_OFFSET = 0x03 * 0x4000 + (0x4461 - 0x4000)
NAME_POINTER_TABLE_OFFSET = 0x41 * 0x4000 + (0x4339 - 0x4000)
NAME_BANK_OFFSET = 0x41 * 0x4000
RECORD_SIZE = 43
RECORD_COUNT = 221
FAMILIES = ("Slime", "Dragon", "Beast", "Flying", "Plant", "Bug", "Devil",
            "Zombie", "Material", "Boss")
GROWTH_STATS = ("hp", "mp", "attack", "defense", "agility", "intelligence")
RESISTANCE_TYPES = (
    "Fire", "Heat", "Explosion", "Wind", "Lightning", "Ice", "Accuracy",
    "Sleep", "Death", "MP", "SpellBlock", "Confusion", "DefenseDown",
    "AgilityDown", "Sacrifice", "MegaMagic", "FireBreath", "IceBreath",
    "Poison", "Paralyze", "Curse", "MissATurn", "DanceBlock", "BreathBlock",
    "Aid", "GigaSlash", "Earth",
)
FEMALE_RATIOS = (0.0, 0.1, 0.5, 0.84)
CHARMAP = {i: str(i) for i in range(10)}
CHARMAP.update({i: str(i - 10) for i in range(10, 14)})
CHARMAP.update({0x24 + i: chr(ord("A") + i) for i in range(26)})
CHARMAP.update({0x3E + i: chr(ord("a") + i) for i in range(26)})
CHARMAP.update({0x5C: "'", 0x5D: ">", 0x5E: ",", 0x5F: ".",
                 0x60: ";", 0x61: "..", 0x63: "!", 0x64: "?", 0x65: '"'})


def read_species_names(rom: bytes) -> list[str]:
    names = []
    for species_id in range(RECORD_COUNT):
        ptr_at = NAME_POINTER_TABLE_OFFSET + species_id * 2
        address = int.from_bytes(rom[ptr_at:ptr_at + 2], "little")
        if not 0x4000 <= address < 0x8000:
            raise ValueError(f"species {species_id}: invalid name pointer 0x{address:04X}")
        pos = NAME_BANK_OFFSET + address - 0x4000
        chars = []
        for _ in range(32):
            value = rom[pos]
            pos += 1
            if value == 0xF0:
                break
            if value not in CHARMAP:
                raise ValueError(f"species {species_id}: unknown name character 0x{value:02X}")
            chars.append(CHARMAP[value])
        else:
            raise ValueError(f"species {species_id}: unterminated name")
        names.append("".join(chars))
    return names


def decode_record(species_id: int, raw: bytes) -> dict[str, object]:
    family_id = raw[0]
    ratio_id = raw[3]
    if family_id >= len(FAMILIES):
        raise ValueError(f"species {species_id}: invalid family id {family_id}")
    if ratio_id >= len(FEMALE_RATIOS):
        raise ValueError(f"species {species_id}: invalid female-ratio id {ratio_id}")
    if raw[4] not in (0, 1) or raw[5] not in (0, 1):
        raise ValueError(f"species {species_id}: invalid boolean flags")
    return {
        "id": species_id,
        "family": FAMILIES[family_id],
        "level_cap": raw[1],
        "experience_curve": raw[2],
        "female_ratio_id": ratio_id,
        "female_ratio": FEMALE_RATIOS[ratio_id],
        "can_fly": bool(raw[4]),
        "metal_body": bool(raw[5]),
        "base_skills": list(raw[6:9]),
        "growth_curve_ids": dict(zip(GROWTH_STATS, raw[9:15])),
        "resistances": dict(zip(RESISTANCE_TYPES, raw[15:42])),
        "tier": raw[42],
    }


def read_rom_input(parser: argparse.ArgumentParser, path: Path) -> bytes:
    if not path.is_file():
        parser.error(f"Expected a regular ROM file at {path}")
    try:
        with path.open("rb") as source:
            rom = source.read(ROM_SIZE + 1)
    except OSError as error:
        parser.error(f"Could not read the ROM at {path}: {error}")
    if len(rom) != ROM_SIZE:
        parser.error(f"Expected a 2 MiB cartridge image at {path}")
    return rom


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rom", type=Path)
    parser.add_argument("--output", type=Path, required=True,
                        help="JSON output path")
    args = parser.parse_args()
    validate_output_path(parser, args.output, args.rom)

    rom = read_rom_input(parser, args.rom)
    md5 = hashlib.md5(rom).hexdigest()
    if md5 != ROM_MD5:
        parser.error(f"expected canonical USA ROM MD5 {ROM_MD5}, got {md5}")
    end = TABLE_OFFSET + RECORD_SIZE * RECORD_COUNT
    if end > len(rom):
        parser.error("ROM is too short to contain the species table")

    names = read_species_names(rom)
    records = [decode_record(i, rom[TABLE_OFFSET + i * RECORD_SIZE:
                                     TABLE_OFFSET + (i + 1) * RECORD_SIZE])
               for i in range(RECORD_COUNT)]
    for record, name in zip(records, names):
        record["name"] = name
        species_id = record["id"]
        record["critical_rate_party_raw"] = rom[0x53 * 0x4000 + 0x25 + species_id]
        record["critical_rate_enemy_raw"] = rom[0x53 * 0x4000 + 0x102 + species_id]
    document = {
        "source_rom_md5": md5,
        "source_table": {"bank": 3, "address": "0x4461", "record_size": RECORD_SIZE},
        "species": records,
    }
    write_text_atomic(args.output, json.dumps(document, indent=2) + "\n")
    print(f"Extracted {len(records)} species records to {args.output}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
