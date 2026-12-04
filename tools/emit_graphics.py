"""Emit local binary assets and typed Rust descriptors for early field locations."""
from extract_graphics import room, sprite, sprite_metadata, maze_screens, palette, word
from rom_lz import decode_stream
from cinema_recorder import recorded
from emit_story import emit as emit_story
from emit_audio import emit as emit_audio

NAMES={0:'CASTLE',1:'GREAT TREE',2:'BAZAAR',3:'GATE HALL',4:'MONSTER FARM',5:'STABLE',6:'ARENA',7:'ARENA',8:'SPIRIT CHAMBER',9:'STARRY SHRINE',93:'ARENA FLOOR',94:'SPIRIT PASSAGE',95:'LINK ROOM',35:'ROOM OF BEGINNING',47:'BEDROOM',48:'BEGINNING BOSS'}
MAPS=[(i,NAMES.get(i,'GREAT TREE' if i<35 else "TRAVELERS' GATE")) for i in range(96)]
# The gate forest (`$61`-`$64`), entered from room `$53` (special-room kind 2).
MAPS+=[(i,'FOREST') for i in range(97,101)]
# Map `$60`, the end of map 66's looping screens.
MAPS+=[(96,"TRAVELERS' GATE")]
MONSTERS = range(215) # Remaining species rows are human/debug records without field art.

