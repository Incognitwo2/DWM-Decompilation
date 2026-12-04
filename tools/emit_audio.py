"""Isolate the cartridge's audio driver/data as local GBS sound assets.

No game maps, event scripts, combat code, input loop, or cartridge runtime is
included. libgme decodes this audio-only resource; gameplay remains native Rust.
"""
import struct
import ctypes
import ctypes.util
import hashlib
import json
from atomic_output import read_cache, write_text_atomic
from extract_graphics import offset
from sound_driver import LOOPS, slot_frames

TRACK_COUNT = 160
STEREO_SAMPLES_PER_SECOND = 2 * 44100


def sound_asset(rom, effects=False):
    payload = bytearray(31 * 16384)
    # ROM0 waveform bank + sound engine, and its public request wrappers.
    payload[0x316e:0x3c25] = rom[0x316e:0x3c25]
    payload[0x1ae5:0x1bb1] = rom[0x1ae5:0x1bb1]
    payload[28*16384:31*16384] = rom[28*16384:31*16384]
    payload[0x4000] = 1  # Initial bank identity, restored by the sound driver.
    # GBS passes its zero-based track in A: expose original sound IDs directly.
    init = bytes.fromhex('f5 cd 31 33 f1 cd 30 1b c9') if effects else bytes.fromhex('cd e5 1a c9')
    payload[0x100:0x100+len(init)] = init
    header = bytearray(0x70)
    header[:6] = bytes([71, 66, 83, 1, TRACK_COUNT, 1])
    struct.pack_into('<HHHH', header, 6, 0, 0x100, 0x3473, 0xdfff)
    return bytes(header + payload)


def effect_mask(rom, sound_id):
    two = {0x3f, 0x47, 0x49, 0x4b, 0x4d, 0x4f, 0x57, 0x5d, 0x63,
           0x69, 0x74, 0x76, 0x78, 0x7c, 0x86, 0x8a, 0x90, 0x97, 0x99, 0x9d}
    count = 2 if sound_id in two else 3 if sound_id in {0x41, 0x44, 0x61} else 1
    mask = 0
    for sound in range(sound_id, sound_id+count):
        start, bank = (0, 28) if sound < 33 else (33, 29) if sound < 55 else (55, 30)
        at = offset(bank, 0x4001 + (sound-start)*4)
        mask |= 1 << (rom[at+1] & 3)
    return mask


def script_ids(rom, op):
    """Sound ids passed to event command `op` in the script banks."""
    ids = set()
    for bank in range(12, 16):
        data = rom[bank*16384:(bank+1)*16384]
        for at in range(0, 16380, 2):
            if data[at:at+2] == bytes([op, 0xff]) and data[at+3] == 0 and 0 < data[at+2] < 160:
                ids.add(data[at+2])
    return ids


def effect_lengths(rom, asset, destination):
    ids = {0x53, 0x55, 0x59, 0x5c, 0x60} | script_ids(rom, 0x21)
    return measured_lengths(rom, asset, ids, destination/'audio-lengths.json', b'lengths-v1')


def jingle_lengths(rom, asset, destination):
    """Music requests that end: event `$41`'s for `$46`, and the battle wipe's."""
    # $13:$7366 also waits for its battle jingles $4B/$4D, and the title
    # ($5F:$49B3) restarts music $06 once every channel has ended.
    ids = script_ids(rom, 0x41) | {0x4b, 0x4d, 0x06}
    # The title theme ends after about 89 seconds.
    return measured_lengths(rom, asset, ids, destination/'jingle-lengths.json', b'jingles-v2', 100)


