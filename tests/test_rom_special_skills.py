"""Execute special-skill arithmetic leaves from bank $52 against the native rules."""
import os
import random
import subprocess
import unittest
from pathlib import Path
from sm83_leaf import LeafCpu

ROOT = Path(__file__).resolve().parents[1]


class Stop(Exception):
    """Raised by a stub to end a leaf at a call into the next stage."""


def stop(_cpu):
    raise Stop


def original_resist(rom, damage, rank, db05):
    """$52:$6756: resistance scaling of $DB56 by rank and $DB05 bits 6/7."""
    cpu = LeafCpu(rom, 0x52)
    cpu.mem[0xC100] = db05
    cpu.set_pair(2, 0xC100)
    cpu.reg[7] = rank
    cpu.set_word(0xDB56, damage)
    cpu.run(0x6756)
    return cpu.word(0xDB56)


def original_kamikaze(rom, rank, byte, db05):
    cpu = LeafCpu(rom, 0x52)
    cpu.mem[0xC100] = db05
    cpu.set_pair(2, 0xC100)
    cpu.reg[7] = rank

    def rng(c):
        c.mem[0xC899] = byte
    cpu.stubs[0x5559] = rng
    cpu.run(0x6733)
    return int(cpu.carry)


def original_ramming(rom, hp, rank, db05):
    """$52:$6214 with the HP accessor and resistance lookup stubbed."""
    cpu = LeafCpu(rom, 0x52)
    cpu.mem[0xC100] = db05

    def target_hp(c):
        c.set_pair(2, hp)

    def lookup(c):
        c.reg[7] = rank
        c.set_pair(2, 0xC100)
    cpu.stubs[0x2FE8] = target_hp
    cpu.stubs[0x6706] = lambda _: None
    cpu.stubs[0x67CA] = lookup
    cpu.run(0x6214)
    return cpu.word(0xDB56)


def original_hl(rom, entry, value):
    cpu = LeafCpu(rom, 0x52)
    cpu.set_pair(2, value)
    cpu.run(entry)
    return cpu.pair(2)


def original_mega(rom, mp, level, word):
    """$52:$653E with the MP accessor and random source stubbed."""
    cpu = LeafCpu(rom, 0x52)
    cpu.mem[0xDB88] = 0
    cpu.mem[0xDB9B] = level

    def actor_mp(c):
        c.set_pair(2, mp)

    def rng(c):
        c.mem[0xC899] = word & 255
        c.mem[0xC89A] = word >> 8
    cpu.stubs[0x2FEF] = actor_mp
    cpu.stubs[0x5559] = rng
    cpu.stubs[0x6706] = stop
    try:
        cpu.run(0x653E)
    except Stop:
        pass
    return cpu.word(0xDB56)


DEBUFF_CHECKS = {0x74: 0x5C51, 0x82: 0x5C51, 0x1A: 0x5D25, 0x75: 0x5D25, 0x76: 0x5D25,
                 0x91: 0x6692, 0x92: 0x669E, 0x70: 0x65E3, 0x7A: 0x5DCC}


# Each ailment skill's landing check (carry = lands), from its handler.
AILMENT_CHECKS = {
    0x15: 0x5C8F, 0x16: 0x5C8F, 0x6A: 0x5C8F,  # Sleep, SleepAll, SleepAir ($4235)
    0x17: 0x5CBC,  # StopSpell ($427C)
    0x18: 0x5CDA, 0x72: 0x5CDA, 0x73: 0x5CDA,  # Surround, SandStorm, Radiant
    0x19: 0x5D05, 0x6E: 0x5D05,  # PanicAll, PaniDance ($42D8)
    0x6B: 0x65B5,  # PalsyAir ($4954)
    0x6C: 0x65C9, 0x6D: 0x65C9,  # PoisonGas, PoisonAir ($497B)
    0x6F: 0x65D5,  # Curse ($49D2)
    0x78: 0x65E3, 0x79: 0x65E3, 0x7D: 0x65E3,  # LureDance, LushLicks, WarCry
    0x7B: 0x65FF, 0x7C: 0x65FF,  # LegSweep, BigTrip ($4B34)
    0x12: 0x5C51, 0x13: 0x5C51, 0x71: 0x5C51,  # Beat, Defeat, K.O.Dance ($41F7)
    0x67: 0x65C9, 0x68: 0x5C8F, 0x69: 0x65B5,  # PoisonHit, NapAttack, Paralyze ($7B31-$7BB7)
}


