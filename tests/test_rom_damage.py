"""Compare the native translation with a bounded execution of original ROM bytes."""
import os
import random
import subprocess
import unittest
from pathlib import Path

from sm83_leaf import LeafCpu

ROOT = Path(__file__).resolve().parents[1]


def original_damage(rom, attack, defense, word, rear):
    cpu = LeafCpu(rom, 0x52)
    cpu.mem[0xDB88] = 0  # ordinary party attacker
    cpu.mem[0xDB89] = 2 if rear else 4  # third party slot, or enemy slot
    cpu.set_word(0xDBE3, attack)
    cpu.set_word(0xDBF3 + 2 * cpu.mem[0xDB89], defense)
    cpu.set_word(0xC899, word)
    cpu.stubs[0x5559] = lambda _: None  # use the supplied RNG word

    def divide(c):
        divisor = c.reg[7]
        if divisor == 0:
            raise ValueError("zero divisor is outside supported combat stats")
        quotient, remainder = divmod(c.pair(2), divisor)
        c.set_pair(2, quotient)
        c.reg[7] = remainder
        c.set_pair(1, divisor)  # D=0, E=divisor after the ROM loop

    cpu.stubs[0x1E0D] = divide
    # The separate positional modifier is multiplication by 8 / 10.
    cpu.stubs[0x69B7] = lambda c: c.set_pair(2, c.pair(2) * 8 // 10)
    cpu.run(0x60D7)
    return cpu.word(0xDB56)


class RomDamageChecks(unittest.TestCase):
    def test_native_matches_original_arithmetic(self):
        probe = Path(os.environ.get("DWM_COMBAT_PROBE", ROOT / "target" / "debug" / "combat-probe"))
        if not probe.exists():
            self.skipTest("Run make check to build the native arithmetic probe")
        rom = (ROOT / "Dragon_Warrior_Monsters.gbc").read_bytes()
        rng = random.Random(142)
        cases = [(a, d, word, rear)
                 for a in (0, 1, 2, 15, 16, 17, 40, 100, 999, 2497)
                 for d in (0, 1, 2, 15, 16, 17, 40, 100, 999, 2497)
                 for word in (0, 1, 2, 3, 255, 256, 2048, 65535)
                 for rear in (0, 1)]
        cases += [(rng.randrange(2498), rng.randrange(2498), rng.randrange(65536), rng.randrange(2))
                  for _ in range(2000)]
        expected = [original_damage(rom, *case) for case in cases]
        run = subprocess.run([str(probe)], input="".join("%d %d %d %d\n" % case for case in cases),
                             text=True, capture_output=True, check=True)
        actual = [int(row) for row in run.stdout.splitlines()]
        self.assertEqual(len(actual), len(cases))
        for case, want, got in zip(cases, expected, actual):
            self.assertEqual(got, want, f"attack/defense/random/rear={case}")
