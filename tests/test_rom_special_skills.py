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


class RomSpecialSkillChecks(unittest.TestCase):
    def setUp(self):
        self.probe = Path(os.environ.get('DWM_COMBAT_PROBE', ROOT / 'target' / 'debug' / 'combat-probe'))
        if not self.probe.exists():
            self.skipTest('Run make check to build the native arithmetic probe')
        self.rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()

    def run_probe(self, mode, rows):
        run = subprocess.run([str(self.probe), mode], input=''.join(' '.join(map(str, r)) + '\n' for r in rows),
                             capture_output=True, text=True, check=True)
        return list(map(int, run.stdout.split()))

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
