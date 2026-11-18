"""Exercise the ROM decompressor's overlap, wrap, and boundary behavior."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
from rom_lz import decode_stream


def encoded_rom(length, body, marker=255):
    rom = bytearray(0x8000)
    rom[0x4001:0x4003] = (0x4100).to_bytes(2, "little")
    rom[0x4100:0x4103] = length.to_bytes(2, "little") + bytes([marker])
    rom[0x4103:0x4103 + len(body)] = bytes(body)
    return bytes(rom)


class RomLzChecks(unittest.TestCase):
    def test_overlapping_absolute_copy(self):
        rom = encoded_rom(8, [1, 2, 255, 0, 0, 3, 4])
        self.assertEqual(decode_stream(rom, 1, 0), bytes([1, 2, 1, 2, 1, 2, 3, 4]))

    def test_copy_before_window_zero_fills_then_overlaps(self):
        rom = encoded_rom(5, [7, 255, 255, 0xF0])
        self.assertEqual(decode_stream(rom, 1, 0), bytes([7, 0, 7, 0, 7]))

    def test_extended_zero_count_means_256(self):
        rom = encoded_rom(257, [17, 255, 0, 0x0F, 237])
        self.assertEqual(decode_stream(rom, 1, 0), bytes([17]) * 257)

    def test_forward_reference_is_rejected(self):
        with self.assertRaisesRegex(ValueError, "forward reference"):
            decode_stream(encoded_rom(4, [255, 1, 0]), 1, 0)

    def test_invalid_bank_is_rejected(self):
        with self.assertRaises(ValueError):
            decode_stream(encoded_rom(1, [7]), 2, 0)


if __name__ == "__main__":
    unittest.main()
