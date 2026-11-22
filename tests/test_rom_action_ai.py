"""Execute bank $57's action AI ($7129-$7859) with only the usability script.

The group script lists at $57:$4302 are cut down to $6784 and $45F2 (the
unported tactical scripts are removed); everything else runs from the
original bytes, including $58:$67BA's Attack weight in a second bank.
"""
import os
import random
import subprocess
import unittest
from pathlib import Path
from sm83_leaf import LeafCpu

ROOT = Path(__file__).resolve().parents[1]
SKILL_RECORDS = 0x54 * 0x4000 + (0x41CF - 0x4000)
STATES = (0x6E2A, 0x7129, 0x73B9, 0x7529, 0x7439, 0x75A2, 0x7859, 0x7865)
WORD_BASES = (0xDBA3, 0xDBB3, 0xDBC3, 0xDBE3, 0xDBF3)  # HP, max HP, MP, ATK, DEF


class Exhausted(Exception):
    pass


def record(rom, skill, field):
    return rom[SKILL_RECORDS + skill * 19 + field]


def original_action(rom, case, words):
    (slot, tactic, klass, tendencies, skills, rnd, seal, counts, stale, slots) = case
    cpu = LeafCpu(rom, 0x57)
    m = cpu.mem
    m[0xDB88] = slot
    m[0xC8DA] = 0x81 if tactic == 3 and slot < 4 else 0
    m[0xDD03 + slot] = tactic
    m[0xDD0B + slot] = klass
    for base, value in zip((0xDC44, 0xDC4C, 0xDC54, 0xDC5C), tendencies):
        m[base + slot] = value
    for k, skill in enumerate(skills):
        m[0xDC64 + slot * 16 + 2 * k] = 0 if skill == 0xFF else record(rom, skill, 1) >> 4
        m[0xDC65 + slot * 16 + 2 * k] = skill
    m[0xDB76] = rnd
    m[0xDB00 if slot < 4 else 0xDB01] = 8 if seal else 0
    m[0xDB74], m[0xDB75] = counts
    m[0xDB6B] = stale
    for s, (alive, *values) in enumerate(slots):
        m[0xDD1B + s] = 0 if alive else 1
        for base, value in zip(WORD_BASES, values[:5]):
            cpu.set_word(base + 2 * s, value)
        m[0xDB02 + 8 * s:0xDB0A + 8 * s] = bytes(values[5:])
    m[0xDCEC + 2 * slot] = 0xFF
    # Keep only the ported scripts: $6784 then $45F2 for every group.
    for g in range(3):
        cpu.set_word(0x4302 + 2 * g, 0x4308)
    m[0x4308:0x430E] = bytes((0x84, 0x67, 0xF2, 0x45, 0, 0))
    queue = list(words)
    used = [0]

    def rng(c):
        if not queue:
            raise Exhausted
        word = queue.pop(0)
        used[0] += 1
        c.mem[0xC899], c.mem[0xC89A] = word & 255, word >> 8

    def divide16(c):
        quotient, remainder = divmod(c.pair(2), c.reg[7])
        c.set_pair(2, quotient)
        c.reg[7] = remainder

    def divide8(c):
        c.reg[0], c.reg[7] = divmod(c.reg[0], c.reg[7])

    def far(c):
        target = c.pair(2)
        if target == 0x5400:
            c.mem[0xDB4C] = record(rom, c.mem[0xDB4C], c.mem[0xDB4E])
        elif target == 0x580B:
            other = LeafCpu(rom, 0x58)
            other.mem[0x8000:] = c.mem[0x8000:]
            other.run(0x67BA)
            c.mem[0x8000:] = other.mem[0x8000:]
        else:
            raise AssertionError(f'unexpected far call {target:04X}')

    cpu.stubs[0x7F2C] = rng
    cpu.stubs[0x1E0D] = divide16
    cpu.stubs[0x1DFB] = divide8
    cpu.stubs[0x0010] = far
    m[0xD9EE] = 1
    for _ in range(200):
        if m[0xD9ED]:
            break
        cpu.run(STATES[m[0xD9EE]], budget=20000)
    else:
        raise AssertionError('action AI did not finish')
    action = m[0xDCEC + 2 * slot]
    return (-1 if action == 0xFF else action), used[0]


