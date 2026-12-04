#!/usr/bin/env python3
"""Extract encounter/battle enemy rows from the USA ROM."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

from atomic_output import validate_output_path, write_text_atomic
from extract_monsters import read_rom_input

ROM_MD5 = "1ca6579359f21d8e27b446f865bf6b83"
BANK_SIZE = 0x4000
TABLE_BANK = 0x14
TABLE_ADDRESS = 0x4C1D
ROW_COUNT = 487
ROW_SIZE = 25
STAT_NAMES = ("hp", "mp", "attack", "defense", "agility", "intelligence")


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

    start = TABLE_BANK * BANK_SIZE + (TABLE_ADDRESS - 0x4000)
    end = start + ROW_COUNT * ROW_SIZE
    if end > len(rom):
        parser.error("ROM is too short to contain the enemy stats table")

    rows = []
    for enemy_id in range(ROW_COUNT):
        raw = rom[start + enemy_id * ROW_SIZE:start + (enemy_id + 1) * ROW_SIZE]
        stats = {name: int.from_bytes(raw[5 + i * 2:7 + i * 2], "little")
                 for i, name in enumerate(STAT_NAMES)}
        rows.append({
            "enemy_id": enemy_id,
            "species_id": raw[0],
            "experience_reward": int.from_bytes(raw[1:3], "little"),
            "joinability": raw[3],
            "level": raw[4],
            "stats": stats,
            "ai_weights_raw": list(raw[17:21]),
            "skills": [None if skill == 0xFF else skill for skill in raw[21:25]],
        })

    document = {
        "source_rom_md5": md5,
        "source_table": {"bank": TABLE_BANK, "address": "0x4C1D", "row_size": ROW_SIZE},
        "enemies": rows,
    }
    write_text_atomic(args.output, json.dumps(document, indent=2) + "\n")
    print(f"Extracted {len(rows)} enemy stat rows to {args.output}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
