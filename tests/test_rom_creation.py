"""Compare the joined-monster stat scaler with original bank $14 bytes."""
import os
import subprocess
import unittest
from pathlib import Path

from sm83_leaf import LeafCpu

ROOT = Path(__file__).resolve().parents[1]


class RomCreationChecks(unittest.TestCase):
    def test_stat_creation_matches_original_bytes(self):
        probe = Path(os.environ.get('DWM_COMBAT_PROBE', ROOT / 'target' / 'debug' / 'combat-probe'))
        if not probe.exists():
            self.skipTest('Run make check to build the native arithmetic probe')
        rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()
        cases = [(base, byte) for base in (0, 1, 2, 30, 255, 511, 999, 65535) for byte in range(256)]
        expected = []
        for base, byte in cases:
            cpu = LeafCpu(rom, 0x14)
            cpu.set_pair(2, 0xCB13)
            cpu.set_word(0xCB13, base)
            cpu.mem[0xC899] = byte
            cpu.stubs[0x12D0] = lambda _: None
            cpu.stubs[0x223B] = lambda _: None  # roster index 0 leaves the pointer unchanged

            def divide8(c):
                divisor = c.reg[7]
                quotient, remainder = divmod(c.reg[0], divisor)
                c.reg[0] = quotient
                c.reg[7] = remainder

            def multiply(c):
                product = c.pair(0) * c.reg[7]
                c.set_pair(2, product & 65535)
                c.reg[3] = product >> 16

            cpu.stubs[0x1DFB] = divide8
            cpu.stubs[0x1DE6] = multiply
            cpu.run(0x4821)
            expected.append(cpu.word(0xCB13))
        run = subprocess.run([str(probe), '--create'], input=''.join('%d %d\n' % case for case in cases),
                             capture_output=True, text=True, check=True)
        self.assertEqual([int(row) for row in run.stdout.splitlines()], expected)
