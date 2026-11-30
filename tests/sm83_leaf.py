"""Small, test-only SM83 interpreter for bounded arithmetic ROM routines.

Unsupported instructions fail explicitly. This is an oracle for translated
arithmetic, not a game runtime. Division and fixed-RNG setup are external calls.
"""

class LeafCpu:
    def __init__(self, rom, bank):
        self.mem = bytearray(65536)
        self.mem[:0x4000] = rom[:0x4000]
        self.mem[0x4000:0x8000] = rom[bank * 0x4000:(bank + 1) * 0x4000]
        self.reg = [0] * 8
        self.zero = self.carry = False
        self.stack = []
        self.stubs = {}

    def pair(self, p):
        indices = ((0, 1), (2, 3), (4, 5), (7, 6))
        if p == 3:
            return self.reg[7] << 8 | int(self.zero) << 7 | int(self.carry) << 4
        h, l = indices[p]
        return (self.reg[h] << 8) | self.reg[l]

    def set_pair(self, p, value):
        if p == 3:
            self.reg[7] = value >> 8 & 255
            self.zero, self.carry = bool(value & 128), bool(value & 16)
            return
        h, l = ((0, 1), (2, 3), (4, 5), (7, 6))[p]
        self.reg[h], self.reg[l] = (value >> 8) & 255, value & 255

    def read(self, reg):
        return self.mem[self.pair(2)] if reg == 6 else self.reg[reg]

    def write(self, reg, value):
        if reg == 6:
            self.mem[self.pair(2)] = value & 255
        else:
            self.reg[reg] = value & 255

    def word(self, at):
        return self.mem[at] | self.mem[at + 1] << 8

    def set_word(self, at, value):
        self.mem[at], self.mem[at + 1] = value & 255, value >> 8 & 255

    def condition(self, code):
        return (not self.zero, self.zero, not self.carry, self.carry)[code]

    def alu(self, group, value):
        a = self.reg[7]
        old_carry = int(self.carry)
        if group <= 1:
            result = a + value + (old_carry if group == 1 else 0)
            self.carry = result > 255
        elif group in (2, 3, 7):
            result = a - value - (old_carry if group == 3 else 0)
            self.carry = result < 0
        else:
            result = (a & value, a ^ value, a | value)[group - 4]
            self.carry = False
        self.zero = (result & 255) == 0
        if group != 7:
            self.reg[7] = result & 255

    def run(self, start, budget=5000):
        pc = start
        self.stack = [0xFFFF]
        for _ in range(budget):
            if pc == 0xFFFF:
                return
            if pc in self.stubs:
                self.stubs[pc](self)
                pc = self.stack.pop()
                continue
            op = self.mem[pc]
            pc += 1
            if op == 0x37:
                self.carry = True
            elif op == 0x3F:
                self.carry = not self.carry
            elif op == 0xC9:
                pc = self.stack.pop()
            elif op in (0xC0, 0xC8, 0xD0, 0xD8):
                if self.condition((op - 0xC0) // 8):
                    pc = self.stack.pop()
            elif op & 0xC7 == 0xC7:
                self.stack.append(pc)
                pc = op & 0x38
            elif op in (0xC4, 0xCC, 0xD4, 0xDC):
                target = self.word(pc)
                pc += 2
                if self.condition((op - 0xC4) // 8):
                    self.stack.append(pc)
                    pc = target
            elif op == 0xCD:
                target = self.word(pc)
                self.stack.append(pc + 2)
                pc = target
            elif op in (0xC2, 0xCA, 0xD2, 0xDA):
                target = self.word(pc)
                pc += 2
                if self.condition((op - 0xC2) // 8):
                    pc = target
            elif op == 0xC3:
                pc = self.word(pc)
            elif op == 0xE9:
                pc = self.pair(2)
            elif op in (0x18, 0x20, 0x28, 0x30, 0x38):
                offset = self.mem[pc]
                pc += 1
                if op == 0x18 or self.condition((op - 0x20) // 8):
                    pc = (pc + (offset if offset < 128 else offset - 256)) & 65535
            elif 0x40 <= op <= 0x7F and op != 0x76:
                self.write((op >> 3) & 7, self.read(op & 7))
            elif 0x80 <= op <= 0xBF:
                self.alu((op >> 3) & 7, self.read(op & 7))
            elif op & 0xC7 == 0x06:
                self.write((op >> 3) & 7, self.mem[pc])
                pc += 1
            elif op & 0xCF == 0x01:
                self.set_pair((op >> 4) & 3, self.word(pc))
                pc += 2
            elif op & 0xCF == 0x09:
                result = self.pair(2) + self.pair((op >> 4) & 3)
                self.set_pair(2, result)
                self.carry = result > 65535
            elif op & 0xC7 in (0x04, 0x05):
                reg = (op >> 3) & 7
                value = (self.read(reg) + (1 if op & 7 == 4 else -1)) & 255
                self.write(reg, value)
                self.zero = value == 0
            elif op & 0xCF in (0x03, 0x0B):
                pair = (op >> 4) & 3
                self.set_pair(pair, self.pair(pair) + (1 if op & 15 == 3 else -1))
            elif op & 0xCF == 0xC5:
                self.stack.append(self.pair((op >> 4) & 3))
            elif op & 0xCF == 0xC1:
                self.set_pair((op >> 4) & 3, self.stack.pop())
            elif op in (0xEA, 0xFA):
                address = self.word(pc)
                pc += 2
                if op == 0xFA: self.reg[7] = self.mem[address]
                else: self.mem[address] = self.reg[7]
            elif op in (0xE0, 0xF0):
                address = 0xFF00 + self.mem[pc]
                pc += 1
                if op == 0xF0: self.reg[7] = self.mem[address]
                else: self.mem[address] = self.reg[7]
            elif op == 0x17:
                value=self.reg[7]
                self.reg[7]=((value<<1)|int(self.carry))&255
                self.zero,self.carry=False,bool(value&128)
            elif op == 0x1F:
                value=self.reg[7]
                self.reg[7]=(value>>1)|(int(self.carry)<<7)
                self.zero,self.carry=False,bool(value&1)
            elif op == 0x0F:
                value=self.reg[7]
                self.reg[7]=(value>>1)|((value&1)<<7)
                self.zero,self.carry=False,bool(value&1)
            elif op == 0x07:
                value=self.reg[7]
                self.reg[7]=((value<<1)|(value>>7))&255
                self.zero,self.carry=False,bool(value&128)
            elif op == 0x2F:
                self.reg[7] ^= 255
            elif op in (0x00, 0xF3, 0xFB):
                pass  # nop, di, ei: no interrupts run in the oracle
            elif op in (0xE2, 0xF2):
                address = 0xFF00 + self.reg[1]
                if op == 0xF2: self.reg[7] = self.mem[address]
                else: self.mem[address] = self.reg[7]
            elif op in (0x02, 0x12):
                self.mem[self.pair(0 if op == 0x02 else 1)] = self.reg[7]
            elif op in (0x0A, 0x1A):
                self.reg[7] = self.mem[self.pair(0 if op == 0x0A else 1)]
            elif op in (0x22, 0x2A, 0x32, 0x3A):
                address = self.pair(2)
                if op in (0x2A, 0x3A): self.reg[7] = self.mem[address]
                else: self.mem[address] = self.reg[7]
                self.set_pair(2, address + (1 if op in (0x22, 0x2A) else -1))
            elif op & 0xC7 == 0xC6:
                self.alu((op >> 3) & 7, self.mem[pc])
                pc += 1
            elif op == 0xCB:
                cb = self.mem[pc]
                pc += 1
                reg, group, bit = cb & 7, cb >> 6, cb >> 3 & 7
                value = self.read(reg)
                if group == 1:
                    self.zero = not (value & (1 << bit))
                elif group in (2, 3):
                    self.write(reg, value & ~(1 << bit) if group == 2 else value | (1 << bit))
                elif group == 0 and bit in (0, 1):
                    # rlc / rrc
                    result = ((value << 1) | (value >> 7)) & 255 if bit == 0 else (value >> 1) | ((value & 1) << 7)
                    self.carry = bool(value & (128 if bit == 0 else 1))
                    self.write(reg, result)
                    self.zero = result == 0
                elif group == 0 and bit in (2, 4):
                    old_carry = int(self.carry)
                    self.carry = bool(value & 128)
                    result = ((value << 1) | (old_carry if bit == 2 else 0)) & 255
                    self.write(reg, result)
                    self.zero = result == 0
                elif group == 0 and bit in (3, 7):
                    old_carry = int(self.carry)
                    self.carry = bool(value & 1)
                    result = (value >> 1) | (old_carry << 7 if bit == 3 else 0)
                    self.write(reg, result)
                    self.zero = result == 0
                elif group == 0 and bit == 5:
                    # sra keeps bit 7
                    self.carry = bool(value & 1)
                    result = (value >> 1) | (value & 128)
                    self.write(reg, result)
                    self.zero = result == 0
                elif group == 0 and bit == 6:
                    result = ((value << 4) | (value >> 4)) & 255
                    self.write(reg, result)
                    self.zero, self.carry = result == 0, False
                else:
                    raise ValueError(f"Unsupported CB instruction {cb:02X}")
            else:
                raise ValueError(f"Unsupported instruction {op:02X} at {pc - 1:04X}")
        raise ValueError("ROM arithmetic routine exceeded execution budget")
