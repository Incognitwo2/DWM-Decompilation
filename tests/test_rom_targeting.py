"""Run $58:$441B, an opponent's target choice, from the original bytes.

The probe's `--enemy-target` (combat_rules::enemy_target) must pick the same
party slot and consume the same `$C899` rolls for each AI class (`$DD0B`).
"""
import os
import random
import subprocess
import unittest
from pathlib import Path
from sm83_leaf import LeafCpu

ROOT = Path(__file__).resolve().parents[1]


def original_target(rom, actor, klass, slots, rolls, rng):
    cpu = LeafCpu(rom, 0x58)
    m = cpu.mem
    m[0xDB88] = actor
    m[0xC86C] = 0
    m[0xDD0B + actor] = klass
    for s in range(8):
        m[0xDD1B + s] = 0
    for s, (alive, hp, defense) in enumerate(slots):
        # $2FA5: 0 alive, 1 fainted, $FF absent.
        m[0xDD1B + s] = 0 if alive else rng.choice((1, 0xFF))
        cpu.set_word(0xDBA3 + 2 * s, hp)
        cpu.set_word(0xDBF3 + 2 * s, defense)
    queue = list(rolls)
    used = [0]

    def roll(c):
        c.mem[0xC899] = queue[used[0]]
        used[0] += 1

    cpu.stubs[0x12D0] = roll
    cpu.run(0x441B, budget=20000)
    return m[0xDCED + 2 * actor], used[0]


class RomTargetingChecks(unittest.TestCase):
    def setUp(self):
        self.probe = Path(os.environ.get('DWM_COMBAT_PROBE',
                                         ROOT / 'target' / 'debug' / 'combat-probe'))
        if not self.probe.exists():
            self.skipTest('Run make check to build the native arithmetic probe')
        self.rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()

    def test_opponent_targets_match_original_bytes(self):
        rng = random.Random(0x441B)
        rows, expected = [], []
        for _ in range(6000):
            klass = rng.randrange(3)
            alive = [rng.random() < 0.75 for _ in range(3)]
            if not any(alive):
                alive[rng.randrange(3)] = True
            pool = rng.choice((4, 40, 1000))
            slots = [(a, rng.randrange(pool), rng.randrange(pool)) for a in alive]
            rolls = [rng.choice((0x7F, 0x80, 0xA9, 0xAA, rng.randrange(256)))
                     if rng.random() < 0.3 else rng.randrange(256) for _ in range(8)]
            actor = rng.randrange(4, 7)
            expected.append(original_target(self.rom, actor, klass, slots, rolls, rng))
            rows.append([klass, *[x for slot in slots for x in (int(slot[0]), *slot[1:])], *rolls])
        run = subprocess.run([str(self.probe), '--enemy-target'],
                             input=''.join(' '.join(map(str, r)) + '\n' for r in rows),
                             capture_output=True, text=True, check=True)
        actual = [tuple(map(int, line.split())) for line in run.stdout.splitlines()]
        self.assertEqual(len(actual), len(rows))
        classes = set()
        for row, want, got in zip(rows, expected, actual):
            self.assertEqual(got, want, f'case={row}')
            classes.add((row[0], want[1]))
        # Every class ran, with sorts (class 2, up to 6 rolls) among them.
        self.assertTrue({(0, 1), (1, 2), (2, 6)} <= classes, classes)


if __name__ == '__main__':
    unittest.main()
