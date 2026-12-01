"""Decode original event words and resolve original text handlers for native scripts."""
from extract_graphics import word, offset

# Counts read from each bank-$04 handler. Branch-alternative reads count once.
ARG_COUNTS = [2,2,1,1,2,1,0,0,0,1,2,2,2,3,2,3,2,2,2,2,1,3,0,0,1,0,2,2,1,0,0,0,0,1,0,2,0,0,0,0,1,1,1,1,1,1,1,1,2,1,2,1,2,0,0,1,2,1,0,3,0,0,0,0,2,1,2,0,0,0,0,1,1,1,1,0,0,1,0,0,0,0,0,0,0,0,0,0,0,1,1,0,0,0,0,2,1,0,0,0,1,0]

ARG_COUNTS[0x24]=1
# $04:$7038 forwards op $61 to entry 2 of the script bank ($0C:$4110),
# which reads one word: the attribute patch pointer.
ARG_COUNTS[0x61]=1

def handler_exits(rom, op):
    """How bank $04's handler for event `op` ends (`$5620` table): 'ret'
    yields the frame, 'next'/'jump' run the following/target word at once
    (`$55F5`/`$5605`, or `$7212`). All paths are followed; calls return."""
    import re
    from gb_disasm import instruction
    memory = bytearray(rom[:0x4000] + rom[4 * 0x4000:5 * 0x4000])
    chain = {0x55f5: 'next', 0x5605: 'next', 0x7212: 'jump'}
    start = memory[0x5620 + 2 * op] | memory[0x5621 + 2 * op] << 8
    kinds, todo, seen = set(), [start], set()
    while todo:
        pc = todo.pop()
        while pc not in seen:
            seen.add(pc)
            if not 0x4000 <= pc < 0x8000:
                raise ValueError(f'Event {op:02X} leaves bank $04 at {pc:04X}')
            following, text = instruction(memory, pc)
            match = re.search(r'\$([0-9A-F]{4})', text)
            target = int(match.group(1), 16) if match else None
            if text in ('ret', 'reti'):
                kinds.add('ret')
                break
            if text.startswith('ret '):
                kinds.add('ret')
            elif text.startswith(('jp ', 'jr ')) and target is not None:
                if target in chain:
                    kinds.add(chain[target])
                elif ',' in text:
                    todo.append(target)
                if ',' not in text:
                    if target in chain:
                        break
                    pc = target
                    continue
            elif text in ('jp hl', 'rst $00'):
                raise ValueError(f'Event {op:02X} dispatches indirectly at {pc:04X}')
            pc = following
    return kinds


def script_bank(map_id):
    return 12 if map_id<6 else 13 if map_id<32 else 14 if map_id<64 else 15

def script_pointer(rom,map_id,index):
    bank=script_bank(map_id)
    table=word(rom,bank,0x41BA+map_id*2)
    return bank,word(rom,bank,table+index*2)


def text_source(rom, text_id):
    # ROM0 $0AD9: handler-bank/mode/id cascade; the handlers can forward
    # overflow IDs to another data bank. Execute this small lookup language,
    # never game code, and require a recognized terminal text-loader call.
    routes=[(0,0xe2,0x42,0),(0xe2,0x100,0x43,0),(0x100,0x198,0x43,1),
        (0x198,0x200,0x44,0),(0x200,0x244,0x44,1),(0x244,0x300,0x45,0),
        (0x300,0x3c8,0x46,0),(0x3c8,0x400,0x47,0),(0x400,0x474,0x47,1),
        (0x474,0x500,0x48,0),(0x500,0x512,0x48,1),(0x512,0x5e0,0x49,0),
        (0x5e0,0x600,0x4a,0),(0x600,0x700,0x4a,1),(0x700,0x7c0,0x4a,2),
        (0x7c0,0x800,0x4b,0),(0x800,0x868,0x4b,1),(0x868,0x900,0x4e,0),(0x900,0xa00,0x4e,1)]
    route=next(row for row in routes if row[0]<=text_id<row[1])
    start,_,bank,mode=route;index=text_id-start
    a=0;carry=False;zero=False;pc=word(rom,bank,0x4001)
    memory={0xc822:mode,0xc823:index};hl=0;de=0
    def read():
        nonlocal pc
        v=rom[offset(bank,pc)];pc+=1;return v
    def imm16():
        low=read();return low|(read()<<8)
    for _ in range(300):
        op=read()
        if op==0xfa:a=memory.get(imm16(),0)
        elif op==0xea:memory[imm16()]=a
        elif op==0xfe:
            v=read();carry=a<v;zero=a==v
        elif op==0xd6:
            v=read();carry=a<v;a=(a-v)&255;zero=a==0
        elif op==0x3e:a=read()
        elif op==0x21:hl=imm16()
        elif op==0x11:de=imm16()
        elif op==0xaf:a=0;zero=True;carry=False
        elif op in (0x18,0x20,0x28,0x30,0x38):
            n=read();condition={0x18:True,0x20:not zero,0x28:zero,0x30:not carry,0x38:carry}[op]
            if condition:pc+=n if n<128 else n-256
        elif op==0xc3:pc=imm16()
        elif op==0xd7:
            bank=hl>>8;pc=word(rom,bank,0x4001+(hl&255)*2)
        elif op==0xcd:
            target=imm16()
            if target not in (0x05b6,0x05f6):raise ValueError(f'Unknown text service {target:04x}')
            table=word(rom,bank,de+memory[0xc822]*2)
            return bank,word(rom,bank,table+memory[0xc823]*2)
        else:raise ValueError(f'Unknown text resolver opcode {op:02x} at {bank:02x}:{pc-1:04x}')
    raise ValueError('Text resolver did not terminate')

