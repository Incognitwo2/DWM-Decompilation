"""Play whole battle rounds on the cartridge's CPU and in the native probe.

Each case runs one menu round (`$50:$5F2F`) with party slot 0 ordered to
Attack, then compares party and opponent HP and the RNG state. The opponents
cover AI classes 0-2, so the turn's re-entry (`$53:$46A8`), the target re-pick
(`$4733`), the per-action target routines and every in-turn draw are checked.
"""
import os
import subprocess
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ROM = ROOT / 'Dragon_Warrior_Monsters.gbc'
PROBE = Path(os.environ.get('DWM_COMBAT_PROBE', ROOT / 'target' / 'debug' / 'combat-probe'))
STATS = (0xDBA3, 0xDBB3, 0xDBC3, 0xDBD3, 0xDBE3, 0xDBF3, 0xDC03, 0xDC13, 0xDC23)
# Opponents by class: 10/60/90 (0-1), 121/130/138/153 (2).
OPPONENTS = (10, 60, 90, 121, 130, 138, 153)


def word(m, at, slot):
    return m[at + 2 * slot] | m[at + 2 * slot + 1] << 8


def rom_round(seed, enemy, members, fast):
    sys.path.insert(0, str(ROOT / 'tools'))
    from battle_rng_trace import setup, play_round
    b = setup([1] * members, [enemy], seed=seed)
    m = b.g.mem
    for slot in range(members):
        for at in STATS:
            # Identical members, so the probe can copy slot 0.
            m[at + 2 * slot], m[at + 2 * slot + 1] = m[at], m[at + 1]
        for k in range(4):
            m[0xDC44 + 8 * k + slot] = m[0xDC44 + 8 * k]
        for at in (0xDBA3, 0xDBB3):
            m[at + 2 * slot], m[at + 2 * slot + 1] = 999 & 255, 999 >> 8
        if fast:
            m[0xDC03 + 2 * slot], m[0xDC04 + 2 * slot] = 500 & 255, 500 >> 8
    state = m[0xC899] << 8 | m[0xC89A]
    row = [state, m[0xDC3C]] + [word(m, at, 0) for at in STATS]
    row += [m[0xDC44 + 8 * k] for k in range(4)] + [enemy, word(m, 0xDBA3, 4), 0x3A, members]
    play_round(b, {slot: (0x3A, 4) for slot in range(members)})
    hp = [word(m, 0xDBA3, slot) for slot in range(members)]
    if members == 1:
        hp = hp[:1]
    return row, tuple(hp + [word(m, 0xDBA3, 4), m[0xC899] << 8 | m[0xC89A]])


@unittest.skipUnless(ROM.exists(), 'needs the cartridge')
class BattleRoundChecks(unittest.TestCase):
    def check(self, cases):
        if not PROBE.exists():
            self.skipTest('Run make check to build the native probe')
        run = subprocess.run([str(PROBE), '--battle-round'],
                             input=''.join(' '.join(map(str, row)) + '\n' for row, _ in cases),
                             capture_output=True, text=True, check=True)
        lines = run.stdout.splitlines()
        self.assertEqual(len(lines), len(cases))
        for (row, want), line in zip(cases, lines):
            self.assertEqual(tuple(map(int, line.split())), want, f'input={row}')

    def test_one_member_rounds(self):
        self.check([rom_round(seed, enemy, 1, fast)
                    for enemy in OPPONENTS for fast in (False, True)
                    for seed in (0, 750, 1500, 2250)])

    def test_three_member_rounds(self):
        self.check([rom_round(seed, enemy, 3, True)
                    for enemy in (10, 60, 121, 138) for seed in (0, 1000, 2000)])


if __name__ == '__main__':
    unittest.main()
