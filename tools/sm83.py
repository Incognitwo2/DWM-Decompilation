"""A headless Game Boy Color CPU for timing oracles.

It runs the cartridge from reset with MBC5 banking, both VRAM banks, the eight
WRAM banks, cartridge RAM, CGB palette RAM, OAM DMA, the joypad and the
VBlank interrupt, counting machine cycles so the frame (70,224 dots, twice as
many CPU cycles in double speed) and LY follow the CPU. There is no PPU or
APU output: the oracle reads RAM, so pictures and sound are left to the
port's own renderer and the recorded requests.

The main loop's idle pass (ROM0 `$02DB`, stepping the generator `$12D0`) is
fast-forwarded to the next VBlank with the same number of generator steps.
"""
import sys

DOTS_PER_FRAME = 70224
DOTS_PER_LINE = 456

# Machine cycles per opcode (branch not taken); taken branches add below.
CYCLES = [
    1, 3, 2, 2, 1, 1, 2, 1, 5, 2, 2, 2, 1, 1, 2, 1,
    1, 3, 2, 2, 1, 1, 2, 1, 3, 2, 2, 2, 1, 1, 2, 1,
    2, 3, 2, 2, 1, 1, 2, 1, 2, 2, 2, 2, 1, 1, 2, 1,
    2, 3, 2, 2, 3, 3, 3, 1, 2, 2, 2, 2, 1, 1, 2, 1,
] + [1] * 64 + [1] * 64 + [
    2, 3, 3, 4, 3, 4, 2, 4, 2, 4, 3, 2, 3, 6, 2, 4,
    2, 3, 3, 1, 3, 4, 2, 4, 2, 4, 3, 1, 3, 1, 2, 4,
    3, 3, 2, 1, 1, 4, 2, 4, 4, 1, 4, 1, 1, 1, 2, 4,
    3, 3, 2, 1, 1, 4, 2, 4, 3, 2, 4, 1, 1, 1, 2, 4,
]
for _op in range(0x40, 0x80):
    if _op & 7 == 6 or _op & 0x38 == 0x30:
        CYCLES[_op] = 2
for _op in range(0x80, 0xC0):
    if _op & 7 == 6:
        CYCLES[_op] = 2
CYCLES[0x76] = 1
CYCLES[0x18] = 2  # jr: the taken branch adds one
CYCLES[0xCB] = 0  # the prefixed instruction counts its own cycles


class Halted(Exception):
    pass