def packed_resistances(rom, ranks, slot):
    """Pack 27 ranks with the original $51:$4404 into $DD28 + 7 * slot."""
    cpu = LeafCpu(rom, 0x51)
    for i, rank in enumerate(ranks):
        cpu.mem[0xC200 + i] = rank
    cpu.set_pair(2, 0xC200)
    cpu.set_pair(1, 0xDD28 + 7 * slot)
    cpu.run(0x4404)
    return [cpu.mem[0xDD28 + 7 * slot + i] for i in range(7)]


def original_debuff(rom, action, packed, slot, byte, db05, focus, routine=None):
    cpu = LeafCpu(rom, 0x52)
    for i, value in enumerate(packed):
        cpu.mem[0xDD28 + 7 * slot + i] = value
    cpu.mem[0xDB89] = slot
    cpu.mem[0xDB8A] = action
    cpu.mem[0xDB05 + 8 * slot] = db05

    def rng(c):
        c.mem[0xC899] = byte

    def not_iron(c):
        c.reg[7] = 0
        c.zero = False

    # $6ADC runs for real: rank 3 never counts as focused, otherwise
    # `$DB42[actor]` bit 2 does.
    actor = 4 if slot < 4 else 0
    cpu.mem[0xDB88] = actor
    cpu.mem[0xDB42 + actor] = 4 if focus else 0
    cpu.stubs[0x5559] = rng
    cpu.stubs[0x6B21] = not_iron
    cpu.mem[0xDB8B + slot] = 0
    cpu.stubs[0x0010] = lambda _: None  # $66D6's record fetch
    cpu.run(routine or DEBUFF_CHECKS[action])
    return int(cpu.carry)


def original_ultra_down(rom, base, defense):
    """$53:$65C8 after the $5707 fetch of $DD72; returns the DEF cut."""
    cpu = LeafCpu(rom, 0x53)
    cpu.mem[0xDB89] = 4
    cpu.set_word(0xDD72, base)
    cpu.set_word(0xDBF3 + 8, defense)
    cpu.stubs[0x4FF3] = stop
    try:
        cpu.run(0x65C8)
    except Stop:
        pass
    return cpu.word(0xDB56)


def original_dodge(rom, dodger, byte, rand, counter, alive):
    """$53:$5091: the redirected slot, or -1 for the failed dodge ($7F)."""
    cpu = LeafCpu(rom, 0x53)
    cpu.mem[0xDB89] = dodger
    cpu.mem[0xDB42 + dodger] = 0x20 if counter else 0
    hits = []

    def rng(c):
        c.mem[0xC899], c.mem[0xC89A] = byte, rand

    def dead(c):
        slot = c.reg[7]
        c.carry = not (slot < 8 and alive >> slot & 1)

    def no_carry(c):
        c.carry = False

    def done(result):
        def stub(c):
            hits.append(c.reg[3] if result else -1)
            raise Stop
        return stub
    cpu.stubs[0x2F76] = no_carry
    cpu.stubs[0x4E33] = rng
    cpu.stubs[0x2FA5] = dead
    cpu.stubs[0x5146] = done(True)
    cpu.stubs[0x5123] = done(False)
    try:
        cpu.run(0x5091)
    except Stop:
        pass
    except ValueError:
        return -1  # the original loops forever when nothing is alive
    return hits[0]


def original_sacrifice(rom, rank, byte, rand, hp):
    """$53:$67B4: -1 for no effect, else the HP removed (all of it on $E9)."""
    cpu = LeafCpu(rom, 0x53)
    cpu.mem[0xDB89] = 5
    cpu.mem[0xDD2B + 7 * 5] = 0xFC | rank
    seen = {}

    def rng(c):
        c.mem[0xC899], c.mem[0xC89A] = byte, rand

    def target_hp(c):
        c.set_pair(2, hp)

    def message(c):
        seen['message'] = c.mem[0xC823]
        raise Stop

    def no_effect(_c):
        seen['message'] = None
        raise Stop
    for address in (0x44A0, 0x4FFD):
        cpu.stubs[address] = lambda _: None
    cpu.stubs[0x4E33] = rng
    cpu.stubs[0x2FE8] = target_hp
    cpu.stubs[0x6C48] = lambda c: setattr(c, 'carry', False)
    cpu.stubs[0x0010] = message
    cpu.stubs[0x6858] = no_effect
    try:
        cpu.run(0x67B4)
    except Stop:
        pass
    if seen['message'] is None:
        return -1
    return hp if seen['message'] == 0xE9 else cpu.word(0xDB56)


