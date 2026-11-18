#!/usr/bin/env python3
"""Decode raw 2bpp Game Boy tile data from one 16 KiB ROM bank to PNG."""

from __future__ import annotations

import argparse
import struct
import zlib
from pathlib import Path

BANK_SIZE = 0x4000
TILE_SIZE = 16
TILES_PER_ROW = 32
ROWS = 32
PALETTE = ((248, 248, 248), (168, 168, 168), (80, 80, 80), (8, 8, 8))


def chunk(tag: bytes, payload: bytes) -> bytes:
    return (struct.pack(">I", len(payload)) + tag + payload +
            struct.pack(">I", zlib.crc32(tag + payload) & 0xFFFFFFFF))


def decode_bank(data: bytes) -> bytes:
    """Return a 256x256 RGB pixel buffer, with transparent/unused bytes white."""
    width = TILES_PER_ROW * 8
    height = ROWS * 8
    pixels = bytearray([248] * (width * height * 3))
    tile_count = min(len(data) // TILE_SIZE, TILES_PER_ROW * ROWS)

    for tile in range(tile_count):
        tile_x = (tile % TILES_PER_ROW) * 8
        tile_y = (tile // TILES_PER_ROW) * 8
        base = tile * TILE_SIZE
        for y in range(8):
            low = data[base + y * 2]
            high = data[base + y * 2 + 1]
            for x in range(8):
                bit = 7 - x
                color = ((low >> bit) & 1) | (((high >> bit) & 1) << 1)
                r, g, b = PALETTE[color]
                pos = ((tile_y + y) * width + tile_x + x) * 3
                pixels[pos:pos + 3] = bytes((r, g, b))
    return bytes(pixels)


def write_png(path: Path, pixels: bytes) -> None:
    width = TILES_PER_ROW * 8
    height = ROWS * 8
    stride = width * 3
    scanlines = b"".join(b"\x00" + pixels[y * stride:(y + 1) * stride]
                        for y in range(height))
    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) +
                     chunk(b"IDAT", zlib.compress(scanlines)) + chunk(b"IEND", b""))


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rom", type=Path, help="GBC ROM file")
    parser.add_argument("--bank", type=lambda x: int(x, 0), required=True,
                        help="16 KiB ROM bank number (decimal or 0x-prefixed)")
    parser.add_argument("--output", type=Path, required=True, help="output PNG path")
    args = parser.parse_args()

    rom = args.rom.read_bytes()
    start = args.bank * BANK_SIZE
    if args.bank < 0 or start >= len(rom):
        parser.error(f"bank {args.bank} is outside this ROM ({len(rom) // BANK_SIZE} banks)")
    bank_data = rom[start:start + BANK_SIZE]
    write_png(args.output, decode_bank(bank_data))
    print(f"ROM bank {args.bank:#04x} (file offset {start:#08x}) -> {args.output}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
