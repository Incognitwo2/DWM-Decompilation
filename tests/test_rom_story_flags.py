"""Softlock guard: every flag or byte a script tests must be set somewhere.

Walks every map's scripts (all branch targets) and collects what the
flag-jump commands ($00/$01) and the byte compare ($15) read. Anything no
script writes ($02/$03 flags, $12/$13/$2F bytes) has to come from native
code. Each such case is listed below with its native source in the ROM and
the port, so a new dependency on native state fails here.
"""
import re
import sys
import unittest
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
sys.path.insert(0,str(ROOT/'tests'))
from test_rom_story_events import ARG_COUNTS,occurrences,word  # noqa: E402

# Flags tested by scripts but set only natively.
NATIVE_FLAGS={
    0x007:'$12:$4EDE the first monster taken from storage (input.rs)',
    0x050:'$12:$6C78 Medal Man prize 1 (story.rs medal_man_step)',
    0x053:'$12:$6C78 Medal Man prize 4 (story.rs medal_man_step)',
    0x2c1:'never set by the ROM: map 19 script 15 always says $3BA',
}
# Bytes compared by $15 that no script writes, with the port's source.
NATIVE_BYTES={
    0xc83c:'YES/NO and menu answers (story_input, menus)',
    0xc92c:'link-battle room state (map 112, link play is not ported)',
    0xca8d:'party count (Game::event_ram)',
    0xcab9:'stashed party count (Game::stash_party)',
    0xd7d2:'map 112 link state (not ported)',
    0xd8e1:'party slot / bracket results of $23/$34/$38/$51/$5F',
    0xd9e0:'rock-paper-scissors result ($2E)',
    0xd9e6:'rare-breed count of $16:$44DA, which can replace the offspring with an unowned species (not ported)',
    0xdb55:'battle result (battle.rs)',
    0xff92:'Terry pixel X (Game::event_ram)',
}

class StoryFlagChecks(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        path=ROOT/'Dragon_Warrior_Monsters.gbc'
        if not path.exists():raise unittest.SkipTest('ROM missing')
        cls.rom=path.read_bytes()
        cls.found=occurrences(cls.rom,(0,1,2,3,0x12,0x13,0x15,0x2f))
    def args(self,op):
        for bank,pc in self.found[op]:
            yield [word(self.rom,bank,pc+2+2*k) for k in range(ARG_COUNTS[op])]
    def test_every_tested_flag_is_set_by_a_script_or_native_code(self):
        tested={a[0] for op in (0,1) for a in self.args(op)}
        set_={a[0] for a in self.args(3)}
        self.assertGreater(len(tested),300)
        self.assertEqual(tested-set_,set(NATIVE_FLAGS))
    def test_every_compared_byte_is_written_by_a_script_or_native_code(self):
        written={a[0] for op in (0x12,0x2f) for a in self.args(op)}
        written|={a[0]+k for a in self.args(0x13) for k in (0,1)}
        compared={a[0] for a in self.args(0x15)}
        self.assertEqual(compared-written,set(NATIVE_BYTES))
        source=''.join(p.read_text() for p in (ROOT/'src').glob('*.rs')).lower()
        for address,why in NATIVE_BYTES.items():
            if 'not ported' in why:continue
            self.assertTrue(f'0x{address:04x}' in source,f'{address:04X}: {why}')
    def test_native_rom_flag_routines_have_only_the_known_callers(self):
        # $26A0 set / $26A6 clear / $26AE test with a constant flag.
        calls=[]
        for m in re.finditer(rb'\xcd(\xa0|\xa6|\xae)\x26',self.rom):calls.append(m.start())
        self.assertEqual(len(calls),8)

if __name__=='__main__':
    unittest.main()
