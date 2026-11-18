"""Execute bank $58's command-time tendency passes and their battle consumers."""
import os
import random
import subprocess
import unittest
from pathlib import Path
from sm83_leaf import LeafCpu

ROOT = Path(__file__).resolve().parents[1]
GROUP_BASES = (0xDC44, 0xDC4C, 0xDC54, 0xDC5C)


def original_flags(rom, action, tendencies, held, forced, first, second, slot):
    """Run $5A63 (pass 1) and $5BC4 (pass 2) after their RNG calls."""
    cpu = LeafCpu(rom, 0x58)
    cpu.mem[0xDB88] = slot
    cpu.mem[0xDCEC + slot * 2] = action
    for base, value in zip(GROUP_BASES, tendencies):
        cpu.mem[base + slot] = value
    cpu.mem[0xDB06 + slot * 8] = 0x0C if held else 0
    cpu.mem[0xDB07 + slot * 8] = 0x04 if forced else 0
    cpu.mem[0xC899] = first
    cpu.run(0x5A63)
    cpu.mem[0xC899] = second
    cpu.run(0x5BC4)
    return cpu.mem[0xDB42 + slot]


def original_battle_cry(rom, damage, flags):
    cpu = LeafCpu(rom, 0x53)
    cpu.mem[0xDB88] = 1
    cpu.mem[0xDB42 + 1] = flags
    cpu.set_word(0xDB56, damage)
    # $59EC starts the target guard stage; stop before it.
    cpu.stubs[0x59EC] = lambda _: None
    cpu.run(0x59C3)
    return cpu.word(0xDB56)


def original_focus(rom, rank, flags):
    cpu = LeafCpu(rom, 0x52)
    cpu.mem[0xDB88] = 2
    cpu.mem[0xDB42 + 2] = flags
    cpu.reg[7] = rank
    cpu.run(0x6ADC)
    return int(not cpu.zero), cpu.reg[7]


def original_guard(rom, damage, guard, flags7, round_flags, slot):
    cpu = LeafCpu(rom, 0x53)
    cpu.mem[0xDB89] = slot
    cpu.mem[0xDB08 + slot * 8] = 0
    cpu.mem[0xDB09 + slot * 8] = guard
    cpu.mem[0xDB42 + slot] = round_flags
    cpu.mem[0xDCFD] = flags7
    cpu.set_word(0xDB56, damage)
    cpu.stubs[0x5A6F] = lambda _: None
    cpu.run(0x59EC)
    return cpu.word(0xDB56)


def original_counter(rom, damage, byte, round_flags, slot):
    cpu = LeafCpu(rom, 0x52)
    cpu.mem[0xDB89] = slot
    cpu.mem[0xDB42 + slot] = round_flags
    cpu.mem[0xC899] = byte
    cpu.set_word(0xDB56, damage)
    cpu.stubs[0x7C47] = lambda _: None
    cpu.run(0x7C19)
    return int(cpu.mem[0xC899] & 1 == 0)


class RomTendencyChecks(unittest.TestCase):
    def setUp(self):
        self.probe = Path(os.environ.get('DWM_COMBAT_PROBE', ROOT / 'target' / 'debug' / 'combat-probe'))
        if not self.probe.exists():
            self.skipTest('Run make check to build the native arithmetic probe')
        self.rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()

    def run_probe(self, mode, rows):
        run = subprocess.run([str(self.probe), mode], input=''.join(' '.join(map(str, r)) + '\n' for r in rows),
                             capture_output=True, text=True, check=True)
        return [int(line) for line in run.stdout.splitlines()]

    def test_command_passes_match_original_bytes(self):
        ladder = (0x00, 0x1D, 0x1E, 0x3E, 0x3F, 0x5F, 0x60, 0x7F, 0x80, 0x81,
                  0xA1, 0xA2, 0xC2, 0xC3, 0xE3, 0xE4, 0xFF)
        cases = []
        for action in range(256):
            for value in ladder:
                for byte in (0, 1, 3, 4, 7, 8, 15, 16, 255):
                    cases.append((action, (value,) * 4, 0, 0, byte, byte, action % 3))
        rng = random.Random(0x5A40)
        for _ in range(6000):
            cases.append((rng.randrange(256), tuple(rng.randrange(256) for _ in range(4)),
                          int(rng.randrange(8) == 0), int(rng.randrange(8) == 0),
                          rng.randrange(20), rng.randrange(20), rng.randrange(3)))
        expected = [original_flags(self.rom, *case) for case in cases]
        actual = self.run_probe('--tendency', [(a, *t, h, f, x, y) for a, t, h, f, x, y, _ in cases])
        self.assertEqual(len(actual), len(cases))
        for case, want, got in zip(cases, expected, actual):
            self.assertEqual(got, want, f'action/tendencies/held/forced/bytes/slot={case}')

    def test_battle_cry_matches_original_bytes(self):
        values = [0, 1, 2, 3, 100, 999, 0x5554, 0x5555, 0xAAAA, 0xFFFF]
        values += random.Random(0x59CF).sample(range(65536), 500)
        for flags in (0x00, 0x40, 0xBF, 0xFF):
            expected = [original_battle_cry(self.rom, d, flags) for d in values]
            if flags & 0x40:
                self.assertEqual(self.run_probe('--battle-cry', [(d,) for d in values]), expected)
            else:
                self.assertEqual(values, expected)

    def test_guard_reduction_matches_original_bytes(self):
        rng = random.Random(0x59EC)
        damages = [0, 1, 2, 9, 10, 11, 19, 20, 255, 999, 0xFFFF] + rng.sample(range(65536), 40)
        cases = [(d, guard | rng.choice((0, 0x10, 0xA0)), flags7, rf, rng.randrange(8))
                 for d in damages for guard in range(16)
                 for flags7 in (0x00, 0x01, 0x80, 0x81, 0x41, 0x83)
                 for rf in (0x00, 0x02, 0xFD, 0xFF)]
        expected = [original_guard(self.rom, *case) for case in cases]
        actual = self.run_probe('--guard', [(d, g, f, int(rf & 2 != 0)) for d, g, f, rf, _ in cases])
        for case, want, got in zip(cases, expected, actual):
            self.assertEqual(got, want, f'damage/guard/flags7/round/slot={case}')

    def test_blade_counter_gate_matches_original_bytes(self):
        cases = [(d, byte, rf, d % 8) for d in (0, 1, 2, 3, 100, 0xFFFF)
                 for byte in range(256) for rf in (0x00, 0x08, 0xF7, 0xFF)]
        expected = [original_counter(self.rom, *case) for case in cases]
        actual = self.run_probe('--blade-counter', [(d, b, int(rf & 8 != 0)) for d, b, rf, _ in cases])
        self.assertEqual(actual, expected)

    def test_focus_gate_matches_original_bytes(self):
        for rank in range(4):
            for flags in range(256):
                forced, kept = original_focus(self.rom, rank, flags)
                self.assertEqual(kept, rank)
                self.assertEqual(bool(forced), rank != 3 and flags & 0x04 != 0, (rank, flags))


if __name__ == '__main__':
    unittest.main()