def emit(rom, destination):
    out = ['// Generated from the local canonical ROM.',
        '#[derive(Clone, Copy, Debug)] pub struct RomNpc { pub x:i32,pub y:i32,pub sprite:usize,pub facing:usize,pub typ:u8,pub script:u8 }',
        '#[derive(Clone, Copy, Debug)] pub struct RomExit { pub x:i32,pub y:i32,pub destination:usize,pub gate:u8,pub screen:u8,pub spawn_x:u8,pub spawn_y:u8 }',
        '#[derive(Clone, Copy, Debug)] pub struct RomScreen { pub index:usize,pub state:u8,pub counter:u16,pub spots:&\'static [RomSpot],pub pixels:&\'static [u8],pub open_pixels:&\'static [u8],pub indices:&\'static [u8],pub open_indices:&\'static [u8],pub layout:&\'static [u8],pub tiles:&\'static [u8],pub attrs:&\'static [u8],pub colors:&\'static [[u8;3]],pub collision:[bool;80],pub npcs:&\'static [RomNpc],pub exits:&\'static [RomExit] }',
        '#[derive(Clone, Copy, Debug)] pub struct RomRoom { pub id:usize,pub name:&\'static str,pub width:i32,pub height:i32,pub threshold:u8,pub screens:&\'static [RomScreen] }',
        '#[derive(Clone, Copy, Debug)] pub struct RomSprite { pub id:usize,pub width:usize,pub height:usize,pub x:i32,pub y:i32,pub flip_x:i32,pub frames:&\'static [&\'static [u8]],pub indices:&\'static [&\'static [u8]] }']
    def asset(name, data):
        (destination/name).write_bytes(data)
        return 'include_bytes!(concat!(env!("OUT_DIR"),"/'+name+'"))'
    out.append("#[derive(Clone,Copy,Debug)] pub struct RomSpot {pub typ:u8,pub x:i32,pub y:i32,pub script:u8}")
    rooms=[]
    for m,name in MAPS:
        data=room(rom,m)
        initial=list(data['screens'])
        for screen in initial:
            for state in range(1,12):
                try:
                    extra=room(rom,m,state,screen['index'])['screens']
                    if not extra:break
                    data['screens'].extend(extra)
                except (ValueError,IndexError):break
        rooms.append((data,name))
    ids=set(range(96))
    out.append('pub static ROM_ROOMS: &[RomRoom] = &[')
    for r,name in rooms:
        out.append(f'RomRoom{{id:{r["id"]},name:"{name}",width:{r["width"]},height:{r["height"]},threshold:{r["threshold"]},screens:&[')
        for s in r['screens']:
            pixels=asset(f'room-{r["id"]}-{s["index"]}-{s["state"]}.rgb',s['pixels'])
            indices=asset(f'room-{r["id"]}-{s["index"]}-{s["state"]}.indices',s['indices'])
            open_indices=indices
            open_pixels=pixels
            if r['id']==47:
                opened=room(rom,47,s['state'],s['index'],wardrobe_open=True)['screens'][0]
                open_indices=asset(f'room-47-{s["index"]}-{s["state"]}-open.indices',opened['indices'])
                open_pixels=asset(f'room-47-{s["index"]}-{s["state"]}-open.rgb',opened['pixels'])
            layout=asset(f'room-{r["id"]}-{s["index"]}-{s["state"]}.layout',s['layout'])
            tiles=asset(f'room-{r["id"]}.tiles',s['tiles'])
            attrs=asset(f'room-{r["id"]}-{s["index"]}-{s["state"]}.attrs',s['attrs'])
            colors='&['+','.join('['+','.join(map(str,c))+']' for c in s['colors'])+']'
            npcs=[]
            for typ,sid,x,y,script in s['npcs']:
                if sid<0x60: ids.add(sid)
                npcs.append(f'RomNpc{{x:{x},y:{y},sprite:{sid},facing:{(typ>>4)&3},typ:{typ},script:{script}}}')
            exits=[f'RomExit{{x:{x},y:{y},destination:{m},gate:{g},screen:{s},spawn_x:{sx},spawn_y:{sy}}}' for x,y,m,g,s,sx,sy in s['exits']]
            spots=[f'RomSpot{{typ:{typ},x:{x},y:{y},script:{script}}}' for typ,_,x,y,script in s['spots']]
            collision=','.join(str(c).lower() for c in s['collision'])
            out.append(f'RomScreen{{index:{s["index"]},state:{s["state"]},counter:{s["counter"]},spots:&[{",".join(spots)}],pixels:{pixels},open_pixels:{open_pixels},indices:{indices},open_indices:{open_indices},layout:{layout},tiles:{tiles},attrs:{attrs},colors:{colors},collision:[{collision}],npcs:&[{",".join(npcs)}],exits:&[{",".join(exits)}]}},')
        out.append(']},')
    out.append('];')
    for label,values,monster in [('ROM_NPC_SPRITES',sorted(ids),False),('ROM_MONSTER_SPRITES',MONSTERS,True)]:
        out.append(f'pub static {label}: &[RomSprite] = &[')
        for sid in values:
            draw=sid+16 if monster else sid
            meta=sprite_metadata(rom,draw,monster)
            # Terry's extended poses reference tiles loaded separately by
            # animation handlers; the ordinary field sheet supplies frames 0-5.
            count=6 if not monster and sid==0x5e else len(meta['frames'])
            frames=[asset(f'{label}-{sid}-{f}.rgba',sprite(rom,draw,f,monster)) for f in range(count)]
            indices=[asset(f'{label}-{sid}-{f}.indices',sprite(rom,draw,f,monster,indexed=True)) for f in range(count)]
            out.append(f'RomSprite{{id:{sid},width:{meta["width"]},height:{meta["height"]},x:{meta["x"]},y:{meta["y"]},flip_x:{meta["flip_x"]},frames:&[{",".join(frames)}],indices:&[{",".join(indices)}]}},')
        out.append('];')
    out.append("#[derive(Clone, Copy, Debug)] pub struct RomMazeScreen { pub layout:&'static [u8],pub attrs:&'static [u8] }")
    for label,pattern in [('ROM_MAZE_A',False),('ROM_MAZE_B',True)]:
        out.append(f'pub static {label}: &[RomMazeScreen] = &[')
        for cell,(layout,attrs) in enumerate(maze_screens(rom,pattern)):
            l=asset(f'{label}-{cell}.map',layout);a=asset(f'{label}-{cell}.attr',attrs)
            out.append(f'RomMazeScreen{{layout:{l},attrs:{a}}},')
        out.append('];')
    out.append('pub static ROM_MAZE_TILESETS: &[&[u8]] = &[')
    for terrain in range(16):
        out.append(asset(f'maze-tiles-{terrain}.2bpp',decode_stream(rom,0x28,terrain))+',')
    out.append('];')
    out.append('pub static ROM_MAZE_PALETTES: &[[[u8;3];16]] = &[')
    for terrain in range(16):
        colors=palette(rom,word(rom,0x17,0x51f5+terrain*2),16)
        out.append('['+','.join('['+','.join(map(str,c))+']' for c in colors)+'],')
    out.append('];')
    out.append('pub static ROM_MAZE_TILES: &[u8] = '+asset('maze-tiles.2bpp',decode_stream(rom,0x28,13))+';')
    colors=palette(rom,word(rom,0x17,0x51F5+13*2),16)
    out.append('pub static ROM_MAZE_COLORS: [[u8;3];16] = ['+','.join('['+','.join(map(str,c))+']' for c in colors)+'];')
    out.append('pub static ROM_TEXT_FONT: &[u8] = '+asset('text-font.2bpp',rom[0x4f*0x4000+16:0x4f*0x4000+16+4096])+';')
    out.append('pub static ROM_WINDOW_TILES: &[u8] = '+asset('window-tiles.2bpp',decode_stream(rom,0x2e,0))+';')
    # Screen letter sheets: $07 menus load $2E:$0D at $9000 (tiles $00+),
    # the bank $09 shop $2E:$0E at $8800 (tiles $80+, letters from $A4).
    out.append('pub static ROM_FIELD_MENU_LETTERS: &[u8] = '+asset('field-menu-letters.2bpp',decode_stream(rom,0x2e,0x0d))+';')
    out.append('pub static ROM_SHOP_LETTERS: &[u8] = '+asset('shop-letters.2bpp',decode_stream(rom,0x2e,0x0e))+';')
    # The farm menu ($12:$442D) loads $2E:$10 at $8800; its letters A C D F H I
    # K L R T U W O N, the monster and egg icons and X sit at $90-$A2.
    out.append('pub static ROM_FARM_LETTERS: &[u8] = '+asset('farm-letters.2bpp',decode_stream(rom,0x2e,0x10))+';')
    # $40C9 window streams: a tilemap offset, then tiles with $D8 ending each
    # row and $D9 the window.
    # The naming screen ($09:$6120) loads $2E:$1E at $9000 (tiles $00-$7F:
    # the font, with the name's own four tiles first and digits at $04),
    # $2E:$1F at $8800 and $2E:$20 (the underline) at $8A00.
    out.append('pub static ROM_NAME_FONT: &[u8] = '+asset('name-font.2bpp',decode_stream(rom,0x2e,0x1e)+decode_stream(rom,0x2e,0x1f)+decode_stream(rom,0x2e,0x20))+';')
    # $50:$7C2A: the battle status icons, one tile each from $1577 streams
    # $5B:$02-$09 (none, poison, PoisonAir, sleep, confusion, curse,
    # paralysis, fainted), loaded at $8DA0 + $10 * slot by $7C4D.
    out.append('pub static ROM_BATTLE_STATUS_ICONS: &[u8] = '+asset('battle-status-icons.2bpp',b''.join(decode_stream(rom,0x5b,k) for k in range(2,10)))+';')
    out.append('#[derive(Clone, Copy, Debug)] pub struct RomWindow { pub bank:u8, pub address:u16, pub column:u8, pub row:u8, pub width:u8, pub height:u8, pub tiles:&\'static [u8] }')
    out.append('pub static ROM_WINDOWS: &[RomWindow] = &[')
    for bank,address in [(7,0x704D),(7,0x70AD),(7,0x70F7),(7,0x71AF),(7,0x7A61),(7,0x7AE7),
                         (9,0x6EFA),(9,0x6F1F),(9,0x6F3C),(9,0x6F7D),(9,0x7033),(9,0x7044),
                         (0x12,0x710C),(0x12,0x71AA),(0x12,0x71F4),(0x12,0x759A),(0x12,0x7B42),
                         (0x12,0x7B6C),(0x12,0x6F54),(0x12,0x7768),(0x12,0x77CD),(0x12,0x78AB),
                         (9,0x7CA5),(9,0x7DC9),(9,0x6EB0),(0,0x2E07)]:
        at=bank*0x4000+address-0x4000 if bank else address
        target=rom[at]|rom[at+1]<<8;at+=2;rows=[[]]
        while rom[at]!=0xd9:
            if rom[at]==0xd8:rows.append([])
            else:rows[-1].append(rom[at])
            at+=1
        if len({len(r) for r in rows})!=1:raise ValueError(f'Ragged window {bank:02X}:{address:04X}')
        out.append(f'RomWindow{{bank:{bank},address:{address},column:{target%32},row:{target//32},width:{len(rows[0])},height:{len(rows)},tiles:&{[t for r in rows for t in r]}}},')
    out.append('];')
    for name,address,count in [('ROM_OBJECT_COLORS',0x5615,32),('ROM_UI_COLORS',0x5655,4)]:
        colors=palette(rom,address,count)
        out.append(f'pub static {name}: [[u8;3];{count}] = ['+','.join('['+','.join(map(str,c))+']' for c in colors)+'];')
    # Maze floor objects ($01:$5FC1): $16:$6002 loads $2E:$15-$1C at OBJ
    # tiles $50-$6F and $01:$4429 loads $2E:$1D (chests) at $18-$1F. A kind
    # below 8 picks its icon by sub-kind ($60B7, a 16-bit offset); the icon
    # selects the tile ($6037) and CGB OBJ palette ($6077).
    tiles=bytearray(0x70*16)
    tiles[0x180:0x200]=decode_stream(rom,0x2e,0x1d)
    for i in range(8):
        tiles[0x500+0x40*i:0x540+0x40*i]=decode_stream(rom,0x2e,0x15+i)
    out.append('pub static ROM_FLOOR_OBJECT_TILES: &[u8] = '+asset('floor-object-tiles.2bpp',bytes(tiles))+';')
    for name,address,count in [('ROM_FLOOR_OBJECT_TILE',0x6037,128),('ROM_FLOOR_OBJECT_PALETTE',0x6077,128),('ROM_FLOOR_OBJECT_ICON',0x60b7,256)]:
        out.append(f'pub static {name}: [u8;{count}] = {list(rom[address:address+count])};')
    # The bank $02 scenes and the save prompt as the cartridge's own routines
    # draw them (tools/cinema_recorder.py; src/cinema.rs reads the format).
    for name,data in recorded(rom,destination/'cinemas.json').items():
        out.append(f'pub static ROM_CINEMA_{name.upper().replace("-","_")}: &[u8] = '+asset(f'cinema-{name}.bin',data)+';')
    # Map $70 holds the gate NPC talk scripts ($06:$6197 sets D8D3=$70 in mazes).
    emit_story(rom,destination,MAPS+[(0x70,"TRAVELERS' GATE")])
    emit_audio(rom,destination)
    out.append('include!(concat!(env!("OUT_DIR"),"/audio.rs"));')
    out.append('include!(concat!(env!("OUT_DIR"),"/story.rs"));')
    (destination/'graphics.rs').write_text('\n'.join(out))
