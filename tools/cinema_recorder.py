"""Record what the cartridge's own cinema routines show, frame by frame.

Mode 3 (`C88A` = 3) runs a bank `$02` scene chosen by `C88B`: the setup from
`$02:$4E9F` (`$4EBF`, `$4F85`, `$5012`, `$509F`) once, then `$512C` every
frame. Each VBlank (ROM0 `$046B`) clears the OAM count `FFCB`, runs the mode's
frame routine (`$04FB`, which skips while a fade-out runs) and blanks the OAM
entries it did not write (`$1424`).

The recorder runs those routines on the test SM83 interpreter with banked ROM,
both VRAM banks (`FF4F`) and the palette buffers (`C797` BG, `C7D7` OBJ),
and keeps, per frame: the scroll (`FFB7`/`FFBB`), LCDC (`C8A1`), the OAM,
the VRAM bytes written and the sound, music and fade requests. Hardware waits
and the OAM DMA are stubbed; a fade-out request is taken as finished by the
next frame the routine runs, as `$04FB` only runs it again then.
"""
import hashlib
import json
import sys
from pathlib import Path

from atomic_output import read_cache, write_text_atomic

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'tests'))
from sm83_leaf import LeafCpu  # noqa: E402

SCENE_SETUPS = {0: 0x4EBF, 1: 0x4F85, 2: 0x5012, 3: 0x509F}
FRAME = 0x512C
LIMIT = 6000
# Event kinds.
SOUND, MUSIC, FADE, END = 1, 2, 3, 4


class _CinemaMemory(bytearray):
    """Banked ROM at `$4000`, read-only ROM and a second VRAM bank: writing
    `FF4F` swaps the bank's 8 KiB into `$8000`."""

    def __init__(self, data, rom):
        super().__init__(data)
        self.rom = rom
        self.vram1 = bytearray(0x2000)
        self.vbk = 0
        self.writes = None

    def __setitem__(self, key, value):
        if isinstance(key, int):
            if key < 0x8000:
                if 0x2000 <= key < 0x4000:
                    bank = value or 1
                    super().__setitem__(slice(0x4000, 0x8000), self.rom[bank * 0x4000:(bank + 1) * 0x4000])
                return
            if key == 0xFF4F and (value & 1) != self.vbk:
                self.vbk = value & 1
                other = bytes(self.vram1)
                self.vram1[:] = super().__getitem__(slice(0x8000, 0xA000))
                super().__setitem__(slice(0x8000, 0xA000), other)
            if 0x8000 <= key < 0xA000 and self.writes is not None:
                self.writes.append((self.vbk, key, value & 255))
        super().__setitem__(key, value)

    def vram(self, bank):
        here = bytes(self[0x8000:0xA000])
        return here if bank == self.vbk else bytes(self.vram1)


def _cpu(rom, bank, events):
    cpu = LeafCpu(rom, bank)
    cpu.mem = _CinemaMemory(cpu.mem, rom)
    cpu.mem[0xC81D] = 1  # Game Boy Color
    cpu.mem[0xC81C] = 0

    def fade(c):
        events.append((FADE, c.reg[7]))
        # A fade-out holds `$04FB` until it ends; the routine then sees 0.
        c.mem[0xC850] = 0 if c.reg[7] & 0x80 == 0 else c.reg[7]
    nothing = lambda c: None  # noqa: E731
    # STAT (`FF41`) reads 0, so the VRAM waits (`$1AA6`, `$1AAD`, `$1240`)
    # pass at once; only the OAM DMA in HRAM and the interrupt enable are
    # left out.
    for address in (0xFF80, 0x11CB):
        cpu.stubs[address] = nothing
    cpu.stubs[0x1688] = fade
    cpu.stubs[0x1B2C] = lambda c: events.append((SOUND, c.reg[7]))
    cpu.stubs[0x1AE1] = lambda c: events.append((MUSIC, c.reg[7]))
    return cpu


def _start(cpu):
    return (cpu.mem.vram(0), cpu.mem.vram(1), bytes(cpu.mem[0xC797:0xC7D7]),
            bytes(cpu.mem[0xC7D7:0xC817]), bytes((cpu.mem[0xFFB7], cpu.mem[0xFFBB], cpu.mem[0xC8A1])))


