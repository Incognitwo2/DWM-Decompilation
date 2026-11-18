"""Compare normal and priority action keys with bank $58's original bytes."""
import os
import random
import subprocess
import unittest
from pathlib import Path
from sm83_leaf import LeafCpu

ROOT = Path(__file__).resolve().parents[1]


def original_key(rom, agility, action, word):
    cpu = LeafCpu(rom, 0x58)
    cpu.set_pair(0, agility)
    cpu.mem[0xDCEC] = action
    cpu.set_word(0xC899, word)
    cpu.stubs[0x5C3E] = lambda _: None
    cpu.run(0x5662, budget=20000)
    # Run the builder's floor and action-priority adjustments up to key storage.
    cpu.stubs[0x5565] = lambda _: None
    cpu.run(0x5537)
    return cpu.pair(0)


class RomOrderChecks(unittest.TestCase):
    def test_turn_keys_match_original_bytes(self):
        probe = Path(os.environ.get('DWM_COMBAT_PROBE', ROOT / 'target' / 'debug' / 'combat-probe'))
        if not probe.exists():
            self.skipTest('Run make check to build the native arithmetic probe')
        rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()
        cases = [(agility, action, word)
                 for agility in (0, 1, 2, 3, 4, 16, 100, 511, 65535)
                 for action in (0x3A, 0x55, 0x56, 0x2A, 0x7F, 0x88, 0x89, 0x8C, 0x8D, 0x8E, 0x8F, 0x90, 0xDC)
                 for word in (0, 1, 2, 255, 256, 1023, 65535)]
        rng = random.Random(0x5662)
        cases += [(rng.randrange(512), rng.randrange(222), rng.randrange(65536)) for _ in range(2000)]
        expected = [original_key(rom, *case) for case in cases]
        run = subprocess.run([str(probe), '--order'], input=''.join('%d %d %d\n' % case for case in cases),
                             capture_output=True, text=True, check=True)
        actual = [int(line) for line in run.stdout.splitlines()]
        self.assertEqual(len(actual), len(cases))
        for case, want, got in zip(cases, expected, actual):
            self.assertEqual(got, want, f'agility/action/random={case}')
