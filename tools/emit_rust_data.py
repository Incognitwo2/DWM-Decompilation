#!/usr/bin/env python3
"""Extract local ROM tables and emit typed Rust constants without Cargo dependencies."""
import argparse
import hashlib
import json
import subprocess
import sys
from pathlib import Path
from typing import Any
from atomic_output import read_json_object, validate_output_path, write_text_atomic
import extract_battle_text
from rom_lz import decode_stream
from emit_graphics import emit as emit_graphics
from extract_intro import emit as emit_intro
from emit_effects import emit as emit_effects
from extract_breeding import SPECIAL_COUNT
from extract_enemy_stats import ROW_COUNT as ENEMY_COUNT
from extract_gate_data import GATE_COUNT
from extract_items import ITEM_COUNT
from extract_monsters import RECORD_COUNT as SPECIES_COUNT, ROM_MD5, read_rom_input
from extract_progression import CURVE_COUNT
from extract_skills import SKILL_COUNT

ROOT = Path(__file__).resolve().parents[1]
STATS = ('hp', 'mp', 'attack', 'defense', 'agility', 'intelligence')
STORY_INPUTS = ('extract_story.py', 'extract_graphics.py', 'rom_lz.py')
EXTRACTOR_COMMON_INPUTS = ('atomic_output.py', 'extract_monsters.py')
EXTRACTOR_INPUTS = {
    'extract_battle_text.py': STORY_INPUTS,
    'extract_gate_data.py': (*STORY_INPUTS, 'extract_battle_text.py'),
}
TABLE_ROW_COUNTS = {
    'monster_species': {'species': SPECIES_COUNT},
    'enemy_stats': {'enemies': ENEMY_COUNT},
    'progression': {'experience_curves': CURVE_COUNT, 'stat_growth_curves': CURVE_COUNT},
    'skills': {'skills': SKILL_COUNT},
    'breeding': {
        'special_recipes': SPECIAL_COUNT,
        'family_recipes': SPECIES_COUNT + 1,
        'skill_line_base': 256,
        'created_gender': ENEMY_COUNT,
    },
    'items': {'items': ITEM_COUNT},
    'gate_generation': {'base_pools': GATE_COUNT, 'depth_thresholds': GATE_COUNT},
    'battle_text': {
        'messages': extract_battle_text.PAGE_SIZE,
        'page1': extract_battle_text.PAGE1_COUNT,
        'page2': extract_battle_text.PAGE2_COUNT,
        'beast_tail': extract_battle_text.BEAST_TAIL_COUNT,
        'results': extract_battle_text.RESULT_COUNT,
        'field': extract_battle_text.FIELD_COUNT,
        'announcements': extract_battle_text.ACTION_COUNT,
    },
}
INDEXED_ROW_IDS = {'species': 'id', 'enemies': 'enemy_id', 'skills': 'id', 'items': 'id'}


def rust_string(text: str) -> str:
    """A Rust string literal; control characters become `\\u{..}` escapes."""
    out = ['"']
    for ch in text:
        if ch in '"\\':
            out.append('\\' + ch)
        elif ch == '\n':
            out.append('\\n')
        elif ord(ch) < 0x20 or ord(ch) == 0x7F:
            out.append('\\u{%x}' % ord(ch))
        else:
            out.append(ch)
    out.append('"')
    return ''.join(out)


def literal(value):
    if isinstance(value, bool):
        return str(value).lower()
    if isinstance(value, str):
        return rust_string(value)
    if isinstance(value, (list, tuple)):
        return '[' + ','.join(map(literal, value)) + ']'
    return str(value)


