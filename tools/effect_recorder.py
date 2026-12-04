"""Record the battle spell effects as the cartridge draws them, frame by frame.

A skill starts its effect through bank `$5F` entry 6 (`$52F0`): the caster
side's command table (`$58DD` party, `$59C3` enemy) gives command 0-3
(`$5591`-`$55B1`), which sets `DD68`/`DB54` and calls `$55BB`. There
`$5630` picks the effect id `DA81` from `$56ED` (party caster, enemy target)
or `$57D5` (enemy caster: an enemy target, or any target for skills `$1A`,
`$1B`, `$29`, `$80`, `$AA` and `$D5`); `$FF` means no effect. `$5696` starts
the bank `$02` entry 0 sprite script (`DD62` = 0, `DD63` = `$60`, `DD64` =
`DAA4`) and `$3103` the metasprite routine of bank `$5C`, `$5D` or `$5E`
(entry 1; `DD60`). `DA80` = 1 then asks the battle's frame routine
(`$50:$5E21`, called from ROM0 `$0537`) to load OBJ palette 0 from
`$17:$6B0D + 8 * DA81` and the tiles `$5A`/`$5B` stream `DA81` at `$8000`;
each later frame runs `$3001` (entry 0 of the metasprite bank) and the
sprite script until `DD62` is 0, when `DA80` returns to 0.

The recorder loads a battle on the full SM83 (`tools/sm83.py` through
`tools/battle_rng_trace.py`), starts an effect, and calls the frame routine
once per frame with the OAM count `FFCB` cleared first and `$1424` (blank
the OAM it did not write) after, as VBlank does. It keeps OBJ palette 0,
the bank-0 tiles the sprites use, the shadow OAM and the sound requests of
every frame. The effects draw only sprites: VRAM does not change after the
load, the scroll stays 0 and every sprite uses palette 0 from VRAM bank 0 (bit 4, the DMG palette, is
ignored on a Game Boy Color),
which the recorder checks.

What an effect draws depends on where it lands. A party caster's effect
depends on the opponent count and the target slot; an enemy caster's on the
count, its own slot and its target. Skills that share a command and an
effect id still draw differently, so every skill is recorded on its own and
identical recordings are stored once.
"""
import copy
import hashlib
import json
import multiprocessing
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

from atomic_output import read_cache, write_text_atomic

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tools'))

PARTY_COMMANDS = 0x58DD
ENEMY_COMMANDS = 0x59C3
PARTY_EFFECTS = 0x56ED
ENEMY_EFFECTS = 0x57D5
SPECIAL = (0x1A, 0x1B, 0x29, 0x80, 0xAA, 0xD5)
SKILLS = 0xE6
LIMIT = 400
# Effect classes: a party caster on an opponent, an enemy caster on its own
# side, and an enemy caster on the party (special skills only).
PARTY_ON_ENEMY, ENEMY_ON_ENEMY, ENEMY_ON_PARTY = 0, 1, 2


def _byte(rom, address):
    return rom[0x5F * 0x4000 + address - 0x4000]


def effect_id(rom, skill, cls):
    """`$5630`'s `DA81` for a class, or `$FF`."""
    if cls == PARTY_ON_ENEMY:
        return _byte(rom, PARTY_EFFECTS + skill)
    if cls == ENEMY_ON_PARTY and skill not in SPECIAL:
        return 0xFF
    return _byte(rom, ENEMY_EFFECTS + skill)


def command(rom, skill, cls):
    return _byte(rom, (PARTY_COMMANDS if cls == PARTY_ON_ENEMY else ENEMY_COMMANDS) + skill)


def keys(rom):
    """(class, skill) for every skill whose command (0-3) starts a sprite
    effect in that class."""
    return [(cls, skill) for cls in (PARTY_ON_ENEMY, ENEMY_ON_ENEMY, ENEMY_ON_PARTY)
            for skill in range(SKILLS)
            if command(rom, skill, cls) <= 3 and effect_id(rom, skill, cls) != 0xFF]


def placements(cls):
    """(opponents, caster slot, target slot) in the port's placement order:
    by count, then caster, then target. Party casters are slot 0; enemy slots
    are 4-6; the party target of an enemy caster is slot 0."""
    out = []
    for n in (1, 2, 3):
        if cls == PARTY_ON_ENEMY:
            out += [(n, 0, 4 + t) for t in range(n)]
        elif cls == ENEMY_ON_PARTY:
            out += [(n, 4 + a, 0) for a in range(n)]
        else:
            out += [(n, 4 + a, 4 + t) for a in range(n) for t in range(n)]
    return out


