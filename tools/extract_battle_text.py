#!/usr/bin/env python3
"""Extract battle message templates (bank $4C) and per-action announcements.

Bank $4C entry 0 (`$42D1`) prints message `$C823` from page `$C822` through
the page table at `$4C:$4009` (`ld de,$4009; call $05B6`). Templates keep
the `$F9` placeholders: `{0}` (argument 0, the subject), `{1}` (`$10`, a
number or second name) and `{2}` (`$20`, the other monster); `{hero}` is
`$F6`. Line, window and wait codes become markers (see `decode`).

`$58:$5806` maps each action id to the announcement message the turn opens
with (`$53:$57E6`, written to `$DB4C`).

Page 1 (`$4C:$4215`, entries 0-`$26`, before the staff credits) holds the
feeding, veil and MP-shortage lines. Bank `$41`'s text table (`$41:$4007`)
holds the post-battle results on its page `$0B` (experience, level-ups,
learned skills, joining) and loose lines such as `$97` (the party is wiped
out) and `$C3`/`$C4` (win/lose).
"""
import argparse
import hashlib
import json
from pathlib import Path

from atomic_output import validate_output_path, write_text_atomic
from extract_monsters import read_rom_input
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
PAGE1_COUNT = 0x27
PAGE2_COUNT = 7
# Page 4 (`$4C:$4009` entry 4): the battle BeastTail (`$54:$5405`).
BEAST_TAIL_COUNT = 4
RESULT_BANK = 0x41
RESULT_TABLE = 0x4007
RESULT_PAGE = 0x0B
RESULT_COUNT = 0x25
LOOSE_RESULTS = (0x95, 0x96, 0x97, 0xC3, 0xC4)
FIELD_PAGE = 0x0D  # field items (`$07:$4F3B`); skills from `$30` (`$0E00`)
FIELD_COUNT = 0x3C


# Marker characters for the text codes the message window acts on
# (`src/message.rs`): every message starts a cleared window.
WINDOW = '\x03'    # `$F2` and each message's start (not whitespace: trims keep it)
INSTANT = '\x01'   # `$ED`: the rest of the window prints at once
PAUSE = '\x02'     # `$FC $10`: 16 frames
BUTTON = '\x07'    # `$FA`/`$F7`: wait for a button
MARKERS = (WINDOW, INSTANT, PAUSE, BUTTON, '\t')


def tidy(text: str) -> str:
    """Single spaces, none at a line's ends or around the markers."""
    lines = []
    for line in text.split('\n'):
        words = line.split(' ')
        line = ' '.join(w for w in words if w)
        for marker in MARKERS:
            line = line.replace(' ' + marker, marker).replace(marker + ' ', marker)
        lines.append(line)
    return '\n'.join(lines)


def decode(rom: bytes, address: int, bank: int = TEXT_BANK) -> tuple[str, int]:
    """Decode one template; return it and its encoded length (with `$F0`).

    `$F1` and `$EE` break the line, `$E8` moves to a column (a tab) or a
    line; the window codes
    become the marker characters above; `$EC` (the timed wait every window
    ends with by default) and the other pacing codes are dropped.
    """
    at = offset(bank, address)
    start = at
    out: list[str] = [WINDOW]
    for _ in range(512):
        value = rom[at]
        at += 1
        if value == 0xF0:
            break
        if value in CHARMAP:
            out.append(CHARMAP[value])
        elif value in (0xF1, 0xEE):
            out.append('\n')
        elif value == 0xF2:
            out.append(WINDOW)
        elif value == 0xED:
            out.append(INSTANT)
        elif value in (0xFA, 0xF7):
            if out[-1] != BUTTON:
                out.append(BUTTON)
        elif value == 0xF9:
            argument = rom[at]
            at += 1
            # Other arguments index the stat-gain layout (`{a41}`...).
            out.append(ARGUMENTS.get(argument, '{a%02X}' % argument))
        elif value == 0xF6:
            out.append('{hero}')
        elif value == 0xFC:
            if rom[at] == 0x10:
                out.append(PAUSE)
            at += 1
        elif value == 0xE8:
            # `$E8 x y` (`$56:$451F`) moves to column x of line y: the stat
            # pages put a second column at 8 (a tab) on lines 0 and 1.
            column, line = rom[at], rom[at + 1]
            at += 2
            if column:
                out.append('\t')
            elif line:
                out.append('\n')
        elif value in (0xE6, 0xEC, 0xF3):
            pass
        else:
            raise ValueError(f'Unknown battle text code {value:02X} at {address:04X}')
    else:
        raise ValueError(f'Unterminated battle text at {address:04X}')
    return tidy(''.join(out)), at - start


