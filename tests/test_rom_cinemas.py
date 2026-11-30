"""Check the cinema recorder (tools/cinema_recorder.py) against the bank $02
and $5F routines read by hand: the port replays its recordings."""
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tools'))
import cinema_recorder as cr  # noqa: E402


def timeline(frames):
    return [(i, e) for i, f in enumerate(frames) for e in f[5]]


class CinemaRecorderTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()

    def test_greattree_tremor(self):
        *_, start, frames = cr.record_mode3(self.rom, 3)
        self.assertEqual(start, bytes((0, 0x70, 3)))
        scy = [f[1] for f in frames]
        # `$5EA9`: SCY drops by one every fourth frame from $70 to 8.
        for i in range(416):
            self.assertEqual(scy[i], 0x70 - (i + 1) // 4, i)
        # `$5EC9`: 121 frames still; `$5EE7`: 240 frames toggling SCY
        # between 8 and 0 whenever its counter reaches 3 mod 4, from the
        # `$5F22` table.
        self.assertTrue(all(y == 8 for y in scy[416:537]))
        shake = scy[537:777]
        self.assertEqual(set(shake), {0, 8})
        self.assertEqual(shake[:10], [8, 8, 0, 0, 0, 0, 8, 8, 8, 8])
        self.assertEqual(timeline(frames), [(536, (cr.SOUND, 0x68)), (839, (cr.FADE, 4)), (840, (cr.END, 1))])
        self.assertTrue(all(not f[3][0] for f in frames), 'scene 3 draws no sprites')

    def test_starry_night_victory(self):
        *_, frames = cr.record_mode3(self.rom, 0)
        events = timeline(frames)
        self.assertEqual([i for i, e in events if e == (cr.SOUND, 0x5D)],
                         [821, 1146, 1385, 1610, 1847, 1965, 2083, 2249, 2367, 2503, 2672, 2831])
        self.assertIn((2903, (cr.MUSIC, 2)), events)
        # `$5BB6` fades out; `$5C58` then waits 241 frames and `$5BD5`
        # switches to the field with LCDC $83.
        self.assertEqual(events[-2:], [(3310, (cr.FADE, 4)), (3553, (cr.END, 1))])
        self.assertEqual(frames[-1][2], 0x83)
        # `$5B80` shows the `$9C00` map (LCDC $8B) for the last states.
        self.assertEqual(frames[3271][2], 3)
        self.assertEqual(frames[3272][2], 0x8B)

    def test_starry_sky(self):
        *_, frames = cr.record_mode3(self.rom, 1)
        self.assertEqual(timeline(frames), [(741, (cr.FADE, 4)), (864, (cr.END, 1))])

    def test_save_prompt(self):
        *_, start, frames = cr.record_save_prompt(self.rom)
        self.assertEqual(start, bytes((0, 0, 1)))
        # The window `$2E07` (`$4298`) writes rows 13-17 of `$9800`.
        rows = {(a - 0x9800) // 32 for a, _ in frames[1][4] if a >= 0x9800}
        self.assertEqual(rows, set(range(13, 18)))


if __name__ == '__main__':
    unittest.main()