def original_chance(rom, flags9, special, actor, rolls):
    """$53:$4D7E: the action Chance settles on, rerolling from `rolls`."""
    cpu = LeafCpu(rom, 0x53)
    cpu.mem[0xDB73] = special
    cpu.mem[0xDB88] = actor
    queue = list(rolls)

    def rng(c):
        if not queue:
            raise Stop
        c.mem[0xC899] = queue.pop(0)

    def far(c):
        if c.pair(2) == 0x5400:
            c.mem[0xDB4C] = flags9[c.mem[0xDB8A]]
        else:
            raise Stop
    cpu.stubs[0x4E33] = rng
    cpu.stubs[0x0010] = far
    try:
        cpu.run(0x4D7E)
    except Stop:
        pass
    return cpu.mem[0xDB8A] if cpu.mem[0xDCEC + 2 * actor] == cpu.mem[0xDB8A] and cpu.mem[0xDB8A] else -1


SPELL_WRAPPERS = {0x00: 0x5BFF, 0x03: 0x5C0D, 0x06: 0x5C1B, 0x09: 0x5C27, 0x0C: 0x5C43, 0x0F: 0x5C35,
                  0x5B: 0x6506, 0x5C: 0x6514, 0x60: 0x6522, 0x65: 0x6530}


def original_spell(rom, skill, action, packed, slot, enemy, byte, db05):
    """A $52 damage wrapper: power roll ($66D6/$679C) then its resistance ladder."""
    cpu = LeafCpu(rom, 0x52)
    for i, value in enumerate(packed):
        cpu.mem[0xDD28 + 7 * slot + i] = value
    cpu.mem[0xDB88] = 4 if enemy else 0
    cpu.mem[0xDB89] = slot
    cpu.mem[0xDB8A] = action
    cpu.mem[0xDB05 + 8 * slot] = db05
    cpu.mem[0xC899] = byte
    power = skill['enemy_power' if enemy else 'party_power']

    def fetch(c):
        offset = c.mem[0xDB4E]
        assert offset == (0x0F if enemy else 0x0B), offset
        c.mem[0xDB4C], c.mem[0xDB4D] = power['min'] & 255, power['min'] >> 8
        c.mem[0xDB4E] = power['range']
    cpu.stubs[0x0010] = fetch
    cpu.run(SPELL_WRAPPERS[action])
    return cpu.word(0xDB56)


def original_sleep_turn(rom, db02, byte):
    """$53:$4AEB: -1 when the sleeper wakes, else its new `$DB02` counter."""
    cpu = LeafCpu(rom, 0x53)
    cpu.mem[0xDB88] = 1
    cpu.mem[0xDB02 + 8] = db02
    cpu.mem[0xC899] = byte
    cpu.set_pair(2, 0xDB02 + 8)
    woke = []

    def far(_c):
        woke.append(True)
        raise Stop
    cpu.stubs[0x0010] = far
    try:
        cpu.run(0x4AEB)
    except Stop:
        pass
    if woke:
        assert cpu.mem[0xDB02 + 8] & 0x8C == 0
        return -1
    assert cpu.reg[7] == 0x0F
    return cpu.mem[0xDB02 + 8] >> 2 & 3


def original_snap(rom, flags9, slot, byte, db02):
    """$53:$5F29: 1 when the hit wakes/unconfuses, 0 when it skips to `$5FF0`."""
    cpu = LeafCpu(rom, 0x53)
    cpu.mem[0xDB89] = slot
    cpu.mem[0xDB02 + 8 * slot] = db02
    cpu.mem[0xDCFF] = flags9
    cpu.mem[0xD9EE] = 0

    def rng(c):
        c.mem[0xC899] = byte
    skipped = []

    def skip(_c):
        skipped.append(True)
        raise Stop
    cpu.stubs[0x4E33] = rng
    cpu.stubs[0x5FF0] = skip
    cpu.stubs[0x0010] = stop
    cpu.stubs[0x43C5] = lambda _: None
    try:
        cpu.run(0x5F29)
    except Stop:
        pass
    return int(not skipped)


