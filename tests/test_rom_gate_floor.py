"""Run the original maze generator ($16:$605B) and compare every WRAM result."""
import os
import random
import subprocess
import sys
import unittest
from pathlib import Path

from sm83_leaf import LeafCpu

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
from rom_lz import decode_stream  # noqa: E402

RAM = ([*range(0xC899, 0xC89B), *range(0xC926, 0xC92F), *range(0xC93F, 0xC961),
        *range(0xC962, 0xC968), *range(0xC96F, 0xC973), *range(0xD793, 0xD794 + 4 * 16)])


def rom_word(rom, bank, address):
    at = bank * 0x4000 + address - 0x4000
    return rom[at] | rom[at + 1] << 8


class RomGateFloorChecks(unittest.TestCase):
    def setUp(self):
        self.probe = Path(os.environ.get("DWM_COMBAT_PROBE", ROOT / "target/debug/combat-probe"))
        if not self.probe.exists():
            self.skipTest("Run make check to build the native probe")
        self.rom = (ROOT / "Dragon_Warrior_Monsters.gbc").read_bytes()
        self.screens = {}

    def screen(self, table, cell):
        at = 0x16 * 0x4000 + table - 0x4000 + cell * 2
        key = (self.rom[at], self.rom[at + 1])
        if key not in self.screens:
            self.screens[key] = decode_stream(self.rom, key[1], key[0])
        return self.screens[key]

    def original(self, seed, size, contents, progress, performance, sub_kind):
        cpu = LeafCpu(self.rom, 0x16)
        m = cpu.mem
        m[0xC899], m[0xC89A] = seed >> 8, seed & 255
        m[0xC93D], m[0xC938], m[0xCAB4] = size, contents, progress
        m[0xC92D], m[0xC92C] = performance, sub_kind
        m[0xC969], m[0xC968] = 1, 0
        m[0xFF9D:0xFFA1] = bytes((0x80, 0x02, 0x00, 0x02))  # 640x512 gate map

        def load_screen(c):
            # $0B entry 8 selects the screen; $14CF decompresses it into $C300.
            table = 0x7A96 if m[0xC93F] == 2 else 0x7896
            m[0xC300:0xC500] = bytes(self.screen(table, m[0xC940 + m[0xC925]]))

        cpu.stubs[0x0010] = lambda c: None  # far-call trampoline
        cpu.stubs[0x14CF] = load_screen
        cpu.run(0x605B, budget=20_000_000)
        return [m[a] for a in RAM]

    def test_screen_origins_follow_rom0_table(self):
        for screen in range(16):
            got = [self.rom[0x2DA7 + screen * 4 + i] for i in range(4)]
            want = list((screen % 4 * 160).to_bytes(2, "little") + (screen // 4 * 128).to_bytes(2, "little"))
            self.assertEqual(got, want)

    def test_generated_floors_match_original_generator(self):
        rng = random.Random(0x605B)
        cases = []
        for contents in range(16):
            for size in (3, 8, 15):
                cases.append((rng.randrange(65536), size, contents, rng.choice((0, 1, 2, 5)),
                              rng.choice((0, 0, 4, 5, 6, 7)), rng.randrange(5)))
        cases += [(rng.randrange(65536), rng.randrange(3, 16), rng.randrange(16), rng.randrange(8),
                   rng.randrange(8), rng.randrange(5)) for _ in range(500)]
        expected = [self.original(*case) for case in cases]
        run = subprocess.run([str(self.probe), "--gate-floor"],
                             input="".join("%d %d %d %d %d %d\n" % c for c in cases),
                             capture_output=True, text=True, check=True)
        got = [list(map(int, line.split())) for line in run.stdout.splitlines()]
        self.assertEqual(len(got), len(cases))
        at = RAM.index
        self.assertGreater(sum(e[at(0xC93F)] == 2 for e in expected), 100)
        self.assertGreater(sum(e[at(0xC926)] != 0xFF for e in expected), 50)
        self.assertGreater(sum(any(e[at(0xD793) + 4 * i] & 0x10 for i in range(16)
                                   if e[at(0xD793) + 4 * i] != 0xFF) for e in expected), 50)
        for case, want, have in zip(cases, expected, got):
            self.assertEqual(have, want, f"seed/size/contents/progress/performance/sub={case}")

    def test_wandering_npc_walk_matches_original(self):
        """$06:$4691 frame by frame, with the stamped stairs and stale C899 rolls."""
        rng = random.Random(0x4691)
        cases = []
        while len(cases) < 150:
            cell = rng.randrange(15) << 4 | rng.randrange(13)
            tiles = self.screen(0x7896, cell)
            spots = [(x, y) for y in range(1, 7) for x in range(1, 9)
                     if tiles[(2 * y + 1) * 32 + 2 * x + 1] >> 2 in (0x0C, 0x0D, 0x0E)]
            if not spots:
                continue
            stairs = rng.choice(spots) if rng.random() < 0.5 else None
            start = rng.choice([p for p in spots if p != stairs])
            rolls = [rng.randrange(256) for _ in range(120)]
            cases.append((cell, stairs, start, rng.randrange(4), rolls))
        expected = []
        for cell, stairs, (x, y), direction, rolls in cases:
            cpu = LeafCpu(self.rom, 0x06)
            m = cpu.mem
            m[0xC300:0xC500] = bytes(self.screen(0x7896, cell))
            if stairs:
                at = 0xC300 + stairs[1] * 64 + stairs[0] * 2
                m[at:at + 2], m[at + 32:at + 34] = b"\x3c\x3d", b"\x3e\x3f"
            m[0xC925] = m[0xC926] = 5
            m[0xC969] = 1
            m[0xFF9D:0xFFA1] = bytes((0x80, 0x02, 0x00, 0x02))
            m[0xFFB7], m[0xFFBB] = 160, 128
            m[0xFF92], m[0xFF95] = 0xF8, 0xC8  # Terry at (15,12)
            m[0xFFD5], m[0xFFD6] = 0xD2, 0xD7
            m[0xD7D2:0xD7DA] = bytes((15, 11, 11, 9, 1, 0, direction, 0))
            px, py = (10 + x) * 16 + 8, (8 + y) * 16 + 8
            m[0xD7EA:0xD7EE] = bytes((px & 255, px >> 8, py & 255, py >> 8))
            cpu.stubs[0x4AA1] = lambda c: None  # pose selection
            trace = []
            for roll in rolls:
                m[0xC899] = roll
                cpu.run(0x4691)
                trace += [m[a] for a in (0xD7D7, 0xD7D8, 0xD7D9, 0xD7EA, 0xD7EB, 0xD7EC, 0xD7ED)]
            expected.append(trace)
        lines = []
        for cell, stairs, (x, y), direction, rolls in cases:
            sx, sy = (10 + stairs[0], 8 + stairs[1]) if stairs else (0, 0)
            lines.append(" ".join(map(str, [cell, sx, sy, 10 + x, 8 + y, direction, *rolls])) + "\n")
        run = subprocess.run([str(self.probe), "--gate-npc"], input="".join(lines),
                             capture_output=True, text=True, check=True)
        got = [list(map(int, line.split())) for line in run.stdout.splitlines()]
        self.assertEqual(len(got), len(cases))
        moved = sum(want[3:7] != want[-4:] for want in expected)
        self.assertGreater(moved, 100)
        for case, want, have in zip(cases, expected, got):
            self.assertEqual(have, want, f"cell/stairs/start/direction={case[:4]}")

    def test_special_rooms_match_original_handlers(self):
        """$16:$5C1C and the $5C32 handlers; coliseum teams are stubbed."""
        rng = random.Random(0x5C1C)
        cases = [(rng.randrange(65536), row, rng.randrange(16)) for row in range(16) for _ in range(40)]
        expected = []
        for seed, row, contents in cases:
            cpu = LeafCpu(self.rom, 0x16)
            m = cpu.mem
            m[0xC899], m[0xC89A] = seed >> 8, seed & 255
            m[0xC937], m[0xC938] = row, contents
            cpu.stubs[0x5D2E] = lambda c: None  # coliseum team creation
            cpu.run(0x5C1C, budget=200_000)
            kind = m[0xC937]
            x, y = (m[0xC96F] | m[0xC970] << 8) >> 4, (m[0xC971] | m[0xC972] << 8) >> 4
            chests = list(m[0xD9CF:0xD9D7]) if kind in (0, 1) else [0] * 8
            expected.append([kind, m[0xC968], x, y, *chests, m[0xC899] << 8 | m[0xC89A]])
        run = subprocess.run([str(self.probe), "--special-room"],
                             input="".join("%d %d %d\n" % c for c in cases),
                             capture_output=True, text=True, check=True)
        got = [list(map(int, line.split())) for line in run.stdout.splitlines()]
        self.assertEqual(len(got), len(cases))
        self.assertEqual({w[0] for w in expected}, set(range(8)))
        for case, want, have in zip(cases, expected, got):
            if want[0] == 5:
                want, have = want[:1], have[:1]
            self.assertEqual(have, want, f"seed/row/contents={case}")

    def test_exploration_codes_match_original(self):
        """$0B:$46DA over grids with 1-16 used screens and partial exploration."""
        rng = random.Random(0x46DA)
        cases = []
        for _ in range(600):
            used = rng.sample(range(16), rng.choice((1, 2, 2, 3, 8, 15, 16, 16)))
            cells = [rng.randrange(15) << 4 | rng.randrange(13) if i in used else 0xF0 | rng.randrange(13)
                     for i in range(16)]
            seen = [int(i in used and rng.random() < 0.97) or int(rng.random() < 0.3) for i in range(16)]
            cases.append(cells + seen + [rng.randrange(8)])
        expected = []
        for case in cases:
            cpu = LeafCpu(self.rom, 0x0B)
            cpu.mem[0xC969] = 1
            cpu.mem[0xC940:0xC960] = bytes(case[:32])
            cpu.mem[0xC92D] = case[32]
            cpu.run(0x46DA)
            expected.append(cpu.mem[0xC92D])
        run = subprocess.run([str(self.probe), "--exploration"],
                             input="".join(" ".join(map(str, c)) + "\n" for c in cases),
                             capture_output=True, text=True, check=True)
        got = list(map(int, run.stdout.split()))
        self.assertEqual(got, expected)
        self.assertTrue({5, 6} <= set(expected))

    def probe_lines(self, mode, cases):
        run = subprocess.run([str(self.probe), mode], capture_output=True, text=True, check=True,
                             input="".join(" ".join(map(str, c)) + "\n" for c in cases))
        return [list(map(int, line.split())) for line in run.stdout.splitlines()]

    def test_master_team_matches_event_52(self):
        """$04:$69A9 sums party levels from roster +$0C and rolls three ids."""
        rng = random.Random(0x69A9)
        cases = [(rng.randrange(65536), *[rng.choice((255, rng.randrange(1, 100))) for _ in range(3)])
                 for _ in range(400)]
        expected = []
        for seed, *levels in cases:
            cpu = LeafCpu(self.rom, 0x04)
            m = cpu.mem
            m[0xC899], m[0xC89A] = seed >> 8, seed & 255
            for slot, level in enumerate(levels):
                m[0xCA8E + slot] = 255 if level == 255 else slot
                m[0xCB0C + slot * 0x95] = 0 if level == 255 else level
            cpu.run(0x69A9)
            self.assertEqual((m[0xDA02], m[0xDA09]), (2, 2))
            expected.append([cpu.word(0xDA03), cpu.word(0xDA05), cpu.word(0xDA07),
                             m[0xC899] << 8 | m[0xC89A]])
        self.assertEqual(self.probe_lines("--master-team", cases), expected)

    def test_medicine_and_wizard_warp_match_events_58_59(self):
        """$04:$6BDF raises one stat by 20 under its cap; $6BA0 moves C939."""
        rng = random.Random(0x6BDF)
        caps = (999, 999, 999, 999, 511, 255)
        cases = []
        for _ in range(500):
            top = rng.choice((30, 120, 999))
            cases.append([min(rng.randrange(1, top + 1), cap) if rng.random() < 0.9 else cap - rng.randrange(25)
                          for cap in caps])
        expected = []
        for stats in cases:
            cpu = LeafCpu(self.rom, 0x04)
            m = cpu.mem
            slot = 1
            m[0xCA8E + slot] = slot
            for i, at in enumerate((0xCB13, 0xCB17, 0xCB19, 0xCB1B, 0xCB1D, 0xCB1F)):
                cpu.set_word(at + slot * 0x95, stats[i])

            def fetch(c):
                c.reg[1] = slot
            cpu.stubs[0x71EF] = fetch
            for stub in (0x0010, 0x097A, 0x0C80, 0x55F5):
                cpu.stubs[stub] = lambda c: None
            cpu.run(0x6BDF)
            after = [cpu.word(at + slot * 0x95) for at in (0xCB13, 0xCB17, 0xCB19, 0xCB1B, 0xCB1D, 0xCB1F)]
            expected.append(after)
        got = []
        for stats, (index,) in zip(cases, self.probe_lines("--medicine", cases)):
            raised = list(stats)
            raised[index] = min(raised[index] + 20, caps[index])
            got.append(raised)
        self.assertEqual(got, expected)
        self.assertGreater(sum(a != list(c) for a, c in zip(expected, cases)), 400)
        warps = [(floor, last) for last in range(3, 40) for floor in range(last)]
        expected = []
        for floor, last in warps:
            cpu = LeafCpu(self.rom, 0x04)
            cpu.mem[0xC939], cpu.mem[0xC93A] = floor, last
            cpu.run(0x6BA0)
            expected.append([cpu.mem[0xC939]])
        self.assertEqual(self.probe_lines("--warp-floor", warps), expected)

    def test_encounter_counter_seed_matches_original(self):
        seeds = list(range(0, 65536, 97))
        expected = []
        for seed in seeds:
            cpu = LeafCpu(self.rom, 0x16)
            cpu.mem[0xC899], cpu.mem[0xC89A] = seed >> 8, seed & 255
            cpu.run(0x6E14)
            expected.append((cpu.mem[0xCA39] | cpu.mem[0xCA3A] << 8,
                             cpu.mem[0xC899] << 8 | cpu.mem[0xC89A]))
        run = subprocess.run([str(self.probe), "--encounter-counter"],
                             input="".join("%d\n" % s for s in seeds),
                             capture_output=True, text=True, check=True)
        got = [tuple(map(int, line.split())) for line in run.stdout.splitlines()]
        self.assertEqual(got, expected)


if __name__ == "__main__":
    unittest.main()
