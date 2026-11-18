"""Check the integer transforms used by supported physical skills."""
import os
import random
import subprocess
import unittest
from pathlib import Path
from sm83_leaf import LeafCpu

ROOT = Path(__file__).resolve().parents[1]


def original_skill(rom, attack, damage, skill, rank, family_match, metal, wall=0):
    cpu = LeafCpu(rom, 0x52)
    cpu.mem[0xDB88], cpu.mem[0xDB89], cpu.mem[0xDB8A] = 0, 4, skill
    cpu.mem[0xDCED] = 4
    cpu.mem[0xDB8F] = int(metal)
    cpu.set_word(0xDBE3, attack)
    scaled_attack = []

    def normal_hit(c):
        scaled_attack.append(c.word(0xDBE3))
        c.set_word(0xDB56, damage)

    cpu.stubs[0x519A] = normal_hit
    cpu.stubs[0x60D7] = normal_hit
    cpu.stubs[0x54EA] = lambda _: None
    cpu.stubs[0x2FA5] = lambda c: setattr(c, 'carry', False)
    families = {0x49: 1, 0x4A: 2, 0x4B: 3, 0x4C: 6, 0x4D: 7, 0x4E: 8}
    cpu.stubs[0x6AC0] = lambda c: c.reg.__setitem__(7, families.get(skill, 9) if family_match else 9)
    cpu.stubs[0x69B7] = lambda c: c.set_pair(2, c.pair(2) * 8 // 10)
    cpu.stubs[0x69D2] = lambda c: c.set_pair(2, c.pair(2) * 6 // 10)
    if 0x44 <= skill <= 0x47:
        cpu.set_word(0xDB56, damage)
        # `$DB05` bit 6 (MagicWall) selects the `$683C` ladder.
        cpu.mem[0xDB05] = 0x40 if wall else 0
        cpu.set_pair(2, 0xDB05)
        cpu.reg[7] = rank
        cpu.run(0x6782)
        return attack, cpu.word(0xDB56)
    address = int.from_bytes(rom[0x52 * 0x4000 + 0x11 + skill * 2:][:2], 'little')
    cpu.run(address)
    assert len(scaled_attack) == 1
    # Multi-hit handlers restore ATK after each calculation.
    assert cpu.word(0xDBE3) == attack
    return scaled_attack[0], cpu.word(0xDB56)


class RomPhysicalSkillChecks(unittest.TestCase):
    def test_physical_skills_match_original_bytes(self):
        probe = Path(os.environ.get('DWM_COMBAT_PROBE', ROOT / 'target' / 'debug' / 'combat-probe'))
        if not probe.exists():
            self.skipTest('Run make check to build the native arithmetic probe')
        rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()
        skills = [0x3A, 0x3B, *range(0x44, 0x4F), 0x50, 0x51, 0x55, 0x56]
        cases = [(attack, damage, skill, rank, match, metal)
                 for attack, damage in ((0, 0), (1, 1), (3, 3), (99, 17), (999, 999))
                 for skill in skills for rank in range(4) for match in (0, 1) for metal in (0, 1)]
        rng = random.Random(0x4798)
        cases += [(rng.randrange(1000), rng.randrange(1000), rng.choice(skills),
                   rng.randrange(4), rng.randrange(2), rng.randrange(2)) for _ in range(2000)]
        cases = [(*case, 0) for case in cases]
        cases += [(attack, damage, skill, rank, 0, 0, 1)
                  for attack, damage in ((0, 0), (1, 1), (99, 17), (999, 999), (500, 777))
                  for skill in range(0x44, 0x48) for rank in range(4)]
        cases += [(rng.randrange(1000), rng.randrange(1000), rng.randrange(0x44, 0x48),
                   rng.randrange(4), 0, 0, 1) for _ in range(500)]
        expected = [original_skill(rom, *case) for case in cases]
        run = subprocess.run([str(probe), '--physical-skill'],
                             input=''.join(' '.join(map(str, case)) + '\n' for case in cases),
                             capture_output=True, text=True, check=True)
        actual = [tuple(map(int, line.split())) for line in run.stdout.splitlines()]
        self.assertEqual(len(actual), len(cases))
        for case, want, got in zip(cases, expected, actual):
            self.assertEqual(got, want, f'atk/damage/skill/rank/family/metal/wall={case}')
