"""Emit the recorded battle spell effects (tools/effect_recorder.py) for the port.

`ROM_EFFECT_KEY[class][skill]` names a key (or `$FF`) for the classes party
on enemy, enemy on enemy and enemy on party; `ROM_EFFECT_PLACES[key]` holds a
recording index per placement (`effect_recorder.placements`); recording `i`
is `ROM_EFFECTS[ROM_EFFECT_OFFSETS[i]..ROM_EFFECT_OFFSETS[i + 1]]`
(`src/battle_anim.rs` reads the format).
"""
from effect_recorder import recorded


def emit(rom, destination):
    table, places, blobs = recorded(rom, destination / 'effects.json')
    offsets = [0]
    for blob in blobs:
        offsets.append(offsets[-1] + len(blob))
    (destination / 'effects.bin').write_bytes(b''.join(blobs))
    out = ['// Generated from the local canonical ROM by tools/emit_effects.py.',
           f'pub static ROM_EFFECT_KEY: [[u8; {len(table[0])}]; 3] = {table};',
           'pub static ROM_EFFECT_PLACES: &[&[u16]] = &[' + ','.join(f'&{p}' for p in places) + '];',
           f'pub static ROM_EFFECT_OFFSETS: [u32; {len(offsets)}] = {offsets};',
           'pub static ROM_EFFECTS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"),"/effects.bin"));']
    (destination / 'effects.rs').write_text('\n'.join(out) + '\n')
