"""Execute bank $57's action AI ($7129-$7859) with the ported group scripts.

The group script lists at $57:$4302 are cut down to the handlers the probe
reports as ported (`--ai-ported`), in ROM order. Everything else runs from
the original bytes, including $58:$67BA's Attack weight and $52:$6A8A's
resistance read in their own banks.
"""
import os
import random
import subprocess
import unittest
from pathlib import Path
from sm83_leaf import LeafCpu
from test_rom_special_skills import packed_resistances

ROOT = Path(__file__).resolve().parents[1]
SKILL_RECORDS = 0x54 * 0x4000 + (0x41CF - 0x4000)
STATES = (0x6E2A, 0x7129, 0x73B9, 0x7529, 0x7439, 0x75A2, 0x7859, 0x7865)
# HP, max HP, MP, ATK, DEF, AGL, max MP
WORD_BASES = (0xDBA3, 0xDBB3, 0xDBC3, 0xDBE3, 0xDBF3, 0xDC03, 0xDBD3)


class Exhausted(Exception):
    pass


def record(rom, skill, field):
    return rom[SKILL_RECORDS + skill * 19 + field]


def far_bank(rom, bank, entry, c):
    other = LeafCpu(rom, bank)
    other.mem[0x8000:] = c.mem[0x8000:]
    other.run(entry)
    c.mem[0x8000:] = other.mem[0x8000:]


def setup(rom, case):
    (slot, tactic, klass, tendencies, rnd, sides, counts, stale, slots) = case
    cpu = LeafCpu(rom, 0x57)
    m = cpu.mem
    m[0xDB88] = slot
    m[0xC8DA] = 0x81 if tactic == 3 and slot < 4 else 0
    m[0xDD03 + slot] = tactic
    m[0xDD0B + slot] = klass
    for base, value in zip((0xDC44, 0xDC4C, 0xDC54, 0xDC5C), tendencies):
        m[base + slot] = value
    m[0xDB76] = rnd
    m[0xDB00], m[0xDB01], m[0xDB73] = sides
    cpu.bases = {}
    m[0xDB74], m[0xDB75] = counts
    m[0xDB6B] = stale
    for s, (alive, words7, state, skills, ranks) in enumerate(slots):
        m[0xDD1B + s] = (0xFF, 1, 0)[alive & 3]  # absent, fainted, alive
        # +4 a flier, +8 metal; the family (bits 4-7) stands in for the
        # species in $DC3C, which the $03:$0301 stub hands back as $DA33.
        m[0xDB8B + s] = (0x10 if alive & 4 else 0) | (1 if alive & 8 else 0)
        m[0xDC3C + s] = alive >> 4
        for base, value in zip(WORD_BASES, words7):
            cpu.set_word(base + 2 * s, value)
        cpu.bases[s] = words7[7:9]  # base DEF, base AGL for the stubs
        m[0xDB02 + 8 * s:0xDB0A + 8 * s] = bytes(state)
        for k, skill in enumerate(skills):
            m[0xDC64 + s * 16 + 2 * k] = 0 if skill == 0xFF else record(rom, skill, 1) >> 4
            m[0xDC65 + s * 16 + 2 * k] = skill
        m[0xDD28 + 7 * s:0xDD2F + 7 * s] = bytes(packed_resistances(rom, ranks, s))
    m[0xDCEC + 2 * slot] = 0xFF
    return cpu, m


def stubs(rom, cpu, words):
    queue = list(words)
    used = [0]

    def rng(c):
        if not queue:
            raise Exhausted
        word = queue.pop(0)
        used[0] += 1
        c.mem[0xC899], c.mem[0xC89A] = word & 255, word >> 8

    def divide8(c):
        c.reg[0], c.reg[7] = divmod(c.reg[0], c.reg[7])

    def far(c):
        target = c.pair(2)
        if target == 0x5400:
            c.mem[0xDB4C] = record(rom, c.mem[0xDB4C], c.mem[0xDB4E])
        elif target == 0x580B:
            far_bank(rom, 0x58, 0x67BA, c)
        elif target == 0x5206:
            far_bank(rom, 0x52, 0x6A8A, c)
        elif target == 0x0301:
            c.mem[0xDA33] = c.mem[0xDA31]
        elif target == 0x5707:
            # $57:$424A: the stored base DEF of slot $DD72.
            c.set_word(0xDD72, c.bases[c.mem[0xDD72]][0])
        else:
            raise AssertionError(f'unexpected far call {target:04X}')

    cpu.stubs[0x7F2C] = rng
    # $1E0D runs from ROM: $7DBE divides 0 by 0 when nobody is alive.
    cpu.stubs[0x1DFB] = divide8
    cpu.stubs[0x0010] = far

    def base_agility(c):
        # $457D: the stored base AGL of slot A, in BC.
        value = c.bases[c.reg[7]][1]
        c.reg[0], c.reg[1] = value >> 8, value & 255

    cpu.stubs[0x457D] = base_agility
    return used


