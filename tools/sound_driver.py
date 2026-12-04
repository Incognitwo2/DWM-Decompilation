"""Run the cartridge's sound driver to time when a music request frees its slots.

ROM0 `$1AE5` starts a music id (after `$3331` clears every driver slot) and
`$3473` steps the driver once per VBlank. The six channel slots sit at
`$DD80 + 26n`; a free slot reads `$FF`. Script events wait on them: `$46`
(`$04:$67FD`) on slots 2-5 and `$65` (`$71D2`) on slots 0-1.
"""
import hashlib
import json
import sys
from pathlib import Path

from atomic_output import read_cache, write_text_atomic

CPU_SOURCE = Path(__file__).resolve().parents[1] / 'tests' / 'sm83_leaf.py'
sys.path.insert(0, str(CPU_SOURCE.parent))
from sm83_leaf import LeafCpu  # noqa: E402

LOOPS = 0xFFFF
# Longer than any `$41` jingle (music $3C, 1059 frames); longer ids loop.
LIMIT = 2400
SLOT_GROUPS = (range(2, 6), range(0, 2))


class _BankedMemory(bytearray):
    """Writes to `$2000-$3FFF` select the ROM bank at `$4000`; ROM is read-only."""

    def __init__(self, data, rom):
        super().__init__(data)
        self.rom = rom

    def __setitem__(self, key, value):
        if isinstance(key, int) and key < 0x8000:
            if 0x2000 <= key < 0x4000:
                bank = value or 1
                super().__setitem__(slice(0x4000, 0x8000), self.rom[bank * 0x4000:(bank + 1) * 0x4000])
            return
        super().__setitem__(key, value)


def free_frames(rom, music):
    """Driver steps after `$1AE5` until slots 2-5 and slots 0-1 are free."""
    cpu = LeafCpu(rom, 1)
    cpu.mem = _BankedMemory(cpu.mem, rom)
    cpu.run(0x3331, 20000)
    cpu.reg[7] = music
    cpu.run(0x1AE5, 200000)
    found = [None, None]
    for step in range(LIMIT + 1):
        for group, slots in enumerate(SLOT_GROUPS):
            if found[group] is None and all(cpu.mem[0xDD80 + 26 * s] == 0xFF for s in slots):
                found[group] = step
        if None not in found:
            break
        cpu.run(0x3473, 200000)
    return tuple(LOOPS if f is None else f for f in found)


def slot_frames(rom, ids, cache):
    """Cache slot free times for the ROM, requested IDs and timing sources."""
    ids = sorted(ids)
    timing_sources = Path(__file__).read_bytes() + CPU_SOURCE.read_bytes()
    key = hashlib.sha256(rom + bytes(ids) + timing_sources).hexdigest()
    saved = read_cache(cache, key, frames=dict)
    if saved is not None:
        frames = saved['frames']
        if frames.keys() == {str(music) for music in ids} and all(
            isinstance(pair, list) and len(pair) == len(SLOT_GROUPS)
            and all(type(frame) is int and (frame == LOOPS or 0 <= frame <= LIMIT) for frame in pair)
            for pair in frames.values()
        ):
            return {music: tuple(frames[str(music)]) for music in ids}
    frames = {music: free_frames(rom, music) for music in ids}
    write_text_atomic(cache, json.dumps({'key': key, 'frames': frames}))
    return frames
