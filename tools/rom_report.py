#!/usr/bin/env python3
"""Print cartridge header and per-bank byte statistics for a GB/GBC ROM."""

from __future__ import annotations

import argparse
import math
import os
from pathlib import Path

BANK_SIZE = 0x4000
# Game Boy cartridge header codes from Pan Docs.
# https://gbdev.io/pandocs/The_Cartridge_Header.html
ROM_SIZES = {code: 32 << code for code in range(9)}
RAM_SIZES = {0: 0, 2: 8, 3: 32, 4: 128, 5: 64}
MAPPERS = {
    0x00: "ROM only",
    0x01: "MBC1",
    0x02: "MBC1+RAM",
    0x03: "MBC1+RAM+battery",
    0x05: "MBC2",
    0x06: "MBC2+battery",
    0x08: "ROM+RAM",
    0x09: "ROM+RAM+battery",
    0x0B: "MMM01",
    0x0C: "MMM01+RAM",
    0x0D: "MMM01+RAM+battery",
    0x0F: "MBC3+RTC+battery",
    0x10: "MBC3+RTC+RAM+battery",
    0x11: "MBC3",
    0x12: "MBC3+RAM",
    0x13: "MBC3+RAM+battery",
    0x19: "MBC5",
    0x1A: "MBC5+RAM",
    0x1B: "MBC5+RAM+battery",
    0x1C: "MBC5+rumble",
    0x1D: "MBC5+rumble+RAM",
    0x1E: "MBC5+rumble+RAM+battery",
    0x20: "MBC6",
    0x22: "MBC7+sensor+rumble+RAM+battery",
    0xFC: "Pocket Camera",
    0xFD: "Bandai TAMA5",
    0xFE: "HuC3",
    0xFF: "HuC1+RAM+battery",
}


def printable_title(raw: bytes) -> str:
    title, _, _ = raw.partition(b"\0")
    return "".join(chr(c) if 32 <= c < 127 else "." for c in title)


def entropy(data: bytes) -> float:
    counts = [0] * 256
    for byte in data:
        counts[byte] += 1
    length = len(data)
    return -sum((n / length) * math.log2(n / length) for n in counts if n)


def parse_bank(value: str) -> int:
    try:
        return int(value, 10)
    except ValueError:
        return int(value, 0)


def print_header(path: Path, header: bytes, size: int) -> None:
    title_end = 0x143 if header[0x143] & 0x80 else 0x144
    title = printable_title(header[0x134:title_end])
    rom_code, ram_code = header[0x148], header[0x149]
    rom_size = ROM_SIZES.get(rom_code)
    rom_label = f"{rom_size} KiB" if rom_size is not None else "unknown"
    if rom_size is not None and rom_size * 1024 != size:
        rom_label += ", MISMATCH"
    ram_label = "unused" if ram_code == 1 else f"{RAM_SIZES.get(ram_code, '?')} KiB"
    checksum = 0
    for byte in header[0x134:0x14D]:
        checksum = (checksum - byte - 1) & 0xFF

    print(f"File: {path}")
    print(f"Size: {size:,} bytes ({size // BANK_SIZE} complete 16 KiB banks)")
    print(f"Title field: {title!r}")
    print(f"CGB flag: 0x{header[0x143]:02X}; SGB flag: 0x{header[0x146]:02X}")
    print(f"Mapper: 0x{header[0x147]:02X} ({MAPPERS.get(header[0x147], 'unknown')})")
    print(f"Header ROM size code: 0x{rom_code:02X} ({rom_label})")
    print(f"Header RAM size code: 0x{ram_code:02X} ({ram_label})")
    print(f"Header checksum: stored 0x{header[0x14D]:02X}, calculated 0x{checksum:02X}, "
          f"{'valid' if header[0x14D] == checksum else 'MISMATCH'}")


def report(path: Path, summary: bool, bank: int | None) -> None:
    if not path.is_file():
        raise ValueError(f"Not a regular ROM file: {path}")
    with path.open("rb") as rom:
        size = os.fstat(rom.fileno()).st_size
        header = rom.read(0x150)
        if len(header) < 0x150:
            raise ValueError("File is too short to contain a Game Boy cartridge header")
        banks = size // BANK_SIZE
        if bank is not None and not 0 <= bank < banks:
            raise ValueError(f"Bank {bank:#04x} is outside the {banks} complete banks")

        print_header(path, header, size)
        if summary:
            return
        print("\nBank  Offset    Zero%  Unique  Entropy(bits/byte)")
        for index in range(banks) if bank is None else (bank,):
            start = index * BANK_SIZE
            rom.seek(start)
            block = rom.read(BANK_SIZE)
            if len(block) != BANK_SIZE:
                raise ValueError(f"File ended while reading bank {index:#04x}")
            print(f"{index:04X}  {start:08X}  {100 * block.count(0) / BANK_SIZE:5.1f}%  "
                  f"{len(set(block)):6d}  {entropy(block):.3f}")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rom", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--summary", action="store_true", help="Print only cartridge header summary")
    mode.add_argument("--bank", type=parse_bank, help="Print header and stats for one bank (e.g. 0x03)")
    args = parser.parse_args()
    try:
        report(args.rom, args.summary, args.bank)
    except (OSError, ValueError) as error:
        parser.error(str(error))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