def plain(text: str) -> str:
    """The words of a template, its codes read as spaces."""
    for marker in MARKERS:
        text = text.replace(marker, ' ')
    return ' '.join(text.split())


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
    page1 = word(rom, TEXT_BANK, PAGE_TABLE + 2)
    second = [decode(rom, word(rom, TEXT_BANK, page1 + i * 2))[0] for i in range(PAGE1_COUNT)]
    if plain(second[0x17]) != 'Not enough MP!':
        raise ValueError('Page 1 does not match $4C:$4215')
    # Page 2 (`$4C:$4009` entry 2): the command menu's refusals (PLAN with
    # nobody able, `$50:$41B9`; SKIL with nothing usable) and the arena's
    # give-up question and answer (`$50:$5772`, `$5866`).
    page2 = word(rom, TEXT_BANK, PAGE_TABLE + 4)
    third = [decode(rom, word(rom, TEXT_BANK, page2 + i * 2))[0] for i in range(PAGE2_COUNT)]
    if plain(third[0]) != 'No monsters that can give commands!' or plain(third[5]) != 'Give up the battle?':
        raise ValueError('Page 2 does not match $4C:$4009 entry 2')
    page4 = word(rom, TEXT_BANK, PAGE_TABLE + 8)
    beast_tail = [decode(rom, word(rom, TEXT_BANK, page4 + i * 2))[0] for i in range(BEAST_TAIL_COUNT)]
    if [plain(t) for t in beast_tail] != [
        '{hero} takes out the BeastTail!',
        'Points the BeastTail at the enemy!',
        '{0} has been your pal before!',
        "{0} hasn't been your pal yet!",
    ]:
        raise ValueError('Page 4 does not match $4C:$4009 entry 4')
    pages = word(rom, RESULT_BANK, RESULT_TABLE + RESULT_PAGE * 2)
    results = []
    for i in range(RESULT_COUNT):
        try:
            results.append(decode(rom, word(rom, RESULT_BANK, pages + i * 2), RESULT_BANK)[0])
        except ValueError:
            results.append('')  # menu tile strings, not text (entry `$0C`)
    if sum(1 for r in results if not r) != 1:
        raise ValueError('Unexpected non-text result entries')
    loose = {f'{i:02X}': decode(rom, word(rom, RESULT_BANK, RESULT_TABLE + i * 2), RESULT_BANK)[0]
             for i in LOOSE_RESULTS}
    if not plain(results[0x0D]).endswith('Exp pts!') or plain(loose['97']) != "{hero}'s side is wiped out!":
        raise ValueError('Result text does not match $41:$4007')
    field_page = word(rom, RESULT_BANK, RESULT_TABLE + FIELD_PAGE * 2)
    field = [decode(rom, word(rom, RESULT_BANK, field_page + i * 2), RESULT_BANK)[0]
             for i in range(FIELD_COUNT)]
    if plain(field[0x02]) != 'But nothing happens.' or plain(field[0x3A]) != 'Cannot use now.':
        raise ValueError('Field text does not match $41 pages $0D/$0E')
    base = offset(ANNOUNCE_BANK, ANNOUNCE_TABLE)
    announcements = list(rom[base:base + ACTION_COUNT])
    if announcements[0x3A] != 0x22 or announcements[0x9B] != 0x57:
        raise ValueError('Announcement table does not match $58:$5806')
    return {
        'source_rom_md5': CANONICAL_MD5,
        'source': {'messages': {'bank': TEXT_BANK, 'page_table': hex(PAGE_TABLE), 'page': 0},
                   'announcements': {'bank': ANNOUNCE_BANK, 'address': hex(ANNOUNCE_TABLE)}},
        'messages': messages,
        'page1': second,
        'page2': third,
        'beast_tail': beast_tail,
        'results': results,
        'loose_results': loose,
        'field': field,
        'announcements': announcements,
    }


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('rom', type=Path)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    validate_output_path(parser, args.output, args.rom)
    rom = read_rom_input(parser, args.rom)
    try:
        data = extract(rom)
    except ValueError as error:
        parser.error(str(error))
    write_text_atomic(args.output, json.dumps(data, indent=1) + '\n')


if __name__ == '__main__':
    main()
