"""Check sound-driver isolation against the cartridge, through the same decoder."""
import ctypes
from pathlib import Path
import sys
import unittest
ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tools'))
from emit_audio import sound_asset


class AudioIsolation(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()
        cls.lib = ctypes.CDLL('libgme.so.0')
        cls.lib.gme_open_data.argtypes = [ctypes.c_void_p, ctypes.c_long, ctypes.POINTER(ctypes.c_void_p), ctypes.c_int]
        cls.lib.gme_open_data.restype = ctypes.c_char_p
        cls.lib.gme_start_track.argtypes = [ctypes.c_void_p, ctypes.c_int]
        cls.lib.gme_start_track.restype = ctypes.c_char_p
        cls.lib.gme_play.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.POINTER(ctypes.c_short)]
        cls.lib.gme_play.restype = ctypes.c_char_p
        cls.lib.gme_delete.argtypes = [ctypes.c_void_p]

    def pcm(self, asset, track, seconds=1):
        decoder = ctypes.c_void_p()
        self.assertIsNone(self.lib.gme_open_data(asset, len(asset), ctypes.byref(decoder), 44100))
        try:
            self.assertIsNone(self.lib.gme_start_track(decoder, track))
            output = (ctypes.c_short * (88200*seconds))()
            self.assertIsNone(self.lib.gme_play(decoder, len(output), output))
            return bytes(output)
        finally:
            self.lib.gme_delete(decoder)

    def test_audio_only_resource_preserves_music_and_effect_samples(self):
        for effects, tracks in [(False, [9, 0x1e, 0x24, 0x27, 0x31, 0x34, 0x9d]),
                                (True, [0x53, 0x55, 0x59, 0x5c, 0x60])]:
            isolated = sound_asset(self.rom, effects)
            full = bytearray(self.rom)
            full[0x100:0x110] = isolated[0x170:0x180]
            for track in tracks:
                with self.subTest(effects=effects, track=track):
                    seconds = 60 if not effects and track in (9,0x9d) else 1
                    self.assertEqual(self.pcm(isolated, track, seconds), self.pcm(isolated[:0x70] + full, track, seconds))
            self.assertEqual(isolated[0x70+0x4007:0x70+0x8000], bytes(0x3ff9))
            self.assertEqual(isolated[0x70+0x8000:0x70+0xc000], bytes(0x4000))


if __name__ == '__main__':
    unittest.main()
