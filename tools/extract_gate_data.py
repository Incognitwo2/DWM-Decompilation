#!/usr/bin/env python3
"""Extract the canonical ROM's gate and procedural-maze configuration tables."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

from atomic_output import validate_output_path, write_text_atomic
from extract_monsters import read_rom_input

from extract_story import CHARMAP
from rom_lz import decode_stream

ROM_MD5 = "1ca6579359f21d8e27b446f865bf6b83"
BANK_SIZE = 0x4000
BANK = 0x16
ENEMY_BANK = 0x14
GATE_COUNT = 32


def bank_offset(address: int, bank: int = BANK) -> int:
    if not 0x4000 <= address < 0x8000:
        raise ValueError(f"address 0x{address:04X} is outside switchable ROM window")
    return bank * BANK_SIZE + (address - 0x4000)


def read_table(rom: bytes, address: int, rows: int, width: int, bank: int = BANK) -> list[list[int]]:
    start = bank_offset(address, bank)
    end = start + rows * width
    if end > len(rom):
        raise ValueError(f"table at 0x{address:04X} extends beyond ROM")
    return [list(rom[start + row * width:start + (row + 1) * width])
            for row in range(rows)]


def encounter_pool_selection(rom: bytes) -> tuple[list[int], list[list[int]]]:
    """Base pool and terminated depth thresholds for each gate."""
    bases = [row[0] for row in read_table(rom, 0x6A22, GATE_COUNT, 1, 1)]
    thresholds = []
    for base, pointer in zip(bases, read_table(rom, 0x6A42, GATE_COUNT, 2, 1), strict=True):
        address = int.from_bytes(bytes(pointer), "little")
        if not 0x6A82 <= address < 0x6AAE:
            raise ValueError(f"Encounter depth pointer outside its table: {address:#06x}")
        start = bank_offset(address, 1)
        limit = min(start + 16, bank_offset(0x6AAE, 1))
        end = rom.find(b"\xff", start, limit)
        if end == -1:
            raise ValueError(f"Unterminated encounter depth bands at {address:#06x}")
        row = list(rom[start:end])
        if row != sorted(set(row)) or any(not 1 <= depth <= 99 for depth in row):
            raise ValueError(f"Invalid encounter depth bands at {address:#06x}")
        if base + len(row) >= 128:
            raise ValueError(f"Encounter depth bands exceed the pool table at {address:#06x}")
        thresholds.append([*row, 0xFF])
    return bases, thresholds


def boss_fights(rom: bytes, map_id: int) -> list[int]:
    """Enemy ids fought by events $5A and $5B in a map's scripts, in order.

    $5B fights the formation that event $13 writes to DA03/DA05/DA07."""
    from extract_story import ARG_COUNTS, script_bank
    word = lambda b, a: rom[bank_offset(a, b)] | rom[bank_offset(a, b) + 1] << 8
    branches = {0: 1, 1: 1, 0x0E: 1, 0x14: 0, 0x15: 2, 0x23: 1, 0x28: 0, 0x2C: 0, 0x31: 0,
                0x34: 1, 0x38: 1, 0x40: 1, 0x5F: 1, 0x60: 0, 0x64: 0}
    bank = script_bank(map_id)
    root = word(bank, 0x41BA + map_id * 2)
    first = word(bank, root)
    found: list[int] = []
    for i in range((first - root) // 2):
        todo, seen, formation = [word(bank, root + i * 2)], set(), []
        while todo:
            pc = todo.pop()
            while 0x4000 <= pc < 0x7FFE and pc not in seen:
                seen.add(pc)
                value = word(bank, pc)
                if value == 0xFFFF:
                    break
                if value < 0xFF00:
                    pc += 2
                    continue
                op = value & 255
                args = [word(bank, pc + 2 + 2 * k) for k in range(ARG_COUNTS[op])]
                if op == 0x13 and args[0] in (0xDA03, 0xDA05, 0xDA07):
                    formation.append(args[1])
                if op == 0x5A:
                    found.append(args[0])
                if op == 0x5B:
                    found += formation
                if op in branches:
                    todo.append(args[branches[op]])
                pc += 2 + 2 * len(args)
                if op in (0x0F, 0x14, 0x3B, 0x43, 0x4F):
                    break
    return found


def room_exits(rom: bytes, map_id: int) -> list[int]:
    """Destination maps of a room's first-state screen exits ($0B:$4B43)."""
    from extract_graphics import room
    return sorted({e[2] for s in room(rom, map_id)["screens"] for e in s["exits"] if e[3] == 0})


