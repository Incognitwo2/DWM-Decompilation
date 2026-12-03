"""Drive the battle command menu (`$50:$4017`) on the cartridge's CPU.

The port's FIGHT, PLAN and order menu (`src/battle.rs`: `fight_round`,
`open_plan`, `choose_tactic`, `choose_order`, `plan_back`) follow what these
runs show: FIGHT starts the round at once with `$C8DA` = `$80`; PLAN opens
the tactic list on the first monster with no scope window; a tactic moves to
the next monster; COMMAND opens ATK/SKIL/DEF; an order or B returns to the
tactic list with `$C8DA` = `$81`.
"""
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ROM = ROOT / 'Dragon_Warrior_Monsters.gbc'
A, B = 0x01, 0x02


class Menu:
    def __init__(self, arena=False):
        sys.path.insert(0, str(ROOT / 'tools'))
        from battle_rng_trace import setup
        self.b = setup([1, 2, 3], [5])
        self.m = self.b.g.mem
        # `$DB73` = 2: an arena match.
        self.m[0xDB73] = 2 if arena else 0
        self.m[0xD9EC] = 3
        self.b.call(0x50, 0x5F2F)
        for _ in range(40):
            self.frame()
            if self.m[0xD9EC] == 4 and self.m[0xD9F4] == 2:
                return
        raise AssertionError('the command grid never opened')

    def frame(self, press=0):
        m = self.m
        m[0xC846] = m[0xC845] = press
        # Text is stubbed: its window always reports done.
        m[0xDD80] = m[0xDD9A] = 0xFF
        m[0xC825] = 0
        self.b.call(0x50, 0x5F2F)

    def press(self, button, frames=4):
        self.frame(button)
        for _ in range(frames):
            self.frame()

    def state(self):
        m = self.m
        return dict(grid=m[0xD9F4], plan=m[0xD9F5], order=m[0xD9F7], c8da=m[0xC8DA],
                    scope=m[0xC8DB], tactic=m[0xC8DC] & 0x7F, slot=m[0xC8DD],
                    ready=list(m[0xDD13:0xDD16]), tactics=list(m[0xDD03:0xDD06]),
                    action=m[0xDCEC], target=m[0xDCED])


@unittest.skipUnless(ROM.exists(), 'requires the local ROM')
class BattleMenuTests(unittest.TestCase):
    def test_fight_starts_the_round_with_every_monster(self):
        menu = Menu()
        menu.m[0xC8DA] = 0  # FIGHT
        menu.press(A, frames=2)
        s = menu.state()
        self.assertEqual(s['c8da'], 0x80)
        self.assertEqual(s['ready'], [1, 1, 1])
        self.assertEqual(s['grid'], 4, 'the round starts with no further menu')

    def test_plan_walks_the_monsters_through_the_tactic_list(self):
        menu = Menu()
        menu.m[0xC8DA] = 1  # PLAN
        menu.press(A)
        s = menu.state()
        # No scope window (`$D9F5` = 2 never comes): the list, each mode.
        self.assertEqual((s['plan'], s['scope'], s['slot']), (4, 0x81, 0))
        self.assertEqual(s['tactic'], 0)
        menu.m[0xC8DC] = 2  # CAUTIOUS
        menu.press(A)
        s = menu.state()
        self.assertEqual((s['slot'], s['ready'][0], s['tactics'][0]), (1, 1, 2))
        self.assertEqual(menu.m[0xC876], 2, '$473D remembers the tactic')
        # B drops the first monster's order and returns to it.
        menu.press(B)
        s = menu.state()
        self.assertEqual((s['slot'], s['ready'][0]), (0, 0))
        # B on the first monster returns to the grid.
        menu.press(B)
        self.assertEqual(menu.state()['grid'], 2)

    def test_command_opens_the_order_menu(self):
        menu = Menu()
        menu.m[0xC8DA] = 1
        menu.press(A)
        menu.m[0xC8DC] = 3  # COMMAND
        menu.press(A)
        s = menu.state()
        self.assertEqual((s['c8da'], s['order']), (4, 2))
        self.assertEqual(menu.m[0xC8DE] & 0x7F, 0, 'the cursor starts on ATK')
        # B: back to the same monster's list, on COMMAND.
        menu.press(B)
        s = menu.state()
        self.assertEqual((s['c8da'], s['slot'], s['tactic']), (0x81, 0, 3))
        # ATK with one opponent: Attack at it, then the next monster's list.
        menu.press(A)
        menu.press(A)
        s = menu.state()
        self.assertEqual((s['action'], s['target']), (0x3A, 4))
        self.assertEqual((s['c8da'], s['slot'], s['tactics'][0]), (0x81, 1, 3))

    def test_def_orders_defence(self):
        menu = Menu()
        menu.m[0xC8DA] = 1
        menu.press(A)
        menu.m[0xC8DC] = 3
        menu.press(A)
        menu.m[0xC8DE] = 2  # DEF
        menu.press(A)
        s = menu.state()
        self.assertEqual((s['action'], s['ready'][0], s['slot']), (0x8D, 1, 1))

    def test_the_arena_keeps_the_grid_and_relabels_command(self):
        for arena, row in ((False, '96908b8b918f95e0'), (True, '8f90e0d6e3e0d698')):
            menu = Menu(arena)
            menu.m[0xC8DA] = 1
            menu.press(A)
            self.assertEqual(menu.state()['plan'], 4, 'PLAN opens the tactic list')
            # Tile row 16 of the list: COMMAND, or `$4567` (NO SP SK).
            self.assertEqual(bytes(menu.m[0xC702:0xC70A]).hex(), row)


if __name__ == '__main__':
    unittest.main()
