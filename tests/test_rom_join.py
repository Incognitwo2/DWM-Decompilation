"""Exercise the two original join-scaling paths and final decision bytes."""
import os
import random
import subprocess
import unittest
from pathlib import Path

from sm83_leaf import LeafCpu

ROOT = Path(__file__).resolve().parents[1]


def original_join(rom, tier, score, caught, first, second):
    cpu = LeafCpu(rom, 0x54)
    cpu.mem[0xDB4D] = tier
    cpu.set_pair(2, score)

    def divide(c):
        divisor = c.reg[7]
        quotient, remainder = divmod(c.pair(2), divisor)
        c.set_pair(2, quotient)
        c.set_pair(1, divisor)
        c.reg[7] = remainder

    cpu.stubs[0x1E0D] = divide
    # Div16x8To16 returns quotient in HL; the scaler calls its wrapper.
    # Find that call by bytes to avoid relying on a disassembler's symbol names.
    at = cpu.mem.find(bytes.fromhex('3e05cd'), 0x563D, 0x5644)
    if at < 0:
        raise ValueError('join scaling division call changed')
    wrapper = cpu.word(at + 3)
    cpu.stubs[wrapper] = divide
    cpu.run(0x5655 if caught else 0x560E)
    words = iter((first, second))
    cpu.stubs[0x12D0] = lambda c: c.set_word(0xC899, next(words))
    cpu.run(0x5683)
    return int(cpu.carry)


class RomJoinChecks(unittest.TestCase):
    def test_join_decision_matches_rom(self):
        probe = Path(os.environ.get('DWM_COMBAT_PROBE', ROOT / 'target' / 'debug' / 'combat-probe'))
        if not probe.exists():
            self.skipTest('Run make check to build the native arithmetic probe')
        rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()
        cases = [(tier, score, caught, first, second)
                 for tier in range(8) for caught in (0, 1)
                 for score in (0, 10, 20, 100, 101, 1000, 16384, 65535)
                 for first, second in ((0, 0), (90, 89), (90, 90), (45, 65535))]
        rng = random.Random(4332)
        cases += [(rng.randrange(8), rng.randrange(65536), rng.randrange(2),
                   rng.randrange(65536), rng.randrange(65536)) for _ in range(2000)]
        expected = [original_join(rom, *case) for case in cases]
        run = subprocess.run([str(probe), '--join'], input=''.join('%d %d %d %d %d\n' % case for case in cases),
                             capture_output=True, text=True, check=True)
        actual = [int(line) for line in run.stdout.splitlines()]
        self.assertEqual(len(actual), len(cases))
        for case, want, got in zip(cases, expected, actual):
            self.assertEqual(got, want, f'tier/score/caught/randoms={case}')

class RomFeedingChecks(unittest.TestCase):
    def test_food_score_matches_original_bytes(self):
        probe = Path(os.environ.get('DWM_COMBAT_PROBE', ROOT / 'target' / 'debug' / 'combat-probe'))
        if not probe.exists():
            self.skipTest('Run make check to build the native arithmetic probe')
        rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()
        cases = [(score, power, bad) for score in (0, 10, 1000, 1023, 1024, 1599, 1600, 65530, 65535)
                 for power in (5, 10, 30, 100, 400) for bad in (0, 1)]
        expected = []
        for score, power, bad in cases:
            cpu = LeafCpu(rom, 0x52)
            cpu.mem[0xDB77] = 4  # foe target
            cpu.set_word(0xDB83, score)
            cpu.stubs[0x10] = lambda c: c.set_word(0xDB4C, power)  # bank $54 record read
            cpu.stubs[0x562C] = lambda _: None  # message presentation
            cpu.run(0x59B8 if bad else 0x5940)
            expected.append(cpu.word(0xDB83))
        run = subprocess.run([str(probe), '--feed'], input=''.join('%d %d %d\n' % case for case in cases),
                             capture_output=True, text=True, check=True)
        self.assertEqual([int(row) for row in run.stdout.splitlines()], expected)
