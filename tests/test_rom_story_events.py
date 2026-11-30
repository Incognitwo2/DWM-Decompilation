"""Check native event commands against the unmodified bank-$04 handlers.

Each case runs one command word taken from a real map script. The original
handler executes with its argument reader ($71EF), jump ($7212) and
fall-through ($55F5) replaced by recorders; name/number printers are stubbed.
"""
import os
import subprocess
import sys
import unittest
from pathlib import Path
from sm83_leaf import LeafCpu
ROOT=Path(__file__).resolve().parents[1]
sys.path.insert(0,str(ROOT/'tools'))
from extract_story import ARG_COUNTS,script_bank  # noqa: E402

def word(rom,bank,at):
    o=bank*0x4000+at-0x4000;return rom[o]|rom[o+1]<<8

# Argument index of each command's jump target.
BRANCHES={0:(1,),1:(1,),0x0e:(1,),0x14:(0,),0x15:(2,),0x23:(1,),0x28:(0,),0x2c:(0,),
          0x31:(0,),0x34:(1,),0x38:(1,),0x40:(1,),0x5f:(1,),0x60:(0,),0x64:(0,)}

# Warps hand over to the destination map; the words after them never run.
WARPS=(0x0f,0x3b,0x43,0x4f)

def occurrences(rom,ops,texts=None):
    """Command words reached from every map's script table, in script order."""
    found={op:[] for op in ops}
    for m in range(128):
        bank=script_bank(m);root=word(rom,bank,0x41ba+m*2)
        if not 0x4000<=root<0x8000:continue
        first=word(rom,bank,root)
        if not root<=first<0x8000 or (first-root)//2>200:continue
        for i in range((first-root)//2):
            todo=[word(rom,bank,root+i*2)];seen=set()
            while todo:
                pc=todo.pop()
                while 0x4000<=pc<0x7ffe and pc not in seen:
                    seen.add(pc);value=word(rom,bank,pc)
                    if value==0xffff:break
                    if value<0xff00:
                        if texts is not None:texts.append((bank,pc,value))
                        pc+=2;continue
                    op=value&255
                    if op in found and (bank,pc) not in found[op]:found[op].append((bank,pc))
                    args=[word(rom,bank,pc+2+2*k) for k in range(ARG_COUNTS[op])]
                    todo+=[args[k] for k in BRANCHES.get(op,())]
                    pc+=2+2*len(args)
                    if op==0x14 or op in WARPS:break
    return found

def rom_event(rom,bank,pc,d9df,cab4,owned,party):
    cpu=LeafCpu(rom,4);op=word(rom,bank,pc)&255
    handler=word(rom,4,0x5620+op*2)
    cpu.set_word(0xd8d5,0);cpu.mem[0xd9df]=d9df;cpu.mem[0xcab4]=cab4
    for bit in range(owned):cpu.mem[0xca94+bit//8]|=0x80>>(bit%8)
    cpu.mem[0xca8d]=len(party)
    for i,(species,skills) in enumerate(party):
        cpu.mem[0xca8e+i]=i;base=0xcac1+i*0x95
        cpu.mem[base]=2;cpu.mem[base+9]=species
        cpu.mem[base+0x29:base+0x31]=bytes(skills)
    result={'next':pc+2+2*ARG_COUNTS[op],'number':0}
    def argument(c):c.set_pair(0,word(rom,bank,pc+2*c.word(0xd8d5)))
    def jump(c):result['next']=c.pair(0)
    def number(c):result['number']=c.reg[7]
    cpu.stubs.update({0x71ef:argument,0x7212:jump,0x55f5:lambda _:None,
                      0x0c80:lambda _:None,0x09a4:number})
    cpu.run(handler,60000)
    return [result['next'],cpu.mem[0xd8e1],cpu.mem[0xd9e0],result['number'],cpu.word(0xda03)]

class RomStoryEventChecks(unittest.TestCase):
    def probe(self,cases):
        probe=Path(os.environ.get('DWM_COMBAT_PROBE',ROOT/'target/debug/combat-probe'))
        if not probe.exists():self.skipTest('Run make check to build the native probe')
        lines=[' '.join(map(str,[b,pc,d9df,cab4,owned,len(party)]+[x for s,k in party for x in [s,*k]]))
               for b,pc,d9df,cab4,owned,party in cases]
        run=subprocess.run([str(probe),'--event'],input='\n'.join(lines)+'\n',capture_output=True,text=True,check=True)
        return [list(map(int,l.split())) for l in run.stdout.splitlines()]

    def compare(self,cases,fields):
        rom=(ROOT/'Dragon_Warrior_Monsters.gbc').read_bytes()
        for case,native in zip(cases,self.probe(cases),strict=True):
            expected=rom_event(rom,*case)
            self.assertEqual([native[i] for i in fields],[expected[i] for i in fields],case)

    def test_every_reached_text_word_is_a_dialogue_id(self):
        # A miscounted argument shifts the stream onto a non-text word.
        rom=(ROOT/'Dragon_Warrior_Monsters.gbc').read_bytes()
        texts=[];occurrences(rom,(),texts)
        self.assertGreater(len(texts),2500)
        self.assertEqual([t for t in texts if t[2]>=0xa00],[])

    def test_party_skill_checks_match_the_original_handlers(self):
        rom=(ROOT/'Dragon_Warrior_Monsters.gbc').read_bytes()
        sites=occurrences(rom,(0x23,0x34,0x38))
        none=[255]*8
        parties=[[],[(0,none)],[(0,[0]+[255]*7)],[(1,none),(2,[0x5a]+[255]*7)],
                 [(1,[7,8,0x44,255,255,255,255,255]),(2,none),(3,[0x87]+[255]*7)],
                 [(4,none),(5,none),(6,[255]*7+[0x5f])],[(7,[0x10]*8),(8,[0x84]*8),(9,[3]*8)]]
        cases=[(b,pc,0,0,0,p) for op in (0x23,0x34,0x38) for b,pc in sites[op] for p in parties]
        self.assertGreater(len(cases),60)
        self.compare(cases,(0,1))

    def test_minigame_results_match_the_original_table(self):
        rom=(ROOT/'Dragon_Warrior_Monsters.gbc').read_bytes()
        sites=occurrences(rom,(0x2e,))[0x2e]
        self.assertEqual(len(sites),9)
        self.compare([(b,pc,r,0,0,[]) for b,pc in sites for r in range(0,7)],(0,2))

    def test_species_counts_match_the_original_handlers(self):
        rom=(ROOT/'Dragon_Warrior_Monsters.gbc').read_bytes()
        sites=occurrences(rom,(0x31,0x51))
        counts=[0,1,6,7,15,16,50,99,100,101,160,161,199,200,214,215,221]
        cases=[(b,pc,0,0,n,[]) for op in (0x31,0x51) for b,pc in sites[op] for n in counts]
        self.compare(cases,(0,1,3))

    def test_owned_species_checks_and_mimics_match_the_original_handlers(self):
        rom=(ROOT/'Dragon_Warrior_Monsters.gbc').read_bytes()
        sites=occurrences(rom,(0x40,0x36))
        species=[w for b,pc in sites[0x40] for w in [word(rom,b,pc+2)]]
        cases=[(b,pc,0,0,0,p) for b,pc in sites[0x40]
               for p in ([],[(species[0],[255]*8)],[(1,[255]*8),(word(rom,b,pc+2),[255]*8)])]
        self.compare(cases,(0,))
        self.compare([(b,pc,0,tier,0,[]) for b,pc in sites[0x36][:1] for tier in range(9)],(0,4))

    def test_coliseum_reruns_match_the_original_handler(self):
        # $04:$6D93 with the species lookup ($14 entry 1, sprites only) and
        # the item-name printer stubbed.
        rom=(ROOT/'Dragon_Warrior_Monsters.gbc').read_bytes()
        self.assertEqual(word(rom,0x0f,0x5a30),0xff5c)
        probe=Path(os.environ.get('DWM_COMBAT_PROBE',ROOT/'target/debug/combat-probe'))
        if not probe.exists():self.skipTest('Run make check to build the native probe')
        cases=[(seed,runs,levels) for seed in (0,1,0x1234,0xbeef,0xffff)
               for runs in (0,7,8,9,20,0x80,0x8f)
               for levels in ([1],[3,4],[9,10,2],[15,16,27],[21,33,45],[46],[99,1,1])]
        run=subprocess.run([str(probe),'--coliseum-reward'],capture_output=True,text=True,check=True,
            input=''.join(' '.join(map(str,[seed,runs,*levels]))+'\n' for seed,runs,levels in cases))
        for (seed,runs,levels),line in zip(cases,run.stdout.splitlines(),strict=True):
            cpu=LeafCpu(rom,4)
            cpu.mem[0xc899],cpu.mem[0xc89a]=seed>>8,seed&255
            cpu.mem[0xd9cf]=runs;cpu.mem[0xca8e:0xca91]=b'\xff\xff\xff'
            for i,level in enumerate(levels):
                cpu.mem[0xca8e+i]=i;cpu.mem[0xcac1+i*0x95]=2;cpu.mem[0xcb0c+i*0x95]=level
            cpu.mem[0xca8d]=len(levels)
            cpu.stubs.update({0x10:lambda _:None,0x097a:lambda _:None,0x55f5:lambda _:None})
            cpu.run(0x6d93,60000)
            expected=[cpu.mem[0xc899]<<8|cpu.mem[0xc89a],cpu.mem[0xd9cf],cpu.mem[0xd9d0],
                      cpu.mem[0xd9cd],cpu.mem[0xda02],*cpu.mem[0xd9d1:0xd9d7],
                      *cpu.mem[0xd9d9:0xd9df],*cpu.mem[0xda03:0xda09]]
            self.assertEqual(list(map(int,line.split())),expected,(seed,runs,levels))

    def test_level_cap_and_full_health_checks_match_the_original_handlers(self):
        rom=(ROOT/'Dragon_Warrior_Monsters.gbc').read_bytes()
        probe=Path(os.environ.get('DWM_COMBAT_PROBE',ROOT/'target/debug/combat-probe'))
        if not probe.exists():self.skipTest('Run make check to build the native probe')
        sites=occurrences(rom,(0x5f,0x64))
        self.assertEqual((len(sites[0x5f]),len(sites[0x64])),(3,1))
        # (level, cap, hp, max hp, mp, max mp, ailment bits)
        well,capped,hurt,drained,sick=(5,20,30,30,9,9,0),(20,20,30,30,9,9,0),(5,20,29,30,9,9,0),(5,20,30,30,0,9,0),(5,20,30,30,9,9,1)
        parties=[[],[well],[capped],[hurt],[well,drained],[well,well,sick],[capped,well,capped],
                 [(0,0,1,1,0,0,0)],[(99,99,500,999,0,0,0)],[(1,1,1,1,1,1,0)]]
        cases=[(b,pc,p) for op in (0x5f,0x64) for b,pc in sites[op] for p in parties]
        lines=[' '.join(map(str,[b,pc,*[x for m in p for x in m]])) for b,pc,p in cases]
        run=subprocess.run([str(probe),'--event-party'],input='\n'.join(lines)+'\n',capture_output=True,text=True,check=True)
        for (bank,pc,party),line in zip(cases,run.stdout.splitlines(),strict=True):
            cpu=LeafCpu(rom,4);op=word(rom,bank,pc)&255
            cpu.set_word(0xd8d5,0);cpu.mem[0xca8d]=len(party)
            for i,(level,cap,hp,max_hp,mp,max_mp,sick) in enumerate(party):
                cpu.mem[0xca8e+i]=i;base=0xcac1+i*0x95
                cpu.mem[base]=2;cpu.mem[base+0x4a]=int(sick!=0)
                cpu.mem[base+0x4b],cpu.mem[base+0x4c]=level,cap
                cpu.set_word(base+0x50,max_hp);cpu.set_word(base+0x52,hp)
                cpu.set_word(base+0x54,max_mp);cpu.set_word(base+0x56,mp)
            result={'next':pc+2+2*ARG_COUNTS[op],'cap':0}
            def argument(c):c.set_pair(0,word(rom,bank,pc+2*c.word(0xd8d5)))
            def jump(c):result['next']=c.pair(0)
            def number(c):result['cap']=c.reg[7]
            cpu.stubs.update({0x71ef:argument,0x7212:jump,0x55f5:lambda _:None,
                              0x0c80:lambda _:None,0x09a4:number})
            cpu.run(word(rom,4,0x5620+op*2),60000)
            self.assertEqual(list(map(int,line.split())),[result['next'],cpu.mem[0xd8e1],result['cap']],(hex(op),party))

    def test_party_chatter_matches_the_original_handlers(self):
        # $04:$6093 with its two far calls run as the ROM does: $03 entry 1
        # copies the species record (byte 0, the family, to DA33) and $01
        # entry 7 ($4C58) folds three tendency bytes into a personality.
        rom=(ROOT/'Dragon_Warrior_Monsters.gbc').read_bytes()
        self.assertEqual(word(rom,0x0d,0x4792),0xff2d)
        probe=Path(os.environ.get('DWM_COMBAT_PROBE',ROOT/'target/debug/combat-probe'))
        if not probe.exists():self.skipTest('Run make check to build the native probe')
        levels=(0,0x3f,0x40,0x80,0xbf,0xc0,0xff)
        cases=[(species,(t0,(t0*7)&255,t2,t3)) for species in range(0,221,11)
               for t0 in levels for t2 in levels[::2] for t3 in levels[1::2]]
        run=subprocess.run([str(probe),'--chatter'],capture_output=True,text=True,check=True,
            input=''.join(' '.join(map(str,[s,*t]))+'\n' for s,t in cases))
        for (species,tendencies),line in zip(cases,run.stdout.splitlines(),strict=True):
            cpu=LeafCpu(rom,4);base=0xcac1
            cpu.mem[0xca8d]=1;cpu.mem[0xca8e]=0;cpu.mem[base]=2;cpu.mem[base+9]=species
            # Record +$64..+$67 (CB25..CB28): physical, support, evasion, status.
            t=tendencies;cpu.mem[0xcb25:0xcb29]=bytes([t[0],t[2],t[3],t[1]])
            def far(c):
                hl=c.pair(2)
                if hl==0x0301:
                    c.mem[0xda33]=rom[3*0x4000+0x4461-0x4000+c.mem[0xda31]*0x2b]
                elif hl==0x0107:
                    sub=LeafCpu(rom,1);sub.mem[0xc000:]=c.mem[0xc000:]
                    sub.reg[2]=c.reg[2];sub.run(0x4c58);c.reg[2]=sub.reg[2]
                else:raise AssertionError(hex(hl))
            cpu.stubs.update({0x10:far,0x71ef:lambda c:c.set_pair(0,word(rom,0x0d,0x4792+2*c.word(0xd8d5)))})
            cpu.set_word(0xd8d5,0);cpu.run(0x6093,60000)
            self.assertTrue(cpu.mem[0xd8d7]&2)
            self.assertEqual(int(line),cpu.word(0xd8d9),(species,tendencies))

class RomEventYieldChecks(unittest.TestCase):
    def test_every_handler_has_a_classified_exit(self):
        from extract_story import handler_exits
        rom=(ROOT/'Dragon_Warrior_Monsters.gbc').read_bytes()
        exits=[handler_exits(rom,op) for op in range(len(ARG_COUNTS))]
        for op,kinds in enumerate(exits):
            self.assertTrue(kinds and kinds<={'ret','next','jump'},(hex(op),kinds))
        # Flag writes and branches chain ($55F5/$7212); texts' window ops,
        # moves and gifts return ($5819, $5860, $5FDB).
        self.assertEqual(exits[0x03],{'next'})
        self.assertEqual(exits[0x15],{'jump','next'})
        self.assertEqual(exits[0x14],{'jump'})
        for op in (0x06,0x0a,0x2a):
            self.assertEqual(exits[op],{'ret'},hex(op))
        # Waits return while waiting and chain once done.
        self.assertEqual(exits[0x19],{'next','ret'})


if __name__=='__main__':
    unittest.main()
