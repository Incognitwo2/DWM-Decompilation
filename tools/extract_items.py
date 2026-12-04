#!/usr/bin/env python3
"""Extract canonical USA item records and names for native inventory use."""
import argparse
import hashlib
import json
from pathlib import Path

from atomic_output import validate_output_path, write_text_atomic
from extract_monsters import CHARMAP, ROM_MD5, read_rom_input

ITEM_COUNT = 44


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rom", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    validate_output_path(parser, args.output, args.rom)
    rom = read_rom_input(parser, args.rom)
    if hashlib.md5(rom).hexdigest() != ROM_MD5:
        parser.error("expected canonical USA ROM")
    items = []
    for item_id in range(ITEM_COUNT):
        name_at = 0x41 * 0x4000 + 0x48E7 - 0x4000 + item_id * 2
        pointer = int.from_bytes(rom[name_at:name_at + 2], "little")
        if not 0x4000 <= pointer < 0x8000:
            raise ValueError("item name pointer outside bank")
        start = 0x41 * 0x4000 + pointer - 0x4000
        end = rom.index(b"\xf0", start, (0x41 + 1) * 0x4000)
        name = "".join(CHARMAP[b] for b in rom[start:end])
        at = 3 * 0x4000 + 0x71DA - 0x4000 + item_id * 12
        row = rom[at:at + 12]
        if row[3] > 100:
            raise ValueError("invalid item consumption percentage")
        items.append({"id": item_id, "name": name, "raw": list(row), "group": row[0],
                      "price": int.from_bytes(row[1:3], "little"), "consume_chance": row[3],
                      "field_use": row[4], "target": row[5], "use_line": row[7],
                      "result_line": row[8], "power": row[9], "flags": row[11]})
    write_text_atomic(args.output, json.dumps({"source_rom_md5": ROM_MD5, "record_bank": 3,
        "record_address": "0x71DA", "record_size": 12, "name_bank": 0x41,
        "name_pointer_address": "0x48E7", "items": items}, indent=2) + "\n")
    print(f"Decoded {len(items)} item records and names to {args.output}")


if __name__ == "__main__":
    main()
