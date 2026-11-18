"""Execute the canonical DEF/AGL movers, including their asymmetric caps."""
import os
import random
import subprocess
import unittest
from pathlib import Path
from sm83_leaf import LeafCpu

ROOT = Path(__file__).resolve().parents[1]


def original_stat(rom, kind, base, current, enemy):
    cpu = LeafCpu(rom, 0x52)
    slot = 4 if enemy else 0
    cpu.mem[0xDB89] = slot
    address = (0xDBF3 if kind < 2 else 0xDC03) + slot * 2
    cpu.set_word(address, current)
    cpu.stubs[0x52B1] = lambda c: c.set_pair(0, base)
    cpu.stubs[0x52C6] = lambda c: c.set_pair(0, base)
    cpu.run((0x5DFC, 0x5E3E, 0x5EB4, 0x5F08)[kind])
    return cpu.word(address)


class RomStatChecks(unittest.TestCase):
    def test_stat_movers_match_original_bytes(self):
        probe = Path(os.environ.get('DWM_COMBAT_PROBE', ROOT / 'target' / 'debug' / 'combat-probe'))
        if not probe.exists():
            self.skipTest('Run make check to build the native arithmetic probe')
        rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()
        cases = [(kind, base, current, enemy) for kind in range(4) for enemy in (0, 1)
                 for base in (0, 1, 2, 3, 5, 100, 255, 420, 511, 999)
                 for current in (0, 1, 2, 3, 100, 255, 420, 510, 511, 830, 998, 999)
                 if kind < 2 or (base <= 511 and current <= 511)]
        rng = random.Random(5662)
        for _ in range(2000):
            kind = rng.randrange(4)
            limit = 1000 if kind < 2 else 512
            cases.append((kind, rng.randrange(limit), rng.randrange(limit), rng.randrange(2)))
        expected = [original_stat(rom, *case) for case in cases]
        run = subprocess.run([str(probe), '--stat'], input=''.join('%d %d %d %d\n' % case for case in cases),
                             capture_output=True, text=True, check=True)
        actual = [int(row) for row in run.stdout.splitlines()]
        self.assertEqual(len(actual), len(cases))
        for case, want, got in zip(cases, expected, actual):
            self.assertEqual(got, want, f'kind/base/current/enemy={case}')

    def test_debuff_ladder_matches_original_bytes(self):
        probe = Path(os.environ.get('DWM_COMBAT_PROBE', ROOT / 'target' / 'debug' / 'combat-probe'))
        if not probe.exists():
            self.skipTest('Run make check to build the native arithmetic probe')
        rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()
        cases = [(rank, byte, flags) for rank in range(4) for byte in range(256) for flags in (0, 0x40, 0x80, 0xC0)]
        expected = []
        for rank, byte, flags in cases:
            cpu = LeafCpu(rom, 0x52)
            cpu.reg[7] = rank
            cpu.set_pair(2, 0xDB05)
            cpu.mem[0xDB05] = flags
            cpu.mem[0xC899] = byte
            cpu.stubs[0x5559] = lambda _: None
            cpu.run(0x6710)
            expected.append(int(cpu.carry))
        run = subprocess.run([str(probe), '--stat-hit'], input=''.join('%d %d %d\n' % case for case in cases),
                             capture_output=True, text=True, check=True)
        self.assertEqual([int(row) for row in run.stdout.splitlines()], expected)

    def test_physical_rider_ladder_matches_original_bytes(self):
        probe = Path(os.environ.get('DWM_COMBAT_PROBE', ROOT / 'target' / 'debug' / 'combat-probe'))
        if not probe.exists():
            self.skipTest('Run make check to build the native arithmetic probe')
        rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()
        cases = [(rank, byte, amp) for rank in range(4) for byte in range(256) for amp in (0, 1)]
        expected = []
        for rank, byte, amp in cases:
            cpu = LeafCpu(rom, 0x52)
            cpu.reg[7] = rank
            cpu.set_pair(2, 0xDB05)
            cpu.mem[0xDB05] = amp << 7
            cpu.mem[0xC899] = byte
            cpu.stubs[0x5559] = lambda _: None
            cpu.run(0x6749)
            expected.append(int(cpu.carry))
        run = subprocess.run([str(probe), '--rider'], input=''.join('%d %d %d\n' % case for case in cases),
                             capture_output=True, text=True, check=True)
        self.assertEqual([int(row) for row in run.stdout.splitlines()], expected)
