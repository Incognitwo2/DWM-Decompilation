"""Run the original join-score writers of the hero's items ($52:$5AD4,
$5733, $5811, $5852) and compare DB83/DB84 and the target's HP or status."""
import os
import random
import subprocess
import unittest
from pathlib import Path

from sm83_leaf import LeafCpu

ROOT = Path(__file__).resolve().parents[1]
# Message, animation, sound and far-call helpers around the writers.
STUBS = (0x0010, 0x1B2C, 0x50E9, 0x560B, 0x561B, 0x562C, 0x6C23)


class RomJoinScoreChecks(unittest.TestCase):
    def setUp(self):
        self.probe = Path(os.environ.get("DWM_COMBAT_PROBE", ROOT / "target/debug/combat-probe"))
        if not self.probe.exists():
            self.skipTest("Run make check to build the native probe")
        self.rom = (ROOT / "Dragon_Warrior_Monsters.gbc").read_bytes()

    def original(self, op, score, a, b, c):
        cpu = LeafCpu(self.rom, 0x52)
        m = cpu.mem
        for at in STUBS:
            cpu.stubs[at] = lambda _c: None
        m[0xDB83], m[0xDB84] = score & 255, score >> 8
        if op == 0:
            target, hp, damage, guard = 4, a, b, c
            m[0xDB89] = target
            m[0xDBA3 + 2 * target], m[0xDBA4 + 2 * target] = hp & 255, hp >> 8
            m[0xDB56], m[0xDB57] = damage & 255, damage >> 8
            m[0xDB09 + 8 * target] = guard
            cpu.run(0x5AD4, budget=5000)
            return [m[0xDB83] | m[0xDB84] << 8, m[0xDBA3 + 2 * target] | m[0xDBA4 + 2 * target] << 8]
        target = a
        m[0xDB89] = target
        if op in (1, 2):
            table = 0xDBA3 if op == 1 else 0xDBC3
            m[0xDB5A], m[0xDB5B] = b & 255, b >> 8
            cpu.run(0x5733 if op == 1 else 0x5811, budget=5000)
            return [m[0xDB83] | m[0xDB84] << 8]
        m[0xDB02 + 8 * target] = b
        cpu.run(0x5852, budget=5000)
        return [m[0xDB83] | m[0xDB84] << 8, m[0xDB02 + 8 * target]]

    def test_item_effects_move_the_join_score_as_the_original(self):
        rng = random.Random(0x5BD1)
        cases = []
        for _ in range(400):
            score = rng.choice([0, 1, 2, 3, 10, 100, 1599, 65535, rng.randrange(65536)])
            hp = rng.randrange(0, 1000)
            damage = rng.choice([0, 1, 9, 10, 19, hp, hp + 1, rng.randrange(0, 1200)])
            cases.append((0, score, hp, damage, rng.choice([0, 1, 2, 3, 0x40, 0x41])))
        for op in (1, 2):
            for _ in range(200):
                cases.append((op, rng.choice([0, 10, 65500, rng.randrange(65536)]),
                              rng.randrange(7), rng.randrange(0, 1000), 0))
        for _ in range(200):
            cases.append((3, rng.choice([0, 10, 65500, rng.randrange(65536)]), rng.randrange(7),
                          rng.randrange(256), 0))
        expected = [self.original(*c) for c in cases]
        run = subprocess.run([str(self.probe), "--join-score"],
                             input="".join("%d %d %d %d %d\n" % c for c in cases),
                             capture_output=True, text=True, check=True)
        got = [list(map(int, line.split())) for line in run.stdout.splitlines()]
        self.assertEqual(len(got), len(cases))
        for case, want, have in zip(cases, expected, got):
            self.assertEqual(have, want, case)


if __name__ == "__main__":
    unittest.main()
