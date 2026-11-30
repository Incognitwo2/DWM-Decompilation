"""Execute the original bank $16 breeding, $06 learner and $04 hatch-fee bytes
against the native rules in src/breeding.rs."""
import os
import random
import subprocess
import sys
import unittest
from pathlib import Path
from sm83_leaf import LeafCpu

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tools'))
from sm83 import Gbc  # noqa: E402
ROSTER = 0xCAC1
RECORD = 0x95
FATHER = 0xD665  # $D665/$D6FA: the parents' records copied before $16:$4015
MOTHER = FATHER + RECORD
SPECIES_TABLE = 0x03 * 0x4000 + 0x4461 - 0x4000
SPECIES_SIZE = 43
CHILD_SLOT = 2


def slot(index, field):
    return ROSTER + index * RECORD + field


def species_record(rom, species):
    at = SPECIES_TABLE + species * SPECIES_SIZE
    return rom[at:at + SPECIES_SIZE]


def load_species(rom):
    """Stub for the far call `ld hl,$0301; rst $10`: the species row of
    $DA31 lands at $DA33 (family, level cap, ..., skills $DA39, resistances
    $DA42)."""
    def stub(cpu):
        row = species_record(rom, cpu.mem[0xDA31])
        cpu.mem[0xDA33:0xDA33 + SPECIES_SIZE] = row
    return stub


def jump_table(cpu):
    """ROM0 `rst $00`: jump through the inline word table after the call."""
    table = cpu.stack.pop()
    cpu.stack.append(cpu.word(table + 2 * cpu.reg[7]))


def bank16(rom):
    cpu = LeafCpu(rom, 0x16)
    cpu.stubs[0x0010] = load_species(rom)
    cpu.stubs[0x0000] = jump_table
    return cpu


def original_resolve(rom, a, b, a_plus, b_plus, a_level, b_level):
    """$16:$456E with both parents in roster slots 0 and 1."""
    cpu = bank16(rom)
    for index, (plus, level) in enumerate(((a_plus, a_level), (b_plus, b_level))):
        cpu.mem[slot(index, 0x62)] = plus
        cpu.mem[slot(index, 0x4B)] = level
    cpu.mem[0xDA6F], cpu.mem[0xDA70] = a, b
    cpu.mem[0xDA75], cpu.mem[0xDA76] = 0, 1
    cpu.mem[0xC86C] = 0
    cpu.run(0x456E, budget=400000)
    return cpu.mem[0xDA71], cpu.mem[0xDA77]


def original_stat(rom, a, b, foreign):
    """$16:$41B8 for HP (+$52); $4313's ancestor count is stubbed."""
    cpu = bank16(rom)
    cpu.mem[0xCAC0] = CHILD_SLOT
    cpu.set_word(FATHER + 0x52, a)
    cpu.set_word(MOTHER + 0x52, b)

    def count(c):
        c.reg[7] = foreign
    cpu.stubs[0x4313] = count
    cpu.set_pair(2, 0xCB13)
    cpu.run(0x41B8)
    return cpu.word(slot(CHILD_SLOT, 0x52))


def original_tendency(rom, a, b):
    cpu = bank16(rom)
    cpu.mem[0xCAC0] = CHILD_SLOT
    cpu.mem[FATHER + 0x64], cpu.mem[MOTHER + 0x64] = a, b
    cpu.set_pair(2, 0xCB25)
    cpu.run(0x41FF)
    return cpu.mem[slot(CHILD_SLOT, 0x64)]


def original_resist(rom, plus, child, father, mother, words):
    """$16:$4360; each $12D0 call supplies the next RNG word."""
    cpu = bank16(rom)
    cpu.mem[0xCAC0] = CHILD_SLOT
    cpu.mem[0xDA77] = plus
    base = slot(CHILD_SLOT, 0x68)
    cpu.mem[base:base + 27] = bytes(child)
    cpu.mem[FATHER + 0x68:FATHER + 0x68 + 27] = bytes(father)
    cpu.mem[MOTHER + 0x68:MOTHER + 0x68 + 27] = bytes(mother)
    feed = iter(words)

    def rng(c):
        w = next(feed)
        c.mem[0xC899], c.mem[0xC89A] = w & 255, w >> 8
    cpu.stubs[0x12D0] = rng
    cpu.run(0x4360, budget=200000)
    return list(cpu.mem[base:base + 27])


def original_candidates(rom, child, father, mother, father_learned, mother_learned):
    """$16:$4171-$41B0 after the child's species row is loaded."""
    cpu = bank16(rom)
    cpu.mem[0xCAC0] = CHILD_SLOT
    cpu.mem[0xDA31] = child
    load_species(rom)(cpu)
    cpu.mem[FATHER + 0x09], cpu.mem[MOTHER + 0x09] = father, mother
    cpu.mem[FATHER + 0x29:FATHER + 0x31] = bytes(father_learned)
    cpu.mem[MOTHER + 0x29:MOTHER + 0x31] = bytes(mother_learned)
    base = slot(CHILD_SLOT, 0x31)
    cpu.mem[base:base + 25] = b'\xff' * 25
    cpu.run(0x4171, budget=200000)
    return list(cpu.mem[base:base + 25])


