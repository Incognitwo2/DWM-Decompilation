#!/usr/bin/env python3
"""Extract the game's experience and per-level stat growth curves."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

from atomic_output import validate_output_path, write_text_atomic
from extract_monsters import read_rom_input

ROM_MD5 = "1ca6579359f21d8e27b446f865bf6b83"
BANK_SIZE = 0x4000
EXP_ADDRESS = 0x41E6
GROWTH_ADDRESS = 0x6706
CURVE_COUNT = 32
LEVEL_COUNT = 99


def bank_offset(bank: int, address: int) -> int:
    if not 0x4000 <= address < 0x8000:
        raise ValueError(f"address 0x{address:04X} is outside switchable ROM window")
    return bank * BANK_SIZE + (address - 0x4000)


def read_exp_curves(rom: bytes) -> list[list[int]]:
    start = bank_offset(0x13, EXP_ADDRESS)
    curves = []
    for curve_id in range(CURVE_COUNT):
        values = []
        base = start + curve_id * LEVEL_COUNT * 3
        for level_index in range(LEVEL_COUNT):
            at = base + level_index * 3
            values.append(int.from_bytes(rom[at:at + 3], "little"))
        if values[0] != 0:
            raise ValueError(f"experience curve {curve_id} does not start at 0")
        curves.append(values)
    return curves


def read_growth_curves(rom: bytes) -> list[list[int]]:
    start = bank_offset(0x13, GROWTH_ADDRESS)
    return [list(rom[start + curve_id * LEVEL_COUNT:
                     start + (curve_id + 1) * LEVEL_COUNT])
            for curve_id in range(CURVE_COUNT)]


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

    exp_curves = read_exp_curves(rom)
    non_monotonic = [
        {"curve": curve_id, "level_index": i, "previous": values[i - 1], "current": values[i]}
        for curve_id, values in enumerate(exp_curves)
        for i in range(1, len(values))
        if values[i] < values[i - 1]
    ]
    document = {
        "source_rom_md5": md5,
        "source_bank": 0x13,
        "level_index_note": "index 0 is level 1; experience is cumulative threshold",
        "experience_curves": exp_curves,
        "non_monotonic_experience_thresholds": non_monotonic,
        "stat_growth_curves": read_growth_curves(rom),
    }
    write_text_atomic(args.output, json.dumps(document, indent=2) + "\n")
    print(f"Extracted {CURVE_COUNT} experience and stat growth curves to {args.output}")
    if non_monotonic:
        print(f"Preserved {len(non_monotonic)} non-monotonic EXP threshold(s) for review")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
