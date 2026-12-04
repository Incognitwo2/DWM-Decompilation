"""Run the cartridge's battle code on the full CPU and log RNG calls."""
import sys
from pathlib import Path
from typing import Callable
ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tools'))
from sm83 import Gbc

ROM = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()
SENTINEL = 0xFEA0  # the unusable region after OAM: never executed


class Battle:
    def __init__(self, seed=0x1234):
        g = self.g = Gbc(ROM)
        g.mem[0xFFFF] = 0
        g.ime = False
        g.sp = 0xDFF0
        g.mem[0xC899], g.mem[0xC89A] = seed >> 8, seed & 255
        self.log = []
        self.text = []
        self.far_stubs = {0x4C00: self._text}
        g.hooks[0x12D0] = self._rng
        g.hooks[0x0010] = self._far
        g.hooks[0x1B2C] = self._ret  # sound request
        g.hooks[0xFF80] = self._ret  # OAM DMA, copied to HRAM at boot

    def _ret(self, g):
        g.pc = g.pop()
        return 1

    def _rng(self, g):
        ret = g.mem[g.sp] | g.mem[g.sp + 1] << 8
        site = ret - 3
        if site in (0x4E39, 0x4E4E, 0x555F, 0x5574, 0x7F33, 0x7F49, 0x5C44, 0x5C29):
            # A bank wrapper (`$53:$4E33`, `$52:$5559`, `$57:$7F2C`,
            # `$58:$5C3E`): name its caller instead.
            outer = g.mem[g.sp + 2] | g.mem[g.sp + 3] << 8
            if site in (0x7F33, 0x7F49):  # `$7F2C` pushes bc first
                outer = g.mem[g.sp + 4] | g.mem[g.sp + 5] << 8
            site = outer - 3
        self.log.append((g.rom_bank if site >= 0x4000 else 0, site))
        return None

    def _text(self, g):
        self.text.append(g.mem[0xC823] | g.mem[0xC822] << 8)

    def _far(self, g):
        hl = g.h << 8 | g.l
        stub = self.far_stubs.get(hl)
        if stub is None:
            return None
        stub(g)
        g.pc = g.pop()
        return 1

    def call(self, bank, addr, budget=3_000_000):
        g = self.g
        if addr >= 0x4000:
            g.select_rom(bank)
        g.push(SENTINEL)
        g.pc = addr
        from sm83 import DOTS_PER_FRAME, DOTS_PER_LINE
        for _ in range(budget):
            if g.pc == SENTINEL:
                return
            if g.ei_pending and g.mem[g.pc] != 0xFB:
                g.ime, g.ei_pending = True, False
            mc = g.step()
            g.cycles += mc * (2 if g.double else 4)
            if g.cycles >= 144 * DOTS_PER_LINE and not g.vblank_taken:
                g.vblank_taken = True
                g.mem[0xFF0F] |= 1
            if g.cycles >= DOTS_PER_FRAME:
                g.cycles -= DOTS_PER_FRAME
                g.vblank_taken = False
                g.frame += 1
            if g.mem[0xFF0F] & g.mem[0xFFFF] & 1 and g.ime:
                g.interrupt(0x40, 1)
        raise RuntimeError(f'budget at {g.rom_bank:02X}:{g.pc:04X}')

    def far(self, bank, entry, budget=3_000_000):
        g = self.g
        g.h, g.l = bank, entry
        self.call(0, 0x0010, budget)

    def create(self, slot, enemy_id):
        m = self.g.mem
        m[0xDA12], m[0xDA13], m[0xDA14] = enemy_id & 255, enemy_id >> 8, slot
        self.far(0x14, 0x02)


if __name__ == '__main__':
    b = Battle()
    b.create(0, 1)
    m = b.g.mem
    print('record', m[0xCAC1:0xCAC1 + 0x40].hex())
    print('rng calls', len(b.log), b.log[:8])


def setup(party, enemies, seed=0x1234):
    """party: enemy-table ids created as roster slots 0..; enemies: ids."""
    b = Battle(seed)
    m = b.g.mem
    for slot, eid in enumerate(party):
        b.create(slot, eid)
        m[0xCA8E + slot] = slot
    m[0xCA8D] = len(party)
    m[0xDA02] = len(enemies) - 1
    for k, eid in enumerate(enemies):
        m[0xDA03 + 2 * k], m[0xDA04 + 2 * k] = eid & 255, eid >> 8
    b.log.clear()
    b.far(0x51, 0x00)
    return b


def command_phase(b, orders, limit=200):
    """orders: {slot: (action, target)} under COMMAND; opponents use the AI."""
    m = b.g.mem
    m[0xD9ED] = m[0xD9EE] = m[0xDB88] = 0
    m[0xC8DA] = 0x81
    for slot in range(8):
        m[0xDD13 + slot] = 0
    for slot, (action, target) in orders.items():
        m[0xDCEC + 2 * slot], m[0xDCED + 2 * slot] = action, target
        m[0xDD13 + slot] = 1
        m[0xDD03 + slot] = 3
    for slot in range(4, 4 + m[0xDB75]):
        m[0xDCEC + 2 * slot] = m[0xDCED + 2 * slot] = 0xFF
        m[0xDD13 + slot] = 1
    for _ in range(limit):
        b.far(0x58, 0x00)
        if m[0xD9ED] == 5:
            return
    raise RuntimeError(f'command phase stuck at D9ED {m[0xD9ED]}')


def play_round(b, orders, frames=3000, trace=False, *, after_step: Callable[[Battle], None] | None = None):
    """Run menu orders to the next menu, optionally calling back after each update."""
    m = b.g.mem
    # The round start (`$D9EC` = 3, `$50:$5FC1`) runs first; the menu (4) is
    # replaced by the orders below.
    m[0xD9EC] = 3
    b.call(0x50, 0x5F2F)
    # `$DB76`: the opening raises the round counter to 1 before the first
    # menu round (it stays 0 only in a surprise opening round).
    m[0xDB76] = max(m[0xDB76], 1)
    m[0xD9ED] = m[0xD9EE] = m[0xDB88] = 0
    m[0xC8DA] = 0x81
    for slot in range(8):
        m[0xDD13 + slot] = 0
    for slot, (action, target) in orders.items():
        m[0xDCEC + 2 * slot], m[0xDCED + 2 * slot] = action, target
        m[0xDD13 + slot] = 1
        m[0xDD03 + slot] = 3
    for slot in range(4, 4 + m[0xDB75]):
        m[0xDCEC + 2 * slot] = m[0xDCED + 2 * slot] = 0xFF
        m[0xDD13 + slot] = 1
    m[0xD9EC] = 5
    states = []
    for _ in range(frames):
        # Text is stubbed: its window always reports done.
        m[0xDD80] = m[0xDD9A] = 0xFF
        m[0xC825] = 0
        b.call(0x50, 0x5F2F)
        if after_step is not None:
            after_step(b)
        s = (m[0xD9EC], m[0xD9ED], m[0xD9EE])
        if not states or states[-1] != s:
            states.append(s)
            if trace:
                print('state', s, 'rng so far', len(b.log))
        if m[0xD9EC] in (3, 4) and len(states) > 2:
            break
    return states
