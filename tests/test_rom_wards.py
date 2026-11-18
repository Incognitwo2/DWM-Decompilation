"""Execute the Barrier, TwinHits and Ironize consumers against the native rules."""
import os
import random
import subprocess
import unittest
from pathlib import Path
from sm83_leaf import LeafCpu

ROOT = Path(__file__).resolve().parents[1]


def mark(hits, name):
    def stub(_cpu):
        hits.append(name)
    return stub


def original_iron_blocks(rom, iron_byte, action, flags8, actor_db06, actor, target):
    """$53:$56E1: does an iron target stop the action before $5747?"""
    cpu = LeafCpu(rom, 0x53)
    hits = []
    cpu.mem[0xDB88] = actor
    cpu.mem[0xDB89] = target
    cpu.mem[0xDB8A] = action
    cpu.mem[0xDCFE] = flags8
    cpu.mem[0xDB06 + actor * 8] = actor_db06
    cpu.mem[0xDB07 + target * 8] = iron_byte
    cpu.mem[0xDD69] = 0
    for address in (0x583A, 0x44A0, 0x0010, 0x1B2C):
        cpu.stubs[address] = lambda _: None
    cpu.stubs[0x5747] = mark(hits, 'through')
    cpu.run(0x56E1)
    return int('through' not in hits)


def original_iron_round(rom, value, slot):
    """$50:$6B25: per-turn countdown; returns new $DB07, wore off, turn skipped."""
    cpu = LeafCpu(rom, 0x50)
    hits = []
    cpu.mem[0xDB88] = slot
    cpu.mem[0xDB02 + slot * 8] = 0
    cpu.mem[0xDB07 + slot * 8] = value
    cpu.stubs[0x7E1E] = lambda _: None
    cpu.stubs[0x6AA0] = lambda c: hits.append(('message', c.reg[7]))
    cpu.stubs[0x6D0C] = mark(hits, 'next')
    cpu.stubs[0x6B5E] = mark(hits, 'acts')
    cpu.run(0x6B25)
    worn = ('message', 0xDD) in hits
    return cpu.mem[0xDB07 + slot * 8], int(worn), int('acts' not in hits)


def original_barrier(rom, damage, barrier, target):
    cpu = LeafCpu(rom, 0x52)
    cpu.mem[0xDB89] = target
    cpu.mem[0xDB04 + target * 8] = 0x04 if barrier else 0xFB & random.Random(damage).randrange(256)
    cpu.set_word(0xDB56, damage)
    cpu.run(0x5539)
    return cpu.word(0xDB56)


def original_twin(rom, damage, twin_byte, flags8, actor):
    """$53:$5916: returns damage and whether the critical stage was skipped."""
    cpu = LeafCpu(rom, 0x53)
    hits = []
    cpu.mem[0xDB88] = actor
    cpu.mem[0xDB03 + actor * 8] = twin_byte
    cpu.mem[0xDCFE] = flags8
    cpu.set_word(0xDB56, damage)
    cpu.stubs[0x59C3] = mark(hits, 'skip-critical')
    cpu.stubs[0x5941] = mark(hits, 'critical')
    cpu.run(0x5916)
    return cpu.word(0xDB56), int('skip-critical' in hits)


def original_ailment(rom, entry, rank, byte, db05):
    cpu = LeafCpu(rom, 0x52)
    cpu.mem[0xC100] = db05
    cpu.reg[7] = rank

    def rng(c):
        c.mem[0xC899] = byte
    cpu.stubs[0x5559] = rng
    cpu.set_pair(2, 0xC100)
    cpu.run(entry)
    return int(cpu.carry)