class Recorder:
    def __init__(self, rom):
        import battle_rng_trace as trace
        self.rom = rom
        self.sounds = []
        self.bases = {}
        for n in (1, 2, 3):
            b = trace.Battle()
            # A Game Boy Color: `$17:$4751` loads the effect palette only then.
            b.g.mem[0xC81D] = 1
            m = b.g.mem
            for slot in range(3):
                b.create(slot, 1)
                m[0xCA8E + slot] = slot
            m[0xCA8D] = 3
            m[0xDA02] = n - 1
            for k in range(n):
                m[0xDA03 + 2 * k], m[0xDA04 + 2 * k] = 1, 0
            b.far(0x51, 0x00)
            self.bases[n] = b

    def record(self, skill, n, caster, target):
        """`(palette, tiles, frames)`; each frame is `(sounds, oam entries)`."""
        b = copy.deepcopy(self.bases[n])
        g, m = b.g, b.g.mem
        sounds = []

        def sound(g):
            sounds.append(g.a)
            g.pc = g.pop()
            return 1
        g.hooks[0x1B2C] = sound
        m[0xC850] = 0
        m[0xDB8A], m[0xDB88], m[0xDB89] = skill, caster, target
        m[0xD9EC] = 0
        b.far(0x5F, 6)
        if m[0xDA80] != 1:
            raise ValueError(f'Skill {skill:#04x} started no effect')
        frames = []
        vram = None
        used = set()
        for _ in range(LIMIT):
            sounds.clear()
            m[0xFFCB] = 0
            m[0xC850] = 0
            b.call(0x50, 0x5E21)
            b.call(0, 0x1424)
            if vram is None:
                vram = (g.vram_bank(0), g.vram_bank(1))
                palette = bytes(m[0xC7D7:0xC7DF])
            oam = bytes(m[0xC000:0xC0A0])
            entries = [oam[i:i + 4] for i in range(0, 160, 4) if oam[i]]
            for entry in entries:
                if entry[3] & 0x8F:
                    raise ValueError(f'Skill {skill:#04x} uses OBJ attributes {entry[3]:#04x}')
                used.add(entry[2])
            if (m[0xFFB7], m[0xFFBB]) != (0, 0):
                raise ValueError(f'Skill {skill:#04x} scrolls the screen')
            frames.append((list(sounds), entries))
            if m[0xDD62] == 0 and m[0xDA80] == 0:
                break
        else:
            raise ValueError(f'Skill {skill:#04x} did not end in {LIMIT} frames')
        if (g.vram_bank(0), g.vram_bank(1)) != vram:
            raise ValueError(f'Skill {skill:#04x} changed VRAM after its load')
        count = max(used, default=-1) + 1
        return palette, vram[0][:count * 16], frames


def encode(recording):
    """OBJ palette 0 (8 bytes), the tile count and tiles (16 bytes each), a
    little-endian frame count, then per frame the sound count and sounds and
    the OAM entry count and entries (Y, X, tile, attributes)."""
    palette, tiles, frames = recording
    out = bytearray(palette)
    out.append(len(tiles) // 16)
    out += tiles
    out += len(frames).to_bytes(2, 'little')
    for sounds, entries in frames:
        out.append(len(sounds))
        out += bytes(sounds)
        out.append(len(entries))
        for entry in entries:
            out += entry
    return bytes(out)


_WORKER: Recorder | None = None


def _start_worker(rom: bytes) -> None:
    global _WORKER
    _WORKER = Recorder(rom)


def _work(args: tuple[int, int, int, int]) -> bytes:
    assert _WORKER is not None
    return encode(_WORKER.record(*args))


def record_all(rom):
    """`(keys by class and skill, placements per key, recordings)`: the
    recordings are deduplicated and placements hold their indices."""
    table = [[0xFF] * SKILLS for _ in range(3)]
    jobs = []
    for k, (cls, skill) in enumerate(keys(rom)):
        table[cls][skill] = k
        jobs.append([(skill, *place) for place in placements(cls)])
    # The single-threaded Linux build can fork workers without a socket server.
    with ProcessPoolExecutor(
        mp_context=multiprocessing.get_context('fork'),
        initializer=_start_worker,
        initargs=(rom,),
    ) as pool:
        flat = list(pool.map(_work, [job for places in jobs for job in places], chunksize=8))
    key_places, blobs, seen = [], [], {}
    for places in jobs:
        indices = []
        for _ in places:
            blob = flat.pop(0)
            if blob not in seen:
                seen[blob] = len(blobs)
                blobs.append(blob)
            indices.append(seen[blob])
        key_places.append(indices)
    return table, key_places, blobs


def recorded(rom, cache):
    """`record_all`, cached by ROM hash and the recorder's sources."""
    sources = [Path(__file__), ROOT / 'tools' / 'sm83.py', ROOT / 'tools' / 'battle_rng_trace.py']
    key = hashlib.sha256(rom + b''.join(p.read_bytes() for p in sources)).hexdigest()
    saved = read_cache(cache, key, table=list, places=list, blobs=list)
    if saved is not None:
        try:
            return saved['table'], saved['places'], [bytes.fromhex(b) for b in saved['blobs']]
        except (TypeError, ValueError):
            pass
    table, places, blobs = record_all(rom)
    write_text_atomic(cache, json.dumps({'key': key, 'table': table, 'places': places,
                                         'blobs': [b.hex() for b in blobs]}))
    return table, places, blobs


if __name__ == '__main__':
    import time
    rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()
    t = time.time()
    table, places, blobs = record_all(rom)
    print(len(places), 'keys', sum(map(len, places)), 'placements', len(blobs), 'recordings',
          sum(map(len, blobs)), 'bytes', f'{time.time() - t:.0f}s')