def read_current_table(path: Path, name: str) -> dict[str, Any] | None:
    data = read_json_object(path)
    if data is None or data.get('source_rom_md5') != ROM_MD5:
        return None
    rows_document = data
    if name == 'gate_generation':
        tables = data.get('tables')
        rows_document = tables.get('encounter_pool_selection') if isinstance(tables, dict) else None
        if not isinstance(rows_document, dict):
            return None
    for key, count in TABLE_ROW_COUNTS.get(name, {}).items():
        rows = rows_document.get(key)
        if not isinstance(rows, list) or len(rows) != count:
            return None
        id_key = INDEXED_ROW_IDS.get(key)
        if id_key is not None:
            for index, row in enumerate(rows):
                row_id = row.get(id_key) if isinstance(row, dict) else None
                if type(row_id) is not int or row_id != index:
                    return None
    return data


def load_data_table(rom: Path, name: str, script: str, extra: list[str]) -> dict[str, Any]:
    dest = ROOT / 'data' / (name + '.json')
    extractor = ROOT / 'tools' / script
    dependencies = (*EXTRACTOR_COMMON_INPUTS, *EXTRACTOR_INPUTS.get(script, ()))
    inputs = [rom, extractor, *[ROOT / 'tools' / p for p in dependencies], *[ROOT / p for p in extra]]
    try:
        stamp = dest.stat().st_mtime_ns
    except FileNotFoundError:
        stamp = None
    if stamp is not None and all(p.stat().st_mtime_ns <= stamp for p in inputs):
        data = read_current_table(dest, name)
        if data is not None:
            return data

    subprocess.run([sys.executable, str(extractor), str(rom),
                    *extra, '--output', str(dest)], cwd=ROOT, check=True)
    data = read_current_table(dest, name)
    if data is None:
        raise ValueError(f'Extractor did not produce a current JSON table at {dest}')
    return data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    rom = ROOT / 'Dragon_Warrior_Monsters.gbc'
    commands = [
        ('monster_species', 'extract_monsters.py', []),
        ('enemy_stats', 'extract_enemy_stats.py', []),
        ('progression', 'extract_progression.py', []),
        ('skills', 'extract_skills.py', []),
        ('breeding', 'extract_breeding.py', ['data/monster_species.json']),
        ('gate_generation', 'extract_gate_data.py', []),
        ('items', 'extract_items.py', []),
        ('battle_text', 'extract_battle_text.py', []),
    ]
    validate_output_path(parser, args.output, rom,
                         *(ROOT / 'data' / f'{name}.json' for name, _, _ in commands))
    rom_data = read_rom_input(parser, rom)
    if hashlib.md5(rom_data).hexdigest() != ROM_MD5:
        parser.error('Expected the canonical USA Dragon Warrior Monsters ROM')
    docs = {name: load_data_table(rom, name, script, extra) for name, script, extra in commands}
    out = ['// Generated from local ROM data. Edit tools/emit_rust_data.py, not this file.',
           '#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]',
           'pub struct Stats { pub hp:i32, pub mp:i32, pub attack:i32, pub defense:i32, pub agility:i32, pub intelligence:i32 }',
           'impl Stats { pub fn values(self)->[i32;6] { [self.hp,self.mp,self.attack,self.defense,self.agility,self.intelligence] }',
           'pub fn from_values(v:[i32;6])->Self { Self { hp:v[0],mp:v[1],attack:v[2],defense:v[3],agility:v[4],intelligence:v[5] } } }']

    def table(name, typ, schema, rows):
        out.append('#[derive(Clone, Copy, Debug)]')
        out.append('pub struct ' + typ + ' { ' + ','.join('pub ' + k + ':' + t for k, t in schema) + ' }')
        out.append(f'pub static {name}: [{typ};{len(rows)}] = [')
        for row in rows:
            out.append(typ + ' {' + ','.join(k + ':' + (v if k == 'stats' else literal(v)) for k, v in row.items()) + '},')
        out.append('];')

    def stats(s):
        return 'Stats {' + ','.join(k + ':' + str(s[k]) for k in STATS) + '}'

    table('SPECIES', 'Species', [('id','usize'),('name',"&'static str"),('family',"&'static str"),('level_cap','i32'),('exp_curve','usize'),('female_ratio','usize'),('can_fly','bool'),('metal_body','bool'),('skills','[usize;3]'),('growth','[usize;6]'),('resistances','[u8;27]'),('tier','u8'),('critical_party_raw','u8'),('critical_enemy_raw','u8')],
          [dict(id=r['id'],name=r['name'],family=r['family'],level_cap=r['level_cap'],exp_curve=r['experience_curve'],female_ratio=r['female_ratio_id'],can_fly=r['can_fly'],metal_body=r['metal_body'],skills=r['base_skills'],growth=[r['growth_curve_ids'][s] for s in STATS],resistances=list(r['resistances'].values()),tier=r['tier'],critical_party_raw=r['critical_rate_party_raw'],critical_enemy_raw=r['critical_rate_enemy_raw']) for r in docs['monster_species']['species']])
    table('ENEMIES','EnemyRow', [('id','usize'),('species_id','usize'),('experience','i32'),('joinability','i32'),('level','i32'),('stats','Stats'),('ai','[u8;4]'),('skills','[usize;4]')],
          [dict(id=r['enemy_id'],species_id=r['species_id'],experience=r['experience_reward'],joinability=r['joinability'],level=r['level'],stats=stats(r['stats']),ai=r['ai_weights_raw'],skills=[255 if s is None else s for s in r['skills']]) for r in docs['enemy_stats']['enemies']])
    rows=[]
    for r in docs['skills']['skills']:
        learn=r.get('learn', {})
        pre=learn.get('prerequisites',[])[:5]
        rows.append(dict(name=r['name'],mp_cost=r['mp_cost'],category=r['category'],target_mode=r['target_mode'],ai_weight=r['ai_weight'],damage_class=r['damage_class'],status_id=r['status_id'],learn_level=learn.get('level',255),flags7=r['flags'][0],flags8=r['flags'][1],flags9=r['flags'][2],record_mp_cost=r['record_mp_cost'],party_min=r['party_power']['min'],party_range=r['party_power']['range'],enemy_min=r['enemy_power']['min'],enemy_range=r['enemy_power']['range'],minimum_stats=[learn.get('minimum_stats',{}).get(s,0) for s in STATS],prerequisites=pre+[255]*(5-len(pre))))
    table('SKILLS','Skill', [('name',"&'static str"),('mp_cost','i32'),*[(k,'u8') for k in ('category','target_mode','ai_weight','damage_class','status_id')],('learn_level','i32'),('flags7','u8'),('flags8','u8'),('flags9','u8'),('record_mp_cost','i32'),*[(k,'i32') for k in ('party_min','party_range','enemy_min','enemy_range')],('minimum_stats','[i32;6]'),('prerequisites','[usize;5]')],rows)
    table('SPECIAL_RECIPES','SpecialRecipe',[(s,'usize') for s in ('parent1','parent2','minimum_plus','result','plus_modifier')],
          [dict(parent1=r['parent1'],parent2=r['parent2'],minimum_plus=r['minimum_plus'],result=r['result'],plus_modifier=r['plus_modifier']) for r in docs['breeding']['special_recipes']])
    table('FAMILY_RECIPES','FamilyRecipe',[('parent1','i32'),('parent2','i32')], [dict(parent1=r['parent1'] if r['parent1'] is not None else -1,parent2=r['parent2'] if r['parent2'] is not None else -1) for r in docs['breeding']['family_recipes']])
    out.append(f"pub static SKILL_LINE_BASE: [u8;256] = {literal(docs['breeding']['skill_line_base'])};")
    out.append(f"pub static CREATED_GENDER: [u8;{len(docs['breeding']['created_gender'])}] = {literal(docs['breeding']['created_gender'])};")
    names=docs['breeding']['created_names']
    out.append(f"pub static CREATED_NAMES: [(usize,&str);{len(names)}] = [" + ','.join(f"({n['eid']},{literal(n['nickname'])})" for n in names) + "];")
    out.append(f"pub static CREATED_EGGS: [usize;{len(docs['breeding']['created_eggs'])}] = {literal(docs['breeding']['created_eggs'])};")
    gates=docs['gate_generation']['tables']
    out.append(f"pub static MIMIC_ENEMIES: [usize;9] = {literal([r[0] for r in gates['mimic_enemies']['values']])};")
    out.append(f"pub static MIMIC_TEXT: &str = {literal(gates['mimic_text']['text'])};")
    out.append(f"pub static FLOOR_FAINT_TEXT: [&str;3] = {literal(gates['floor_faint_text']['text'])};")
    out.append(f"pub static MASTER_TEAM_BASES: [usize;8] = {literal([r[0] for r in gates['master_team_bases']['values']])};")
    out.append(f"pub static STAT_NAMES: [&str;6] = {literal(gates['stat_names']['values'])};")
    keys=('floor_type1','floor_type2','floor_type3','last_floor','boss_map_type','boss_x','boss_y','depth_tier')
    table('GATE_FLOOR_CONFIGS','GateFloorConfig',[(k,'usize') for k in keys],[dict(zip(keys,r)) for r in gates['gate_floor_data']['values']])
    out.append(f"pub static JOIN_SWAPS: [[usize;2];{len(gates['join_swaps']['values'])}] = {literal(gates['join_swaps']['values'])};")
    table('GATE_BOSS_ENCOUNTERS','GateBossEncounter',[('fight_eid','usize'),('join_eid','usize')],[dict(zip(('fight_eid','join_eid'),r)) for r in gates['boss_gate_encounters']['values']])
    table('ENCOUNTER_POOLS','EncounterPool',[('rate_code','usize'),('group_chance','[u8;3]'),('slot_chance','[u8;5]'),('enemy_ids','[usize;5]'),('max_counts','[u8;5]'),('maze_size','usize')],[dict(rate_code=r['rate_code'],group_chance=r['group_chance_codes'],slot_chance=r['slot_chance_codes'],enemy_ids=r['enemy_ids'],max_counts=r['max_counts'],maze_size=r['maze_size']) for r in gates['encounter_pools']['values']])
    table('ENCOUNTER_COUNTERS','EncounterCounterEntry',[('threshold','i32'),('counter','i32')],[dict(threshold=r['threshold'],counter=r['counter']) for r in gates['encounter_counter_table']['values']])
    table('MAZE_PIECES','MazePiece',[(k,'u8') for k in ('openings','piece','weight_class','unused')],[dict(zip(('openings','piece','weight_class','unused'),r)) for r in gates['maze_piece_data']['values']])
    def array(name, values, typ):
        out.append(f'pub static {name}: [{typ};{len(values)}] = {literal(values)};')
    # $07:$43AB/$466D resolve species through ROM0 $2B9F.
    # $17:$41D0 selects four RGB555 colors at $62FD + species*8.
    # Every portrait is 36 row-major 2bpp tiles (48 by 48 pixels).
    from extract_graphics import palette
    portrait_sources = [(i,rom_data[0x2ba0+i*2],rom_data[0x2b9f+i*2]) for i in range(221)]
    portraits = []
    for species_id, bank, entry in portrait_sources:
        tiles = decode_stream(rom_data, bank, entry)
        if len(tiles) != 576:
            raise ValueError(f'Unexpected portrait size for species {species_id}')
        pixels = []
        for y in range(48):
            for x in range(48):
                at = ((y // 8) * 6 + x // 8) * 16 + (y % 8) * 2
                bit = 7 - x % 8
                pixels.append(((tiles[at] >> bit) & 1) | (((tiles[at + 1] >> bit) & 1) << 1))
        portraits.append(pixels)
    array('PORTRAIT_SPECIES', [p[0] for p in portrait_sources], 'usize')
    array('MONSTER_PORTRAITS', portraits, '[u8;2304]')
    array('MONSTER_PORTRAIT_COLORS', [[list(c) for c in palette(rom_data,0x62fd+i*8,4)] for i,_,_ in portrait_sources], '[[u8;3];4]')
    array('ENCOUNTER_CHANCE_PERCENT',[0,10,20,30,40,50,70,100],'i32')
    for key,name in [('maze_patterns','MAZE_PATTERNS'),('maze_screen_table','MAZE_SCREEN_TABLE'),('maze_screen_table_b','MAZE_SCREEN_TABLE_B'),('floor_type_selection_1','FLOOR_TYPE_SELECTION1'),('floor_type_selection_2','FLOOR_TYPE_SELECTION2'),('floor_type_selection_3','FLOOR_TYPE_SELECTION3'),('floor_layout_data','FLOOR_LAYOUT_DATA'),('encounter_rate_data','ENCOUNTER_RATE_DATA'),('gate_npc_records','GATE_NPC_RECORDS')]:
        rows=gates[key]['values']; array(name,rows,f'[u8;{len(rows[0])}]')
    for key,name in [('maze_screen_table','MAZE_COLLISION_TILES'),('maze_screen_table_b','MAZE_COLLISION_TILES_B')]:
        array(name,gates[key]['collision_tiles'],'[u8;80]')
    for key,name in [('maze_cell_order','MAZE_CELL_ORDER'),('maze_shape_modes','MAZE_SHAPE_MODES'),('maze_npc_chance','MAZE_NPC_CHANCE'),('maze_item_sub_kind','MAZE_ITEM_SUB_KIND'),('rare_chest_items','RARE_CHEST_ITEMS'),('encounter_rate_modifiers','ENCOUNTER_RATE_MODIFIERS'),('floor_damage','FLOOR_DAMAGE')]:
        array(name,[r[0] for r in gates[key]['values']],'u8')
    table('ITEMS','Item',[('name',"&'static str"),*[(k,'i32') for k in ('price','group','consume_chance','field_use','target','use_line','result_line','power','flags')]], [dict(name=r['name'],price=r['price'],group=r['group'],consume_chance=r['consume_chance'],field_use=r['field_use'],target=r['target'],use_line=r['use_line'],result_line=r['result_line'],power=r['power'],flags=r['flags']) for r in docs['items']['items']])
    out.append(f"pub static BATTLE_TEXT: [&str;{len(docs['battle_text']['messages'])}] = {literal(docs['battle_text']['messages'])};")
    bt=docs['battle_text']
    out.append(f"pub static BATTLE_TEXT_1: [&str;{len(bt['page1'])}] = {literal(bt['page1'])};")
    out.append(f"pub static BATTLE_TEXT_2: [&str;{len(bt['page2'])}] = {literal(bt['page2'])};")
    out.append(f"pub static BEAST_TAIL_TEXT: [&str;{len(bt['beast_tail'])}] = {literal(bt['beast_tail'])};")
    out.append(f"pub static RESULT_TEXT: [&str;{len(bt['results'])}] = {literal(bt['results'])};")
    out.append(f"pub static FIELD_TEXT: [&str;{len(bt['field'])}] = {literal(bt['field'])};")
    out.append(f"pub static RESULT_LOOSE: [(u16,&str);{len(bt['loose_results'])}] = [" + ','.join(f"(0x{k},{literal(v)})" for k,v in bt['loose_results'].items()) + "];")
    out.append(f"pub static ANNOUNCEMENTS: [u8;{len(docs['battle_text']['announcements'])}] = {literal(docs['battle_text']['announcements'])};")
    array('EXPERIENCE',docs['progression']['experience_curves'],'[i64;99]')
    array('GROWTH',docs['progression']['stat_growth_curves'],'[i32;99]')
    args.output.parent.mkdir(parents=True,exist_ok=True)
    emit_graphics(rom_data, args.output.parent)
    out.append('include!(concat!(env!("OUT_DIR"),"/graphics.rs"));')
    emit_intro(rom_data, args.output.parent)
    out.append('include!(concat!(env!("OUT_DIR"),"/intro.rs"));')
    emit_effects(rom_data, args.output.parent)
    out.append('include!(concat!(env!("OUT_DIR"),"/effects.rs"));')
    write_text_atomic(args.output, '\n'.join(out)+'\n')

if __name__=='__main__':
    main()
