"""Check the hit/miss gate against bank $53, with presentation calls stubbed."""
import os
import random
import subprocess
import unittest
from pathlib import Path
from sm83_leaf import LeafCpu

ROOT = Path(__file__).resolve().parents[1]


def original_hit(rom, flags7, flags8, marks, agility, can_dodge, sidestep, airborne, word):
    cpu = LeafCpu(rom, 0x53)
    cpu.mem[0xDCFD] = flags7
    cpu.mem[0xDCFE] = flags8
    cpu.mem[0xDB88], cpu.mem[0xDB89], cpu.mem[0xDB8A] = 0, 4, 0x3A
    cpu.mem[0xDB03] = 2 if marks & 1 else 0
    cpu.mem[0xDB07] = 3 if marks & 2 else 0
    cpu.mem[0xDB26] = 4 if airborne else 0
    cpu.mem[0xDB27] = 4 if sidestep else 0
    cpu.set_word(0xC899, word)
    landed = []
    cpu.stubs[0x4E33] = lambda _: None  # Injected RNG word; no runtime emulation.
    cpu.stubs[0x44A0] = lambda _: None  # Animation preparation.
    cpu.stubs[0x2F76] = lambda c: setattr(c, 'carry', not can_dodge)
    cpu.stubs[0x5D68] = lambda c: c.set_pair(2, agility)
    cpu.stubs[0x2F45] = lambda c: setattr(c, 'carry', c.pair(2) < c.pair(0))
    cpu.stubs[0x586A] = lambda _: landed.append(True)
    for address in (0x57F7, 0x5810, 0x582A):
        cpu.stubs[address] = lambda _: landed.append(False)
    cpu.run(0x5747)
    assert len(landed) == 1
    return int(landed[0])


class RomAccuracyChecks(unittest.TestCase):
    def test_accuracy_matches_original_bytes(self):
        probe = Path(os.environ.get('DWM_COMBAT_PROBE', ROOT / 'target' / 'debug' / 'combat-probe'))
        if not probe.exists():
            self.skipTest('Run make check to build the native arithmetic probe')
        rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()
        # Exhaust the low byte across agility boundaries and both accuracy marks.
        cases = [(0x83, 0xFE, marks, agility, 1, 0, 0, byte | 95 << 8)
                 for marks in range(4) for agility in (0, 31, 32, 447, 448, 511)
                 for byte in range(256)]
        rng = random.Random(0x5747)
        for _ in range(3000):
            cases.append((rng.choice((0, 2, 0x80, 0x83)), rng.choice((6, 0xFE)),
                          rng.randrange(4), rng.randrange(512), rng.randrange(2),
                          rng.randrange(2), rng.randrange(2), rng.randrange(65536)))
        expected = [original_hit(rom, *case) for case in cases]
        run = subprocess.run([str(probe), '--accuracy'],
                             input=''.join(' '.join(map(str, case)) + '\n' for case in cases),
                             capture_output=True, text=True, check=True)
        actual = [int(row) for row in run.stdout.splitlines()]
        self.assertEqual(len(actual), len(cases))
        for case, want, got in zip(cases, expected, actual):
            self.assertEqual(got, want, f'flags/marks/agl/dodge/step/air/rng={case}')
