"""Check the cross-room jump's two axes against bank $04's handler."""
import os
import subprocess
import unittest
from pathlib import Path
from sm83_leaf import LeafCpu
ROOT=Path(__file__).resolve().parents[1]

def original_jump(rom,x,y,ticks):
    cpu=LeafCpu(rom,4)
    cpu.set_word(0xffd5,0xd7d2)
    cpu.set_word(0xffd7,0xd8f1)
    cpu.set_word(0xd7ea,x+8)
    cpu.set_word(0xd7ec,y+8)
    cpu.mem[0xd8f1]=1
    trace=[]
    for _ in range(ticks):
        cpu.set_pair(2,0xd7ec)
        cpu.run(0x487f)
        trace.append((cpu.word(0xd7ea)-8,cpu.word(0xd7ec)-8))
    return trace

class RomFieldMotionChecks(unittest.TestCase):
    def test_jump_keeps_horizontal_drift_and_last_update(self):
        probe=Path(os.environ.get('DWM_COMBAT_PROBE',ROOT/'target/debug/combat-probe'))
        if not probe.exists():self.skipTest('Run make check to build the native probe')
        rom=(ROOT/'Dragon_Warrior_Monsters.gbc').read_bytes()
        # $4892 has 39 Y entries followed by the terminator update.
        cases=[(5,x,128,40) for x in (0,32,160,230,300)]
        run=subprocess.run([str(probe),'--npc-jump'],input=''.join('%d %d %d %d\n'%c for c in cases),
                           capture_output=True,text=True,check=True)
        for case,line in zip(cases,run.stdout.splitlines(),strict=True):
            got=[tuple(map(int,row.split())) for row in line.split(';')]
            self.assertEqual(got,original_jump(rom,*case[1:]),f'code/x/y/ticks={case}')
    def test_story_lifts_falls_and_spinning_jumps_match_rom_handlers(self):
        probe=Path(os.environ.get('DWM_COMBAT_PROBE',ROOT/'target/debug/combat-probe'))
        if not probe.exists():self.skipTest('Run make check to build the native probe')
        rom=(ROOT/'Dragon_Warrior_Monsters.gbc').read_bytes()
        handlers={9:0x49d2,10:0x4a2c,11:0x4a52,12:0x4aa2,
                  14:0x4b6d,15:0x4b9b,16:0x4be7,17:0x4c33}
        cases=[(code,x,128,80) for code in handlers for x in (0,32,230,300)]
        run=subprocess.run([str(probe),'--npc-jump'],input=''.join('%d %d %d %d\n'%c for c in cases),
                           capture_output=True,text=True,check=True)
        for case,line in zip(cases,run.stdout.splitlines(),strict=True):
            code,x,y,ticks=case
            cpu=LeafCpu(rom,4)
            cpu.set_word(0xffd5,0xd7d2);cpu.set_word(0xffd7,0xd8f1)
            cpu.set_word(0xd7ea,x+8);cpu.set_word(0xd7ec,y+8)
            cpu.mem[0xd8f1]=1
            # This callback clears the movement presentation flag, not position.
            cpu.stubs[0x454b]=lambda _:None
            expected=[]
            for tick in range(ticks):
                cpu.mem[0xc8a6]=(tick+1)&255
                if cpu.mem[0xd8f1]:
                    cpu.set_pair(2,0xd7ec)
                    cpu.run(handlers[code])
                expected.append((cpu.word(0xd7ea)-8,cpu.word(0xd7ec)-8))
            got=[tuple(map(int,row.split())) for row in line.split(';')]
            self.assertEqual(got,expected,f'code/x/y/ticks={case}')
    def test_watabou_entry_arcs_match_both_directions_and_heights(self):
        probe=Path(os.environ.get('DWM_COMBAT_PROBE',ROOT/'target/debug/combat-probe'))
        if not probe.exists():self.skipTest('Run make check to build the native probe')
        rom=(ROOT/'Dragon_Warrior_Monsters.gbc').read_bytes()
        cases=[(code,160 if code==0x15 else 0,0,distance*8,distance,height)
               for code in (0x15,0x16) for distance in range(1,10) for height in range(1,5)]
        run=subprocess.run([str(probe),'--npc-jump'],input=''.join(' '.join(map(str,c))+'\n' for c in cases),
                           capture_output=True,text=True,check=True)
        for case,line in zip(cases,run.stdout.splitlines(),strict=True):
            code,x,y,ticks,distance,height=case
            cpu=LeafCpu(rom,4)
            cpu.set_word(0xffd5,0xd7d2);cpu.set_word(0xffd7,0xd8f1)
            cpu.set_word(0xd7ea,x+8);cpu.set_word(0xd7ec,y+8)
            cpu.mem[0xd8f1]=1;cpu.mem[0xd8e3]=distance;cpu.mem[0xd8e4]=height
            expected=[]
            def signed(n):return (n+32768)%65536-32768
            for _ in range(ticks):
                cpu.set_pair(2,0xd7ec)
                cpu.run(0x4da8 if code==0x15 else 0x507b)
                expected.append((signed(cpu.word(0xd7ea))-8,signed(cpu.word(0xd7ec))-8))
            got=[tuple(map(int,row.split())) for row in line.split(';')]
            self.assertEqual(got,expected,f'code/x/y/ticks/distance/height={case}')
if __name__=='__main__':unittest.main()
