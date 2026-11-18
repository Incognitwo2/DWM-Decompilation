#!/usr/bin/env python3
"""Disassemble a bounded region of the supplied Game Boy ROM (SM83 CPU).

This is a linear listing: data and alternate instruction entry points require
manual interpretation. It neither executes the ROM nor infers code boundaries.
"""
import argparse
from pathlib import Path

REG = ("b", "c", "d", "e", "h", "l", "[hl]", "a")
PAIR = ("bc", "de", "hl", "sp")
STACK = ("bc", "de", "hl", "af")
COND = ("nz", "z", "nc", "c")
ALU = ("add a,", "adc a,", "sub", "sbc a,", "and", "xor", "or", "cp")


def instruction(data, pc):
    at = pc

    def byte():
        nonlocal at
        if at >= len(data):
            raise ValueError("truncated instruction")
        value = data[at]
        at += 1
        return value

    def imm8():
        return f"${byte():02X}"

    def imm16():
        low = byte()
        return f"${low | (byte() << 8):04X}"

    def relative():
        value = byte()
        return f"${(at + (value if value < 128 else value - 256)) & 65535:04X}"

    op = byte()
    x, y, z = op >> 6, (op >> 3) & 7, op & 7
    p, q = y >> 1, y & 1
    text = f"db ${op:02X} ; invalid SM83 opcode"
    if x == 0:
        if z == 0:
            if y == 0: text = "nop"
            elif y == 1: text = f"ld [{imm16()}],sp"
            elif y == 2: text = f"stop {imm8()}"
            elif y == 3: text = f"jr {relative()}"
            else: text = f"jr {COND[y - 4]},{relative()}"
        elif z == 1:
            text = f"add hl,{PAIR[p]}" if q else f"ld {PAIR[p]},{imm16()}"
        elif z == 2:
            target = ("bc", "de", "hl+", "hl-")[p]
            text = f"ld a,[{target}]" if q else f"ld [{target}],a"
        elif z == 3: text = f"{'dec' if q else 'inc'} {PAIR[p]}"
        elif z == 4: text = f"inc {REG[y]}"
        elif z == 5: text = f"dec {REG[y]}"
        elif z == 6: text = f"ld {REG[y]},{imm8()}"
        else: text = ("rlca", "rrca", "rla", "rra", "daa", "cpl", "scf", "ccf")[y]
    elif x == 1:
        text = "halt" if op == 0x76 else f"ld {REG[y]},{REG[z]}"
    elif x == 2:
        text = f"{ALU[y]} {REG[z]}"
    elif z == 0:
        if y < 4: text = f"ret {COND[y]}"
        elif y == 4: text = f"ldh [{imm8()}],a"
        elif y == 5: text = f"add sp,{imm8()}"
        elif y == 6: text = f"ldh a,[{imm8()}]"
        else: text = f"ld hl,sp+{imm8()}"
    elif z == 1:
        if not q: text = f"pop {STACK[p]}"
        else: text = ("ret", "reti", "jp hl", "ld sp,hl")[p]
    elif z == 2:
        if y < 4: text = f"jp {COND[y]},{imm16()}"
        elif y == 4: text = "ld [$FF00+c],a"
        elif y == 5: text = f"ld [{imm16()}],a"
        elif y == 6: text = "ld a,[$FF00+c]"
        else: text = f"ld a,[{imm16()}]"
    elif z == 3:
        if y == 0: text = f"jp {imm16()}"
        elif y == 1:
            cb = byte()
            group, bit, reg = cb >> 6, (cb >> 3) & 7, REG[cb & 7]
            if group == 0: text = f"{('rlc','rrc','rl','rr','sla','sra','swap','srl')[bit]} {reg}"
            else: text = f"{('bit','res','set')[group - 1]} {bit},{reg}"
        elif y == 6: text = "di"
        elif y == 7: text = "ei"
    elif z == 4:
        if y < 4: text = f"call {COND[y]},{imm16()}"
    elif z == 5:
        if not q: text = f"push {STACK[p]}"
        elif p == 0: text = f"call {imm16()}"
    elif z == 6: text = f"{ALU[y]} {imm8()}"
    else: text = f"rst ${y * 8:02X}"
    return at, text


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rom", type=Path)
    parser.add_argument("--bank", type=lambda s: int(s, 0), required=True)
    parser.add_argument("--start", type=lambda s: int(s, 0), required=True)
    parser.add_argument("--length", type=lambda s: int(s, 0), default=128)
    args = parser.parse_args()
    rom = args.rom.read_bytes()
    start, bank = args.start, args.bank
    low, high = (0, 0x4000) if bank == 0 else (0x4000, 0x8000)
    if bank < 0 or bank >= len(rom) // 0x4000 or not low <= start < high or not 0 < args.length <= high - start:
        parser.error("requested region must fit inside a ROM bank")
    # Index by CPU address so relative branch targets in the listing are correct.
    data = bytes(low) + rom[bank * 0x4000:(bank + 1) * 0x4000]
    end = start + args.length
    while start < end:
        try:
            next_pc, text = instruction(data[:end], start)
        except ValueError:
            print(f"{bank:02X}:{start:04X}  {data[start:end].hex(' '):<9} ; truncated instruction")
            break
        print(f"{bank:02X}:{start:04X}  {data[start:next_pc].hex(' '):<9} {text}")
        start = next_pc


if __name__ == "__main__":
    main()
