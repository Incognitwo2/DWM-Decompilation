"""Play a party Call on the cartridge's CPU and in the native probe.

Party slot 0 orders TatsuCall-BazooCall (`$84`-`$87`) in a menu round
(`$50:$5F2F`). On success `$52:$6648` builds the called monster in slot 3
(`$DD1B` = 0); the probe's `--battle-round` adds it as the last party entry.
Both sides must agree on the caller's and the called monster's HP, the
opponent's HP and the RNG state after the round. The called monster's
fixed stats (`$51` entries 5-8) must be enemy rows 344-347's.
"""
import json
import os
import subprocess
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tools'))
ROM = ROOT / 'Dragon_Warrior_Monsters.gbc'
PROBE = Path(os.environ.get('DWM_COMBAT_PROBE', ROOT / 'target' / 'debug' / 'combat-probe'))
STATS = (0xDBA3, 0xDBB3, 0xDBC3, 0xDBD3, 0xDBE3, 0xDBF3, 0xDC03, 0xDC13, 0xDC23)
CALLS = (0x84, 0x85, 0x86, 0x87)


def word(m, at, slot):
    return m[at + 2 * slot] | m[at + 2 * slot + 1] << 8


def setup_round(seed, enemy, call):
    from battle_rng_trace import setup
    b = setup([1], [enemy], seed=seed)
    m = b.g.mem
    for at in STATS[:4]:
        m[at], m[at + 1] = 999 & 255, 999 >> 8
    # A sturdy opponent, so the round never ends the battle.
    m[0xDBA3 + 8], m[0xDBA4 + 8] = 999 & 255, 999 >> 8
    m[0xDC64], m[0xDC65] = 7, call
    return b


def rom_round(seed, enemy, call):
    from battle_rng_trace import play_round
    b = setup_round(seed, enemy, call)
    m = b.g.mem
    state = m[0xC899] << 8 | m[0xC89A]
    row = [state, m[0xDC3C]] + [word(m, at, 0) for at in STATS]
    row += [m[0xDC44 + 8 * k] for k in range(4)] + [enemy, word(m, 0xDBA3, 4), call, 1]
    play_round(b, {0: (call, 4)})
    hp = [word(m, 0xDBA3, 0)]
    if m[0xDD1B + 3] == 0:
        hp.append(word(m, 0xDBA3, 3))
    return row, tuple(hp + [word(m, 0xDBA3, 4), m[0xC899] << 8 | m[0xC89A]])


def called_stats(call):
    """Slot 3 after `$6648`: HP, max HP, MP, max MP, ATK, DEF, AGL, INT."""
    b = setup_round(0, 10, call)
    m = b.g.mem
    m[0xDB88], m[0xDB8A] = 0, call
    b.call(0x52, 0x6648)
    return [word(m, at, 3) for at in STATS[:8]], [m[0xDC65 + 16 * 3 + 2 * k] for k in range(3)]


@unittest.skipUnless(ROM.exists(), 'needs the cartridge')
class PartyCallChecks(unittest.TestCase):
    def test_called_monsters_are_enemy_rows_344_to_347(self):
        enemies = {e['enemy_id']: e for e in
                   json.loads((ROOT / 'data' / 'enemy_stats.json').read_text())['enemies']}
        for k, call in enumerate(CALLS):
            stats, skills = called_stats(call)
            row = enemies[344 + k]
            s = row['stats']
            max_hp = 444 if call == 0x87 else s['hp']
            self.assertEqual(stats, [s['hp'], max_hp, s['mp'], s['mp'], s['attack'],
                                     s['defense'], s['agility'], s['intelligence']], hex(call))
            self.assertEqual(skills, row['skills'][:3], hex(call))

    def test_call_rounds_match_the_cartridge(self):
        if not PROBE.exists():
            self.skipTest('Run make check to build the native probe')
        cases = [rom_round(seed, enemy, call)
                 for call in CALLS for enemy in (10, 60) for seed in (0, 1500, 3000)]
        joined = sum(len(want) == 4 for _, want in cases)
        self.assertTrue(0 < joined < len(cases), 'both outcomes are covered')
        run = subprocess.run([str(PROBE), '--battle-round'],
                             input=''.join(' '.join(map(str, row)) + '\n' for row, _ in cases),
                             capture_output=True, text=True, check=True)
        lines = run.stdout.splitlines()
        self.assertEqual(len(lines), len(cases))
        for (row, want), line in zip(cases, lines):
            self.assertEqual(tuple(map(int, line.split())), want, f'input={row}')


if __name__ == '__main__':
    unittest.main()
