"""Compare the staff roll's frames with the cartridge running headless.

`tools/sm83.py` boots the ROM to the bedroom, switches to mode 4 scene 0
(`$5F:$40F7`) and samples, at every VBlank, the page `C0D9`, the state
`C0D8` and whether a fade runs (`C850`). A lag VBlank (`C8A2` bit 0) repeats
the state the next complete handler leaves, which is what the port shows
after its lag ticks. The port's `--staff-roll-trace` prints the same three
values from `F7B4`, `F7B3` and `C850`.
"""
import itertools
import os
import subprocess
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tools'))
from sm83 import Gbc  # noqa: E402

TITLE_PRESSES = {600: 0x08, 700: 0x01, 760: 0x01}
FRAMES = 9500


def original_roll(rom):
    gbc = Gbc(rom)
    mem = gbc.mem
    n = 0
    while not (mem[0xC88A] == 1 and mem[0xD8D7] & 1 and not mem[0xC8A2] & 1):
        gbc.buttons = TITLE_PRESSES.get(n, 0)
        gbc.run_frame()
        n += 1
    gbc.buttons = 0
    for _ in range(30):
        gbc.run_frame()
    # Script op `$3E` with `C88A` = 4, `C88B` = 0: the mode switch.
    mem[0xC88A], mem[0xC88B], mem[0xC88E] = 4, 0, 1
    while not (mem[0xC88A] == 4 and mem[0xC850] and not mem[0xC8A2] & 1):
        gbc.run_frame()
    samples, pending = [], 0
    while len(samples) < FRAMES and mem[0xC88A] == 4:
        gbc.run_frame()
        if mem[0xC8A2] & 1:
            pending += 1
            continue
        samples += [(mem[0xC0D9], mem[0xC0D8], int(mem[0xC850] != 0))] * (pending + 1)
        pending = 0
    return samples


def port_roll(probe):
    run = subprocess.run([str(probe), '--staff-roll-trace'], input=f'{FRAMES}\n',
                         capture_output=True, text=True, check=True)
    return [tuple(map(int, line.split())) for line in run.stdout.splitlines()]


def page_draws(samples):
    """VBlanks spent in state 2 per page: the drawing frame and its lags."""
    return {page: len(list(run)) for (page, state, _), run in itertools.groupby(samples)
            if state == 2}


class RomStaffRollChecks(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        probe = Path(os.environ.get('DWM_COMBAT_PROBE', ROOT / 'target/debug/combat-probe'))
        if not probe.exists():
            raise unittest.SkipTest('Run make check to build the native probe')
        cls.original = original_roll((ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes())
        port = port_roll(probe)
        # The port's trace starts on page 0's hold, without the mode's
        # entry fade: align both on the first fade-out.
        start = cls.original.index((0, 1, 1))
        cls.original = cls.original[start:]
        cls.port = port[port.index((0, 1, 1)):]

    def test_every_page_draw_overruns_like_the_cartridge(self):
        draws = page_draws(self.original)
        self.assertEqual(sorted(draws), list(range(1, 27)))
        self.assertEqual(page_draws(self.port), draws)

    def test_the_roll_matches_frame_by_frame_until_page_23_fades_in(self):
        # Page 23's fade-in has one step that runs past two VBlanks; the
        # port gives every fade step one.
        page_23 = self.original.index((23, 3, 1))
        for frame in range(page_23 + 10):
            self.assertEqual(self.port[frame], self.original[frame], f'frame {frame}')
        last = self.original.index((26, 4, 0))
        self.assertEqual(self.port.index((26, 4, 0)), last - 1)


if __name__ == '__main__':
    unittest.main()
