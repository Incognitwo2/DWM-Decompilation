"""Compare the boot intro with the cartridge's own handler ($5F:$4619).

The original runs one step per frame with fades made instant. A raised
`$C88E` is a reload: the screen loaders for screens 0, 4 and 6 clear
`$C0D8`-`$C0FF`. Objects are drawn and stepped by `$02:$6A78`.
"""
import os
import subprocess
import sys
import unittest
from pathlib import Path
from sm83_leaf import LeafCpu
ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tools'))
from extract_intro import animation, metasprites, tilemap  # noqa: E402


def original_trace(rom, steps, presses):
    cpu = LeafCpu(rom, 0x5f)
    intro_bank = bytes(cpu.mem[0x4000:0x8000])
    object_bank = rom[0x8000:0xc000]
    sounds = []

    def far_call(c):
        if c.pair(2) != 0x0204:
            raise AssertionError(f'unexpected far call {c.pair(2):04X}')
        inner = LeafCpu(rom, 2)
        inner.mem = c.mem
        inner.stubs = c.stubs
        c.mem[0x4000:0x8000] = object_bank
        inner.run(0x6a78, 20000)
        c.mem[0x4000:0x8000] = intro_bank

    def fade(c):
        c.mem[0xc850] = 0

    cpu.stubs = {0x0010: far_call, 0x1275: lambda c: None, 0x1688: fade,
                 0x1b2c: lambda c: sounds.append(c.reg[7]), 0x1ae1: lambda c: None}
    trace = []
    for step in range(steps):
        cpu.mem[0xc846] = 1 if step in presses else 0
        sounds.clear()
        cpu.mem[0xffcb] = 0
        cpu.run(0x4619, 20000)
        if cpu.mem[0xc88b] and step not in presses:
            break
        if step not in presses:
            fields = [cpu.mem[0xc88c], cpu.mem[0xc88d], cpu.mem[0xc0d8], *cpu.mem[0xc0dc:0xc0e8], *sounds]
            trace.append(' '.join(map(str, fields)))
        if cpu.mem[0xc88e]:
            cpu.mem[0xc88e] = 0
            if cpu.mem[0xc88b] == 0 and cpu.mem[0xc88c] in (0, 4, 6):
                cpu.mem[0xc0d8:0xc100] = bytes(0x28)
    return ';'.join(trace)


class RomIntroChecks(unittest.TestCase):
    def setUp(self):
        self.rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()

    def test_intro_traces_match_the_original_handler(self):
        probe = Path(os.environ.get('DWM_COMBAT_PROBE', ROOT / 'target/debug/combat-probe'))
        if not probe.exists():
            self.skipTest('Run make check to build the native probe')
        # Uninterrupted; skips from each logo, a star pass, the logo and the
        # closing stars (the license ignores a press).
        cases = [(1100, ()), (400, (10, 70)), (400, (100,)), (700, (300, 500)),
                 (1100, (560,)), (1100, (800,)), (1100, (862,)), (1100, (900,))]
        run = subprocess.run([str(probe), '--intro'],
                             input=''.join(' '.join(map(str, (steps, *presses))) + '\n' for steps, presses in cases),
                             capture_output=True, text=True, check=True)
        for (steps, presses), line in zip(cases, run.stdout.splitlines(), strict=True):
            self.assertEqual(line, original_trace(self.rom, steps, set(presses)), (steps, presses))

    def test_screen_data_is_bounded(self):
        for address in (0x669d, 0x666e, 0x6457, 0x64f1, 0x6583):
            layout = tilemap(self.rom, address)
            self.assertEqual(len(layout), 1024)
        self.assertEqual([len(f) for f in metasprites(self.rom, 0x6b4c, 3)], [2, 2, 0])
        self.assertEqual([len(f) for f in metasprites(self.rom, 0x6ca9, 7)], [23, 23, 18, 11, 7, 2, 0])
        self.assertEqual(animation(self.rom, 0), ([(0, 2), (2, 1)], True))
        steps, loops = animation(self.rom, 1)
        self.assertFalse(loops)
        self.assertEqual(sum(frames for _, frames in steps), 70)

    def test_the_master_name_is_the_squeezed_terry_tiles(self):
        # `$01:$427D`: ld a,$D3 / ld [$CA42],a ... through $D6 at `$CA45`.
        at = 0x4000 + 0x027d
        self.assertEqual(self.rom[at:at + 20], bytes([
            0x3e, 0xd3, 0xea, 0x42, 0xca, 0x3e, 0xd4, 0xea, 0x43, 0xca,
            0x3e, 0xd5, 0xea, 0x44, 0xca, 0x3e, 0xd6, 0xea, 0x45, 0xca]))
        # The CONTINUE window draws `$CA42` from `$15:$44F6`.
        at = 0x15 * 0x4000 + 0x04f6
        self.assertEqual(self.rom[at:at + 9], bytes([0x11, 0x42, 0xca, 0x21, 0x00, 0x90, 0xcd, 0x2e, 0x5e]))
        # Tiles `$D3`-`$D6` of the text font are drawn, not blank.
        font = self.rom[0x4f * 0x4000 + 16:0x4f * 0x4000 + 16 + 4096]
        for tile in range(0xd3, 0xd7):
            self.assertTrue(any(font[tile * 16:tile * 16 + 16]), hex(tile))


if __name__ == '__main__':
    unittest.main()
