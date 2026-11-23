"""ROM graphics readers: room tiles, packed CGB attributes, and field metasprites.

All offsets refer to the canonical USA ROM. No emulator state or generated art.
"""
from functools import lru_cache
from rom_lz import decode_stream


def offset(bank, address):
    if not 0x4000 <= address < 0x8000:
        raise ValueError(f'Invalid banked pointer {bank:02X}:{address:04X}')
    return bank * 0x4000 + address - 0x4000


def word(rom, bank, address):
    at = address if bank == 0 else offset(bank, address)
    return int.from_bytes(rom[at:at + 2], 'little')


def color(raw):
    return bytes((((raw >> shift) & 31) * 255 // 31 for shift in (0, 5, 10)))


def palette(rom, address, count=32):
    return [color(word(rom, 0x17, address + i * 2)) for i in range(count)]


def tile_pixel(tiles, tile, x, y):
    at = tile * 16 + y * 2
    if at + 1 >= len(tiles):
        raise ValueError(f'Tile {tile} outside sheet of {len(tiles)} bytes')
    bit = 7 - x
    return ((tiles[at] >> bit) & 1) | (((tiles[at + 1] >> bit) & 1) << 1)


@lru_cache(maxsize=None)
def sprite_metadata(rom, sprite_id, monster=False):
    # NPC resolver $0B:$48FE/$490B. Monster draw IDs are species+$10.
    if monster:
        gfx = offset(0x0B, 0x4974 + sprite_id * 2)
        bank = 0x10 if sprite_id < 0x90 else 0x11
        draw = sprite_id - (0x10 if bank == 0x10 else 0x90)
        pal_table = 0x417F if bank == 0x10 else 0x416B
    else:
        gfx = 0x2ADF + sprite_id * 2
        bank, draw, pal_table = 5, sprite_id, 0x4152
    tiles = decode_stream(rom, rom[gfx + 1], rom[gfx])
    base = word(rom, bank, 0x407F + draw * 2)
    count = (word(rom, bank, base) - base) // 2
    if not 1 <= count <= 64:
        raise ValueError(f'Invalid metasprite frame count {count} for {sprite_id:02X}')
    frames=[]
    left,top,right,bottom=-16,-24,16,8
    for frame in range(count):
        ptr=word(rom,bank,base+frame*2)
        pieces=[]
        for _ in range(64):
            at=offset(bank,ptr)
            if rom[at]==0x80:break
            yy,xx,tile,flags=rom[at:at+4]
            yy=yy if yy<128 else yy-256
            xx=xx if xx<128 else xx-256
            pieces.append((xx,yy,tile,flags))
            left,top=min(left,xx),min(top,yy)
            right,bottom=max(right,xx+8),max(bottom,yy+8)
            ptr+=4
        else:raise ValueError('Unterminated metasprite')
        frames.append(tuple(pieces))
    return dict(frames=tuple(frames),tiles=tiles,palette=rom[offset(bank,pal_table+draw)]&7,
                left=left,top=top,width=right-left,height=bottom-top,
                x=left+8,y=top+16,flip_x=8-right)


def sprite(rom, sprite_id, frame, monster=False, indexed=False):
    data=sprite_metadata(rom,sprite_id,monster)
    width,height=data['width'],data['height']
    pixels=bytearray(width*height*4)
    indices=bytearray([255]*(width*height))
    colors=palette(rom,0x5615)
    for xx,yy,tile,flags in data['frames'][frame%len(data['frames'])]:
        for y in range(8):
            for x in range(8):
                c=tile_pixel(data['tiles'],tile,7-x if flags&32 else x,7-y if flags&64 else y)
                px,py=xx+x-data['left'],yy+y-data['top']
                if c:
                    index=((flags&7)|data['palette'])*4+c
                    indices[py*width+px]=index
                    pixels[(py*width+px)*4:(py*width+px)*4+4]=colors[index]+b'\xff'
    return bytes(indices if indexed else pixels)


def room(rom, map_id, state=0, only_screen=None, wardrobe_open=False):
    at = 0x26DD + map_id * 8
    entry, bank = rom[at:at+2]
    width = word(rom, 0, at + 2) // 16
    height = word(rom, 0, at + 4) // 16
    threshold = rom[at + 6]
    tiles = decode_stream(rom, bank, entry)
    common = decode_stream(rom, 0x29, 0x1D)
    tiles = tiles + common
    if wardrobe_open and map_id == 47:
        tiles = bytearray(tiles)
        for a,b in [(0x380,0x360),(0x600,0x620)]:
            tiles[a:a+32],tiles[b:b+32] = tiles[b:b+32],tiles[a:a+32]
        tiles = bytes(tiles)
    root = word(rom, 11, 0x4B43 + map_id * 2)
    first = min(word(rom,11,root+i*2) for i in range(16) if root < word(rom,11,root+i*2) < 0x8000)
    count = (first - root) // 2
    # The forest rooms `$61`-`$64` are one screen each; their lists at
    # `$0B:$784D`-`$7853` overlap, so the first-pointer count runs on. Map
    # `$60`'s list at `$7144` is the tail of map 66's (`$7142`): its one
    # screen is map 66's second record `$7184`.
    if 0x60 <= map_id <= 0x64:
        count = 1
    attr_root = word(rom, 23, 0x476F + map_id * 2)
    screens = []
    for screen in range(min(16, count)):
        if only_screen is not None and screen != only_screen: continue
        ptr = word(rom, 11, root + screen * 2)
        if ptr == 0xFFFF:
            continue
        counter = word(rom,11,ptr)
        at = offset(11, ptr + 2 + state*6)
        entry, bank = rom[at:at+2]
        layout = decode_stream(rom, bank, entry)
        if len(layout)!=512: raise ValueError("Invalid room state layout")
        npc_ptr = int.from_bytes(rom[at+2:at+4], 'little')
        exit_ptr = int.from_bytes(rom[at+4:at+6], 'little')
        attr_ptr = word(rom, 23, attr_root + screen * 2)
        aa = offset(23, attr_ptr + 2 + state*4)
        attrs = decode_stream(rom, rom[aa+1], rom[aa])
        colors = palette(rom, int.from_bytes(rom[aa+2:aa+4], 'little'))
        pixels = bytearray()
        indices=bytearray()
        for y in range(128):
            for x in range(160):
                tx, ty = x//8, y//8
                tile = layout[ty*32+tx]
                if tile >= 0xB0:
                    tile = 0
                packed = attrs[ty*16+tx//2]
                pal = (packed >> (0 if tx % 2 else 4)) & 15
                if pal > 7:
                    raise ValueError('Invalid BG palette')
                index=pal*4+tile_pixel(tiles,tile,x%8,y%8)
                indices.append(index)
                pixels += colors[index]
        collision = [layout[(y*2+1)*32+x*2+1] >= threshold for y in range(8) for x in range(10)]
        npcs = []
        spots = []
        if npc_ptr != 0xFFFF:
            p = offset(11, npc_ptr)
            for _ in range(64):
                if rom[p] == 0xFF: break
                row = list(rom[p:p+5]);p += 5
                if row[0] < 0x80:
                    npcs.append(row)
                else: spots.append(row)
        exits = []
        if exit_ptr != 0xFFFF:
            p = offset(11, exit_ptr)
            for _ in range(64):
                if rom[p] == 0xFF: break
                exits.append(list(rom[p:p+7]));p += 7
        screens.append(dict(index=screen,state=state,counter=counter,layout=layout,pixels=bytes(pixels),indices=bytes(indices),tiles=tiles,attrs=attrs,colors=colors,collision=collision,npcs=npcs,spots=spots,exits=exits))
    return dict(id=map_id,width=width,height=height,threshold=threshold,screens=screens)


def maze_screens(rom, pattern=False):
    result = []
    for cell in range(256):
        at = offset(0x16, (0x7A96 if pattern else 0x7896) + cell*2)
        layout = decode_stream(rom, rom[at+1], rom[at])
        at = offset(0x17, (0x5415 if pattern else 0x5215) + cell*2)
        attrs = decode_stream(rom, rom[at+1], rom[at])
        if len(layout) != 512 or len(attrs) != 256:
            raise ValueError('Unexpected maze graphics dimensions')
        result.append((layout, attrs))
    return result