def original_poison(rom, max_hp, db02, word, slot=1):
    """$50:$6B5E: the poison damage stored in `$DB56`."""
    cpu = LeafCpu(rom, 0x50)
    cpu.mem[0xDB88] = slot
    cpu.mem[0xDB02 + 8 * slot] = db02
    cpu.mem[0xDBB3 + 2 * slot], cpu.mem[0xDBB4 + 2 * slot] = max_hp & 255, max_hp >> 8
    cpu.mem[0xC899], cpu.mem[0xC89A] = word & 255, word >> 8
    for address in (0x7E1E, 0x6AA0, 0x0A7C):
        cpu.stubs[address] = lambda _: None
    cpu.run(0x6B5E, budget=20000)
    return cpu.word(0xDB56)


def original_curse(rom, byte2, hp, max_hp, mp, max_mp, lead_hp, slot=5):
    """$53:$4C50: (message, HP, MP) after a curse fires."""
    cpu = LeafCpu(rom, 0x53)
    cpu.mem[0xDBA3], cpu.mem[0xDBA4] = lead_hp & 255, lead_hp >> 8
    cpu.mem[0xDB88] = slot
    cpu.mem[0xC89A] = byte2
    cpu.mem[0xC823] = 0
    for base, value in ((0xDBA3, hp), (0xDBB3, max_hp), (0xDBC3, mp), (0xDBD3, max_mp)):
        cpu.mem[base + 2 * slot], cpu.mem[base + 2 * slot + 1] = value & 255, value >> 8
    for address in (0x44A0, 0x4FFD, 0x0010):
        cpu.stubs[address] = lambda _: None
    cpu.run(0x4C50, budget=20000)
    message = cpu.mem[0xC823]
    if message == 0x19:
        assert cpu.mem[0xDB02 + 8 * slot] & 0x10
    return f"{message} {cpu.word(0xDBA3 + 2 * slot)} {cpu.word(0xDBC3 + 2 * slot)}"


def original_confused(rom, slot, db73, rolls):
    """$53:$4BEB: the action written to `$DB8A` for a confused monster."""
    cpu = LeafCpu(rom, 0x53)
    cpu.mem[0xDB88] = slot
    cpu.mem[0xDB73] = db73
    queue = list(rolls)

    def rng(c):
        c.mem[0xC899], c.mem[0xC89A] = queue.pop(0)
    cpu.stubs[0x4E33] = rng
    cpu.stubs[0x0010] = lambda _: None
    cpu.run(0x4BEB, budget=20000)
    assert cpu.mem[0xD9ED] == 0x10
    return cpu.mem[0xDB8A]


def original_confused_strike(rom, action, byte):
    """HitAlly $52:$4E8A / HitEnemy $4EA4: 1 when the strike ($519A) runs."""
    cpu = LeafCpu(rom, 0x52)
    struck = []

    def rng(c):
        c.mem[0xC899] = byte
    cpu.stubs[0x5559] = rng
    cpu.stubs[0x519A] = lambda _: struck.append(1)
    for address in (0x54EA, 0x545D):
        cpu.stubs[address] = lambda _: None
    cpu.run({0x99: 0x4E8A, 0x9A: 0x4EA4}[action])
    return len(struck)


def original_message_variant(rom, routine, message, action, target):
    """$53:$5BC6 / $5C07: the message $C823 becomes for target `$DB89`."""
    cpu = LeafCpu(rom, 0x53)
    cpu.mem[0xC823] = message
    cpu.mem[0xDB8A] = action
    cpu.mem[0xDB89] = target
    cpu.mem[0xC863] = 0
    cpu.run(routine)
    return cpu.mem[0xC823]


