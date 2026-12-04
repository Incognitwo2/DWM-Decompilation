#!/usr/bin/env python3
"""Decode skill names, MP costs, battle records, and learn requirements."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

from atomic_output import validate_output_path, write_text_atomic
from extract_monsters import read_rom_input

ROM_MD5 = "1ca6579359f21d8e27b446f865bf6b83"
SKILL_COUNT = 222
LEARNABLE_COUNT = 218
SKILL_NAME_PTR = 0x41 * 0x4000 + (0x4539 - 0x4000)
SKILL_NAME_BANK = 0x41 * 0x4000
MP_COSTS = 0x07 * 0x4000 + (0x570C - 0x4000)
LEARN_REQS = 0x06 * 0x4000 + (0x50E0 - 0x4000)
SKILL_RECORDS = 0x54 * 0x4000 + (0x41CF - 0x4000)
RECORD_SIZE = 19
REQ_SIZE = 18
STAT_NAMES = ("hp", "mp", "attack", "defense", "agility", "intelligence")

CHARMAP = {i: str(i) for i in range(10)}
CHARMAP.update({i: str(i - 10) for i in range(10, 14)})
CHARMAP.update({0x24 + i: chr(ord("A") + i) for i in range(26)})
CHARMAP.update({0x3E + i: chr(ord("a") + i) for i in range(26)})
CHARMAP.update({0x5C: "'", 0x5D: ">", 0x5E: ",", 0x5F: ".",
                 0x60: ";", 0x61: "..", 0x63: "!", 0x64: "?", 0x65: '"'})


def decode_names(rom: bytes) -> list[str]:
    names = []
    for skill_id in range(SKILL_COUNT):
        at = SKILL_NAME_PTR + skill_id * 2
        address = int.from_bytes(rom[at:at + 2], "little")
        if not 0x4000 <= address < 0x8000:
            raise ValueError(f"skill {skill_id}: invalid pointer 0x{address:04X}")
        pos = SKILL_NAME_BANK + address - 0x4000
        chars = []
        for _ in range(32):
            byte = rom[pos]
            pos += 1
            if byte == 0xF0:
                break
            if byte not in CHARMAP:
                raise ValueError(f"skill {skill_id}: unknown name byte 0x{byte:02X}")
            chars.append(CHARMAP[byte])
        else:
            raise ValueError(f"skill {skill_id}: unterminated name")
        names.append("".join(chars))
    return names


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rom", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    validate_output_path(parser, args.output, args.rom)
    rom = read_rom_input(parser, args.rom)
    md5 = hashlib.md5(rom).hexdigest()
    if md5 != ROM_MD5:
        parser.error(f"expected canonical USA ROM MD5 {ROM_MD5}, got {md5}")

    names = decode_names(rom)
    skills = []
    for skill_id, name in enumerate(names):
        cost_at = MP_COSTS + skill_id * 2
        record_at = SKILL_RECORDS + skill_id * RECORD_SIZE
        record = rom[record_at:record_at + RECORD_SIZE]
        skill = {
            "id": skill_id,
            "name": name,
            "mp_cost": int.from_bytes(rom[cost_at:cost_at + 2], "little"),
            "effect_class": record[0],
            "category": record[1],
            "target_mode": record[2],
            "ai_weight": record[3],
            "record_mp_cost": record[4],
            "status_id": record[5],
            "damage_class": record[6],
            "flags": list(record[7:11]),
            "party_power": {"min": int.from_bytes(record[11:13], "little"),
                            "range": int.from_bytes(record[13:15], "little")},
            "enemy_power": {"min": int.from_bytes(record[15:17], "little"),
                            "range": int.from_bytes(record[17:19], "little")},
        }
        if skill_id < LEARNABLE_COUNT:
            req_at = LEARN_REQS + skill_id * REQ_SIZE
            req = rom[req_at:req_at + REQ_SIZE]
            prerequisites = []
            for value in req[13:18]:
                if value == 0xFF:
                    break
                prerequisites.append(value)
            skill["learn"] = {
                "level": req[0],
                "minimum_stats": {name: int.from_bytes(req[1 + i * 2:3 + i * 2], "little")
                                  for i, name in enumerate(STAT_NAMES)},
                "prerequisites": prerequisites,
            }
        skills.append(skill)

    doc = {"source_rom_md5": md5, "skills": skills,
           "learn_requirement_count": LEARNABLE_COUNT}
    write_text_atomic(args.output, json.dumps(doc, indent=2) + "\n")
    print(f"Extracted {len(skills)} skill records to {args.output}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