def table(address: int, rows: int, width: int, values: list[list[int]]) -> dict:
    return {"bank": BANK, "address": f"0x{address:04X}", "rows": rows,
            "row_width": width, "values": values}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rom", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    validate_output_path(parser, args.output, args.rom)
    rom = read_rom_input(parser, args.rom)
    md5 = hashlib.md5(rom).hexdigest()
    if md5 != ROM_MD5:
        parser.error(f"expected canonical USA ROM MD5 {ROM_MD5}, got {md5}")

    layouts = {
        "gate_floor_data": (0x70A6, 32, 8),
        "maze_piece_data": (0x7055, 16, 4),
        "maze_cell_order": (0x7096, 16, 1),
        "maze_shape_modes": (0x6056, 5, 1),
        "floor_type_selection_1": (0x71A6, 16, 16),
        "floor_type_selection_2": (0x72A6, 16, 8),
        "floor_type_selection_3": (0x7326, 16, 16),
        "floor_layout_data": (0x7436, 16, 48),
        "maze_patterns": (0x7736, 21, 16),
        "maze_npc_chance": (0x7886, 16, 1),
        "maze_item_sub_kind": (0x7426, 16, 1),
        "rare_chest_items": (0x6E04, 16, 1),
        "maze_screen_table": (0x7896, 256, 2),
        "maze_screen_table_b": (0x7A96, 256, 2),
        "encounter_rate_data": (0x6FAB, 16, 8),
        "encounter_rate_modifiers": (0x702B, 8, 1),
    }
    decoded = {name: table(address, rows, width, read_table(rom, address, rows, width))
               for name, (address, rows, width) in layouts.items()}
    # $14:$4869 swaps a joining monster's id (DA12) through the [fight, join]
    # word pairs at $4893 (FFFF-terminated). Bosses are the fights started by
    # events $5A/$5B (DA09 = 3) in each gate's boss room, or in a room one of
    # its exits leads to (gate 17's doors), that the swap table lists.
    if rom[bank_offset(0x4871, ENEMY_BANK):bank_offset(0x4871, ENEMY_BANK) + 3] != bytes((0x21, 0x93, 0x48)):
        raise ValueError("unexpected join swap lookup")
    swaps, at = [], bank_offset(0x4893, ENEMY_BANK)
    while rom[at] & rom[at + 1] != 0xFF:
        swaps.append([rom[at] | rom[at + 1] << 8, rom[at + 2] | rom[at + 3] << 8])
        at += 4
    if len(swaps) != 34 or swaps[0] != [4, 0x1E6] or swaps[1] != [0x0B, 0x0C]:
        raise ValueError("unexpected join swap table")
    decoded["join_swaps"] = {"bank": ENEMY_BANK, "address": "0x4893", "rows": len(swaps),
                             "row_width": 4, "values": swaps}
    join = dict(map(tuple, swaps))
    bosses = []
    for gate, row in enumerate(read_table(rom, 0x70A6, 32, 8)):
        rooms = [row[4]]
        fights = [eid for eid in boss_fights(rom, rooms[0]) if eid in join]
        if not fights:
            fights = [eid for m in room_exits(rom, rooms[0]) for eid in boss_fights(rom, m)
                      if eid in join]
        if fights:
            bosses.append([fights[0], join[fights[0]]])
        else:
            # Map 79 (the last gate) starts no fight; keep the old row order.
            bosses.append(swaps[1 + gate])
    if bosses[0] != [0x0B, 0x0C] or bosses[23] != [0xCB, 0xCC] or bosses[24] != [0xCF, 0xD0]:
        raise ValueError("unexpected gate boss fights")
    decoded["boss_gate_encounters"] = {
        "bank": ENEMY_BANK, "address": "0x4893 by boss-room script", "rows": 32,
        "row_width": 4, "values": bosses,
    }
    pool_rows = read_table(rom, 0x6AAE, 128, 26, 0x01)
    decoded["encounter_pools"] = {
        "bank": 0x01, "address": "0x6AAE", "rows": 128, "row_width": 26,
        "values": [{
            "rate_code": row[0], "unused": row[1],
            "group_chance_codes": row[2:5], "slot_chance_codes": row[5:10],
            "enemy_ids": [int.from_bytes(bytes(row[10 + i * 2:12 + i * 2]), "little")
                          for i in range(5)],
            "max_counts": row[20:25], "maze_size": row[25],
        } for row in pool_rows],
    }
    decoded["encounter_pools"]["chance_percentages"] = [0, 10, 20, 30, 40, 50, 70, 100]
    if decoded["encounter_pools"]["values"][0]["enemy_ids"][:3] != [2, 4, 3]:
        raise ValueError("unexpected first-gate encounter pool")
    bases, thresholds = encounter_pool_selection(rom)
    decoded["encounter_pool_selection"] = {
        "bank": 1,
        "base_address": "0x6A22",
        "threshold_pointer_address": "0x6A42",
        "base_pools": bases,
        "depth_thresholds": thresholds,
    }
    npc_rows = read_table(rom, 0x42D8, 8, 6, 0x0B)
    if any(row[0] != 15 or row[5] != 0xFF for row in npc_rows):
        raise ValueError("unexpected wandering-NPC records")
    decoded["gate_npc_records"] = {
        "bank": 0x0B, "address": "0x42D8", "rows": 8, "row_width": 6,
        "values": npc_rows,
    }
    # $01:$5B7B requests field text $0217 for an empty (sub-kind $FF) object;
    # $06:$6A1A sees C917 = $17 and $6AD7 starts a battle with $6B0C[CAB4].
    if rom[bank_offset(0x5B7B, 0x01):bank_offset(0x5B7B, 0x01) + 3] != bytes((0x21, 0x17, 0x02)):
        raise ValueError("unexpected empty-object text request")
    mimic_rows = read_table(rom, 0x6B0C, 9, 2, 0x06)
    mimic_ids = [row[0] | row[1] << 8 for row in mimic_rows]
    if mimic_ids != [*range(0x13D, 0x145), 0x144]:
        raise ValueError("unexpected Mimic encounter table")
    decoded["mimic_enemies"] = {"bank": 0x06, "address": "0x6B0C", "rows": 9, "row_width": 2,
                                "values": [[i] for i in mimic_ids]}
    at, chars = bank_offset(0x509B, 0x41), []
    while rom[at] not in (0xF0, 0xF7):
        value = rom[at]
        chars.append("\n" if value in (0xEE, 0xF1) else CHARMAP[value])
        at += 1
    decoded["mimic_text"] = {"bank": 0x41, "address": "0x509B", "text": "".join(chars)}
    if not decoded["mimic_text"]["text"].endswith("!"):
        raise ValueError("unexpected Mimic text")
    # $01:$5E19 damages each party member by $5E7D[C968] on a tile of class
    # $0E (IDs $38-$3B) unless StepGuard set C93E bit 0. C968 is the terrain
    # on maze floors and the room ID in authored gate rooms, where the read
    # runs past the 16-byte table into code; rows cover rooms up to $64.
    if rom[bank_offset(0x5E44, 0x01):bank_offset(0x5E44, 0x01) + 6] != bytes((0xFA, 0x68, 0xC9, 0x21, 0x7D, 0x5E)):
        raise ValueError("unexpected damage-floor lookup")
    damage = read_table(rom, 0x5E7D, 0x65, 1, 0x01)
    if [row[0] for row in damage[:16]] != [0, 0, 0, 5, 0, 0, 10, 0, 0, 0, 0, 0, 2, 0, 2, 0]:
        raise ValueError("unexpected damage-floor table")
    decoded["floor_damage"] = {"bank": 0x01, "address": "0x5E7D", "rows": 0x65, "row_width": 1,
                               "values": damage}
    # $01:$5EA9 then names the members it just marked fainted: field text
    # $0217 + count ($0218 one, $0219 two), or $021A when none is left.
    from extract_battle_text import decode as decode_text, plain, word as text_word
    page = text_word(rom, 0x41, 0x4007 + 2 * 2)
    faints = [decode_text(rom, text_word(rom, 0x41, page + i * 2), 0x41)[0] for i in (0x18, 0x19, 0x1A)]
    if [plain(f) for f in faints] != ["{0} faints.", "{0} faints. {1} faints.", "{hero}'s side is wiped out!"]:
        raise ValueError("unexpected damage-floor faint text")
    decoded["floor_faint_text"] = {"bank": 0x41, "address": "page 2 $18-$1A", "text": faints}
    # $04:$69A9 (event $52): master team base by (party level sum + 1) / 20.
    master_rows = read_table(rom, 0x6A3C, 8, 2, 0x04)
    master_bases = [row[0] | row[1] << 8 for row in master_rows]
    if master_bases != list(range(0x160, 0x1E0, 0x10)):
        raise ValueError("unexpected master team table")
    decoded["master_team_bases"] = {"bank": 0x04, "address": "0x6A3C", "rows": 8, "row_width": 2,
                                    "values": [[b] for b in master_bases]}
    # Event $59 names the raised stat with $41 name text $02:$35+n.
    stat_names = []
    for address in (0x53A4, 0x53A7, 0x53AA, 0x53B7, 0x53C5, 0x53CD):
        at, chars = bank_offset(address, 0x41), []
        while rom[at] != 0xF0:
            chars.append(CHARMAP[rom[at]])
            at += 1
        stat_names.append("".join(chars))
    if [len(n) for n in stat_names] != [2, 2, 12, 13, 7, 12]:
        raise ValueError("unexpected stat name text")
    decoded["stat_names"] = {"bank": 0x41, "address": "0x53A4", "values": stat_names}
    counter_rows = read_table(rom, 0x6E3D, 50, 4)
    decoded["encounter_counter_table"] = {
        "bank": BANK, "address": "0x6E3D", "rows": 50, "row_width": 4,
        "values": [{"threshold": row[0],
                    "counter": int.from_bytes(bytes(row[2:4]), "little")}
                   for row in counter_rows],
    }
    if [row["counter"] for row in decoded["encounter_counter_table"]["values"]] != list(range(1100, 6001, 100)):
        raise ValueError("unexpected random encounter counter distribution")

    screen_cache: dict[tuple[int, int], list[int]] = {}
    for table_name in ("maze_screen_table", "maze_screen_table_b"):
        cells = []
        for entry, bank in decoded[table_name]["values"]:
            key = (entry, bank)
            if key not in screen_cache:
                layout = decode_stream(rom, bank, entry)
                if len(layout) != 512:
                    raise ValueError("Maze screen must decode to 512 bytes")
                screen_cache[key] = list(layout)
            layout = screen_cache[key]
            cells.append([layout[(2 * y + 1) * 32 + 2 * x + 1]
                          for y in range(8) for x in range(10)])
        decoded[table_name]["collision_tiles"] = cells

    gate_rows = decoded["gate_floor_data"]["values"]
    if any(row[3] == 0 or row[7] not in (1, 2, 3) for row in gate_rows):
        raise ValueError("gate configuration contains an invalid floor count or depth tier")
    if decoded["maze_shape_modes"]["values"] != [[0], [0], [0], [1], [2]]:
        raise ValueError("unexpected maze shape-mode selection table")
    if decoded["maze_cell_order"]["values"] != [[x] for x in (5, 6, 10, 9, 8, 4, 0, 1,
                                                                 2, 3, 7, 11, 15, 14, 13, 12)]:
        raise ValueError("unexpected maze cell visit order")
    if [row[0] for row in decoded["maze_item_sub_kind"]["values"]][7:9] != [0, 0xFF]:
        raise ValueError("unexpected floor-object sub-kind table")
    if rom[bank_offset(0x7055) + 16 * 4] != 0xFF:
        raise ValueError("maze-piece terminator is missing")

    document = {
        "source_rom_md5": md5,
        "decoded_maze_screen_count": len(screen_cache),
        "notes": {
            "gate_floor_data": "32 rows [floor_type_1, floor_type_2, floor_type_3, last_floor, boss_map_type, boss_x, boss_y, boss_depth_tier]",
            "floor_type_selection": "cumulative percent rows; zero skips an index, 100 guarantees selection",
            "floor_type_selection_3": "16 rows; the following address begins MazeItemSubKind",
            "maze_item_sub_kind": "object kind & 15 -> 1 rolls FloorLayoutData, 0 gold, FF empty",
            "maze_piece_data": "16 rows [openings, piece, weight_class, unused], followed by FF",
            "maze_patterns": "21 prebuilt 4x4 screen grids, packed as 16 bytes each",
            "maze_screen_tables": "256 [layout_id, bank] pairs each",
        },
        "tables": decoded,
    }
    write_text_atomic(args.output, json.dumps(document, indent=2) + "\n")
    print(f"Decoded {len(gate_rows)} gate configurations and {len(decoded) - 1} "
          f"gate-generation tables to {args.output}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
