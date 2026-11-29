"""Check the per-round state aging against bank $50's `$6ABC`.

Battle state 10 (`$50:$6AAC`, entered from `$60CB`) runs `$6ABC` before the
first action of every round. It walks the eight 8-byte slot blocks at `$DB02`.
"""
import os
import random
import subprocess
import unittest
from pathlib import Path
from sm83_leaf import LeafCpu

ROOT = Path(__file__).resolve().parents[1]

# Native `ST_*` bits (src/game.rs) and the ROM bit each one stands for.
ST_SUCK_ALL, ST_BESERK, ST_DODGE, ST_SIDE_STEP = 1 << 8, 1 << 3, 1 << 4, 1 << 5
ST_IMITATE, ST_TRANSFORMED, ST_ULTRA_DOWN = 1 << 6, 1 << 12, 1 << 16
ST_AIRBORNE, ST_LANDING = 1 << 21, 1 << 22
DB08_BITS = {ST_SUCK_ALL: 0x02, ST_BESERK: 0x04, ST_IMITATE: 0x08, ST_DODGE: 0x20,
             ST_TRANSFORMED: 0x40, ST_ULTRA_DOWN: 0x80}
AGED = list(DB08_BITS) + [ST_SIDE_STEP, ST_AIRBORNE, ST_LANDING]


def encode(guard, cover, iron, states):
    """The slot's `$DB06`-`$DB09` bytes for a native ward state."""
    db06 = 0x0C if states & ST_AIRBORNE else 0x04 if states & ST_LANDING else 0
    db07 = iron << 6 | (0x0C if states & ST_SIDE_STEP else 0)
    db08 = (0x10 if cover else 0) | sum(b for s, b in DB08_BITS.items() if states & s)
    return [db06, db07, db08, guard]


def decode(db06, db07, db08, db09):
    states = {0: 0, 0x0C: ST_AIRBORNE, 0x04: ST_LANDING}.get(db06 & 0x0C, -1)
    assert states >= 0, f'unexpected $DB06 {db06:#x}'
    if db07 & 0x0C:
        states |= ST_SIDE_STEP
    states |= sum(s for s, b in DB08_BITS.items() if db08 & b)
    return [db09 & 7, int(bool(db08 & 0x10)), db07 >> 6, states]


def original_aging(rom, slots):
    cpu = LeafCpu(rom, 0x50)
    for slot, value in enumerate(slots):
        base = 0xDB02 + 8 * slot
        cpu.mem[base + 4:base + 8] = bytes(encode(*value))
    cpu.stubs[0x6B11] = lambda _: None  # The first actor's turn follows.
    cpu.run(0x6ABC)
    rows = []
    for slot, value in enumerate(slots):
        base = 0xDB02 + 8 * slot
        rows.append(decode(*cpu.mem[base + 4:base + 8]))
        # The native cover slot number only maps to `$DB08` bit 4.
        if value[1] and rows[-1][1]:
            rows[-1][1] = value[1]
    assert not any(cpu.mem[0xDB42:0xDB4A]), '$DB42 round flags clear'
    return rows


class RomRoundAgingChecks(unittest.TestCase):
    def test_round_aging_matches_original_bytes(self):
        probe = Path(os.environ.get('DWM_COMBAT_PROBE', ROOT / 'target' / 'debug' / 'combat-probe'))
        if not probe.exists():
            self.skipTest('Run make check to build the native arithmetic probe')
        rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()
        rng = random.Random(0x6ABC)
        cases = []
        for _ in range(500):
            states = sum(s for s in AGED if rng.randrange(2))
            if states & ST_AIRBORNE and states & ST_LANDING:
                states &= ~ST_LANDING
            cases.append((rng.choice((0, 1, 2, 4)), rng.randrange(4), rng.randrange(4), states))
        expected = []
        for i in range(0, len(cases), 8):
            expected += original_aging(rom, cases[i:i + 8])
        run = subprocess.run([str(probe), '--age-round'],
                             input=''.join(' '.join(map(str, c)) + '\n' for c in cases),
                             capture_output=True, text=True, check=True)
        actual = [list(map(int, row.split())) for row in run.stdout.splitlines()]
        self.assertEqual(len(actual), len(cases))
        for case, want, got in zip(cases, expected, actual):
            self.assertEqual(got, want, f'guard/cover/iron/states={case}')

    def test_a_jump_lands_within_two_rounds(self):
        rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()
        cpu = LeafCpu(rom, 0x50)
        cpu.mem[0xDB06] = 0x0C
        cpu.stubs[0x6B11] = lambda _: None
        seen = []
        for _ in range(2):
            cpu.run(0x6ABC)
            seen.append(cpu.mem[0xDB06])
        self.assertEqual(seen, [0x04, 0x00])


if __name__ == '__main__':
    unittest.main()