CHARMAP={i:str(i) for i in range(10)}
CHARMAP.update({0x24+i:chr(65+i) for i in range(26)})
CHARMAP.update({0x3e+i:chr(97+i) for i in range(26)})
CHARMAP.update({0x5c:"'",0x5d:'>',0x5e:',',0x5f:'.',0x60:';',0x61:'..',0x62:' ',0x63:'!',0x64:'?',0x65:'"',0x96:'[',0x97:']',0x9c:'-',0x9d:'~',0x9e:'/',0x9f:'*',0xa0:'(',0xa1:')',0xa2:'+',0xa3:':',0xa4:'...',0xb6:'&'})
for i,c in enumerate('ltsrmyvdec nT'.replace(' ','')):CHARMAP[0x66+i]="'"+c

def text(rom,text_id):
    value,choice=raw_text(rom,text_id)
    return value.strip(),choice

def text_tail(rom,text_id):
    """Newlines (`$EF $EE`) after the last character: the window scrolls
    for each before the text ends, which `text` strips."""
    value,_=raw_text(rom,text_id)
    return value[len(value.rstrip()):].count('\n')

def raw_text(rom,text_id):
    bank,pc=text_source(rom,text_id);at=offset(bank,pc);result=[];choice=False
    for _ in range(8192):
        value=rom[at];at+=1
        if value==0xf0:break
        if value in CHARMAP:result.append(CHARMAP[value])
        elif value in (0xee,0xf1):result.append('\n')
        elif value in (0xfa,0xf3):result.append('\f')
        elif value==0xf6:result.append('{hero}')
        elif value==0xf9:
            parameter=rom[at];at+=1
            result.append('{subject}')
        elif value in (0xe7,0xff):choice=True
        elif value in (0xe9,0xf8,0xfb,0xfc):at+=1
        elif value==0xe8:at+=2
        elif value in (0xea,0xeb,0xec,0xed,0xef,0xfd,0xfe,0xf2,0xf4,0xf5,0xf7):pass
        else:result.append('{%02X}'%value)
    else:raise ValueError('Unterminated text')
    return ''.join(result),choice

def text_sounds(rom,text_id):
    """Bank $56 text sound codes: ($EA $5B / $EB $5A voice, $E9 inline sound).

    Every voice and inline sound code but one sits before the first character, so
    each text carries one voice and one opening sound (0 = none)."""
    bank,pc=text_source(rom,text_id);at=offset(bank,pc);voice=sound=0
    for _ in range(8192):
        value=rom[at];at+=1
        if value==0xf0:break
        if value==0xea and not voice:voice=0x5b
        elif value==0xeb and not voice:voice=0x5a
        elif value==0xe9:
            if not sound:sound=rom[at]
            at+=1
        elif value in (0xf8,0xf9,0xfb,0xfc):at+=1
        elif value==0xe8:at+=2
    return voice,sound

def text_subject_slots(rom,text_id):
    """The `$F9 n` placeholders' buffers in text order, as offsets from `C180`
    (0, `$10`, `$20`, `$30`); most texts use them in order, three do not."""
    bank,pc=text_source(rom,text_id);at=offset(bank,pc);slots=[]
    for _ in range(8192):
        value=rom[at];at+=1
        if value==0xf0:break
        if value==0xf9:slots.append(rom[at]);at+=1
        elif value in (0xe9,0xf8,0xfb,0xfc):at+=1
        elif value==0xe8:at+=2
    return slots

if __name__=='__main__':
    from pathlib import Path
    r=Path('Dragon_Warrior_Monsters.gbc').read_bytes()
    for i in range(20):
        try:print(i,text(r,i))
        except Exception as e:print(i,e)
