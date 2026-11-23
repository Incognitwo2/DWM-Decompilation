"""Run the original coliseum setup ($16:$5D2E with $5E38) and compare its WRAM."""
import json
import os
import random
import subprocess
import unittest
from pathlib import Path

from sm83_leaf import LeafCpu

ROOT = Path(__file__).resolve().parents[1]
RAM = [*range(0xC899, 0xC89B), *range(0xD9CD, 0xD9D7), *range(0xD9D9, 0xD9DF),
       *range(0xDA02, 0xDA09), *range(0xD7CA, 0xD7D0)]
ROSTER, LEVEL = 0x95, 0xCB0C  # $223B: slot * $95 into the roster


class RomColiseumChecks(unittest.TestCase):
    def setUp(self):
        self.probe = Path(os.environ.get("DWM_COMBAT_PROBE", ROOT / "target/debug/combat-probe"))
        if not self.probe.exists():
            self.skipTest("Run make check to build the native probe")
        self.rom = (ROOT / "Dragon_Warrior_Monsters.gbc").read_bytes()
        enemies = json.loads((ROOT / "data/enemy_stats.json").read_text())["enemies"]
        self.species = {e["enemy_id"]: e["species_id"] for e in enemies}

    def original(self, seed, levels):
        cpu = LeafCpu(self.rom, 0x16)
        m = cpu.mem
        m[0xC899], m[0xC89A] = seed >> 8, seed & 255
        slots = [i if level else 0xFF for i, level in enumerate(levels)]
        m[0xCA8E:0xCA91] = bytes(slots)
        for i, level in enumerate(levels):
            m[LEVEL + i * ROSTER] = level
        m[0xD9CD] = 0x55

        def far_call(c):
            # $14:$01 puts the species of enemy DA12 in DA18.
            if c.pair(2) != 0x1401:
                raise AssertionError("unexpected far call %04X" % c.pair(2))
            m[0xDA18] = self.species[m[0xDA12] | m[0xDA13] << 8]

        cpu.stubs[0x0010] = far_call
        cpu.run(0x5D2E, budget=200_000)
        return [m[a] for a in RAM]

    def test_coliseum_teams_match_the_original_setup(self):
        rng = random.Random(0x5E38)
        cases = [(rng.randrange(65536), [level, 0, 0]) for level in range(1, 100, 3)]
        cases += [(rng.randrange(65536), [rng.randrange(1, 100) for _ in range(3)]) for _ in range(150)]
        cases += [(rng.randrange(65536), [rng.randrange(1, 100), rng.randrange(1, 100), 0])
                  for _ in range(50)]
        expected = [self.original(seed, levels) for seed, levels in cases]
        run = subprocess.run([str(self.probe), "--coliseum"],
                             input="".join("%d %d %d %d\n" % (s, *l) for s, l in cases),
                             capture_output=True, text=True, check=True)
        got = [list(map(int, line.split())) for line in run.stdout.splitlines()]
        self.assertEqual(len(got), len(cases))
        # Both ends of the threshold table are reached: $02 + 9, $B5 + 18.
        first = [e[RAM.index(0xDA03)] for e in expected]
        self.assertLess(min(first), 0x0B)
        self.assertGreaterEqual(max(first), 0xB5)
        for case, want, have in zip(cases, expected, got):
            self.assertEqual(have, want, case)


if __name__ == "__main__":
    unittest.main()
