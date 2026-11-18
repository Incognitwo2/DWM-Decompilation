"""Compare NPC frame/delay programs with the cartridge's animation engine."""
import os
import subprocess
import unittest
from pathlib import Path
from sm83_leaf import LeafCpu
ROOT=Path(__file__).resolve().parents[1]

def original_frames(rom,sheet,mode,ticks):
    cpu=LeafCpu(rom,2)
    cpu.set_word(0xd7b4,0xc000)
    cpu.mem[0xc001]=sheet
    cpu.mem[0xc002]=mode
    frames=[]
    for _ in range(ticks):
        cpu.run(0x400d)
        frames.append(cpu.mem[0xc004])
    return frames

class RomAnimationChecks(unittest.TestCase):
    def test_npc_frame_traces_match_original_animation_engine(self):
        probe=Path(os.environ.get('DWM_COMBAT_PROBE',ROOT/'target/debug/combat-probe'))
        if not probe.exists():self.skipTest('Run make check to build the native probe')
        rom=(ROOT/'Dragon_Warrior_Monsters.gbc').read_bytes()
        cases=[(sheet,mode,160) for sheet in range(96) for mode in range(9)]
        run=subprocess.run([str(probe),'--npc-animation'],input=''.join('%d %d %d\n'%c for c in cases),
                           capture_output=True,text=True,check=True)
        for case,line in zip(cases,run.stdout.splitlines(),strict=True):
            got=list(map(int,line.split()))
            want=original_frames(rom,*case)
            self.assertEqual(got,want,f'sheet/mode/ticks={case}')
if __name__=='__main__':unittest.main()
