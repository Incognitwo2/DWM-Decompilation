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


    def test_a_group_spell_starts_its_effect_once_at_the_first_opponent(self):
        # A full round: party slot 0 casts Bang (`$06`, all opponents) at
        # three opponents. `$5F:$52F0` runs for each target, yet `DA80` goes
        # to 1 once, with `DB89` on the first opponent still standing.
        from battle_rng_trace import setup, play_round
        for fallen, first in (((), 4), ((0,), 5), ((0, 1), 6)):
            b = setup([1], [1, 1, 1])
            g, m = b.g, b.g.mem
            for base in (0xDBA3, 0xDBB3):  # HP, max HP
                m[base], m[base + 1] = 0xE7, 0x03
                for k in range(3):
                    hp = 0 if k in fallen else 999
                    m[base + 8 + 2 * k], m[base + 9 + 2 * k] = hp & 255, hp >> 8
            m[0xDBC3], m[0xDBC4] = 200, 0  # MP
            calls, starts = [], []

            def entry(g):
                if g.rom_bank == 0x5F and m[0xDB88] == 0:
                    calls.append(m[0xDB89])
            g.hooks[0x52F0] = entry
            frame = b.call

            def call(bank, addr, budget=3_000_000):
                before = m[0xDA80]
                frame(bank, addr, budget)
                if m[0xDA80] and not before and m[0xDB88] == 0:
                    starts.append(m[0xDB89])
            b.call = call
            play_round(b, {0: (0x06, first)})
            self.assertEqual(starts, [first], fallen)
            self.assertEqual(sorted(set(calls)), list(range(first, 7)), fallen)


if __name__ == '__main__':
    unittest.main()
