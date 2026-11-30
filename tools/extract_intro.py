"""Boot intro and title screen (`$C88A` = 0, `$C88B` = 0): bank $5F entries 2/3.

`$5F:$441C` loads screen `$C88C` (screen 0 by `$C88D`): LZ tiles at `$9000`
(and `$8800`), a `$4263` tilemap (a VRAM offset word, then tiles with `$D8`
ending a row and `$D9` the map), `$3F` attribute streams and the
`$17:$4712` BG palette set `$C81E` (eight palettes from `$17:$69BD`).
Screens 1-3 and 5 are a sky of tile 0 (`$FF` bytes, colour 3) under the
shooting-star objects: `$5B:$18`/`$19` at OBJ tiles 0/4, OBJ palette 0 from
`$17:$6AFD` (`$4733`), drawn by `$02:$6A78` from metasprites `$02:$6B4C`
(set 0) and `$6CA9` (set 1) with the frame/duration lists at `$02:$4E17`.
"""
from extract_graphics import offset, palette, tile_pixel, word
from rom_lz import decode_stream

# (`$C88C`, `$C88D`) -> tile streams, tilemap, attribute stream (None:
# palette 5 everywhere, `$45FD`) and BG palette set.
SCREENS = [
    ('LICENSE', [(0x56, 0x0e, 0x9000)], 0x669d, 0, 0),
    ('EIDOS', [(0x56, 0x0c, 0x9000)], 0x666e, 0, 0),
    ('ENIX', [(0x5b, 0x1f, 0x9000)], 0x6457, 0, 0),
    ('LOGO', [(0x5b, 0x20, 0x9000), (0x5b, 0x21, 0x8800)], 0x64f1, 2, 1),
    ('TITLE', [(0x5b, 0x20, 0x9000), (0x5b, 0x21, 0x8800)], 0x6583, None, 1),
]


def tilemap(rom, address):
    at = offset(0x5f, address)
    start = word(rom, 0x5f, address)
    at += 2
    layout = bytearray(1024)
    row = index = start
    for _ in range(4096):
        value = rom[at]
        at += 1
        if value == 0xd9:
            return layout
        if value == 0xd8:
            row += 32
            index = row
        else:
            if index >= len(layout):
                raise ValueError(f'Tilemap $5F:{address:04X} exceeds VRAM')
            layout[index] = value
            index += 1
    raise ValueError(f'Unterminated tilemap $5F:{address:04X}')


def screen(rom, loads, map_address, attributes, palette_set):
    vram = bytearray(0x2000)
    for bank, entry, address in loads:
        data = decode_stream(rom, bank, entry)
        vram[address - 0x8000:address - 0x8000 + len(data)] = data
    layout = tilemap(rom, map_address)
    attrs = bytes([5]) * 1024 if attributes is None else decode_stream(rom, 0x3f, attributes)
    colors = palette(rom, 0x69bd + palette_set * 64, 32)
    pixels = bytearray()
    for y in range(144):
        for x in range(160):
            cell = y // 8 * 32 + x // 8
            flags = attrs[cell]
            xx = 7 - x % 8 if flags & 32 else x % 8
            yy = 7 - y % 8 if flags & 64 else y % 8
            tile = layout[cell]
            address = 0x1000 + (tile if tile < 128 else tile - 256) * 16
            pixels.extend(colors[(flags & 7) * 4 + tile_pixel(vram, address // 16, xx, yy)])
    return bytes(pixels)


def metasprites(rom, table, count):
    frames = []
    for frame in range(count):
        at = offset(2, word(rom, 2, table + frame * 2))
        parts = []
        while rom[at] != 0x80:
            dy, dx, tile, attr = rom[at:at + 4]
            parts.append((dy - 256 if dy > 127 else dy, dx - 256 if dx > 127 else dx, tile, attr))
            at += 4
            if len(parts) > 40:
                raise ValueError(f'Unterminated metasprite $02:{table:04X} frame {frame}')
        frames.append(parts)
    return frames


def animation(rom, index):
    """`$02:$6AB9` steps: (frame, frames held); a final `$FE` loops, `$FF` ends."""
    at = offset(2, word(rom, 2, 0x4e17 + index * 2))
    steps = []
    while rom[at] not in (0xfe, 0xff):
        steps.append((rom[at], rom[at + 1]))
        at += 2
        if len(steps) > 64:
            raise ValueError(f'Unterminated animation {index}')
    return steps, rom[at] == 0xfe


def emit(rom, destination):
    out = ['// Generated from the local canonical ROM: the boot intro and title screen.']
    for name, loads, map_address, attributes, palette_set in SCREENS:
        data = screen(rom, loads, map_address, attributes, palette_set)
        (destination / f'intro-{name.lower()}.rgb').write_bytes(data)
        out.append(f'pub static ROM_INTRO_{name}: &[u8] = include_bytes!(concat!(env!("OUT_DIR"),"/intro-{name.lower()}.rgb"));')
    tiles = bytearray(0x70)
    for entry, address in ((0x18, 0), (0x19, 0x40)):
        data = decode_stream(rom, 0x5b, entry)
        tiles[address:address + len(data)] = data
    out.append(f'pub static ROM_INTRO_OBJ_TILES: [u8;{len(tiles)}] = {list(tiles)};')
    sky = palette(rom, 0x69bd, 4)[3]
    out.append(f'pub static ROM_INTRO_SKY: [u8;3] = {list(sky)};')
    out.append('pub static ROM_INTRO_OBJ_COLORS: [[u8;3];4] = [' + ','.join(str(list(c)) for c in palette(rom, 0x6afd, 4)) + '];')
    sets = [metasprites(rom, 0x6b4c, 3), metasprites(rom, 0x6ca9, 7)]
    # `$0D91` entries: Y offset, X offset, tile, attributes.
    out.append('pub type IntroSpritePart = (i8,i8,u8,u8);')
    out.append('pub static ROM_INTRO_METASPRITES: [&[&[IntroSpritePart]];2] = [' + ','.join(
        '&[' + ','.join('&[' + ','.join(f'({dy},{dx},{t},{a})' for dy, dx, t, a in parts) + ']' for parts in frames) + ']'
        for frames in sets) + '];')
    animations = [animation(rom, i) for i in range(2)]
    out.append('pub static ROM_INTRO_ANIMATIONS: [(&[(u8,u8)],bool);2] = [' + ','.join(
        '(&' + str(list(steps)).replace(' ', '') + f',{str(loops).lower()})' for steps, loops in animations) + '];')
    # `$15:$40A0` loads the menu letters $2E:$1E at tile 0 ($9000).
    out.append(f'pub static ROM_TITLE_MENU_FONT: [u8;2048] = {list(decode_stream(rom, 0x2e, 0x1e))};')
    (destination / 'intro.rs').write_text('\n'.join(out) + '\n')
