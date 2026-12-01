"""Compare the opening's frames with the cartridge running headless.

`tools/sm83.py` boots the ROM, starts a new game from the title menu and
records, for every VBlank from the bedroom script's start, what the port's
`--story-trace` prints: the fade (`C850`), the text window (`C915`), Terry's
pixel centre and facing (`FF92`, `FF95`, `FF8E`), the frame counter (`C8A4`,
from the first sample), actors 0-2 (record +$18, +$1A at `D7D2 + 32n`) and
the sound and music requests.

A VBlank that arrives while the previous handler still runs (`C8A2` bit 0,
ROM0 `$045C`) is a lag frame: it only steps the music and the counter does
not advance. Its sample is the state the next complete handler leaves. The
port does an overrunning frame's work on the first of its VBlanks and idles
on the rest, so that frame's sounds are compared on the first.
"""
import os
import subprocess
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tools'))
from sm83 import Gbc  # noqa: E402

# Frames (VBlanks) of the title sequence: Start at the title, A for the
# menu, A on NEW GAME.
TITLE_PRESSES = {600: 0x08, 700: 0x01, 760: 0x01}
PRESS_PERIOD = 64
SOUND, MUSIC = 1, 2
# Through the bedroom dialogue (typed, rushed, scrolled and closed) and
# Milayou's walk after it.
FRAMES = 1600


def word(mem, at):
    return mem[at] | mem[at + 1] << 8


def original_opening(rom, frames):
    """Per frame, the sample and whether that VBlank was a lag frame."""
    gbc = Gbc(rom)
    events = []
    gbc.hooks[0x1B2C] = lambda c: events.append((SOUND, c.a))
    gbc.hooks[0x1AE1] = lambda c: events.append((MUSIC, c.a))
    samples, lags = [], []
    start, n, pending, counter = None, 0, 0, 0
    while len(samples) < frames:
        if start is None:
            gbc.buttons = TITLE_PRESSES.get(n, 0)
        else:
            gbc.buttons = 1 if (n - start) % PRESS_PERIOD == 0 else 0
        gbc.run_frame()
        n += 1
        mem = gbc.mem
        nested = mem[0xC8A2] & 1
        if start is None:
            if mem[0xC88A] == 1 and mem[0xD8D7] & 1 and not nested:
                start = n
                counter = mem[0xC8A4]
                events.clear()
            continue
        if nested:
            pending += 1
            continue
        sample = [mem[0xC850], mem[0xC915], word(mem, 0xFF92), word(mem, 0xFF95), mem[0xFF8E],
                  (mem[0xC8A4] - counter) & 0xFF]
        for actor in range(3):
            record = 0xD7D2 + 32 * actor
            sample += [word(mem, record + 0x18), word(mem, record + 0x1A)]
        # `$1B2C` keeps one request a frame (`C8B8`), as does `$1AE1`.
        last = dict(events)
        for kind in sorted(last):
            sample += [kind, last[kind]]
        events.clear()
        # The port does an overrunning frame's work on its first VBlank and
        # idles on the rest, so the sounds go with the first.
        quiet = sample[:len(sample) - 2 * len(last)]
        samples += [sample] + [quiet] * pending if pending else [sample]
        lags += [True] * pending + [False]
        pending = 0
    base = samples[0][5]
    samples = [s[:5] + [(s[5] - base) & 0xFF] + s[6:] for s in samples]
    return samples[:frames], lags[:frames]


def port_opening(probe, frames):
    run = subprocess.run([str(probe), '--story-trace'], input=f'{frames} {PRESS_PERIOD}\n',
                         capture_output=True, text=True, check=True)
    return [list(map(int, line.split()))[1:] for line in run.stdout.splitlines()]


class RomStoryTimingChecks(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()
        cls.original, cls.lags = original_opening(cls.rom, FRAMES)

    def test_every_fade_step_runs_past_the_next_vblank(self):
        # The field fades in with `$FC`: seven steps, each a frame long and
        # each followed by a lag frame, so the bedroom is lit after 14.
        fading = [i for i, sample in enumerate(self.original) if sample[0]]
        self.assertEqual(fading, list(range(12)))
        self.assertEqual([i for i in range(14) if self.lags[i]], [0, 2, 4, 6, 8, 10, 12])

    def test_the_opening_matches_frame_by_frame(self):
        probe = Path(os.environ.get('DWM_COMBAT_PROBE', ROOT / 'target/debug/combat-probe'))
        if not probe.exists():
            self.skipTest('Run make check to build the native probe')
        port = port_opening(probe, len(self.original))
        window = next(i for i, sample in enumerate(self.original) if sample[1])
        self.assertGreater(window, 400)
        # The window's drawing, the letters, the rushed first page, every
        # scroll and the close lag where the cartridge's do.
        self.assertGreater(sum(self.lags[window:]), 30)
        for frame in range(len(self.original)):
            self.assertEqual(port[frame], self.original[frame], f'frame {frame}')


if __name__ == '__main__':
    unittest.main()
