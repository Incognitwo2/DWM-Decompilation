"""Embed original event data and resolved dialogue, without a CPU interpreter."""
import json
from extract_gate_data import encounter_pool_selection
from extract_story import ARG_COUNTS,CHARMAP,handler_exits,script_bank,script_pointer,text,text_sounds,text_subject_slots,text_tail
from extract_graphics import word

def emit(rom,destination,maps):
    out=['// Original event words and dialogue extracted from the local ROM.',
        '#[derive(Clone,Copy,Debug)] pub struct RomScript {pub map:usize,pub id:usize,pub bank:usize,pub pc:u16}',
        '#[derive(Clone,Copy,Debug)] pub struct RomText {pub id:usize,pub text:&\'static str,pub choice:bool,pub voice:u8,pub sound:u8,pub subjects:&\'static [u8],pub tail:u8}',
        'pub static ROM_SCRIPTS: &[RomScript] = &[']
    for m,_ in maps:
        bank=script_bank(m);root=word(rom,bank,0x41ba+m*2)
        count=(word(rom,bank,root)-root)//2
        for i in range(count):
            bank,pc=script_pointer(rom,m,i)
            out.append(f'RomScript{{map:{m},id:{i},bank:{bank},pc:{pc}}},')
    out.append('];')
    for label,pc in [('IDLE',0x41bf),('WALK',0x41d1)]:
        at=2*16384+pc-16384
        if rom[at+4:at+6]!=b'\xff\xff':raise ValueError('Unexpected hero animation terminator')
        rows=[list(rom[at+i*2:at+i*2+2]) for i in range(2)]
        out.append(f'pub static ROM_HERO_{label}: [[u8;2];2] = {rows};')
    out.append("pub type RomSpriteAnimation = &'static [(u8,u8)];")
    out.append('pub static ROM_NPC_ANIMATIONS: &[[RomSpriteAnimation;9]] = &[')
    for sid in range(96):
        root=word(rom,2,0x40e3+sid*2)
        programs=[]
        for mode in range(9):
            pc=word(rom,2,root+mode*2)
            program=[]
            for index in range(80):
                at=2*16384+pc-16384+index*2
                frame,delay=rom[at:at+2]
                program.append(f'({frame},{delay})')
                if frame==255 and delay==255:break
            else:raise ValueError('Unterminated NPC animation')
            programs.append('&['+','.join(program)+']')
        out.append('['+','.join(programs)+'],')
    out.append('];')
    bases, thresholds = encounter_pool_selection(rom)
    out.append('pub static ROM_GATE_ENCOUNTER_BASES: [u8;32] = '+str(bases)+';')
    out.append('pub static ROM_GATE_ENCOUNTER_DEPTHS: &[&[u8]] = &[')
    for row in thresholds:
        out.append('&'+str(row)+',')
    out.append('];')
    credits=[]
    for page in range(27):
        columns=[]
        for mode in [5,6]:
            table=word(rom,0x4c,0x4009+mode*2)
            pc=word(rom,0x4c,table+page*2)
            at=0x4c*16384+pc-16384
            chars=[]
            for value in rom[at:at+1024]:
                if value==0xf0:break
                if value in CHARMAP:chars.append(CHARMAP[value])
                elif value in (0xee,0xf1):chars.append('\n')
            else:raise ValueError('Unterminated staff credit')
            columns.append(''.join(chars))
        credits.append(columns)
    out.append('pub static ROM_STAFF_CREDITS: &[[&str;2]] = &['+','.join('['+','.join(json.dumps(t) for t in c)+']' for c in credits)+'];')
    out.append('pub static ROM_STAFF_MONSTERS: [u8;27] = '+str(list(rom[0x5f*16384+0x3f4:0x5f*16384+0x40f]))+';')
    out.append('pub static ROM_ARENA_MASTERS: [u16;30] = '+str([word(rom,4,0x5e22+i*2) for i in range(30)])+';')
    out.append('pub static ROM_ARENA_FEES: [u16;8] = '+str([word(rom,9,0x5d23+i*2) for i in range(8)])+';')
    # $09:$604D: the Travelers' Gates list (menu 13); per gate, the flag that
    # lists it ($609E), the flag that shows its boss ($607E) and that boss ($608E).
    gate_list=[[rom[9*16384+a-16384+i] for a in (0x609e,0x607e,0x608e)] for i in range(16)]
    out.append('pub static ROM_GATE_LIST: [[u8;3];16] = '+str(gate_list)+';')
    # $12:$63D0: a Library page prints bank $4D string group 0 (the two
    # breeding parents, 9 tiles each; $10+n is family n's icon) and group 1
    # (three lines of description) for species CAC0.
    def library_text(table,i):
        at=0x4d*16384+word(rom,0x4d,table+i*2)-16384;chars=[]
        while rom[at] not in (0xf0,0xf7):
            c=rom[at];chars.append('\n' if c in (0xee,0xf1) else chr(c) if 0x10<=c<=0x1a else CHARMAP[c]);at+=1
        return ''.join(chars)
    if word(rom,0x4d,0x4007)!=0x400b or word(rom,0x4d,0x4009)!=0x420b:raise ValueError('Unexpected Library text groups')
    parents=[]
    for i in range(215):
        pair=library_text(0x400b,i);halves=[pair[:9].rstrip(),pair[9:].rstrip()]
        parents.append('['+','.join(f'({ord(h[0])-0x10+1 if h and h[0]<" " else 0},{json.dumps(h[1:] if h and h[0]<" " else h)})' for h in halves)+']')
    out.append('pub static ROM_LIBRARY_PARENTS: [[(u8,&str);2];215] = ['+','.join(parents)+'];')
    out.append('pub static ROM_LIBRARY_TEXT: [&str;215] = ['+','.join(json.dumps(library_text(0x420b,i)) for i in range(215))+'];')
    # The naming screen ($09:$6120). A new roster record is named from bank
    # $41 mode 3 (16 per family, $01:$4D4B; $688E picks one when the name is
    # left empty) by the family in the species record's first byte
    # ($03:$4461, $2B bytes each).
    def mode_string(mode,i):
        page=word(rom,0x41,0x4007+mode*2);at=0x41*16384+word(rom,0x41,page+i*2)-16384;out=[]
        while rom[at]!=0xf0:out.append(rom[at]);at+=1
        return out
    def name_text(codes):
        return ''.join('\u2026' if c==0x61 else CHARMAP[c] for c in codes)
    out.append('pub static ROM_FAMILY_NAMES: [&str;160] = ['+','.join(json.dumps(name_text(mode_string(3,i))) for i in range(160))+'];')
    out.append('pub static ROM_SPECIES_FAMILY: [u8;221] = '+str([rom[3*16384+0x4461+i*0x2b-16384] for i in range(221)])+';')
    # $68EF refuses the names in $09:$6985 (8 bytes, $9F-padded, $FF ends);
    # the entries with tiles the English letter page lacks cannot be typed.
    forbidden=[];at=9*16384+0x6985-16384
    while rom[at]!=0xff:
        entry=[c for c in rom[at:at+8] if c!=0x9f];at+=8
        if all(c in CHARMAP and len(CHARMAP[c])==1 or c==0x61 for c in entry):forbidden.append(name_text(entry))
    out.append('pub static ROM_FORBIDDEN_NAMES: &[&str] = &['+','.join(json.dumps(n) for n in forbidden)+'];')
    # Its questions, bank $41 mode 2: $F1 breaks the line, $FA waits for a
    # press before the $F2 clear, $F7 waits at the end; $F9 $00/$10 print
    # C180 (the name) and C190 (the species).
    def question(i):
        pages=[[]];wait=False;codes=mode_string(2,i);k=0
        while k<len(codes):
            c=codes[k];k+=1;wait=False
            if c==0xf1:pages[-1].append('\n')
            elif c==0xf9:pages[-1].append('{%d}'%(codes[k]>>4));k+=1
            elif c==0xfa:pages.append([])
            elif c==0xf7:wait=True
            elif c==0xf2:pass
            else:pages[-1].append(CHARMAP[c])
        return '(&['+','.join(json.dumps(''.join(p).strip('\n')) for p in pages)+'],'+('true' if wait else 'false')+')'
    out.append('pub static ROM_NAMING_TEXT: [(&[&str],bool);4] = ['+','.join(question(i) for i in (0x09,0x0a,0x0f,0x45))+'];')
    out.append('pub static ROM_SHOP_STOCK: &[&[usize]] = &[')
    for pc in [0x476b,0x4774,0x477d,0x4784,0x478c]:
        stock=[]
        for n in range(32):
            item=rom[9*16384+pc-16384+n]
            if item==255:break
            stock.append(item)
        else:raise ValueError('Unterminated shop stock')
        out.append(f'&{stock},')
    out.append('];')
    out.append('pub type RomNpcPath = (u8, &\'static [(bool,i32,i32)]);')
    out.append('pub static ROM_NPC_PATHS: &[RomNpcPath] = &[')
    for code,root,count in [(2,0x410c,2),(3,0x4179,4),(4,0x4206,8),(5,0x42c1,2),(8,0x439a,2),(9,0x4409,2),(10,0x4479,2)]:
        steps=[]
        for i in range(count):
            pc=word(rom,6,root+i*2)
            if rom[6*16384+pc-16384]!=1:raise ValueError('Unexpected NPC path instruction')
            delta=word(rom,6,pc+1);target=word(rom,6,pc+4);handler=word(rom,6,pc+7)
            if handler not in (0x49ba,0x4a01,0x448f):raise ValueError('Unknown NPC path axis')
            steps.append(f'({str(handler==0x4a01).lower()},{delta if delta<32768 else delta-65536},{target if target<32768 else target-65536})')
        out.append(f'({code},&[{",".join(steps)}]),')
    out.append('];')
    out.append('pub static ROM_STORY_ANIMATIONS: &[(u8,&[i16])] = &[')
    for code,pc in [(1,0x4770),(2,0x4790),(3,0x47d9),(4,0x485d),(5,0x4892),
                    (9,0x4a0a),(10,0x4a32),(11,0x4a58),(12,0x4ab5),
                    (14,0x4b79),(15,0x4ba1),(16,0x4bed),(17,0x4c39),
                    (18,0x4c6b),(19,0x4ca5),(0x19,0x5559),
                    # Terry only: $4931 and $55A9 walk these with $4745.
                    (7,0x494c),(0x1a,0x55ca)]:
        values=[]
        for i in range(256):
            v=word(rom,4,pc+i*2)
            if v==0x8080:break
            values.append(v if v<32768 else v-65536)
        else:raise ValueError('Unterminated animation')
        out.append(f'({code},&{values}),')
    out.append('];')
    # $04:$54C8: code $18 hops by $D8E3 (1-9, else the last table); the
    # handler stops on a low byte of $80 and subtracts each word from Y.
    out.append('pub static ROM_STORY_HOPS: &[&[i16]] = &[')
    for pc in (0x5144,0x5156,0x5178,0x51aa,0x51ec,0x523e,0x52a0,0x5312,0x5394,0x5426):
        values=[]
        for n in range(256):
            value=word(rom,4,pc+n*2)
            if value&255==0x80:break
            values.append(value if value<32768 else value-65536)
        else:raise ValueError('Unterminated hop')
        out.append(f'&{values},')
    out.append('];')
    # Spirit birth sparkles ($02:$5FA7, $6A80): tiles $5B:$18/$19 load at
    # $8700 (OBJ $70) and $8740 ($74); $4E17[kind] lists (frame, frames)
    # ending $FE (loop) or $FF (hide); $6A6C[kind] lists metasprite frames of
    # (dy, dx, tile, attr) pieces ending $80. Kind 5 reuses table 0.
    from rom_lz import decode_stream
    tiles=decode_stream(rom,0x5b,0x18)+decode_stream(rom,0x5b,0x19)
    if len(tiles)!=7*16:raise ValueError('Unexpected sparkle tiles')
    out.append(f'pub static ROM_SPARKLE_TILES: [u8; 112] = {list(tiles)};')
    signed=lambda b:b-256 if b>127 else b
    # Raw bytes, so a step past the end reads what the ROM would.
    out.append('pub static ROM_SPARKLE_ANIMS: [[u8; 512]; 3] = [')
    for kind in (0,1,5):
        at=0x4000*2+word(rom,2,0x4e17+kind*2)-0x4000
        out.append(f'{list(rom[at:at+512])},')
    out.append('];')
    out.append('/// (dy, dx, tile, attributes)\npub type SparklePiece = (i8, i8, u8, u8);')
    out.append('pub static ROM_SPARKLE_FRAMES: [&[&[SparklePiece]]; 2] = [')
    for kind,count in ((0,3),(1,7)):
        table=word(rom,2,0x6a6c+kind*2);frames=[]
        for f in range(count):
            at=0x4000*2+word(rom,2,table+f*2)-0x4000;pieces=[]
            while rom[at]!=0x80:
                pieces.append(f'({signed(rom[at])},{signed(rom[at+1])},{rom[at+2]},{rom[at+3]})');at+=4
            frames.append('&['+','.join(pieces)+']')
        out.append('&['+','.join(frames)+'],')
    out.append('];')
    # $5F:$5433: per-skill battle effect commands for a party ($58DD: $53E9
    # takes it for DB88 < 4 while C863 bit 1, set only in link play, is clear)
    # and an enemy ($59C3) caster; $58BD maps commands 4-12, 14 and 15 to
    # animation types 4-13, 3 and 13 ($55CD-$5627), 0-3 to effect sprites
    # (tools/effect_recorder.py), 13 to none.
    out.append('pub static ROM_BATTLE_EFFECTS: [[u8; 230]; 2] = [')
    for table in (0x58dd,0x59c3):
        at=0x5f*0x4000+table-0x4000
        out.append(f'{list(rom[at:at+230])},')
    out.append('];')
    out.append('pub static ROM_STORY_ARCS: &[&[i16]] = &[')
    for pc in [0x4df3,0x4e95,0x4f37,0x4fd9]:
        values=[]
        for n in range(81):
            value=word(rom,4,pc+n*2)
            if value==0x8080:break
            values.append(value if value<32768 else value-65536)
        else:raise ValueError('Missing entry arc terminator')
        out.append(f'&{values},')
    out+= ['];','pub static ROM_SCRIPT_BANKS: [&[u8];4] = [']
    for b in range(12,16):
        name=f'story-bank-{b}.bin';(destination/name).write_bytes(rom[b*16384:(b+1)*16384])
        out.append(f'include_bytes!(concat!(env!("OUT_DIR"),"/{name}")),')
    # $03:$4461: 43-byte species records; byte 0 is the family ($03 entry 1).
    families=[rom[3*16384+0x4461-16384+s*0x2b] for s in range(221)]
    # Bank $04 holds the event interpreter and the tables its handlers read.
    (destination/'event-bank.bin').write_bytes(rom[4*16384:5*16384])
    out+= ['];',f'pub static ROM_SPECIES_FAMILIES: [u8; 221] = {families};','pub static ROM_EVENT_BANK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"),"/event-bank.bin"));',f'pub static ROM_SCRIPT_ARGS: [usize;102] = {ARG_COUNTS};',
        # Events whose `$04` handler always ends the frame (`ret`, `$41C4`).
        'pub static ROM_SCRIPT_YIELDS: [bool;102] = ['+','.join('true' if handler_exits(rom,op)=={'ret'} else 'false' for op in range(102))+'];','pub static ROM_TEXTS: &[RomText] = &[']
    failures=[]
    for i in range(2560):
        try:
            value,choice=text(rom,i)
            literal=json.dumps(value,ensure_ascii=False).replace('\\f','\\u{c}')
            voice,sound=text_sounds(rom,i)
            out.append(f'RomText{{id:{i},text:{literal},choice:{str(choice).lower()},voice:{voice},sound:{sound},subjects:&{text_subject_slots(rom,i)},tail:{text_tail(rom,i)}}},')
        except (ValueError,StopIteration,IndexError) as e:failures.append((i,str(e)))
    out.append('];')
    (destination/'story.rs').write_text('\n'.join(out))
    print(f'Extracted {2560-len(failures)} dialogue entries; unresolved: {len(failures)}')
    (destination/'unresolved-text.json').write_text(json.dumps(failures))
    if failures:
        raise ValueError('Original dialogue extraction is incomplete; see unresolved-text.json')