def original_scripts(rom, case, lists, group, skill):
    """$7865 for one skill: the ported handlers of `group`, then $DD26/$DD27."""
    cpu, m = setup(rom, case)
    stubs(rom, cpu, [])
    m[0xDB8A] = skill
    m[0xDD6B] = record(rom, skill, 7)
    m[0xDD26] = m[0xDD27] = 0
    for handler in lists[group - 1]:
        cpu.run(handler, budget=20000)
        if m[0xDD27] == 0xFF:
            break
    return m[0xDD26], m[0xDD27]


class ReadLog(bytearray):
    """Memory that records RAM reads, to see which skills pass a guard."""
    def __getitem__(self, at):
        if isinstance(at, int) and at >= 0xC000:
            self.reads.add(at)
        return bytearray.__getitem__(self, at)


def guard_passes(rom, case, handler, skill):
    """Whether `handler` reads past the skill id, side and class checks."""
    cpu, m = setup(rom, case)
    stubs(rom, cpu, [])
    m[0xDB8A] = skill
    m[0xDD6B] = record(rom, skill, 7)
    log = ReadLog(m)
    log.reads = set()
    cpu.mem = log
    cpu.run(handler, budget=20000)
    return bool(log.reads - {0xDB8A, 0xDB88, 0xDD0B + case[0]})


def original_action(rom, case, words, lists):
    cpu, m = setup(rom, case)
    # Keep only the ported scripts, in ROM order.
    at = 0x4308
    for g, handlers in enumerate(lists):
        cpu.set_word(0x4302 + 2 * g, at)
        for h in handlers + [0]:
            cpu.set_word(at, h)
            at += 2
    assert at <= 0x4456
    used = stubs(rom, cpu, words)
    m[0xD9EE] = 1
    for _ in range(200):
        if m[0xD9ED]:
            break
        cpu.run(STATES[m[0xD9EE]], budget=20000)
    else:
        raise AssertionError('action AI did not finish')
    action = m[0xDCEC + 2 * case[0]]
    return (-1 if action == 0xFF else action), used[0]


HANDLED = (0x03, 0x12, 0x14, 0x15, 0x16, 0x18, 0x19, 0x1C, 0x1D, 0x20, 0x21, 0x24, 0x27,
           0x28, 0x2A, 0x2B, 0x2F, 0x32, 0x34, 0x35, 0x36, 0x41, 0x43, 0x54, 0x5C, 0x63,
           0x67, 0x68, 0x6A, 0x6C, 0x6D, 0x6E, 0x70, 0x72, 0x78, 0x7D, 0x8A, 0x8F, 0x92,
           0x93, 0x94, 0x96, 0xDA, 0xDC, 0x2C, 0x2D, 0x2E, 0x30, 0x31, 0x33, 0x3B,
           0x3D, 0x3F, 0x40, 0x42, 0x44, 0x4F, 0x50, 0x51, 0x55, 0x57, 0x59, 0x66, 0x81,
           0x95, 0xD6, 0x00, 0x13, 0x24, 0x25, 0x41, 0x7A, 0x1C, 0x82, 0x18, 0x1E, 0x72,
           0x77, 0x26, 0x43, 0x7F, 0x17, 0x28, 0x2F, 0x94, 0x45, 0x20, 0x23, 0x29, 0x1A,
           0x76, 0x80, 0x83, 0x88, 0x8F, 0x8C, 0x90, 0x27, 0x5C, 0x63, 0x6F, 0x8A, 0x92, 0x91, 0x14, 0x32,
           0x34, 0x03, 0x11, 0x71, 0x58, 0x8B, 0x7B, 0x7C, 0x74,
           0x73, 0x1C, 0x21, 0x00, 0x19, 0x3B, 0x53, 0x8C, 0xDD,
           0xDB, 0x15, 0x6A, 0x70, 0x78, 0x7D, 0x68, 0x8E, 0x75, 0x76, 0x67, 0x6C, 0x6D, 0x92)


