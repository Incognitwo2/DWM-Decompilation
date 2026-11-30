"""Compare normal and priority action keys with bank $58's original bytes."""
import os
import random
import subprocess
import unittest
from pathlib import Path
from sm83_leaf import LeafCpu

ROOT = Path(__file__).resolve().parents[1]


def original_key(rom, agility, action, word):
    cpu = LeafCpu(rom, 0x58)
    cpu.set_pair(0, agility)
    cpu.mem[0xDCEC] = action
    cpu.set_word(0xC899, word)
    cpu.stubs[0x5C3E] = lambda _: None
    cpu.run(0x5662, budget=20000)
    # Run the builder's floor and action-priority adjustments up to key storage.
    cpu.stubs[0x5565] = lambda _: None
    cpu.run(0x5537)
    return cpu.pair(0)


class RomOrderChecks(unittest.TestCase):
    def test_turn_keys_match_original_bytes(self):
        probe = Path(os.environ.get('DWM_COMBAT_PROBE', ROOT / 'target' / 'debug' / 'combat-probe'))
        if not probe.exists():
            self.skipTest('Run make check to build the native arithmetic probe')
        rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()
        cases = [(agility, action, word)
                 for agility in (0, 1, 2, 3, 4, 16, 100, 511, 65535)
                 for action in (0x3A, 0x55, 0x56, 0x2A, 0x7F, 0x88, 0x89, 0x8C, 0x8D, 0x8E, 0x8F, 0x90, 0xDC)
                 for word in (0, 1, 2, 255, 256, 1023, 65535)]
        rng = random.Random(0x5662)
        cases += [(rng.randrange(512), rng.randrange(222), rng.randrange(65536)) for _ in range(2000)]
        expected = [original_key(rom, *case) for case in cases]
        run = subprocess.run([str(probe), '--order'], input=''.join('%d %d %d\n' % case for case in cases),
                             capture_output=True, text=True, check=True)
        actual = [int(line) for line in run.stdout.splitlines()]
        self.assertEqual(len(actual), len(cases))
        for case, want, got in zip(cases, expected, actual):
            self.assertEqual(got, want, f'agility/action/random={case}')

    def test_round_order_matches_original_sorter(self):
        probe = Path(os.environ.get('DWM_COMBAT_PROBE', ROOT / 'target' / 'debug' / 'combat-probe'))
        if not probe.exists():
            self.skipTest('Run make check to build the native arithmetic probe')
        rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()
        rng = random.Random(0x55C2)
        cases = []
        for n in range(9):
            for _ in range(300):
                # Small key ranges force ties; the tail is usually the cleared 0.
                # Actor $10 is the hero's item turn ($58:$5599).
                top = rng.choice((3, 8, 0x700))
                keys = [(rng.randrange(top), actor) for actor in rng.sample([0, 1, 2, 3, 4, 5, 6, 0x10], n)]
                tail = rng.choice((0, 0, 0, rng.randrange(0x700)))
                cases.append((tail, keys))
        expected = [original_order(rom, tail, keys) for tail, keys in cases]
        lines = ''.join(' '.join(map(str, [tail] + [x for pair in keys for x in pair])) + '\n'
                        for tail, keys in cases)
        run = subprocess.run([str(probe), '--round-order'], input=lines,
                             capture_output=True, text=True, check=True)
        actual = [[int(x) for x in line.split()] for line in run.stdout.splitlines()]
        self.assertEqual(len(actual), len(cases))
        for case, want, got in zip(cases, expected, actual):
            self.assertEqual(got, want, f'tail/keys={case}')


def original_order(rom, tail, keys):
    """Run `$58:$55C2`-`$565B` on a table built as `$54D1`-`$5586` leaves it."""
    cpu = LeafCpu(rom, 0x58)
    for k in range(9):
        cpu.mem[0xDB4C + k] = 0xFF
        cpu.mem[0xDB79 + k] = 0xFF
    for k, (key, actor) in enumerate(keys):
        cpu.set_word(0xDB61 + 2 * k, key)
        cpu.mem[0xDB4C + k] = actor
    cpu.set_word(0xDB71, tail)
    cpu.mem[0xDB82] = 0
    cpu.stubs[0x5707] = lambda _: None
    cpu.run(0x55C2, budget=40000)
    order = []
    for k in range(8):
        if cpu.mem[0xDB79 + k] == 0xFF:
            break
        order.append(cpu.mem[0xDB79 + k])
    return order