def original_learn(rom, level_byte, stats, learned, candidates):
    """$06:$4F9A with $C0D8 holding the learned list ($51:$573B)."""
    cpu = LeafCpu(rom, 0x06)
    cpu.mem[0xCAC0] = CHILD_SLOT
    cpu.mem[slot(CHILD_SLOT, 0x4B)] = level_byte
    for field, value in zip((0x52, 0x56, 0x58, 0x5A, 0x5C, 0x5E), stats):
        cpu.set_word(slot(CHILD_SLOT, field), value)
    cpu.mem[slot(CHILD_SLOT, 0x29):slot(CHILD_SLOT, 0x31)] = bytes(learned)
    cpu.mem[slot(CHILD_SLOT, 0x31):slot(CHILD_SLOT, 0x4A)] = bytes(candidates)
    cpu.mem[0xC0D8:0xC0D8 + 40] = b'\xff' * 40
    cpu.mem[0xC0D8:0xC0D8 + 8] = bytes(learned)
    cpu.run(0x4F9A, budget=2000000)
    mode = cpu.mem[0xFFD9]
    prereq = cpu.mem[0xFFDA] if mode == 1 else 255
    return cpu.mem[0xFFD8], mode, prereq


def original_fee_paid(rom, plus, gold):
    """$04:$6FFB (event $60): pays (plus + 1) * 10 or takes the jump."""
    cpu = LeafCpu(rom, 0x04)
    hits = []
    cpu.mem[0xCA40] = CHILD_SLOT
    cpu.mem[slot(CHILD_SLOT, 0x62)] = plus
    cpu.mem[0xCA4B:0xCA4E] = gold.to_bytes(3, 'little')
    cpu.stubs[0x71EF] = lambda _: None
    cpu.stubs[0x7212] = lambda _: hits.append('short')
    cpu.stubs[0x2424] = lambda c: hits.append(('pay', c.pair(2)))
    cpu.stubs[0x55F5] = lambda _: None
    cpu.run(0x6FFB)
    return hits