def record_mode3(rom, scene):
    """`(vram0, vram1, bg palettes, obj palettes, (scx, scy, lcdc), frames)`;
    each frame is `(scx, scy, lcdc, oam, vram writes, events)`."""
    events = []
    cpu = _cpu(rom, 2, events)
    cpu.mem[0xC88A], cpu.mem[0xC88B] = 3, scene
    cpu.run(SCENE_SETUPS[scene], 5_000_000)
    start = _start(cpu)
    events.clear()
    frames = []
    for _ in range(LIMIT):
        cpu.mem.writes = []
        cpu.mem[0xFFCB] = 0
        cpu.run(FRAME, 2_000_000)
        cpu.run(0x1424, 10_000)
        writes = cpu.mem.writes
        cpu.mem.writes = None
        if any(bank for bank, _, _ in writes):
            raise ValueError('A cinema frame wrote VRAM bank 1')
        if cpu.mem[0xC88E]:
            events.append((END, cpu.mem[0xC88A]))
        frames.append((cpu.mem[0xFFB7], cpu.mem[0xFFBB], cpu.mem[0xC8A1],
                       bytes(cpu.mem[0xC000:0xC0A0]),
                       [(a, v) for _, a, v in writes], list(events)))
        events.clear()
        if cpu.mem[0xC88E]:
            return start + (frames,)
    raise ValueError(f'Mode 3 scene {scene} did not end in {LIMIT} frames')


def record_save_prompt(rom):
    """Mode 4 scene 1 (`$5F:$4095`, after the staff roll's `$4039`, whose
    palettes it keeps): the "...TO BE CONTINUED" box, then, once a button is
    pressed (state 2, `$41F6`), the window `$2E07` that holds the save
    question. Two frames: the setup's screen and the window's VRAM writes.
    The text engine's printing is the port's own."""
    events = []
    cpu = _cpu(rom, 0x5F, events)
    for scene in (0, 1):
        cpu.mem[0xC88A], cpu.mem[0xC88B] = 4, scene
        cpu.mem[0x2100] = 0x5F
        cpu.run(0x4017, 5_000_000)
    start = _start(cpu)
    cpu.mem[0xC850] = 0
    cpu.mem.writes = []
    for _ in range(3):
        cpu.mem[0x2100] = 0x5F
        cpu.mem[0xC846] = 1
        cpu.run(0x40F7, 5_000_000)
    if cpu.mem[0xC0D8] != 3:
        raise ValueError('The save prompt did not reach its question')
    writes = [(a, v) for _, a, v in cpu.mem.writes]
    oam = bytes(160)
    scroll = (cpu.mem[0xFFB7], cpu.mem[0xFFBB], cpu.mem[0xC8A1])
    return start + ([scroll + (oam, [], []), scroll + (oam, writes, [])],)


def encode(recording):
    """The port's byte format: four starting tables (8 KiB, 8 KiB, 64, 64),
    the starting scx, scy and lcdc, a little-endian frame count, then per frame scx, scy, lcdc, the OAM
    entry count and entries (Y, X, tile, attributes; Y = 0 skipped), a
    16-bit VRAM write count with (address - $8000 as u16, value) and the
    event count with (kind, value)."""
    vram0, vram1, bg, obj, scroll, frames = recording
    out = bytearray(vram0 + vram1 + bg + obj + scroll)
    out += len(frames).to_bytes(2, 'little')
    for scx, scy, lcdc, oam, writes, events in frames:
        entries = [oam[i:i + 4] for i in range(0, 160, 4) if oam[i]]
        out += bytes((scx, scy, lcdc, len(entries)))
        for entry in entries:
            out += entry
        out += len(writes).to_bytes(2, 'little')
        for address, value in writes:
            out += (address - 0x8000).to_bytes(2, 'little') + bytes((value,))
        out += bytes((len(events),))
        for kind, value in events:
            out += bytes((kind, value))
    return bytes(out)


def recorded(rom, cache):
    """Encoded recordings by name, cached by ROM hash and this file."""
    key = hashlib.sha256(rom + Path(__file__).read_bytes()).hexdigest()
    saved = read_cache(cache, key, scenes=dict)
    if saved is not None:
        try:
            return {k: bytes.fromhex(v) for k, v in saved['scenes'].items()}
        except (TypeError, ValueError):
            pass
    result = {
        'victory': encode(record_mode3(rom, 0)),
        'starry': encode(record_mode3(rom, 1)),
        'tremor': encode(record_mode3(rom, 3)),
        'save-prompt': encode(record_save_prompt(rom)),
    }
    write_text_atomic(cache, json.dumps({'key': key, 'scenes': {k: v.hex() for k, v in result.items()}}))
    return result


if __name__ == '__main__':
    import time
    rom = Path(sys.argv[1]).read_bytes()
    for scene in map(int, sys.argv[2:]):
        t = time.time()
        rec = record_mode3(rom, scene)
        frames = rec[5]
        print(scene, len(frames), 'frames', f'{time.time() - t:.1f}s',
              [(i, e) for i, f in enumerate(frames) for e in f[5]])
