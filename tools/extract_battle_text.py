#!/usr/bin/env python3
"""Extract battle message templates (bank $4C) and per-action announcements.

Bank $4C entry 0 (`$42D1`) prints message `$C823` from page `$C822` through
the page table at `$4C:$4009` (`ld de,$4009; call $05B6`). Templates keep
the `$F9` placeholders: `{0}` (argument 0, the subject), `{1}` (`$10`, a
number or second name) and `{2}` (`$20`, the other monster); `{hero}` is
`$F6`. Line and box breaks become single spaces; pacing codes are dropped.

`$58:$5806` maps each action id to the announcement message the turn opens
with (`$53:$57E6`, written to `$DB4C`).
"""
import argparse
import hashlib
import json
from pathlib import Path

from extract_graphics import offset, word
from extract_story import CHARMAP

CANONICAL_MD5 = '1ca6579359f21d8e27b446f865bf6b83'
TEXT_BANK = 0x4C
PAGE_TABLE = 0x4009
PAGE_SIZE = 256
ANNOUNCE_BANK = 0x58
ANNOUNCE_TABLE = 0x5806
ACTION_COUNT = 0xDC
ARGUMENTS = {0x00: '{0}', 0x10: '{1}', 0x20: '{2}'}


def decode(rom: bytes, address: int) -> tuple[str, int]:
    """Decode one template; return it and its encoded length (with `$F0`)."""
    at = offset(TEXT_BANK, address)
    start = at
    out: list[str] = []
    for _ in range(512):
        value = rom[at]
        at += 1
        if value == 0xF0:
            break
        if value in CHARMAP:
            out.append(CHARMAP[value])
        elif value in (0xEE, 0xF1, 0xF2, 0xF3, 0xFA):
            out.append(' ')
        elif value == 0xF9:
            argument = rom[at]
            at += 1
            if argument not in ARGUMENTS:
                raise ValueError(f'Unknown $F9 argument {argument:02X} at {address:04X}')
            out.append(ARGUMENTS[argument])
        elif value == 0xF6:
            out.append('{hero}')
        elif value == 0xFC:
            at += 1
        elif value in (0xEC, 0xED, 0xF7):
            pass
        else:
            raise ValueError(f'Unknown battle text code {value:02X} at {address:04X}')
    else:
        raise ValueError(f'Unterminated battle text at {address:04X}')
    return ' '.join(''.join(out).split()), at - start


def extract(rom: bytes) -> dict:
    if hashlib.md5(rom).hexdigest() != CANONICAL_MD5:
        raise ValueError('Expected the canonical USA Dragon Warrior Monsters ROM')
    table = word(rom, TEXT_BANK, PAGE_TABLE)
    messages = []
    for index in range(PAGE_SIZE):
        address = word(rom, TEXT_BANK, table + index * 2)
        text, length = decode(rom, address)
        # Round trip: the template's byte span must stay inside the bank.
        if not (0x4000 <= address and address + length <= 0x8000):
            raise ValueError(f'Message {index:02X} leaves bank $4C')
        messages.append(text)
    base = offset(ANNOUNCE_BANK, ANNOUNCE_TABLE)
    announcements = list(rom[base:base + ACTION_COUNT])
    if announcements[0x3A] != 0x22 or announcements[0x9B] != 0x57:
        raise ValueError('Announcement table does not match $58:$5806')
    return {
        'source': {'messages': {'bank': TEXT_BANK, 'page_table': hex(PAGE_TABLE), 'page': 0},
                   'announcements': {'bank': ANNOUNCE_BANK, 'address': hex(ANNOUNCE_TABLE)}},
        'messages': messages,
        'announcements': announcements,
    }


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('rom', type=Path)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    data = extract(args.rom.read_bytes())
    args.output.write_text(json.dumps(data, indent=1) + '\n')


if __name__ == '__main__':
    main()