class RomSpecialSkillChecks(unittest.TestCase):
    def setUp(self):
        self.probe = Path(os.environ.get('DWM_COMBAT_PROBE', ROOT / 'target' / 'debug' / 'combat-probe'))
        if not self.probe.exists():
            self.skipTest('Run make check to build the native arithmetic probe')
        self.rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()

    def run_probe(self, mode, rows, lines=False):
        run = subprocess.run([str(self.probe), mode], input=''.join(' '.join(map(str, r)) + '\n' for r in rows),
                             capture_output=True, text=True, check=True)
        return run.stdout.splitlines() if lines else list(map(int, run.stdout.split()))

    def damages(self, seed):
        return [0, 1, 2, 9, 10, 999, 0x7FFF, 0xFFFF] + random.Random(seed).sample(range(65536), 150)

    def test_resistance_scaling_matches_original_bytes(self):
        cases = [(d, rank, db05) for d in self.damages(0x6756) for rank in range(4)
                 for db05 in (0x00, 0x40, 0x80, 0xC0, 0x3F)]
        self.assertEqual(self.run_probe('--resist', cases), [original_resist(self.rom, *c) for c in cases])

    def test_kamikaze_gate_matches_original_bytes(self):
        cases = [(rank, byte, db05) for rank in range(4) for byte in range(256) for db05 in (0, 0x40, 0x80, 0xC0)]
        self.assertEqual(self.run_probe('--kamikaze', cases), [original_kamikaze(self.rom, *c) for c in cases])

    def test_ramming_damage_matches_original_bytes(self):
        hps = [0, 1, 2, 5, 100, 999, 8191, 8192] + random.Random(0x6214).sample(range(1000), 60)
        cases = [(hp, rank, db05) for hp in hps for rank in range(4) for db05 in (0, 0x40, 0x80)]
        self.assertEqual(self.run_probe('--ramming', cases), [original_ramming(self.rom, *c) for c in cases])

    def test_rain_slash_and_family_multipliers_match_original_bytes(self):
        damages = [d for d in self.damages(0x69B7) if d < 8192]
        for index, entry in ((1, 0x69B7), (2, 0x69D2), (3, 0x69E1)):
            got = self.run_probe('--rain', [(d, index) for d in damages])
            self.assertEqual(got, [original_hl(self.rom, entry, d) for d in damages], index)
        self.assertEqual(self.run_probe('--family', [(d,) for d in self.damages(0x6979)]),
                         [original_hl(self.rom, 0x6979, d) for d in self.damages(0x6979)])

    def test_mega_magic_matches_original_bytes(self):
        rng = random.Random(0x653E)
        cases = [(mp, level, rng.randrange(65536))
                 for mp in (0, 1, 4, 7, 100, 999) for level in (1, 20, 99) for _ in range(12)]
        expected = [original_mega(self.rom, *c) for c in cases]
        self.assertEqual(self.run_probe('--mega', cases), expected)

    def test_debuff_landing_checks_match_original_bytes(self):
        """Ranks come from the packed $DD28 table at each skill's status slot."""
        from_data = __import__('json').loads((ROOT / 'data' / 'skills.json').read_text())['skills']
        rng = random.Random(0x5C51)
        cases, expected = [], []
        for action in DEBUFF_CHECKS:
            status = from_data[action]['status_id']
            for _ in range(600):
                ranks = [rng.randrange(4) for _ in range(27)]
                slot, byte, db05 = rng.randrange(7), rng.randrange(256), rng.choice((0, 0x40, 0x80, 0xC0))
                focus = rng.randrange(4) == 0
                packed = packed_resistances(self.rom, ranks, slot)
                expected.append(original_debuff(self.rom, action, packed, slot, byte, db05, focus))
                cases.append((action, ranks[status - 1], byte, db05, int(focus)))
        self.assertEqual(self.run_probe('--debuff', cases), expected)

    def test_every_ailment_check_matches_original_bytes(self):
        """Each ailment handler's landing check, at the skill's status slot."""
        skills = __import__('json').loads((ROOT / 'data' / 'skills.json').read_text())['skills']
        rng = random.Random(0x6749)
        cases, expected = [], []
        for action, routine in AILMENT_CHECKS.items():
            status = skills[action]['status_id']
            for _ in range(400):
                ranks = [rng.randrange(4) for _ in range(27)]
                slot, byte, db05 = rng.randrange(7), rng.randrange(256), rng.choice((0, 0x40, 0x80, 0xC0))
                focus = rng.randrange(4) == 0
                packed = packed_resistances(self.rom, ranks, slot)
                expected.append(original_debuff(self.rom, action, packed, slot, byte, db05, focus, routine))
                cases.append((action, ranks[status - 1], byte, db05, int(focus)))
        got = self.run_probe('--ailment-check', cases)
        bad = sorted({(hex(c[0]), c[1], c[4]) for c, g, e in zip(cases, got, expected) if g != e})
        self.assertEqual(bad, [], 'mismatching actions')

    def test_confused_action_matches_original_bytes(self):
        rng = random.Random(0x4BEB)
        cases, expected = [], []
        for _ in range(3000):
            slot, db73 = rng.choice((0, 1, 2, 4, 5, 6)), rng.choice((0, 1, 2))
            rolls = [(rng.randrange(256), rng.randrange(256)) for _ in range(12)]
            if rng.randrange(4) == 0:  # force the RUN reroll path
                rolls[0] = (0, 7 | rng.randrange(32) << 3)
            expected.append(original_confused(self.rom, slot, db73, rolls))
            cases.append((int(slot >= 4), int(db73 != 0), *[b for r in rolls for b in r]))
        self.assertEqual(self.run_probe('--confused', cases), expected)

    def test_confused_strikes_match_original_bytes(self):
        cases = [(a, b) for a in (0x99, 0x9A) for b in range(256)]
        self.assertEqual(self.run_probe('--confused-strike', cases),
                         [original_confused_strike(self.rom, *c) for c in cases])

    def test_message_variants_match_original_bytes(self):
        """Result ($5BC6) and failure ($5C07) variants by action and side."""
        party = [(m,) for m in range(256)]
        self.assertEqual(
            self.run_probe('--party-result', party),
            [original_message_variant(self.rom, 0x5BC6, m, 0, 0) for (m,) in party])
        failures = [(m, a, p) for m in (0xB6, 0xB8, 0xC3, 0xC9, 0xCA, 0x82, 0xCC)
                    for a in range(0x60, 0x80) for p in (0, 1)]
        self.assertEqual(
            self.run_probe('--failure-message', failures),
            [original_message_variant(self.rom, 0x5C07, m, a, 0 if p else 4)
             for m, a, p in failures])

    def test_ultra_down_cut_matches_original_bytes(self):
        values = [0, 1, 2, 3, 4, 50, 255, 999]
        cases = [(b, d) for b in values for d in values if d > 1]
        self.assertEqual(self.run_probe('--ultra-down', cases), [original_ultra_down(self.rom, *c) for c in cases])

    def test_dodge_redirect_matches_original_bytes(self):
        rng = random.Random(0x5091)
        cases = []
        for dodger in (0, 1, 2, 4, 5, 6):
            for _ in range(500):
                alive = rng.randrange(256) & 0x77 | 1 << dodger
                cases.append((dodger, rng.randrange(256), rng.randrange(256), int(rng.randrange(5) == 0), alive))
        expected = [original_dodge(self.rom, *c) for c in cases]
        self.assertEqual(self.run_probe('--dodge', cases), expected)

    def test_sacrifice_outcome_matches_original_bytes(self):
        rng = random.Random(0x67B4)
        hps = [1, 2, 99, 100, 101, 199, 200, 999]
        cases = [(rank, rng.randrange(256), rng.randrange(256), hp) for rank in range(4) for hp in hps
                 for _ in range(40)]
        self.assertEqual(self.run_probe('--sacrifice', cases), [original_sacrifice(self.rom, *c) for c in cases])

    def test_chance_pick_matches_original_bytes(self):
        flags9 = [s['flags'][2] for s in __import__('json').loads((ROOT / 'data' / 'skills.json').read_text())['skills']]
        rng = random.Random(0x4D7E)
        cases, expected = [], []
        for _ in range(1500):
            special, actor = rng.randrange(2), rng.choice((0, 1, 2, 4, 5, 6))
            rolls = [rng.randrange(256) for _ in range(12)]
            expected.append(original_chance(self.rom, flags9, special, actor, rolls))
            cases.append((special, int(actor >= 4), *rolls))
        self.assertEqual(self.run_probe('--chance', cases), expected)

    def test_spell_and_breath_damage_match_original_bytes(self):
        skills = __import__('json').loads((ROOT / 'data' / 'skills.json').read_text())['skills']
        bank = 0x52 * 0x4000
        word = lambda a: self.rom[bank + a - 0x4000] | self.rom[bank + a - 0x3FFF] << 8
        rng = random.Random(0x5BFF)
        cases, expected = [], []
        for first, wrapper in SPELL_WRAPPERS.items():
            handler = word(0x4011 + 2 * first)
            family = [i for i in range(0xB0) if word(0x4011 + 2 * i) == handler and skills[i]['party_power']['min']]
            for action in family:
                status = skills[action]['status_id']
                for _ in range(120):
                    ranks = [rng.randrange(4) for _ in range(27)]
                    slot, enemy = rng.randrange(7), rng.randrange(2)
                    byte, db05 = rng.randrange(256), rng.choice((0, 0x40, 0x80, 0xC0))
                    packed = packed_resistances(self.rom, ranks, slot)
                    expected.append(original_spell(self.rom, skills[action], first, packed, slot, enemy, byte, db05))
                    cases.append((action, enemy, byte, ranks[status - 1], db05))
        self.assertEqual(self.run_probe('--spell', cases), expected)

    def test_sleep_turn_matches_original_bytes(self):
        cases = [(counter, byte) for counter in range(4) for byte in range(256)]
        expected = [original_sleep_turn(self.rom, 0x80 | c << 2 | 0x11, b) for c, b in cases]
        self.assertEqual(self.run_probe('--sleep', cases), expected)

    def test_wake_on_hit_matches_original_bytes(self):
        cases = [(f, slot, b, db02) for f in (0, 8, 0xF7, 0xFF) for slot in (0, 2, 4, 6)
                 for b in range(0, 256, 3) for db02 in (0x80, 0x10, 0x90)]
        expected = [original_snap(self.rom, *c) for c in cases]
        self.assertEqual(self.run_probe('--snap', [(f, int(slot >= 4), b) for f, slot, b, _ in cases]), expected)

    def test_poison_damage_matches_original_bytes(self):
        rng = random.Random(0x6B5E)
        hps = [0, 1, 5, 15, 16, 17, 100, 159, 160, 161, 179, 180, 181, 500, 999, 0xFFFF]
        hps += [rng.randrange(1000) for _ in range(150)]
        cases, expected = [], []
        for hp in hps:
            for db02 in (1, 2, 3):
                word = rng.randrange(0x10000)
                cases.append((hp, int(db02 == 2), word))
                expected.append(original_poison(self.rom, hp, db02, word))
        self.assertEqual(self.run_probe('--poison', cases), expected)

    def test_curse_turn_matches_original_bytes(self):
        rng = random.Random(0x4C50)
        cases, expected = [], []
        for _ in range(800):
            max_hp, max_mp = rng.choice((0, 1, 5, 6, 7, 999, rng.randrange(1000))), rng.choice((0, 5, 6, 300, rng.randrange(1000)))
            hp, mp = rng.randrange(max_hp + 1), rng.randrange(max_mp + 1)
            byte2, lead_hp = rng.randrange(256), rng.choice((0, 1, 0x100, rng.randrange(1000)))
            cases.append((byte2, hp, max_hp, mp, max_mp, lead_hp))
            expected.append(original_curse(self.rom, byte2, hp, max_hp, mp, max_mp, lead_hp))
        self.assertEqual(self.run_probe('--curse', cases, lines=True), expected)

    def test_special_handlers_are_wired_as_documented(self):
        bank = 0x52 * 0x4000
        word = lambda a: self.rom[bank + a - 0x4000] | self.rom[bank + a - 0x3FFF] << 8
        handlers = {0xA2: 0x4EF9, 0xA4: 0x4EF9, 0xA5: 0x4BA1, 0xA7: 0x4F54, 0xA8: 0x4F7F,
                    0xAC: 0x4FCC, 0xAD: 0x44F8, 0xAE: 0x4FFC, 0xAF: 0x501F}
        for action, address in handlers.items():
            self.assertEqual(word(0x4011 + 2 * action), address, hex(action))
        # Smashlime/Sheldodge/Branching compare $6AC0's family with 0/5/4.
        self.assertEqual(word(0x4011 + 2 * 0xD6), 0x4E15)


if __name__ == '__main__':
    unittest.main()
