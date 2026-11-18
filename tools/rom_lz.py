"""Decode DWM's ROM0 $1627 indexed LZ streams.

Header: decompressed length (LE16), marker. A marker introduces a 12-bit
absolute source offset and 4-bit length (4..18); length nibble F reads an
extra byte, adds 19 in 8 bits, and interprets zero as 256. Every copied byte
wraps a source at/after the destination window down by 4096; a source below
that window produces zero. Source and destination may overlap.
"""
from __future__ import annotations


def decode_stream(rom: bytes, bank: int, entry: int) -> bytes:
    if not 0 <= entry <= 255 or not 1 <= bank < len(rom) // 0x4000:
        raise ValueError("LZ bank or entry is outside the ROM")
    bank_start = bank * 0x4000
    bank_end = bank_start + 0x4000
    pointer_at = bank_start + 1 + 2 * entry
    address = int.from_bytes(rom[pointer_at:pointer_at + 2], "little")
    if not 0x4000 <= address <= 0x7FFD:
        raise ValueError(f"Invalid LZ pointer {bank:02X}:{address:04X}")
    position = bank_start + address - 0x4000
    length = int.from_bytes(rom[position:position + 2], "little")
    marker = rom[position + 2]
    position += 3
    if not 1 <= length <= 0x1000:
        raise ValueError(f"Unsupported LZ window length {length}")
    output = bytearray()

    def read() -> int:
        nonlocal position
        if position >= bank_end:
            raise ValueError("LZ stream crosses ROM bank boundary")
        value = rom[position]
        position += 1
        return value

    while len(output) < length:
        value = read()
        if value != marker:
            output.append(value)
            continue
        low = read()
        packed = read()
        source = low | ((packed & 0xF0) << 4)
        count = (packed & 15) + 4
        if count == 19:
            count = ((read() + 19) & 255) or 256
        for _ in range(count):
            effective = source if source < length else source - 4096
            if effective >= len(output):
                raise ValueError(f"LZ forward reference to unwritten byte {effective}")
            output.append(0 if effective < 0 else output[effective])
            source += 1
            if len(output) == length:
                break
    return bytes(output)
