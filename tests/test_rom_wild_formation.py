"""Run the original wild formation builder ($01:$683E with $69E1) and compare its WRAM."""
import os
import random
import subprocess
import unittest
from pathlib import Path

from sm83_leaf import LeafCpu

ROOT = Path(__file__).resolve().parents[1]
RAM = [0xC899, 0xC89A, *range(0xDA02, 0xDA09)]


class RomWildFormationChecks(unittest.TestCase):
    def setUp(self):
        self.probe = Path(os.environ.get("DWM_COMBAT_PROBE", ROOT / "target/debug/combat-probe"))
        if not self.probe.exists():
            self.skipTest("Run make check to build the native probe")
        self.rom = (ROOT / "Dragon_Warrior_Monsters.gbc").read_bytes()

    def original(self, seed, gate, floor):
        cpu = LeafCpu(self.rom, 0x01)
        m = cpu.mem
        m[0xC899], m[0xC89A] = seed >> 8, seed & 255
        m[0xC935], m[0xC939] = gate, floor
        cpu.run(0x683E, budget=200_000)
        return [m[a] for a in RAM]

    def test_wild_formations_match_the_original_builder(self):
        rng = random.Random(0x683E)
        cases = [(rng.randrange(65536), gate, rng.randrange(0, 99))
                 for gate in range(32) for _ in range(40)]
        expected = [self.original(*case) for case in cases]
        run = subprocess.run([str(self.probe), "--wild-formation"],
                             input="".join("%d %d %d\n" % c for c in cases),
                             capture_output=True, text=True, check=True)
        got = [list(map(int, line.split())) for line in run.stdout.splitlines()]
        self.assertEqual(len(got), len(cases))
        sizes = {e[RAM.index(0xDA02)] for e in expected}
        self.assertEqual(sizes, {0, 1, 2})
        for case, want, have in zip(cases, expected, got):
            self.assertEqual(have, want, case)


if __name__ == "__main__":
    unittest.main()
