"""Execute the original species critical gate and replacement damage arithmetic."""
import json
import os
import random
import subprocess
import unittest
from pathlib import Path
from sm83_leaf import LeafCpu

ROOT = Path(__file__).resolve().parents[1]


def original_critical(rom, species, enemy, byte, attack, word, quad):
    cpu = LeafCpu(rom, 0x53)
    slot = 4 if enemy else 0
    cpu.mem[0xDB88] = slot
    cpu.mem[0xDC3C + slot] = species
    cpu.mem[0xC899] = byte
    cpu.run(0x5ED9)
    critical = int(cpu.carry)
    cpu.set_pair(2, attack)
    cpu.set_word(0xC899, word)
    if quad:
        cpu.run(0x5973)

    def divide(c):
        divisor = c.reg[7]
        quotient, remainder = divmod(c.pair(2), divisor)
        c.set_pair(2, quotient)
        c.reg[7] = remainder

    cpu.stubs[0x1E0D] = divide
    cpu.run(0x5D73, budget=20000)
    return critical, cpu.pair(2)


class RomCriticalChecks(unittest.TestCase):
    def test_evil_slash_matches_original_bytes(self):
        probe = Path(os.environ.get('DWM_COMBAT_PROBE', ROOT / 'target' / 'debug' / 'combat-probe'))
        if not probe.exists():
            self.skipTest('Run make check to build the native arithmetic probe')
        rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()
        cases = [(helpless, byte) for helpless in (0, 1) for byte in range(256)]
        expected = []
        for helpless, byte in cases:
            cpu = LeafCpu(rom, 0x52)
            cpu.mem[0xDB88], cpu.mem[0xDB89], cpu.mem[0xDB8A] = 0, 4, 0x40
            cpu.mem[0xC899] = byte
            cpu.stubs[0x2FA5] = lambda c: setattr(c, 'carry', False)
            cpu.stubs[0x2F76] = lambda c: setattr(c, 'carry', bool(helpless))
            cpu.stubs[0x54EA] = lambda _: None
            cpu.stubs[0x545D] = lambda _: None
            cpu.run(0x4683)
            expected.append(int(bool(cpu.mem[0xDB04] & 128)))
        run = subprocess.run([str(probe), '--evil-slash'],
                             input=''.join('%d %d\n' % case for case in cases),
                             capture_output=True, text=True, check=True)
        self.assertEqual([int(line) for line in run.stdout.splitlines()], expected)

    def test_critical_matches_original_bytes(self):
        probe = Path(os.environ.get('DWM_COMBAT_PROBE', ROOT / 'target' / 'debug' / 'combat-probe'))
        if not probe.exists():
            self.skipTest('Run make check to build the native arithmetic probe')
        rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()
        records = json.loads((ROOT / 'data' / 'monster_species.json').read_text())['species']
        cases = [(species, enemy, byte, 100, 1023, quad)
                 for species in range(221) for enemy in (0, 1)
                 for byte in (0, 1, 2, 3, 4, 255) for quad in (0, 1)]
        rng = random.Random(0x5ED9)
        cases += [(rng.randrange(221), rng.randrange(2), rng.randrange(256),
                   rng.choice((0, 1, 9, 10, 19, 20, 999, 2497, 65535)),
                   rng.randrange(65536), rng.randrange(2)) for _ in range(2000)]
        expected = [original_critical(rom, *case) for case in cases]
        native = []
        for species, enemy, byte, attack, word, quad in cases:
            rate = records[species]['critical_rate_enemy_raw' if enemy else 'critical_rate_party_raw']
            address = 0x53 * 0x4000 + (0x102 if enemy else 0x25) + species
            self.assertEqual(rate, rom[address])
            native.append((rate, byte, attack, word, quad))
        run = subprocess.run([str(probe), '--critical'],
                             input=''.join(' '.join(map(str, case)) + '\n' for case in native),
                             capture_output=True, text=True, check=True)
        actual = [tuple(map(int, line.split())) for line in run.stdout.splitlines()]
        self.assertEqual(len(actual), len(cases))
        for case, want, got in zip(cases, expected, actual):
            self.assertEqual(got, want, f'species/enemy/byte/attack/rng/quad={case}')
