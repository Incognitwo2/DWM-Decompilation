"""Check gate encounter depth bands and floor selection against original code."""
import os
import subprocess
import unittest
from pathlib import Path
from sm83_leaf import LeafCpu
ROOT=Path(__file__).resolve().parents[1]
class RomGateProgressionChecks(unittest.TestCase):
    def setUp(self):
        self.probe=Path(os.environ.get('DWM_COMBAT_PROBE',ROOT/'target/debug/combat-probe'))
        if not self.probe.exists():self.skipTest('Run make check to build the native probe')
        self.rom=(ROOT/'Dragon_Warrior_Monsters.gbc').read_bytes()
    def test_all_gate_depth_bands_match_original_selector(self):
        cases=[(gate,depth) for gate in range(32) for depth in range(1,100)]
        expected=[]
        for gate,depth in cases:
            cpu=LeafCpu(self.rom,1)
            cpu.mem[0xc935]=gate;cpu.mem[0xc939]=depth-1
            cpu.stubs[0x1de6]=lambda c:c.set_pair(2,c.reg[7]*c.pair(0))
            cpu.run(0x69e1)
            expected.append(cpu.mem[0xca38])
        run=subprocess.run([str(self.probe),'--gate-pool'],input=''.join('%d %d\n'%c for c in cases),
                           capture_output=True,text=True,check=True)
        self.assertEqual(list(map(int,run.stdout.split())),expected)
    def test_cumulative_floor_selection_preserves_inclusive_boundaries(self):
        cases=[(kind,word) for kind in range(16) for word in range(200)]
        expected=[]
        for kind,word in cases:
            cpu=LeafCpu(self.rom,0x16)
            cpu.set_pair(2,0x71a6+kind*16);cpu.set_word(0xc899,word)
            cpu.stubs[0x12d0]=lambda _:None
            cpu.stubs[0x1e0d]=lambda c:setattr(c,'reg',c.reg[:7]+[c.pair(2)%c.reg[7]])
            cpu.run(0x5fc0)
            expected.append(cpu.reg[7])
        run=subprocess.run([str(self.probe),'--gate-terrain'],input=''.join('%d %d\n'%c for c in cases),
                           capture_output=True,text=True,check=True)
        self.assertEqual(list(map(int,run.stdout.split())),expected)
if __name__=='__main__':unittest.main()
