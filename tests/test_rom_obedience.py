"""Execute bank $57's obedience roll ($78D4-$7A5D) and own-action pick ($7F5F)."""
import os
import random
import subprocess
import unittest
from pathlib import Path
from sm83_leaf import LeafCpu

ROOT = Path(__file__).resolve().parents[1]
GROUP_BASES = (0xDC44, 0xDC4C, 0xDC54, 0xDC5C)


def original_disobeys(rom, wild, tendencies, tactic, byte, slot=1):
    cpu = LeafCpu(rom, 0x57)
    cpu.mem[0xDB88] = slot
    cpu.mem[0xDD03 + slot] = tactic
    cpu.set_word(0xDC23 + slot * 2, wild)
    for base, value in zip(GROUP_BASES, tendencies):
        cpu.mem[base + slot] = value
    # $7F2C refreshes $C899 through $12D0 outside link play.
    cpu.stubs[0x7F2C] = lambda c: c.mem.__setitem__(0xC899, byte)
    cpu.reg[7] = tactic
    for routine in (0x78D4, 0x7905, 0x791A, 0x7A03, 0x7A16, 0x7A5D):
        if routine == 0x78D4:
            cpu.reg[7] = tactic
        cpu.run(routine)
    return int(cpu.carry)


def original_action(rom, tendencies, slot=2):
    cpu = LeafCpu(rom, 0x57)
    cpu.mem[0xDB88] = slot
    for base, value in zip(GROUP_BASES, tendencies):
        cpu.mem[base + slot] = value
    cpu.run(0x7F5F)
    return cpu.reg[0]


class RomObedienceChecks(unittest.TestCase):
    def setUp(self):
        self.probe = Path(os.environ.get('DWM_COMBAT_PROBE',
                                         ROOT / 'target' / 'debug' / 'combat-probe'))
        if not self.probe.exists():
            self.skipTest('Run make check to build the native arithmetic probe')
        self.rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()

    def native(self, flag, cases):
        run = subprocess.run([str(self.probe), flag],
                             input=''.join(' '.join(map(str, c)) + '\n' for c in cases),
                             capture_output=True, text=True, check=True)
        return [int(line) for line in run.stdout.splitlines()]

    def test_obedience_roll_matches_original_bytes(self):
        edges = (0, 0x14, 0x15, 0x1F, 0x20, 0x3F, 0x40, 0x5F, 0x60, 0x8F, 0x90, 0xBF,
                 0xC0, 0xEF, 0xF0, 0xFF)
        levels = (0, 0x3F, 0x40, 0xBF, 0xC0, 0xFF)
        rng = random.Random(0x7A5D)
        cases = [(wild, (p, s, u, rng.randrange(256)), tactic, byte)
                 for wild in edges for p in levels[::2] for s in levels[1::2]
                 for u in levels[::3] for tactic in range(4) for byte in (0, 5, 0x3F, 0xC4)]
        cases += [(rng.randrange(256), tuple(rng.randrange(256) for _ in range(4)),
                   rng.randrange(4), rng.randrange(256)) for _ in range(3000)]
        expected = [original_disobeys(self.rom, *case) for case in cases]
        flat = [(w, *t, tactic, byte) for w, t, tactic, byte in cases]
        actual = self.native('--disobey', flat)
        self.assertEqual(len(actual), len(cases))
        for case, want, got in zip(cases, expected, actual):
            self.assertEqual(got, want, f'wild/tendencies/tactic/byte={case}')

    def test_own_action_matches_original_bytes(self):
        values = (0, 0x3E, 0x3F, 0x40, 0x80, 0xFF)
        cases = [(p, s, u, e) for p in values for s in values for u in values for e in (0, 0xFF)]
        expected = [original_action(self.rom, case) for case in cases]
        actual = self.native('--disobedient-action', cases)
        self.assertEqual(actual, expected)


if __name__ == '__main__':
    unittest.main()
