"""Check native tournament teams and floor gold against unmodified ROM code."""
import os
import subprocess
import unittest
from pathlib import Path
from sm83_leaf import LeafCpu
ROOT=Path(__file__).resolve().parents[1]
class RomArenaChecks(unittest.TestCase):
    def probe(self,mode,cases):
        probe=Path(os.environ.get('DWM_COMBAT_PROBE',ROOT/'target/debug/combat-probe'))
        if not probe.exists():self.skipTest('Run make check to build the native probe')
        run=subprocess.run([str(probe),mode],input=''.join(' '.join(map(str,c))+'\n' for c in cases),capture_output=True,text=True,check=True)
        return run.stdout.splitlines()
    def test_all_class_and_final_teams_match_original_setup(self):
        rom=(ROOT/'Dragon_Warrior_Monsters.gbc').read_bytes()
        cases=[(rank,round) for rank in range(10) for round in range(3)]
        for case,line in zip(cases,self.probe('--arena-team',cases),strict=True):
            cpu=LeafCpu(rom,4);cpu.mem[0xd9ce],cpu.mem[0xd9cd]=case
            # Sprite lookup has no effect on the three enemy record IDs.
            cpu.stubs[0x5e10]=lambda c:c.reg.__setitem__(7,0)
            cpu.run(0x5d5b)
            self.assertEqual(list(map(int,line.split())),[cpu.word(a) for a in (0xda03,0xda05,0xda07)],case)
    def test_pickup_gold_matches_original_tier_arithmetic(self):
        rom=(ROOT/'Dragon_Warrior_Monsters.gbc').read_bytes()
        cases=[(tier,pool,depth,roll) for tier in (1,2,3) for pool in (0,16,75,127)
               for depth in (1,7,30,99) for roll in (0,12,29,49,50,99,200,255)]
        for case,line in zip(cases,self.probe('--ground-gold',cases),strict=True):
            tier,pool,depth,roll=case;cpu=LeafCpu(rom,1)
            cpu.mem[0xc93c]=tier;cpu.mem[0xca38]=pool;cpu.mem[0xc939]=depth-1;cpu.mem[0xc899]=roll
            cpu.stubs[0x5b22]=lambda _:None
            cpu.run(0x5ac5)
            self.assertEqual(int(line),cpu.word(0xd791),case)