def random_skills(rng, skills_by_group):
    count = rng.randrange(9)
    pool = []
    for _ in range(count):
        if rng.random() < 0.5:
            pool.append(rng.choice(HANDLED))
        else:
            pool.append(rng.choice(skills_by_group[rng.choice((1, 1, 2, 2, 3, 3, 4, 6))]))
    if rng.random() < 0.15:
        pool.insert(0, rng.choice((0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x93, 0x94)))
    if rng.random() < 0.1:
        # Full lists from the high ids, around the scan boundaries.
        pool = [rng.choice((0x73, 0x74, 0x75, 0x79, 0x7A, 0x90, 0xD5, 0xDA, 0xDC,
                            rng.randrange(0x79, 0xDC))) for _ in range(8)]
    return tuple((pool + [0xFF] * 8)[:8])


def random_case(rng, skills_by_group):
    slot = rng.choice((0, 1, 2, 4, 5, 6))
    party = slot < 4
    tactic = rng.randrange(4) if party else 0xFF
    klass = rng.randrange(3)
    edge = (0, 9, 10, 0x31, 0x32, 0x63, 0x64, 0x95, 0x96, 0xC7, 0xC8, 0xFF)
    tendencies = tuple(rng.choice(edge) if rng.random() < 0.3 else rng.randrange(256)
                       for _ in range(4))
    rnd = rng.choice((0, 1, 1, 7))
    sides = tuple(rng.choice((0, 0, 0, 0, 1 << rng.randrange(8), rng.randrange(256)))
                  for _ in range(2)) + (rng.choice((0, 0, 1, 2)),)
    counts = (rng.randint(1, 3), rng.randint(1, 3))
    stale = 0 if rng.random() < 0.8 else rng.randrange(1, 12)
    slots = []
    for s in range(8):
        side = 0 if s < 4 else 1
        present = (s & 3) < counts[side]
        alive = 2 if s == slot or (present and rng.random() < 0.85) else int(present)
        max_hp = rng.choice((rng.randrange(1, 5), rng.randrange(1, 60), rng.randrange(1, 1000)))
        hp = rng.choice((max_hp, rng.randrange(max_hp + 1), max_hp // 7, max_hp * 3 // 4,
                         max_hp * 3 // 4 + 1, max_hp // 5, max_hp // 5 + 1, max_hp // 2,
                         max_hp // 4, max_hp // 10, 1))
        defense = rng.choice((rng.randrange(0, 600), 1, 256))
        agility = rng.choice((rng.randrange(0, 600), 1, 256))
        max_mp = rng.choice((rng.randrange(0, 200), max_hp))
        words7 = [hp, max_hp, rng.choice((rng.randrange(0, 120), 0, 1)),
                  rng.choice((rng.randrange(1, 1000), rng.randrange(1, 90))), defense, agility,
                  max_mp]
        # Base DEF/AGL around the boost caps (x2, x4, 999, 511).
        for stat in (defense, agility):
            base = rng.choice((rng.randrange(1, 300), stat // 4, stat // 2, stat // 4 + 1,
                               stat // 2 + 1, rng.randrange(120, 260)))
            words7.append(base)
        state = [0] * 8
        for _ in range(rng.choice((0, 0, 1, 2, 3))):
            state[rng.randrange(8)] |= 1 << rng.randrange(8)
        if rng.random() < 0.1:
            state[rng.randrange(8)] |= rng.randrange(256)
        if rng.random() < 0.15:
            # Bits the scripts test: DB03 1-3, DB06 0-1, DB07 0-1.
            k, bit = rng.choice(((1, 1), (1, 2), (1, 4), (1, 8), (4, 1), (4, 2), (5, 1), (5, 2)))
            state[k] |= bit
        ranks = [rng.choice((0, 0, 1, 2, 3)) for _ in range(27)]
        if rng.random() < 0.2:
            ranks = [3] * 27
        alive |= 4 if rng.random() < 0.3 else 0
        alive |= 8 if rng.random() < 0.2 else 0
        alive |= rng.randrange(10) << 4
        slots.append([alive, words7, state, random_skills(rng, skills_by_group), ranks])
    if rng.random() < 0.15:
        # One shared state byte, so side-wide checks see uniform sides.
        k, bits = rng.randrange(8), 1 << rng.randrange(8)
        for entry in slots:
            entry[2][k] |= bits
    if rng.random() < 0.3:
        # Exact ties for $77B4's two comparisons.
        me, foe = slots[slot][1], slots[(slot ^ 4) & 4 | rng.randrange(3)][1]
        if rng.random() < 0.5:
            foe[3] = (me[0] >> 1) + (me[4] >> 1)
        else:
            me[3] = (foe[1] >> 1) + (foe[4] >> 1)
    if rng.random() < 0.1:
        # An ally on the actor's HP.
        slots[slot & 4 | rng.randrange(3)][1][0] = slots[slot][1][0]
    if rng.random() < 0.05:
        # Every opponent down: the averages divide by zero.
        for c in range((slot & 4) ^ 4, ((slot & 4) ^ 4) + 4):
            slots[c][0] = min(slots[c][0] & 3, 1) | slots[c][0] & ~3
    return (slot, tactic, klass, tendencies, rnd, sides, counts, stale, slots)


def flatten(case, words):
    slot, tactic, klass, tendencies, rnd, sides, counts, stale, slots = case
    row = [slot, tactic, klass, *tendencies, *slots[slot][3], rnd, *sides, *counts, stale]
    for alive, words7, state, skills, ranks in slots:
        row += [alive, *words7, *state, *skills, *ranks]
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
        listing = subprocess.run([str(self.probe), '--ai-ported'], capture_output=True,
                                 text=True, check=True).stdout.splitlines()
        lists = [[int(x) for x in line.split()] for line in listing]
        self.assertEqual(len(lists), 3)
        cases, rows, expected = [], [], []
        while len(cases) < 6000:
            case = random_case(rng, by_group)
            words = [rng.randrange(65536) for _ in range(48)]
            try:
                want = original_action(self.rom, case, words, lists)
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
            self.assertEqual(got, want, f'case={case}')
        # The sample reaches Attack, Defence, skills and COMMAND's kept order.
        self.assertTrue({-1, 0x3A, 0x8D} <= kinds and len(kinds) > 20, kinds)


    def test_each_handler_matches_original_bytes(self):
        """Every ported handler alone, on skills that get past its guard."""
        rng = random.Random(0x45F2)
        by_group = {}
        for skill in range(218):
            by_group.setdefault(record(self.rom, skill, 1) >> 4, []).append(skill)
        listing = subprocess.run([str(self.probe), '--ai-ported'], capture_output=True,
                                 text=True, check=True).stdout.splitlines()
        handlers = sorted({int(x) for line in listing for x in line.split()})
        probe_case = random_case(rng, by_group)
        probe_case = probe_case[:2] + (2,) + probe_case[3:]
        rows, expected, labels = [], [], []
        for handler in handlers:
            passing = [k for k in range(218) if guard_passes(self.rom, probe_case, handler, k)]
            for _ in range(60):
                case = random_case(rng, by_group)
                case = case[:2] + (rng.choice((1, 2, 2)),) + case[3:]
                if rng.random() < 0.05:
                    # A called opponent (slot 7) acting.
                    case[8][7][0] = case[8][7][0] & ~3 | 2
                    case = (7,) + case[1:]
                for entry in case[8]:
                    for k in range(8):
                        if rng.random() < 0.25:
                            entry[2][k] = rng.randrange(256) & rng.randrange(256)
                skill = rng.choice(passing) if passing and rng.random() < 0.9 else rng.randrange(218)
                rows.append(flatten(case, []) + [1, skill, handler])
                expected.append(original_scripts(self.rom, case, [[handler]], 1, skill))
                labels.append((hex(handler), hex(skill), case))
        run = subprocess.run([str(self.probe), '--ai-script'],
                             input=''.join(' '.join(map(str, r)) + '\n' for r in rows),
                             capture_output=True, text=True, check=True)
        actual = [tuple(map(int, line.split())) for line in run.stdout.splitlines()]
        self.assertEqual(len(actual), len(rows))
        for label, want, got in zip(labels, expected, actual):
            self.assertEqual(got, want, f'handler/skill={label[:2]} case={label[2]}')

    def test_first_opponent_loops_ignore_later_opponents(self):
        """`$4E36`, `$6BCB` and `$44A7` (via `$4C41`) never advance their slot.

        Changing the second and third opponents leaves the ROM's verdict alone,
        and the port agrees on every case."""
        rng = random.Random(0x4E36)
        by_group = {}
        for skill in range(218):
            by_group.setdefault(record(self.rom, skill, 1) >> 4, []).append(skill)
        rows, expected, labels = [], [], []
        for handler, skills in ((0x4E36, (0x03, 0x4F, 0x60)), (0x6BCB, (0x80,)),
                                (0x4C41, (0x49, 0x4C, 0xD6))):
            seen = set()
            for n in range(40):
                case = random_case(rng, by_group)
                case = case[:2] + (2,) + case[3:6] + ((3, 3),) + case[7:]
                slots = case[8]
                foe = (case[0] & 4) ^ 4
                skill = rng.choice(skills)
                verdicts = set()
                for later in range(2):
                    for c in (foe + 1, foe + 2):
                        entry = slots[c]
                        if later:
                            # Alive, with the removable states and the family
                            # the slayer wants.
                            entry[0] = 2 | (entry[0] & 0xC) | rng.randrange(10) << 4
                            entry[2][1 + rng.randrange(2)] |= 0x0C
                        else:
                            entry[0] = (entry[0] & ~3) | (n & 1)
                            entry[2] = [0] * 8
                    rows.append(flatten(case, []) + [1, skill, handler])
                    want = original_scripts(self.rom, case, [[handler]], 1, skill)
                    expected.append(want)
                    verdicts.add(want)
                    labels.append((hex(handler), hex(skill), later))
                self.assertEqual(len(verdicts), 1, f'{hex(handler)} {hex(skill)} {case}')
                seen.update(verdicts)
            # The first opponent still decides: both verdicts occur.
            self.assertGreater(len(seen), 1, hex(handler))
        run = subprocess.run([str(self.probe), '--ai-script'],
                             input=''.join(' '.join(map(str, r)) + '\n' for r in rows),
                             capture_output=True, text=True, check=True)
        actual = [tuple(map(int, line.split())) for line in run.stdout.splitlines()]
        self.assertEqual(len(actual), len(rows))
        for label, want, got in zip(labels, expected, actual):
            self.assertEqual(got, want, f'handler/skill/later={label}')

    def test_group_scripts_match_original_bytes(self):
        rng = random.Random(0x7865)
        by_group = {}
        for skill in range(218):
            by_group.setdefault(record(self.rom, skill, 1) >> 4, []).append(skill)
        listing = subprocess.run([str(self.probe), '--ai-ported'], capture_output=True,
                                 text=True, check=True).stdout.splitlines()
        lists = [[int(x) for x in line.split()] for line in listing]
        cases, rows, expected = [], [], []
        for n in range(10000):
            case = random_case(rng, by_group)
            skill = rng.choice(HANDLED) if n % 2 else rng.randrange(218)
            # Mostly the skill's own group and a script-running class (1/2).
            own = record(self.rom, skill, 1) >> 4
            group = own if 1 <= own <= 3 and rng.random() < 0.8 else rng.randint(1, 3)
            case = case[:2] + (rng.choice((0, 1, 2, 2)),) + case[3:]
            cases.append((case, group, skill))
            rows.append(flatten(case, []) + [group, skill])
            expected.append(original_scripts(self.rom, case, lists, group, skill))
        run = subprocess.run([str(self.probe), '--ai-script'],
                             input=''.join(' '.join(map(str, r)) + '\n' for r in rows),
                             capture_output=True, text=True, check=True)
        actual = [tuple(map(int, line.split())) for line in run.stdout.splitlines()]
        self.assertEqual(len(actual), len(cases))
        for case, want, got in zip(cases, expected, actual):
            self.assertEqual(got, want, f'group/skill={case[1:]} case={case[0]}')
        self.assertTrue(any(b for b, _ in expected) and any(p == 255 for _, p in expected))


if __name__ == '__main__':
    unittest.main()