class RomBreedingChecks(unittest.TestCase):
    def setUp(self):
        combat = Path(os.environ.get('DWM_COMBAT_PROBE', ROOT / 'target' / 'debug' / 'combat-probe'))
        self.probe = combat.with_name('breeding_probe')
        if not self.probe.exists():
            self.skipTest('Run make check to build the native breeding probe')
        self.rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()

    def run_probe(self, mode, rows):
        run = subprocess.run([str(self.probe), mode], input=''.join(' '.join(map(str, r)) + '\n' for r in rows),
                             capture_output=True, text=True, check=True)
        return run.stdout.splitlines()

    def test_resolver_and_plus_match_original_bytes(self):
        rng = random.Random(0x456E)
        recipes = 0x16 * 0x4000 + 0x4B30 - 0x4000
        special = []
        for i in range(825):
            p1, p2 = self.rom[recipes + i * 5], self.rom[recipes + i * 5 + 1]
            special.append((p1, p2))
        family = {}
        for s in range(221):
            family.setdefault(0xF0 + species_record(self.rom, s)[0], []).append(s)
        pick = lambda m: m if m < 0xF0 else rng.choice(family[m])
        cases = []
        # Every special recipe's parents, at a range of plus and levels.
        for p1, p2 in special:
            cases.append((pick(p1), pick(p2), rng.randrange(100), rng.randrange(100),
                          rng.randrange(1, 100), rng.randrange(1, 100)))
        for _ in range(1500):
            cases.append((rng.randrange(221), rng.randrange(221), rng.choice((0, 1, 4, 9, 50, 98, 99)),
                          rng.randrange(100), rng.randrange(1, 100), rng.randrange(1, 100)))
        for level_sum in (38, 39, 40, 59, 60, 75, 76, 99, 100, 198):
            cases.append((0, 1, 3, 0, level_sum // 2, level_sum - level_sum // 2))
        expected = [original_resolve(self.rom, *case) for case in cases]
        actual = [tuple(map(int, line.split())) for line in self.run_probe('--resolve', cases)]
        self.assertEqual(len(actual), len(cases))
        for case, want, got in zip(cases, expected, actual):
            self.assertEqual(got, want, f'species/plus/levels={case}')

    def test_word_stats_and_tendencies_match_original_bytes(self):
        rng = random.Random(0x41B8)
        stats = [(a, b, f) for a in (0, 1, 2, 3, 4, 999) for b in (0, 1, 3, 999) for f in range(7)]
        stats += [(rng.randrange(1000), rng.randrange(1000), rng.randrange(7)) for _ in range(800)]
        stats += [(rng.randrange(65536), rng.randrange(65536), rng.randrange(7)) for _ in range(200)]
        expected = [original_stat(self.rom, *case) for case in stats]
        self.assertEqual(list(map(int, self.run_probe('--stat', stats))), expected)
        tendencies = [(a, b) for a in range(0, 256, 5) for b in range(0, 256, 3)]
        expected = [original_tendency(self.rom, *case) for case in tendencies]
        self.assertEqual(list(map(int, self.run_probe('--tendency', tendencies))), expected)

    def test_resistance_inheritance_matches_original_bytes(self):
        rng = random.Random(0x4360)
        cases = []
        for _ in range(600):
            plus = rng.choice((0, 1, 2, 5, 10, 20, 30, 40, 99, rng.randrange(100)))
            ranks = lambda: [rng.randrange(4) for _ in range(27)]
            words = [rng.randrange(65536) for _ in range(60)]
            cases.append((plus, ranks(), ranks(), ranks(), words))
        expected = [original_resist(self.rom, *case) for case in cases]
        rows = [(p, *c, *f, *m, *w) for p, c, f, m, w in cases]
        actual = [list(map(int, line.split())) for line in self.run_probe('--resist', rows)]
        for case, want, got in zip(cases, expected, actual):
            self.assertEqual(got, want, f'plus={case[0]}')

    def test_skill_candidates_match_original_bytes(self):
        rng = random.Random(0x4496)
        cases = []
        for _ in range(600):
            learned = lambda: [rng.choice((255, 255, rng.randrange(256))) for _ in range(8)]
            cases.append((rng.randrange(221), rng.randrange(221), rng.randrange(221), learned(), learned()))
        expected = [original_candidates(self.rom, *case) for case in cases]
        rows = [(c, f, m, *fl, *ml) for c, f, m, fl, ml in cases]
        actual = [list(map(int, line.split())) for line in self.run_probe('--candidates', rows)]
        self.assertEqual(actual, expected)

    def test_skill_learner_matches_original_bytes(self):
        """Native `level >= requirement` equals the ROM's `level + 1` test
        when the ROM sees the level byte one lower (see next_skill)."""
        rng = random.Random(0x4F9A)
        cases = []
        for _ in range(1500):
            level = rng.randrange(1, 100)
            stats = [rng.choice((0, 5, 20, 60, 120, 250, 500, 999)) for _ in range(6)]
            learned = [rng.choice((255, rng.randrange(218))) for _ in range(8)]
            candidates = [rng.choice((255, 255, rng.randrange(218))) for _ in range(25)]
            cases.append((level, stats, learned, candidates))
        expected = [original_learn(self.rom, lv - 1, st, le, ca) for lv, st, le, ca in cases]
        rows = [(lv, *st, *le, *ca) for lv, st, le, ca in cases]
        actual = [tuple(map(int, line.split())) for line in self.run_probe('--learn', rows)]
        for case, want, got in zip(cases, expected, actual):
            self.assertEqual(got, want, f'level/stats/learned/candidates={case}')

    def test_hatch_fee_matches_original_bytes(self):
        cases = [(plus, gold) for plus in range(100) for gold in (0, plus * 10 + 9, plus * 10 + 10, 999999)]
        expected = []
        for plus, gold in cases:
            hits = original_fee_paid(self.rom, plus, gold)
            if hits == ['short']:
                expected.append(0)
            else:
                self.assertEqual(hits, [('pay', (plus + 1) * 10)], (plus, gold))
                expected.append(1)
        self.assertEqual(list(map(int, self.run_probe('--fee', cases))), expected)

    def test_hatching_keeps_the_inherited_tendencies(self):
        # `$16:$474A` on random farm records with the whole cartridge mapped:
        # it clears WLD (+$60/+$61) and the egg flag (+$63) beside the four
        # tendency bytes (+$64..+$67, written by `$41FF`) and leaves those.
        for trial in range(40):
            rng = random.Random(trial)
            cpu = Gbc(self.rom)
            cpu.select_rom(0x16)
            for at in range(0xC000, 0xDF00):
                cpu.write(at, rng.randrange(256))
            index = rng.randrange(20)
            cpu.write(0xCAC0, index)
            tendencies = [cpu.read(slot(index, 0x64 + i)) for i in range(4)]
            cpu.write(slot(index, 0x63), 1)
            cpu.sp = 0xDFF0
            cpu.push(0xFFF0)
            cpu.pc = 0x474A
            for _ in range(1_000_000):
                if cpu.pc == 0xFFF0:
                    break
                cpu.step()
            else:
                self.fail('the hatch did not return')
            self.assertEqual([cpu.read(slot(index, f)) for f in (0x60, 0x61, 0x63)], [0, 0, 0])
            self.assertEqual([cpu.read(slot(index, 0x64 + i)) for i in range(4)], tendencies)


if __name__ == '__main__':
    unittest.main()
