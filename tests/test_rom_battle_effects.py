"""Check the battle spell effect recordings against the cartridge's routines.

`tools/effect_recorder.py` starts each skill's effect through `$5F` entry 6
on a loaded battle and records what the frame routine draws. Skills that
share a command and an effect id still differ, so it records each skill.
"""
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ROM = ROOT / 'Dragon_Warrior_Monsters.gbc'


@unittest.skipUnless(ROM.exists(), 'needs the cartridge')
class BattleEffectChecks(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        sys.path.insert(0, str(ROOT / 'tools'))
        import effect_recorder
        cls.fx = effect_recorder
        cls.rom = ROM.read_bytes()
        cls.recorder = effect_recorder.Recorder(cls.rom)

    def test_every_skill_with_a_command_and_an_effect_is_recorded(self):
        fx = self.fx
        keys = fx.keys(self.rom)
        self.assertEqual(len(keys), 143)
        # Firebal and FireAir share command 3 and effect 3, yet draw apart.
        self.assertIn((fx.PARTY_ON_ENEMY, 0x0C), keys)
        self.assertIn((fx.PARTY_ON_ENEMY, 0x60), keys)
        self.assertNotEqual(self.recorder.record(0x0C, 1, 0, 4), self.recorder.record(0x60, 1, 0, 4))
        # A recording does not depend on earlier ones.
        self.assertEqual(self.recorder.record(0x0C, 2, 0, 5), self.recorder.record(0x0C, 2, 0, 5))

    def test_skills_without_a_key_start_no_effect(self):
        fx = self.fx
        # Blaze from an opponent onto the party, and a party Heal: `$5630`
        # gives `$FF`, so `$55BB` never asks for the load (`DA80` stays 0).
        for skill, caster, target in ((0x00, 4, 0), (0x2B, 0, 0)):
            with self.subTest(skill=hex(skill)):
                with self.assertRaises(ValueError):
                    self.recorder.record(skill, 1, caster, target)

    def test_blaze_lasts_forty_frames_and_moves_with_its_target(self):
        fx = self.fx
        palette, tiles, frames = self.recorder.record(0x00, 1, 0, 4)
        self.assertEqual(len(frames), 40)
        self.assertEqual(frames[0][1], [])
        # Its OBJ palette is `$17:$6B0D` entry 0.
        at = 0x17 * 0x4000 + 0x6B0D - 0x4000
        self.assertEqual(palette, self.rom[at:at + 8])
        left = self.recorder.record(0x00, 3, 0, 4)[2]
        right = self.recorder.record(0x00, 3, 0, 6)[2]
        xs = lambda fr: [e[1] for _, entries in fr for e in entries]  # noqa: E731
        self.assertLess(max(xs(left)), min(xs(right)))


    def test_a_group_spell_restarts_its_effect_at_each_opponent(self):
        # A full round: party slot 0 casts Bang (`$06`, all opponents) at
        # three opponents. `$5F:$52F0` passes for every opponent standing
        # (`$DD1B` = 0), and `$5696` sets the effect up again each time.
        from battle_rng_trace import setup, play_round
        for fallen in ((), (0,), (1,), (2,)):
            b = setup([1], [1, 1, 1])
            g, m = b.g, b.g.mem
            for base in (0xDBA3, 0xDBB3):  # HP, max HP
                m[base], m[base + 1] = 0xE7, 0x03
                for k in range(3):
                    hp = 0 if k in fallen else 999
                    m[base + 8 + 2 * k], m[base + 9 + 2 * k] = hp & 255, hp >> 8
            for k in fallen:
                m[0xDD1B + 4 + k] = 1
            m[0xDBC3], m[0xDBC4] = 200, 0  # MP
            starts = []

            def start(g):
                if g.rom_bank == 0x5F and m[0xDB88] == 0:
                    starts.append(m[0xDB89])
            g.hooks[0x5696] = start
            standing = [4 + k for k in range(3) if k not in fallen]
            play_round(b, {0: (0x06, standing[0])})
            self.assertEqual(starts, standing, fallen)

    def test_sleepall_draws_at_each_newly_sleeping_opponent(self):
        from battle_rng_trace import play_round, setup

        sleepall = 0x16
        sprites_by_slot = {
            slot: {entry for _, entries in self.recorder.record(sleepall, 3, 0, slot)[2]
                   for entry in entries}
            for slot in (4, 5, 6)
        }
        cases = (
            (('susceptible', 'susceptible', 'susceptible'), [4, 5, 6]),
            (('susceptible', 'immune', 'susceptible'), [4, 6]),
            (('susceptible', 'susceptible', 'immune'), [4, 5]),
            (('susceptible', 'fallen', 'asleep'), [4]),
            (('immune', 'immune', 'immune'), []),
        )
        for conditions, expected in cases:
            with self.subTest(conditions=conditions):
                b = setup([1], [1, 1, 1])
                g, m = b.g, b.g.mem
                m[0xC81D] = 1  # CGB palette path
                for slot in (0, 4, 5, 6):
                    for base, value in ((0xDBA3, 999), (0xDBB3, 999), (0xDBC3, 200),
                                        (0xDC03, 500 if slot == 0 else 1)):
                        address = base + 2 * slot
                        m[address:address + 2] = value.to_bytes(2, 'little')
                for slot, condition in enumerate(conditions, start=4):
                    # Rank 0 with EerieLite always lands; rank 3 is immune.
                    resistance = 0xDD2A + 7 * slot
                    m[resistance] = (m[resistance] & 0x3F) | (0xC0 if condition == 'immune' else 0)
                    m[0xDB05 + 8 * slot] |= 0x80
                    if condition == 'asleep':
                        m[0xDB02 + 8 * slot] |= 0x8C
                    if condition == 'fallen':
                        m[0xDBA3 + 2 * slot:0xDBA5 + 2 * slot] = b'\x00\x00'
                        m[0xDD1B + slot] = 1

                starts = []
                drawn = []

                def start(cpu):
                    if cpu.rom_bank == 0x5F and m[0xDB88] == 0 and m[0xDB8A] == sleepall:
                        self.assertEqual(m[0xD9EC:0xD9EF], bytes((7, 1, 0x0E)))
                        starts.append(m[0xDB89])

                def draw_frame(battle):
                    m[0xFFCB] = m[0xC850] = 0
                    battle.call(0x50, 0x5E21)
                    battle.call(0, 0x1424)
                    if m[0xDB88] == 0 and m[0xDB8A] == sleepall and m[0xDA80] == 2:
                        sprites = {bytes(m[i:i + 4]) for i in range(0xC000, 0xC0A0, 4)
                                   if m[i]}
                        for slot, reference in sprites_by_slot.items():
                            if slot not in drawn and sprites & reference:
                                drawn.append(slot)

                g.hooks[0x5696] = start
                play_round(b, {0: (sleepall, 4)}, after_step=draw_frame)
                self.assertEqual(starts, expected)
                self.assertEqual(drawn, expected)

    def test_group_debuff_animation_uses_the_target_result(self):
        from battle_rng_trace import play_round, setup

        # Skill, one-based resistance slot, and DD6F modes for success and resistance.
        cases = (
            (0x16, 8, 0x98, 0x80),  # SleepAll
            (0x17, 11, 0x98, 0x80),  # StopSpell
            (0x18, 7, 0x90, 0x80),  # Surround
            (0x19, 12, 0x98, 0x80),  # PanicAll
            (0x1D, 13, 0x98, 0x80),  # Defence
            (0x21, 14, 0x98, 0x80),  # SlowAll
            (0x6A, 8, 0x98, 0x80),  # SleepAir
            (0x6B, 20, 0x90, 0x88),  # PalsyAir
            (0x6C, 19, 0x90, 0x88),  # PoisonGas
            (0x6D, 19, 0x90, 0x88),  # PoisonAir
            (0x6E, 12, 0x98, 0x80),  # PaniDance
            (0x6F, 21, 0x90, 0x88),  # Curse
            (0x72, 7, 0x90, 0x88),  # SandStorm
            (0x78, 22, 0x90, 0x80),  # LureDance
            (0x91, 23, 0x98, 0x80),  # DanceShut
        )
        for skill, resistance, success, resisted in cases:
            with self.subTest(skill=hex(skill)):
                b = setup([1], [1, 1, 1])
                g, m = b.g, b.g.mem
                # The caster acts first. Opponent 5 is immune and opponent 6
                # is susceptible at the agility floor.
                for slot, agility in ((0, 500), (4, 2), (5, 1), (6, 1)):
                    at = 0xDC03 + 2 * slot
                    m[at:at + 2] = agility.to_bytes(2, 'little')
                m[0xDBC3:0xDBC5] = (200).to_bytes(2, 'little')
                for slot in (4, 5, 6):
                    ranks = bytearray(27)
                    ranks[resistance - 1] = 3 if slot == 5 else 0
                    m[0xC200:0xC21B] = ranks
                    g.h, g.l = 0xC2, 0
                    g.d, g.e = divmod(0xDD28 + 7 * slot, 256)
                    b.call(0x51, 0x4404)  # Original resistance packer.
                    m[0xDB05 + 8 * slot] |= 0x80  # EerieLite guarantees rank 0.

                results = []
                starts = []

                def result(cpu):
                    if cpu.rom_bank == 0x53 and m[0xDB88] == 0 and m[0xDB8A] == skill:
                        results.append((m[0xDB89], m[0xDD6F]))

                def start(cpu):
                    if cpu.rom_bank == 0x5F and m[0xDB88] == 0 and m[0xDB8A] == skill:
                        self.assertEqual(m[0xD9EC:0xD9EF], bytes((7, 1, 0x0E)))
                        starts.append(m[0xDB89])

                g.hooks[0x5AD2] = result
                g.hooks[0x5696] = start
                play_round(b, {0: (skill, 4)})
                if skill == 0x21:
                    self.assertEqual(results, [(4, success), (5, resisted), (6, 0x84)])
                    self.assertEqual(starts, [4])
                    self.assertEqual(int.from_bytes(m[0xDC0B:0xDC0D], 'little'), 1)
                else:
                    self.assertEqual(results, [(4, success), (5, resisted), (6, success)])
                    self.assertEqual(starts, [4, 6])

    def test_the_last_start_is_the_effect_drawn(self):
        # Starts at opponents 4 and 5 in one frame and 6 the next draw the
        # sprites the start at 6 alone draws (the frame timing interleaves
        # differently), none of the start at 4's.
        import copy
        b = copy.deepcopy(self.recorder.bases[3])
        g, m = b.g, b.g.mem

        def sound(g):
            g.pc = g.pop()
            return 1
        g.hooks[0x1B2C] = sound
        m[0xC850] = m[0xD9EC] = 0
        frames = []

        def frame():
            m[0xFFCB] = m[0xC850] = 0
            b.call(0x50, 0x5E21)
            b.call(0, 0x1424)
            oam = bytes(m[0xC000:0xC0A0])
            frames.append([oam[i:i + 4] for i in range(0, 160, 4) if oam[i]])
        for group in ((4, 5), (6,)):
            for target in group:
                m[0xDB8A], m[0xDB88], m[0xDB89] = 0x06, 0, target
                b.far(0x5F, 6)
            frame()
        while m[0xDD62] or m[0xDA80]:
            frame()
        def drawn(frames):
            return {bytes(e) for entries in frames for e in entries}
        last = drawn(entries for _, entries in self.recorder.record(0x06, 3, 0, 6)[2])
        first = drawn(entries for _, entries in self.recorder.record(0x06, 3, 0, 4)[2])
        self.assertEqual(drawn(frames), last)
        self.assertFalse(drawn(frames) & first)


if __name__ == '__main__':
    unittest.main()
