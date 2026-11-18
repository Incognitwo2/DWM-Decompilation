#!/usr/bin/env python3
"""Print cartridge header and per-bank byte statistics for a GB/GBC ROM."""

from __future__ import annotations

import argparse
import math
from pathlib import Path

ROM_SIZES = {0x00: 32, 0x01: 64, 0x02: 128, 0x03: 256, 0x04: 512,
             0x05: 1024, 0x06: 2048, 0x07: 4096, 0x08: 8192}
RAM_SIZES = {0: 0, 1: 2, 2: 8, 3: 32, 4: 128, 5: 64}
MAPPERS = {0x00: "ROM only", 0x01: "MBC1", 0x05: "MBC2", 0x0F: "MBC3+RTC",
           0x10: "MBC3+RTC+RAM+battery", 0x11: "MBC3", 0x12: "MBC3+RAM",
           0x13: "MBC3+RAM+battery", 0x19: "MBC5", 0x1A: "MBC5+RAM",
           0x1B: "MBC5+RAM+battery", 0x1C: "MBC5+rumble",
           0x1D: "MBC5+rumble+RAM", 0x1E: "MBC5+rumble+RAM+battery"}


def printable_title(raw: bytes) -> str:
    return "".join(chr(c) if 32 <= c < 127 else "." for c in raw).rstrip(".")


def entropy(data: bytes) -> float:
    counts = [0] * 256
    for byte in data:
        counts[byte] += 1
    length = len(data)
    return -sum((n / length) * math.log2(n / length) for n in counts if n)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rom", type=Path)
    args = parser.parse_args()
    data = args.rom.read_bytes()
    if len(data) < 0x150:
        parser.error("file is too short to contain a Game Boy cartridge header")

    title_end = 0x143 if data[0x143] in (0x80, 0xC0) else 0x144
    title = printable_title(data[0x134:title_end])
    rom_code, ram_code = data[0x148], data[0x149]
    banks = len(data) // 0x4000
    checksum = 0
    for byte in data[0x134:0x14D]:
        checksum = (checksum - byte - 1) & 0xFF

    print(f"File: {args.rom}")
    print(f"Size: {len(data):,} bytes ({banks} complete 16 KiB banks)")
    print(f"Title field: {title!r}")
    print(f"CGB flag: 0x{data[0x143]:02X}; SGB flag: 0x{data[0x146]:02X}")
    print(f"Mapper: 0x{data[0x147]:02X} ({MAPPERS.get(data[0x147], 'unknown')})")
    print(f"Header ROM size code: 0x{rom_code:02X} ({ROM_SIZES.get(rom_code, '?')} KiB)")
    print(f"Header RAM size code: 0x{ram_code:02X} ({RAM_SIZES.get(ram_code, '?')} KiB)")
    print(f"Header checksum: stored 0x{data[0x14D]:02X}, calculated 0x{checksum:02X}, "
          f"{'valid' if data[0x14D] == checksum else 'MISMATCH'}")
    print("\nBank  Offset    Zero%  Unique  Entropy(bits/byte)")
    for bank in range(banks):
        start = bank * 0x4000
        block = data[start:start + 0x4000]
        zeros = block.count(0)
        print(f"{bank:04X}  {start:08X}  {100 * zeros / len(block):5.1f}%  "
              f"{len(set(block)):6d}  {entropy(block):.3f}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