class Gbc:
    def __init__(self, rom):
        self.rom = rom
        self.mem = bytearray(0x10000)
        self.mem[:0x8000] = rom[:0x8000]
        self.rom_bank = 1
        self.vram = [bytearray(0x2000), bytearray(0x2000)]
        self.vbk = 0
        self.wram = [bytearray(0x1000) for _ in range(8)]
        self.svbk = 1
        self.sram = [bytearray(0x2000) for _ in range(16)]
        self.sram_bank = 0
        self.bg_palette = bytearray(64)
        self.obj_palette = bytearray(64)
        self.a = 0x11
        self.f = 0x80
        self.b = self.c = self.d = self.e = self.h = self.l = 0
        self.sp = 0xFFFE
        self.pc = 0x100
        self.ime = False
        self.ei_pending = False
        self.halted = False
        self.double = False
        self.cycles = 0  # dots into the current frame
        self.frame = 0
        self.buttons = 0  # bit 0-3: A B Select Start, 4-7: R L U D
        self.hooks = {}
        self.writes = None
        self.idle_skip = True

    # Memory.
    def read(self, addr):
        if addr < 0xFF00:
            return self.mem[addr]
        return self.io_read(addr)

    def io_read(self, addr):
        mem = self.mem
        if addr == 0xFF00:
            p1 = mem[0xFF00]
            low = 0x0F
            if not p1 & 0x20:
                low &= ~self.buttons & 0x0F
            if not p1 & 0x10:
                low &= ~(self.buttons >> 4) & 0x0F
            return 0xC0 | (p1 & 0x30) | low
        if addr == 0xFF44:
            return self.ly()
        if addr == 0xFF41:
            ly = self.ly()
            if not mem[0xFF40] & 0x80:
                mode = 0
            elif ly >= 144:
                mode = 1
            else:
                dot = self.cycles % DOTS_PER_LINE
                mode = 2 if dot < 80 else 3 if dot < 252 else 0
            return 0x80 | (mem[0xFF41] & 0x78) | (4 if ly == mem[0xFF45] else 0) | mode
        if addr == 0xFF4D:
            return (0x80 if self.double else 0) | (mem[0xFF4D] & 1) | 0x7E
        if addr == 0xFF69:
            return self.bg_palette[mem[0xFF68] & 0x3F]
        if addr == 0xFF6B:
            return self.obj_palette[mem[0xFF6A] & 0x3F]
        return mem[addr]

    def ly(self):
        if not self.mem[0xFF40] & 0x80:
            return 0
        return (self.cycles // DOTS_PER_LINE) % 154

    def write(self, addr, value):
        mem = self.mem
        if 0x8000 <= addr < 0xFF00:
            if self.writes is not None and addr < 0xA000:
                self.writes.append((self.vbk, addr, value))
            if 0xA000 <= addr < 0xC000:
                self.sram[self.sram_bank][addr - 0xA000] = value
            mem[addr] = value
            if 0xE000 <= addr < 0xFE00:
                mem[addr - 0x2000] = value
            return
        if addr < 0x8000:
            if 0x2000 <= addr < 0x3000:
                self.select_rom(value | (self.rom_bank & 0x100))
            elif 0x3000 <= addr < 0x4000:
                self.select_rom((self.rom_bank & 0xFF) | (value & 1) << 8)
            elif 0x4000 <= addr < 0x6000:
                self.select_sram(value & 0x0F)
            return
        self.io_write(addr, value)

    def select_rom(self, bank):
        bank %= len(self.rom) // 0x4000
        if bank != self.rom_bank:
            self.rom_bank = bank
            self.mem[0x4000:0x8000] = self.rom[bank * 0x4000:(bank + 1) * 0x4000]

    def select_sram(self, bank):
        if bank != self.sram_bank:
            self.sram[self.sram_bank][:] = self.mem[0xA000:0xC000]
            self.sram_bank = bank
            self.mem[0xA000:0xC000] = self.sram[bank]

    def io_write(self, addr, value):
        mem = self.mem
        if addr == 0xFF4F:
            bank = value & 1
            if bank != self.vbk:
                self.vram[self.vbk][:] = mem[0x8000:0xA000]
                self.vbk = bank
                mem[0x8000:0xA000] = self.vram[bank]
            mem[addr] = value | 0xFE
            return
        if addr == 0xFF70:
            bank = (value & 7) or 1
            if bank != self.svbk:
                self.wram[self.svbk][:] = mem[0xD000:0xE000]
                self.svbk = bank
                mem[0xD000:0xE000] = self.wram[bank]
            mem[addr] = value
            return
        if addr == 0xFF46:
            source = value << 8
            mem[0xFE00:0xFEA0] = bytes(self.read(source + i) for i in range(0xA0))
            mem[addr] = value
            return
        if addr == 0xFF69:
            index = mem[0xFF68]
            self.bg_palette[index & 0x3F] = value
            if index & 0x80:
                mem[0xFF68] = 0x80 | ((index + 1) & 0x3F)
            return
        if addr == 0xFF6B:
            index = mem[0xFF6A]
            self.obj_palette[index & 0x3F] = value
            if index & 0x80:
                mem[0xFF6A] = 0x80 | ((index + 1) & 0x3F)
            return
        if addr == 0xFF44:
            return
        if addr == 0xFF40 and not value & 0x80:
            self.cycles = 0
        mem[addr] = value

    def vram_bank(self, bank):
        if bank == self.vbk:
            return bytes(self.mem[0x8000:0xA000])
        return bytes(self.vram[bank])

    def wram_bank(self, bank):
        if bank == self.svbk:
            return bytes(self.mem[0xD000:0xE000])
        return bytes(self.wram[bank])

    def word(self, addr):
        return self.read(addr) | self.read(addr + 1) << 8

    # Registers.
    def push(self, value):
        self.sp = (self.sp - 1) & 0xFFFF
        self.write(self.sp, value >> 8)
        self.sp = (self.sp - 1) & 0xFFFF
        self.write(self.sp, value & 0xFF)

    def pop(self):
        value = self.read(self.sp) | self.read((self.sp + 1) & 0xFFFF) << 8
        self.sp = (self.sp + 2) & 0xFFFF
        return value

    def get_r(self, i):
        if i == 7:
            return self.a
        if i == 6:
            return self.read(self.h << 8 | self.l)
        return (self.b, self.c, self.d, self.e, self.h, self.l)[i]

    def set_r(self, i, v):
        if i == 7:
            self.a = v
        elif i == 6:
            self.write(self.h << 8 | self.l, v)
        elif i == 0:
            self.b = v
        elif i == 1:
            self.c = v
        elif i == 2:
            self.d = v
        elif i == 3:
            self.e = v
        elif i == 4:
            self.h = v
        else:
            self.l = v

    def get_rr(self, i):
        if i == 0:
            return self.b << 8 | self.c
        if i == 1:
            return self.d << 8 | self.e
        if i == 2:
            return self.h << 8 | self.l
        return self.sp

    def set_rr(self, i, v):
        if i == 0:
            self.b, self.c = v >> 8 & 0xFF, v & 0xFF
        elif i == 1:
            self.d, self.e = v >> 8 & 0xFF, v & 0xFF
        elif i == 2:
            self.h, self.l = v >> 8 & 0xFF, v & 0xFF
        else:
            self.sp = v & 0xFFFF

    def cond(self, i):
        f = self.f
        if i == 0:
            return not f & 0x80
        if i == 1:
            return bool(f & 0x80)
        if i == 2:
            return not f & 0x10
        return bool(f & 0x10)

    def alu(self, group, v):
        a = self.a
        if group == 0 or group == 1:
            carry = 1 if group == 1 and self.f & 0x10 else 0
            r = a + v + carry
            self.f = (0 if r & 0xFF else 0x80) | (0x20 if (a & 15) + (v & 15) + carry > 15 else 0) | (0x10 if r > 255 else 0)
            self.a = r & 0xFF
        elif group == 2 or group == 3 or group == 7:
            carry = 1 if group == 3 and self.f & 0x10 else 0
            r = a - v - carry
            self.f = 0x40 | (0 if r & 0xFF else 0x80) | (0x20 if (a & 15) - (v & 15) - carry < 0 else 0) | (0x10 if r < 0 else 0)
            if group != 7:
                self.a = r & 0xFF
        elif group == 4:
            self.a = a & v
            self.f = 0x20 | (0 if self.a else 0x80)
        elif group == 5:
            self.a = a ^ v
            self.f = 0 if self.a else 0x80
        else:
            self.a = a | v
            self.f = 0 if self.a else 0x80

    def fetch(self):
        v = self.read(self.pc)
        self.pc = (self.pc + 1) & 0xFFFF
        return v

    def fetch16(self):
        v = self.read(self.pc) | self.read((self.pc + 1) & 0xFFFF) << 8
        self.pc = (self.pc + 2) & 0xFFFF
        return v

    # Execution.
    def step(self):
        """Run one instruction (or a halted cycle); return machine cycles."""
        if self.halted:
            return 1
        pc = self.pc
        hook = self.hooks.get(pc)
        if hook is not None and hook(self) is not None:
            return 0
        op = self.fetch()
        m = CYCLES[op]
        if 0x40 <= op < 0x80:
            if op == 0x76:
                self.halted = True
            else:
                self.set_r(op >> 3 & 7, self.get_r(op & 7))
            return m
        if 0x80 <= op < 0xC0:
            self.alu(op >> 3 & 7, self.get_r(op & 7))
            return m
        x = op >> 6
        if x == 0:
            return m + self.step_low(op)
        return m + self.step_high(op)

    def step_low(self, op):
        z = op & 7
        y = op >> 3 & 7
        if z == 6:
            self.set_r(y, self.fetch())
        elif z == 4 or z == 5:
            v = self.get_r(y)
            if z == 4:
                r = (v + 1) & 0xFF
                self.f = (self.f & 0x10) | (0 if r else 0x80) | (0x20 if v & 15 == 15 else 0)
            else:
                r = (v - 1) & 0xFF
                self.f = (self.f & 0x10) | 0x40 | (0 if r else 0x80) | (0x20 if v & 15 == 0 else 0)
            self.set_r(y, r)
        elif z == 1:
            if y & 1:
                hl = self.get_rr(2)
                v = self.get_rr(y >> 1)
                r = hl + v
                self.f = (self.f & 0x80) | (0x20 if (hl & 0xFFF) + (v & 0xFFF) > 0xFFF else 0) | (0x10 if r > 0xFFFF else 0)
                self.set_rr(2, r & 0xFFFF)
            else:
                self.set_rr(y >> 1, self.fetch16())
        elif z == 3:
            p = y >> 1
            self.set_rr(p, (self.get_rr(p) + (-1 if y & 1 else 1)) & 0xFFFF)
        elif z == 2:
            p = y >> 1
            if p < 2:
                addr = self.get_rr(p)
            else:
                addr = self.get_rr(2)
                self.set_rr(2, (addr + (1 if p == 2 else -1)) & 0xFFFF)
            if y & 1:
                self.a = self.read(addr)
            else:
                self.write(addr, self.a)
        elif z == 0:
            if y == 0:
                pass
            elif y == 1:
                addr = self.fetch16()
                self.write(addr, self.sp & 0xFF)
                self.write((addr + 1) & 0xFFFF, self.sp >> 8)
            elif y == 2:
                self.fetch()
                if self.mem[0xFF4D] & 1:
                    self.double = not self.double
                    self.mem[0xFF4D] &= 0xFE
            else:
                offset = self.fetch()
                if y == 3 or self.cond(y - 4):
                    self.pc = (self.pc + (offset - 256 if offset > 127 else offset)) & 0xFFFF
                    return 1
        else:  # z == 7
            a, f = self.a, self.f
            if y == 0:
                self.a = (a << 1 | a >> 7) & 0xFF
                self.f = 0x10 if a & 0x80 else 0
            elif y == 1:
                self.a = (a >> 1 | (a & 1) << 7)
                self.f = 0x10 if a & 1 else 0
            elif y == 2:
                self.a = (a << 1 | (1 if f & 0x10 else 0)) & 0xFF
                self.f = 0x10 if a & 0x80 else 0
            elif y == 3:
                self.a = a >> 1 | (0x80 if f & 0x10 else 0)
                self.f = 0x10 if a & 1 else 0
            elif y == 4:
                if not f & 0x40:
                    if f & 0x10 or a > 0x99:
                        a += 0x60
                        f |= 0x10
                    if f & 0x20 or (a & 0x0F) > 9:
                        a += 6
                else:
                    if f & 0x10:
                        a -= 0x60
                    if f & 0x20:
                        a -= 6
                a &= 0xFF
                self.a = a
                self.f = (f & 0x50) | (0 if a else 0x80)
            elif y == 5:
                self.a = a ^ 0xFF
                self.f = f | 0x60
            elif y == 6:
                self.f = (f & 0x80) | 0x10
            else:
                self.f = (f & 0x80) | (0 if f & 0x10 else 0x10)
        return 0

    def step_high(self, op):
        z = op & 7
        y = op >> 3 & 7
        if op == 0xCD:
            target = self.fetch16()
            self.push(self.pc)
            self.pc = target
            return 0
        if op == 0xC9:
            self.pc = self.pop()
            return 0
        if z == 6:
            self.alu(y, self.fetch())
            return 0
        if z == 7:
            self.push(self.pc)
            self.pc = y * 8
            return 0
        if z == 5:
            self.push(self.get_rr(y >> 1) if y >> 1 != 3 else self.a << 8 | self.f)
            return 0
        if z == 1 and not y & 1:
            v = self.pop()
            if y >> 1 == 3:
                self.a, self.f = v >> 8, v & 0xF0
            else:
                self.set_rr(y >> 1, v)
            return 0
        if op == 0xC3:
            self.pc = self.fetch16()
            return 0
        if op in (0xC2, 0xCA, 0xD2, 0xDA):
            target = self.fetch16()
            if self.cond(y):
                self.pc = target
                return 1
            return 0
        if op in (0xC4, 0xCC, 0xD4, 0xDC):
            target = self.fetch16()
            if self.cond(y):
                self.push(self.pc)
                self.pc = target
                return 3
            return 0
        if op in (0xC0, 0xC8, 0xD0, 0xD8):
            if self.cond(y):
                self.pc = self.pop()
                return 3
            return 0
        if op == 0xCB:
            return self.step_cb(self.fetch())
        if op == 0xD9:
            self.pc = self.pop()
            self.ime = True
            return 0
        if op == 0xE9:
            self.pc = self.h << 8 | self.l
            return 0
        if op == 0xE0:
            self.write(0xFF00 | self.fetch(), self.a)
        elif op == 0xF0:
            self.a = self.read(0xFF00 | self.fetch())
        elif op == 0xE2:
            self.write(0xFF00 | self.c, self.a)
        elif op == 0xF2:
            self.a = self.read(0xFF00 | self.c)
        elif op == 0xEA:
            self.write(self.fetch16(), self.a)
        elif op == 0xFA:
            self.a = self.read(self.fetch16())
        elif op == 0xF3:
            self.ime = False
            self.ei_pending = False
        elif op == 0xFB:
            self.ei_pending = True
        elif op == 0xE8 or op == 0xF8:
            offset = self.fetch()
            signed = offset - 256 if offset > 127 else offset
            sp = self.sp
            self.f = (0x20 if (sp & 15) + (offset & 15) > 15 else 0) | (0x10 if (sp & 0xFF) + offset > 0xFF else 0)
            if op == 0xE8:
                self.sp = (sp + signed) & 0xFFFF
            else:
                self.set_rr(2, (sp + signed) & 0xFFFF)
        elif op == 0xF9:
            self.sp = self.get_rr(2)
        else:
            raise ValueError(f'Unsupported opcode {op:02X} at {self.pc - 1:04X} (bank {self.rom_bank:02X})')
        return 0

    def step_cb(self, cb):
        reg = cb & 7
        bit = cb >> 3 & 7
        group = cb >> 6
        v = self.get_r(reg)
        extra = 2 if reg != 6 else (3 if group == 1 else 4)
        if group == 1:
            self.f = (self.f & 0x10) | 0x20 | (0 if v & (1 << bit) else 0x80)
            return extra
        if group == 2:
            self.set_r(reg, v & ~(1 << bit))
            return extra
        if group == 3:
            self.set_r(reg, v | (1 << bit))
            return extra
        carry = 1 if self.f & 0x10 else 0
        if bit == 0:
            r, c = (v << 1 | v >> 7) & 0xFF, v >> 7
        elif bit == 1:
            r, c = v >> 1 | (v & 1) << 7, v & 1
        elif bit == 2:
            r, c = (v << 1 | carry) & 0xFF, v >> 7
        elif bit == 3:
            r, c = v >> 1 | carry << 7, v & 1
        elif bit == 4:
            r, c = (v << 1) & 0xFF, v >> 7
        elif bit == 5:
            r, c = v >> 1 | (v & 0x80), v & 1
        elif bit == 6:
            r, c = (v << 4 | v >> 4) & 0xFF, 0
        else:
            r, c = v >> 1, v & 1
        self.f = (0 if r else 0x80) | (0x10 if c else 0)
        self.set_r(reg, r)
        return extra

    def interrupt(self, vector, bit):
        self.ime = False
        self.halted = False
        self.mem[0xFF0F] &= ~bit & 0xFF
        self.push(self.pc)
        self.pc = vector
        self.cycles += 20

    def run_frame(self, budget=4_000_000):
        """Run until the next VBlank starts (LY 144), then take it."""
        scale = 1 if self.double else 2  # dots per machine cycle / 2
        for _ in range(budget):
            pc = self.pc
            if pc == 0x02DB and self.idle_skip and self.ime and not self.halted:
                self.skip_idle()
            if self.ei_pending and self.mem[pc] != 0xFB:
                self.ime = True
                self.ei_pending = False
            m = self.step()
            self.cycles += m * 4 if not self.double else m * 2
            if self.cycles >= 144 * DOTS_PER_LINE and not self.vblank_taken:
                self.vblank_taken = True
                self.mem[0xFF0F] |= 1
            if self.cycles >= DOTS_PER_FRAME:
                self.cycles -= DOTS_PER_FRAME
                self.vblank_taken = False
                self.frame += 1
            if self.mem[0xFF0F] & self.mem[0xFFFF] & 1:
                if self.ime:
                    self.interrupt(0x40, 1)
                    return
                self.halted = False
        del scale
        raise ValueError(f'No VBlank within the budget (pc {self.pc:04X}, bank {self.rom_bank:02X})')

    vblank_taken = False

    def skip_idle(self):
        """`$02DB`: `ld a,[C86C]; or a; call z,$12D0; ld a,[C88E]; or a;
        jr z,$02DB`, 4+1+6+(51 for `$12D0`)+4+1+3 machine cycles a pass."""
        mem = self.mem
        if mem[0xC86C] or mem[0xC88E]:
            return
        per_pass = 4 + 1 + 6 + 51 + 4 + 1 + 3
        dots = per_pass * (4 if not self.double else 2)
        target = 144 * DOTS_PER_LINE if not self.vblank_taken else DOTS_PER_FRAME + 144 * DOTS_PER_LINE
        passes = max(0, (target - self.cycles) // dots)
        if passes <= 1:
            return
        state = mem[0xC899] << 8 | mem[0xC89A]
        for _ in range(passes):
            state = (state * 5 + 0x1357) & 0xFFFF
        mem[0xC899], mem[0xC89A] = state >> 8, state & 0xFF
        self.a = mem[0xC88E]
        self.f = 0x80
        self.cycles += passes * dots
        if self.cycles >= DOTS_PER_FRAME:
            self.cycles -= DOTS_PER_FRAME
            self.vblank_taken = False
            self.frame += 1


if __name__ == '__main__':
    import time
    gbc = Gbc(open(sys.argv[1], 'rb').read())
    t = time.time()
    for n in range(int(sys.argv[2]) if len(sys.argv) > 2 else 300):
        gbc.run_frame()
    print(gbc.frame, f'{time.time() - t:.1f}s', hex(gbc.pc), gbc.mem[0xC88A], gbc.mem[0xC88B], gbc.mem[0xC88C])