class RomWardChecks(unittest.TestCase):
    def setUp(self):
        self.probe = Path(os.environ.get('DWM_COMBAT_PROBE', ROOT / 'target' / 'debug' / 'combat-probe'))
        if not self.probe.exists():
            self.skipTest('Run make check to build the native arithmetic probe')
        self.rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()

    def run_probe(self, mode, rows):
        run = subprocess.run([str(self.probe), mode], input=''.join(' '.join(map(str, r)) + '\n' for r in rows),
                             capture_output=True, text=True, check=True)
        return run.stdout.splitlines()

    def test_iron_blocks_match_original_bytes(self):
        rng = random.Random(0x56E1)
        cases = []
        for action in range(0xB0):
            for iron in range(4):
                for flags8 in (0x00, 0x04, 0xFB, 0xFF, 0x8E):
                    for db06 in (0x00, 0x04, 0x08, 0x0C, 0xF3):
                        low = rng.randrange(64)
                        cases.append((iron << 6 | low, action, flags8, db06, rng.randrange(3), 4 + rng.randrange(3)))
        expected = [original_iron_blocks(self.rom, *case) for case in cases]
        actual = self.run_probe('--iron', [(b >> 6, a, f, int(d & 0x0C != 0)) for b, a, f, d, _, _ in cases])
        self.assertEqual(len(actual), len(cases))
        for case, want, got in zip(cases, expected, actual):
            self.assertEqual(int(got), want, f'iron/action/flags8/db06/actor/target={case}')

    def test_iron_countdown_matches_original_bytes(self):
        for value in range(256):
            slot = value % 7
            new, worn, skipped = original_iron_round(self.rom, value, slot)
            left, native_worn = map(int, self.run_probe('--iron-round', [(value >> 6,)])[0].split())
            self.assertEqual(new, left << 6 | value & 0x3F, value)
            self.assertEqual(worn, native_worn, value)
            self.assertEqual(skipped, int(value >> 6 != 0), value)

    def test_barrier_matches_original_bytes_and_handlers(self):
        bank = 0x52 * 0x4000
        word = lambda a: self.rom[bank + a - 0x4000] | self.rom[bank + a - 0x3FFF] << 8
        breath = {i for i in range(0xB0) if word(0x4011 + 2 * i) in (0x4932, 0x493C)}
        self.assertEqual(breath, set(range(0x5C, 0x64)))
        damages = [0, 1, 2, 3, 999, 0xFFFF] + random.Random(0x5539).sample(range(65536), 200)
        cases = [(d, b, a) for d in damages for b in (0, 1) for a in (0x5C, 0x63, 0x5B, 0x3A)]
        expected = [original_barrier(self.rom, d, b, 4) if a in breath else d for d, b, a in cases]
        actual = self.run_probe('--barrier', cases)
        self.assertEqual(list(map(int, actual)), expected)

    def test_ailment_ladders_match_original_bytes(self):
        cases = [(r, rank, byte, db05) for r in (0, 1) for rank in range(4) for byte in range(256)
                 for db05 in (0x00, 0x40, 0x80, 0xC0, 0x3F)]
        expected = [original_ailment(self.rom, 0x6710 if r else 0x6749, rank, b, d) for r, rank, b, d in cases]
        self.assertEqual(list(map(int, self.run_probe('--ailment', cases))), expected)
        # The checks' action comparisons that pick each ladder.
        bank = 0x52 * 0x4000
        for check, action in ((0x5CAE, 0x15), (0x5CF5, 0x72), (0x5DEC, 0x7A)):
            self.assertEqual(self.rom[bank + check - 0x4000:bank + check - 0x4000 + 5],
                             bytes([0xFA, 0x8A, 0xDB, 0xFE, action]))

    def test_twin_hits_match_original_bytes(self):
        damages = [0, 1, 2, 0x7FFF, 0x8000, 0xFFFF] + random.Random(0x5916).sample(range(65536), 100)
        cases = [(d, byte, f, d % 3) for d in damages for byte in (0x00, 0x04, 0xFB, 0xFF)
                 for f in (0x00, 0x20, 0xDF, 0xFF)]
        expected = [original_twin(self.rom, *case) for case in cases]
        actual = self.run_probe('--twin', [(d, int(b & 4 != 0), f) for d, b, f, _ in cases])
        for case, (want, skipped), got in zip(cases, expected, actual):
            self.assertEqual(int(got), want, case)
            self.assertEqual(skipped, int(case[1] & 4 != 0 and case[2] & 0x20 != 0), case)


if __name__ == '__main__':
    unittest.main()