def measured_lengths(rom, asset, ids, cache, version, seconds=20):
    """Stereo samples at 44.1 kHz until each id falls silent (0 if it loops)."""
    ids = sorted(ids)
    settings = struct.pack('<q', seconds) + version + bytes(ids)
    key = hashlib.sha256(rom + asset + settings).hexdigest()
    last_sample = max(0, seconds - 1) * STEREO_SAMPLES_PER_SECOND
    saved = read_cache(cache, key, lengths=list)
    if saved is not None:
        lengths = saved['lengths']
        if len(lengths) == TRACK_COUNT and all(
            type(length) is int and 0 <= length <= last_sample for length in lengths
        ):
            return lengths
    lib = ctypes.CDLL(ctypes.util.find_library('gme') or 'libgme.so.0')
    lib.gme_open_data.argtypes = [ctypes.c_void_p, ctypes.c_long, ctypes.POINTER(ctypes.c_void_p), ctypes.c_int]
    lib.gme_open_data.restype = ctypes.c_char_p
    lib.gme_start_track.argtypes = [ctypes.c_void_p, ctypes.c_int]
    lib.gme_start_track.restype = ctypes.c_char_p
    lib.gme_play.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.POINTER(ctypes.c_short)]
    lib.gme_play.restype = ctypes.c_char_p
    lib.gme_delete.argtypes = [ctypes.c_void_p]
    lib.gme_ignore_silence.argtypes = [ctypes.c_void_p, ctypes.c_int]
    decoder = ctypes.c_void_p()
    error = lib.gme_open_data(asset, len(asset), ctypes.byref(decoder), 44100)
    if error:
        raise ValueError(error.decode())
    lengths = [0] * TRACK_COUNT
    try:
        lib.gme_ignore_silence(decoder, 1)
        for sound in ids:
            error = lib.gme_start_track(decoder, sound)
            if error:
                raise ValueError(error.decode())
            last = 0
            samples = (ctypes.c_short * STEREO_SAMPLES_PER_SECOND)()
            # Measure the entire effect, retaining internal rests. A non-silent
            # final second denotes a looping request rather than an effect end.
            for second in range(seconds):
                error = lib.gme_play(decoder, len(samples), samples)
                if error:
                    raise ValueError(error.decode())
                for position in range(len(samples)-1, -1, -1):
                    if abs(samples[position]) >= 4:
                        last = second*len(samples)+position+1
                        break
            lengths[sound] = last if last <= last_sample else 0
    finally:
        lib.gme_delete(decoder)
    write_text_atomic(cache, json.dumps({'key': key, 'lengths': lengths}))
    return lengths


def emit(rom, destination):
    for name, effects in [('music.gbs', False), ('effects.gbs', True)]:
        (destination/name).write_bytes(sound_asset(rom, effects))
    lengths = effect_lengths(rom, sound_asset(rom, True), destination)
    rows = ['// Local cartridge sound assets; decoded only by the audio subsystem.']
    for name in ['music', 'effects']:
        rows.append(f'pub static ROM_{name.upper()}_GBS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"),"/{name}.gbs"));')
    rows.append(f'pub static ROM_ROOM_MUSIC: [u8;107] = {list(rom[offset(1,0x4373):offset(1,0x4373)+107])};')
    rows.append(f'pub static ROM_EFFECT_LENGTHS: [u32;160] = {lengths};')
    jingles = jingle_lengths(rom, sound_asset(rom, False), destination)
    # Frames at the Game Boy's 59.7275 Hz from stereo 44.1 kHz samples.
    frames = [round(n / 2 / 44100 * 59.7275) for n in jingles]
    rows.append(f'pub static ROM_JINGLE_FRAMES: [u16;160] = {frames};')
    # `$46`/`$65` wait on the driver's slots: the steps after a `$41` id
    # starts until slots 2-5 and 0-1 are free ($FFFF: it loops). Other ids
    # are taken to loop on slots 2-5 and leave 0-1 free.
    slots = [(LOOPS, 0)] * 160
    slots[0] = (0, 0)
    for music, free in slot_frames(rom, script_ids(rom, 0x41), destination/'slot-frames.json').items():
        slots[music] = free
    rows.append(f'pub static ROM_MUSIC_SLOT_FRAMES: [(u16, u16); 160] = {slots};'.replace("'", ''))
    rows.append(f'pub static ROM_EFFECT_MASKS: [u8;160] = {[effect_mask(rom,i) for i in range(160)]};')
    (destination/'audio.rs').write_text('\n'.join(rows))
