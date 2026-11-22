"""Run the original spirit-birth scene ($02:$5FD6) and check its timeline."""
import unittest
from pathlib import Path
from sm83_leaf import LeafCpu

ROOT = Path(__file__).resolve().parents[1]
# (frame, new state) from a field frame counter starting at 0; the Rust test
# tests/spirit_birth.rs checks the native scene against the same list.
TIMELINE = [(479, 1), (599, 2), (719, 3), (839, 4), (899, 5), (1099, 6),
            (1279, 7), (1449, 8), (1450, 9), (1601, 10), (1781, 11),
            (1961, 12), (1962, 13), (1992, 14), (1993, 0)]


def rom_timeline(rom):
    cpu = LeafCpu(rom, 2)
    events = []
    # Video, sound and far-call helpers only touch hardware or OAM.
    for address in (0x0010, 0x1688, 0x14CF, 0x1577, 0x1AA6, 0x1B2C, 0x1AE1):
        cpu.stubs[address] = lambda c, a=address: events.append((frame, a, c.reg[7]))

    def fill(c):
        for i in range(c.pair(0)):
            c.mem[c.pair(2) + i] = c.reg[7]
    cpu.stubs[0x12C7] = fill
    timeline, d9cb, state = [], [], 0
    for frame in range(3000):
        counter = (cpu.mem[0xC8A6] | cpu.mem[0xC8A7] << 8) + 1
        cpu.mem[0xC8A6], cpu.mem[0xC8A7] = counter & 255, counter >> 8
        before = cpu.mem[0xD9CB]
        cpu.run(0x5FD6, budget=200000)
        if cpu.mem[0xC0FC] != state:
            state = cpu.mem[0xC0FC]
            timeline.append((frame, state))
        if cpu.mem[0xD9CB] != before:
            d9cb.append((frame, cpu.mem[0xD9CB]))
        if cpu.mem[0xD951] == 8:
            break
    return timeline, d9cb, [e for e in events if e[1] == 0x1688]


class SpiritBirthTest(unittest.TestCase):
    def test_scene_timeline(self):
        rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()
        timeline, d9cb, fades = rom_timeline(rom)
        self.assertEqual(timeline, TIMELINE)
        # $D9CB: the hall lights switch at states 6 and 13.
        self.assertEqual(d9cb, [(1099, 1), (1962, 2), (1993, 0)])
        self.assertEqual(fades, [(1993, 0x1688, 3)])


if __name__ == '__main__':
    unittest.main()
