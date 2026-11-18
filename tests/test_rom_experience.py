"""Execute the battle experience split from bank $50 against the native rules."""
import os
import random
import subprocess
import unittest
from pathlib import Path
from sm83_leaf import LeafCpu

ROOT = Path(__file__).resolve().parents[1]


def original_experience(rom, total, members):
    """$50:$61E2: the party share ($6197 into $FFD8) and the farm sixteenth
    ($FFDB), with the member count ($61CD) stubbed."""
    cpu = LeafCpu(rom, 0x50)
    for i in range(3):
        cpu.mem[0xDD23 + i] = total >> (8 * i) & 255

    def count(c):
        c.reg[0] = members
    cpu.stubs[0x61CD] = count
    cpu.run(0x61E2, budget=50000)
    share = cpu.mem[0xFFD8] | cpu.mem[0xFFD9] << 8 | cpu.mem[0xFFDA] << 16
    farm = cpu.mem[0xFFDB] | cpu.mem[0xFFDC] << 8 | cpu.mem[0xFFDD] << 16
    return f'{share} {farm}'


class RomExperienceChecks(unittest.TestCase):
    def setUp(self):
        self.probe = Path(os.environ.get('DWM_COMBAT_PROBE', ROOT / 'target' / 'debug' / 'combat-probe'))
        if not self.probe.exists():
            self.skipTest('Run make check to build the native arithmetic probe')
        self.rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()

    def test_experience_split_matches_original_bytes(self):
        totals = [1, 2, 3, 15, 16, 17, 255, 256, 0xFFFF, 0x10000, 0xFFFFFF]
        totals += random.Random(0x6197).sample(range(1, 0x1000000), 120)
        cases = [(t, m) for t in totals for m in (1, 2, 3)]
        run = subprocess.run([str(self.probe), '--exp-share'],
                             input=''.join(f'{t} {m}\n' for t, m in cases),
                             capture_output=True, text=True, check=True)
        self.assertEqual(run.stdout.splitlines(), [original_experience(self.rom, *c) for c in cases])


if __name__ == '__main__':
    unittest.main()
