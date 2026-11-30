"""Compare the music fade with ROM0 `$1BD5` (start) and `$1C18` (per frame).

The cartridge runs on a Game Boy Color, where `$C81C` (the Super Game Boy
flag set by `$01A7`/`$1024`) is 0, so `$1BD5` halves the fade interval. NR50
starts at `$77`, as the driver's init (`$3331`) leaves it.
"""
import os
import subprocess
import unittest
from pathlib import Path
from sm83_leaf import LeafCpu
ROOT = Path(__file__).resolve().parents[1]


def original_trace(rom, interval, frames):
    cpu = LeafCpu(rom, 1)
    cpu.mem[0xff24] = 0x77
    cpu.mem[0xc81c] = 0
    cpu.stubs = {0x3331: lambda c: None}
    # `di`/`ei` around the music stop become `ld b,b` (the oracle has neither).
    cpu.mem[0x1c7f] = cpu.mem[0x1c83] = 0x40
    cpu.reg[7] = interval
    cpu.run(0x1bd5)
    trace = []
    for _ in range(frames):
        cpu.run(0x1c18)
        trace.append(f'{cpu.mem[0xff24]} {cpu.mem[0xc894]}')
    return ';'.join(trace)


class RomMusicFadeChecks(unittest.TestCase):
    def test_fades_match_the_original_routines(self):
        rom = (ROOT / 'Dragon_Warrior_Monsters.gbc').read_bytes()
        probe = Path(os.environ.get('DWM_COMBAT_PROBE', ROOT / 'target/debug/combat-probe'))
        if not probe.exists():
            self.skipTest('Run make check to build the native probe')
        # `start_rom_fade` passes speed >> 2 for speeds 0-127.
        cases = [(interval, 60) for interval in range(0, 32)] + [(0x80, 10), (0xff, 10)]
        run = subprocess.run([str(probe), '--music-fade'],
                             input=''.join(f'{i} {n}\n' for i, n in cases),
                             capture_output=True, text=True, check=True)
        for (interval, frames), line in zip(cases, run.stdout.splitlines(), strict=True):
            self.assertEqual(line, original_trace(rom, interval, frames), interval)


if __name__ == '__main__':
    unittest.main()