def random_case(rng, skills_by_group):
    slot = rng.choice((0, 1, 2, 4, 5, 6))
    party = slot < 4
    tactic = rng.randrange(4) if party else 0xFF
    klass = rng.randrange(3)
    edge = (0, 9, 10, 0x31, 0x32, 0x63, 0x64, 0x95, 0x96, 0xC7, 0xC8, 0xFF)
    tendencies = tuple(rng.choice(edge) if rng.random() < 0.3 else rng.randrange(256)
                       for _ in range(4))
    count = rng.randrange(9)
    pool = [rng.choice(skills_by_group[rng.choice((1, 1, 2, 2, 3, 3, 4, 6))])
            for _ in range(count)]
    if rng.random() < 0.15:
        pool.insert(0, rng.choice((0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x93, 0x94)))
    skills = tuple((pool + [0xFF] * 8)[:8])
    rnd = rng.choice((0, 1, 1, 7))
    seal = rng.random() < 0.1
    counts = (rng.randint(1, 3), rng.randint(1, 3))
    stale = 0 if rng.random() < 0.8 else rng.randrange(1, 12)
    slots = []
    for s in range(8):
        side = 0 if s < 4 else 1
        present = (s & 3) < counts[side]
        alive = s == slot or (present and rng.random() < 0.85)
        max_hp = rng.choice((rng.randrange(1, 60), rng.randrange(1, 1000)))
        hp = rng.choice((max_hp, rng.randrange(max_hp + 1), max_hp // 7))
        state = [0] * 8
        if rng.random() < 0.35:
            state[rng.randrange(8)] = 1 << rng.randrange(8)
        if rng.random() < 0.1:
            state[rng.randrange(8)] |= rng.randrange(256)
        values = (hp, max_hp, rng.randrange(0, 120), rng.randrange(1, 1000), rng.randrange(0, 600))
        slots.append((int(alive), *values, *state))
    if rng.random() < 0.3:
        # Exact ties for $77B4's two comparisons.
        me = list(slots[slot])
        foe = (slot ^ 4) & 4 | rng.randrange(3)
        other = list(slots[foe])
        if rng.random() < 0.5:
            other[4] = (me[1] >> 1) + (me[5] >> 1)
        else:
            me[4] = (other[2] >> 1) + (other[5] >> 1)
        slots[slot], slots[foe] = tuple(me), tuple(other)
    return (slot, tactic, klass, tendencies, skills, rnd, int(seal), counts, stale, slots)


def flatten(case, words):
    slot, tactic, klass, tendencies, skills, rnd, seal, counts, stale, slots = case
    row = [slot, tactic, klass, *tendencies, *skills, rnd, seal, *counts, stale]
    for s in slots:
        row += s
    return row + list(words)


class RomActionAiChecks(unittest.TestCase):
    def setUp(self):
        self.probe = Path(os.environ.get('DWM_COMBAT_PROBE',
                                         ROOT / 'target' / 'debug' / 'combat-probe'))
        if not self.probe.exists():
            self.skipTest('Run make check to build the native arithmetic probe')
        self.rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()

    def test_action_ai_matches_original_bytes(self):
        rng = random.Random(0x7129)
        by_group = {}
        for skill in range(218):
            by_group.setdefault(record(self.rom, skill, 1) >> 4, []).append(skill)
        cases, rows, expected = [], [], []
        while len(cases) < 6000:
            case = random_case(rng, by_group)
            words = [rng.randrange(65536) for _ in range(48)]
            try:
                want = original_action(self.rom, case, words)
            except Exhausted:
                continue
            cases.append(case)
            rows.append(flatten(case, words))
            expected.append(want)
        run = subprocess.run([str(self.probe), '--action-ai'],
                             input=''.join(' '.join(map(str, r)) + '\n' for r in rows),
                             capture_output=True, text=True, check=True)
        actual = [tuple(map(int, line.split())) for line in run.stdout.splitlines()]
        self.assertEqual(len(actual), len(cases))
        kinds = set()
        for case, want, got in zip(cases, expected, actual):
            kinds.add(want[0])
            self.assertEqual(got, want, f'case={case[:9]}')
        # The sample reaches Attack, Defence, skills and COMMAND's kept order.
        self.assertTrue({-1, 0x3A, 0x8D} <= kinds and len(kinds) > 20, kinds)


if __name__ == '__main__':
    unittest.main()
