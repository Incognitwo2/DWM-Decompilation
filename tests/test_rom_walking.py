"""Compare native step traces with the cartridge's field routines.

Tile probes return clear floor; graphics/cell-entry presentation is stubbed.
The original input gate, turn delay, fractional carries, alignment stop and
step completion run unmodified from bank $01.
"""
import os
import random
import subprocess
import unittest
from pathlib import Path
from sm83_leaf import LeafCpu

ROOT = Path(__file__).resolve().parents[1]

def original_trace(rom, inputs):
    cpu = LeafCpu(rom, 1)
    for at, value in [(0xff92,72),(0xff95,72),(0xff9d,640),(0xff9f,512)]:
        cpu.set_word(at,value)
    cpu.mem[0xff97]=cpu.mem[0xff98]=4
    cpu.mem[0xc968]=47
    cpu.stubs[0x1e31]=lambda c:c.mem.__setitem__(0xffa9,15)
    for at in (0x10,0x546d,0x5487,0x54ac,0x54c6,0x5a66,0x5a29,0x5a4d,
               0x55d7,0x5510,0x5c65,0x5e19,0x5ea9,0x5d6d):
        cpu.stubs[at]=lambda _:None
    trace=[]
    for key in inputs:
        cpu.mem[0xc842]={0:0,1:128,2:32,3:64,4:16}[key]
        if cpu.mem[0xc8a8]:cpu.mem[0xc8a8]-=1
        if not cpu.mem[0xc8a8]:cpu.run(0x4f70)
        cpu.run(0x5277)
        trace.append((cpu.word(0xff92)-8,cpu.word(0xff95)-8,cpu.mem[0xff91],
                      cpu.mem[0xff94],cpu.mem[0xff97],cpu.mem[0xff98]))
    return trace

class RomWalkingChecks(unittest.TestCase):
    def test_field_step_traces_match_original_bytes(self):
        probe=Path(os.environ.get('DWM_COMBAT_PROBE',ROOT/'target/debug/combat-probe'))
        if not probe.exists():self.skipTest('Run make check to build the native probe')
        rom=(ROOT/'Dragon_Warrior_Monsters.gbc').read_bytes()
        cases=[]
        for direction in range(1,5):
            for held in (1,5,6,7,10,21,22,43,65):
                cases.append([direction]*held+[0]*50)
        cases += [[4]*10+[3]*30+[2]*30+[1]*30+[0]*40,
                  [4]*30+[2]*30+[4]*30+[0]*40]
        rng=random.Random(0x5277)
        for _ in range(40):
            # Stay away from world edges; test releases and changing inputs
            # while a step is underway, rather than room-boundary scrolling.
            cases.append([rng.randrange(5) for _ in range(180)])
        run=subprocess.run([str(probe),'--walking'],input=''.join(' '.join(map(str,c))+'\n' for c in cases),
                           capture_output=True,text=True,check=True)
        for inputs,line in zip(cases,run.stdout.splitlines(),strict=True):
            got=[tuple(map(int,row.split())) for row in line.split(';')]
            want=original_trace(rom,inputs)
            for frame,(a,b) in enumerate(zip(got,want,strict=True)):
                self.assertEqual(a,b,f'frame {frame}, input history {inputs[:frame+1]}')

if __name__=='__main__':unittest.main()
