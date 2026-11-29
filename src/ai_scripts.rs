//! Bank `$57` group scripts (`$57:$4302`): per-skill handlers that reject a
//! skill or adjust its weight before the action AI picks the heaviest one.
//! Each handler is named by its ROM address; the lists keep ROM order and
//! [`ported`] says which handlers are translated (the rest do nothing).
#![forbid(unsafe_code)]
use crate::combat_rules::{AiInput, ai_skill_usable};
use crate::data::SKILLS;

/// `$4308`, `$4358`, `$4404`: the physical, status and support lists.
pub const GROUP_SCRIPTS: [&[u16]; 3] = [
    &[
        0x6784, 0x45F2, 0x4702, 0x4725, 0x4745, 0x4785, 0x4AF6, 0x4B3D, 0x4C13, 0x5D4D, 0x5EE5,
        0x5F1F, 0x5F91, 0x6267, 0x6444, 0x64FB, 0x6848, 0x6A0D, 0x6A67, 0x6C62, 0x5D8E, 0x4B8C,
        0x6596, 0x6619, 0x4BCC, 0x4C41, 0x4D56, 0x4DF9, 0x4E18, 0x4E36, 0x4E76, 0x5454, 0x5BAE,
        0x5FFD, 0x6180, 0x66FB, 0x6810, 0x6B89, 0x6C8C,
    ],
    &[
        0x6784, 0x45F2, 0x4685, 0x4702, 0x4725, 0x4745, 0x4785, 0x47D9, 0x47F5, 0x4821, 0x4843,
        0x4865, 0x4890, 0x4902, 0x4A94, 0x4ACC, 0x4AF6, 0x4B3D, 0x4C13, 0x5493, 0x5B34, 0x5B4A,
        0x5BCD, 0x5BF5, 0x5C25, 0x5C5D, 0x5CC8, 0x5D4D, 0x5DE0, 0x5DFA, 0x5E10, 0x5E3E, 0x5E7E,
        0x5EA4, 0x5EBB, 0x5EE5, 0x5F1F, 0x5F91, 0x6267, 0x62A8, 0x6382, 0x63B0, 0x63E3, 0x6414,
        0x6444, 0x6474, 0x649D, 0x64CC, 0x667B, 0x6757, 0x695E, 0x6975, 0x6A0D, 0x6AB4, 0x6AF5,
        0x6BCB, 0x6C0F, 0x55C4, 0x55D6, 0x6C62, 0x6CC0, 0x6596, 0x6619, 0x69CB, 0x4BCC, 0x54BE,
        0x54E4, 0x551B, 0x55F6, 0x5660, 0x5739, 0x57FC, 0x5842, 0x593D, 0x59F7, 0x5FFD, 0x604A,
        0x608E, 0x60C8, 0x6107, 0x6144, 0x6180, 0x61BC, 0x61F1, 0x622C,
    ],
    &[
        0x6784, 0x45F2, 0x4969, 0x4983, 0x499D, 0x49B7, 0x4A5C, 0x4A94, 0x5C25, 0x5D16, 0x5D4D,
        0x5F1F, 0x5F91, 0x64FB, 0x667B, 0x66D4, 0x67B1, 0x4785, 0x4EB9, 0x4EE4, 0x4F2E, 0x4F61,
        0x4F94, 0x4FB3, 0x4FD2, 0x502C, 0x50BC, 0x5113, 0x5149, 0x51DA, 0x52DC, 0x536A, 0x53B6,
        0x53DD, 0x5411, 0x5434, 0x55F6, 0x5A4C, 0x5AEF, 0x67D5,
    ],
];

/// `$DD26` (bonus) and `$DD27` (penalty; `$FF` rejects, `$45E4`).
/// Work RAM the handlers leave behind for later skills of the same decision:
/// the heal family's `$DB61..$DB6A` flags and the `$DB58` word, which `$5660`
/// reads without writing. Each decision starts from zero (natively; the ROM
/// keeps whatever older code left there).
#[derive(Clone, Copy, Default)]
pub struct Scratch {
    flags: [u8; 10],
    db58: u16,
}

#[derive(Default)]
struct Script {
    bonus: u8,
    penalty: u8,
    scratch: Scratch,
}
impl Script {
    fn reject(&mut self) {
        self.penalty = 0xff;
    }
    /// `$455F` on `$DD26`.
    fn plus(&mut self, n: u8) {
        self.bonus = self.bonus.saturating_add(n);
    }
    /// `$455F` on `$DD27`.
    fn minus(&mut self, n: u8) {
        self.penalty = self.penalty.saturating_add(n);
    }
    fn set(&mut self, at: u16, value: u8) {
        self.scratch.flags[usize::from(at - 0xdb61)] = value;
    }
    /// Two adjacent flags summed (`$53B6`-`$5434`).
    fn pair(&self, at: u16) -> u8 {
        let i = usize::from(at - 0xdb61);
        self.scratch.flags[i].wrapping_add(self.scratch.flags[i + 1])
    }
}

/// The battle as the handlers address it.
struct View<'a> {
    input: &'a AiInput,
    id: u8,
}
impl View<'_> {
    fn me(&self) -> usize {
        self.input.slot
    }
    /// `$DB88 & 4`: the actor's side base.
    fn own(&self) -> usize {
        self.input.slot & 4
    }
    /// `$DB88 & 4 ^ 4`: the opposing side base.
    fn foe(&self) -> usize {
        (self.input.slot & 4) ^ 4
    }
    /// `$2FA5` without carry.
    fn alive(&self, slot: usize) -> bool {
        slot < 8 && self.input.slots[slot].alive
    }
    /// One byte of `$DB00..$DB41`.
    fn ram(&self, at: u16) -> u8 {
        match at {
            0xdb00 | 0xdb01 => self.input.side_flags[usize::from(at - 0xdb00)],
            0xdb02..0xdb42 => {
                let i = usize::from(at - 0xdb02);
                self.input.slots[i / 8].state[i % 8]
            }
            _ => 0,
        }
    }
    /// The word at `base + 2·index` in the stat arrays `$DBA3..$DC13`
    /// (HP, max HP, MP, max MP, ATK, DEF, AGL); an index past 7 runs into
    /// the next array.
    fn word(&self, base: u16, index: usize) -> u16 {
        let offset = usize::from(base - 0xdba3) + 2 * index;
        let Some(m) = self.input.slots.get(offset % 16 / 2) else {
            return 0;
        };
        match offset / 16 {
            0 => m.hp,
            1 => m.max_hp,
            2 => m.mp,
            3 => m.max_mp,
            4 => m.attack,
            5 => m.defense,
            6 => m.agility,
            _ => 0,
        }
    }
    /// `$DB02 + 8·slot + k`.
    fn state(&self, slot: usize, k: u16) -> u8 {
        self.ram(0xdb02 + 8 * slot as u16 + k)
    }
    /// Byte `d` of the packed resistances at `$DD28 + 7·slot` (`$52:$6A8A`).
    fn packed(&self, slot: usize, d: usize) -> u8 {
        let at = 7 * slot + d;
        let (slot, k) = (at / 7, at % 7);
        let Some(s) = self.input.slots.get(slot) else {
            return 0;
        };
        let r = |i: usize| s.ranks[i] & 3;
        let quad = if k == 0 {
            [r(26), r(0), r(1), r(2)]
        } else {
            [r(4 * k - 1), r(4 * k), r(4 * k + 1), r(4 * k + 2)]
        };
        quad[0] << 6 | quad[1] << 4 | quad[2] << 2 | quad[3]
    }
    /// `$4532` + `$52:$5206` + `$7AA6`: a slot's rank for `status`.
    fn rank(&self, slot: usize, status: u8) -> u8 {
        let byte = self.packed(slot, usize::from((status >> 2) & 0x0f));
        (byte >> (6 - 2 * (status & 3))) & 3
    }
    fn status_id(&self) -> u8 {
        SKILLS[usize::from(self.id)].status_id
    }
    fn knows(&self, slot: usize, f: impl Fn(u8) -> bool) -> bool {
        self.input.slots[slot]
            .skills
            .iter()
            .take_while(|&&id| id != 0xff)
            .any(|&id| f(id))
    }
}

/// `$4456`: rejects unless a living slot of `base..base+3` lacks `mask` in
/// state byte `k`.
fn unless_any_lacks(v: &View, s: &mut Script, base: usize, k: u16, mask: u8) {
    if !(base..base + 3).any(|c| v.alive(c) && v.state(c, k) & mask == 0) {
        s.reject();
    }
}
/// `$448C`: rejects unless a living slot holds `mask` in state byte `k`.
fn unless_any_has(v: &View, s: &mut Script, base: usize, k: u16, mask: u8) {
    if !(base..base + 3).any(|c| v.alive(c) && v.state(c, k) & mask != 0) {
        s.reject();
    }
}
/// `$4471`: rejects unless a living slot's word differs from `$0100` (the
/// helper loads it byte-swapped and tests for 1).
fn unless_any_word_not_256(v: &View, s: &mut Script, word: impl Fn(usize) -> u16) {
    if !(v.foe()..v.foe() + 3).any(|c| v.alive(c) && word(c) != 0x0100) {
        s.reject();
    }
}
/// `$7AC4`: HP above three quarters of max HP (`max/4·3`, or 1 below 4).
fn healthy(hp: u16, max: u16) -> bool {
    let threshold = if max < 0x100 {
        match max >> 2 {
            0 => 1,
            q => q * 3,
        }
    } else {
        let q = ((max as i16) >> 2) as u16;
        q.wrapping_mul(3)
    };
    threshold < hp
}
/// `$7B01`: HP above half max HP (`max/2`, or 1 below 2).
fn above_half(hp: u16, max: u16) -> bool {
    let threshold = if max < 0x100 {
        match max >> 1 {
            0 => 1,
            q => q,
        }
    } else {
        ((max as i16) >> 1) as u16
    };
    threshold < hp
}
/// `$7C7E`: the physical attacks that `$4D56` weighs against DEF.
fn strike_set(id: u8) -> bool {
    matches!(id, 0x3b | 0x3d | 0x42 | 0x44..=0x4e | 0x50 | 0x51 | 0x55..=0x57 | 0x67..=0x69 | 0xd6..=0xd8)
}
/// `$7CB5`: the attacks `$4DF9` favours at low HP.
fn desperate_set(id: u8) -> bool {
    matches!(
        id,
        0x3b | 0x3d | 0x3f | 0x40 | 0x42 | 0x50 | 0x51 | 0x55..=0x57
    )
}
/// `$7CE0`: the spells `$4E18` favours.
fn spell_set(id: u8) -> bool {
    matches!(id, 0x00..=0x13 | 0x4f | 0x52 | 0x53 | 0x58..=0x65)
}
/// The heal family of `$4FD2`-`$5113` (`$2B-$2F`, Meditate, Hustle).
fn heal_set(id: u8) -> bool {
    matches!(id, 0x2b..=0x2f | 0x93 | 0x94)
}
/// The ally form of the heal family (`$5149`-`$536A`): no Meditate.
fn ally_heal_set(id: u8) -> bool {
    matches!(id, 0x2b..=0x2f | 0x94)
}
/// `$7B7D`: the slot knows a breath (`$5C-$63`, `$6A-$6D`).
fn knows_breath(v: &View, slot: usize) -> bool {
    v.knows(slot, |id| matches!(id, 0x5c..=0x63 | 0x6a..=0x6d))
}

fn handler(v: &View, s: &mut Script, at: u16) {
    let id = v.id;
    let input = v.input;
    let (own, foe, me) = (v.own(), v.foe(), v.me());
    match at {
        // Only acts once `$D9ED` reaches `$15`, beyond ordinary play.
        0x6784 => {}
        0x45F2 => {
            if !ai_skill_usable(input, id) {
                s.reject();
            }
        }
        0x4685 => {
            let db = |k| v.state(me, k);
            match id {
                0x41 if db(4) & 0x03 != 0 => s.reject(),
                0x54 if db(4) & 0xc0 != 0 => s.reject(),
                0x8f if db(6) & 0x02 != 0 => s.reject(),
                0x27 | 0x28 if db(2) & 0x22 != 0 => s.reject(),
                0x24 => unless_any_lacks(v, s, own, 2, 0x04),
                _ => {}
            }
        }
        0x4702 if matches!(id, 0x67 | 0x6c | 0x6d) => unless_any_lacks(v, s, foe, 0, 0x02),
        0x4725 if matches!(id, 0x67 | 0x6c) => unless_any_lacks(v, s, foe, 0, 0x03),
        0x4745
            if matches!(
                id,
                0x15 | 0x16 | 0x2a | 0x68 | 0x6a | 0x70 | 0x72 | 0x73 | 0x78..=0x7d | 0xdc
            ) =>
        {
            unless_any_lacks(v, s, foe, 0, 0x8c)
        }
        0x4785
            if matches!(
                id,
                0x15..=0x19
                    | 0x1c..=0x28
                    | 0x2a
                    | 0x68..=0x6b
                    | 0x6e
                    | 0x70
                    | 0x72
                    | 0x73
                    | 0x77..=0x80
                    | 0x88..=0xd9
                    | 0xdc
            ) =>
        {
            unless_any_lacks(v, s, foe, 0, 0x40)
        }
        0x47D9 if id == 0x18 => unless_any_lacks(v, s, foe, 1, 0x02),
        0x47F5 if matches!(id, 0x19 | 0x2a | 0x6e | 0xda | 0xdc) => {
            unless_any_lacks(v, s, foe, 0, 0x10)
        }
        0x4821 if matches!(id, 0x1c | 0x1d) => {
            unless_any_word_not_256(v, s, |c| input.slots[c].defense)
        }
        0x4843 if matches!(id, 0x20 | 0x21) => {
            unless_any_word_not_256(v, s, |c| input.slots[c].agility)
        }
        0x4865 if matches!(id, 0x2a | 0x70 | 0x78..=0x7d | 0xdc) => {
            unless_any_lacks(v, s, foe, 3, 0x3f)
        }
        0x4969 if id == 0x34 => unless_any_has(v, s, own, 0, 0xc0),
        0x4983 if id == 0x35 => unless_any_has(v, s, own, 0, 0x10),
        0x499D if id == 0x36 => unless_any_has(v, s, own, 0, 0x20),
        0x49B7 => match id {
            0x93 => {
                let m = &input.slots[me];
                if healthy(m.hp, m.max_hp) {
                    s.reject();
                }
            }
            0x2b..=0x2f | 0x94 => {
                let hurt = (own..own + 3).any(|c| {
                    let m = &input.slots[c];
                    v.alive(c) && !healthy(m.hp, m.max_hp)
                });
                if !hurt {
                    s.reject();
                }
            }
            _ => {}
        },
        0x4A5C if matches!(id, 0x14 | 0x32 | 0x96) => {
            let others: Vec<_> = (own..own + 3).filter(|&c| c != me && v.alive(c)).collect();
            if !others.is_empty() && others.iter().all(|&c| v.state(c, 0) & 0x40 != 0) {
                s.reject();
            }
        }
        0x4A94 => {
            if input.class == 2
                && matches!(id, 0x24 | 0x8a | 0x8b | 0x8f | 0x92)
                && !(foe..foe + 3).any(|c| v.alive(c) && knows_breath(v, c))
            {
                s.reject();
            }
        }
        0x4ACC if id == 0x43 => {
            if !v.knows(me, |k| (0x5c..0x64).contains(&k)) {
                s.reject();
            }
        }
        0x4AF6 if matches!(id, 0x03..=0x19 | 0x1d | 0x21 | 0xda) && !matches!(id, 0x12 | 0x15) => {
            if (foe..foe + 3).any(|c| v.alive(c) && v.state(c, 2) & 0x22 != 0) {
                s.reject();
            }
        }
        0x4B3D if matches!(id, 0x5c..=0x63 | 0x6a..=0x6d) => {
            let side = v.ram(0xdb00 + (foe as u16 >> 2));
            let blocked = (foe..foe + 3)
                .any(|c| v.alive(c) && (v.state(c, 2) & 0x48 != 0 || v.state(c, 6) & 0x02 != 0));
            if side & 0x60 != 0 || blocked {
                s.reject();
            }
        }
        0x4B8C => {
            // A dead slot skips the `inc hl`, so the next slot is read one
            // byte early (its `$DB07`/`$DB08`).
            if input.class == 2 && SKILLS[usize::from(id)].flags7 & 0x80 != 0 {
                let mut at = 0xdb08 + 8 * foe as u16;
                for c in foe..foe + 3 {
                    if v.alive(c) {
                        if v.ram(at) & 0x20 != 0 || v.ram(at + 1) & 0x05 != 0 {
                            s.minus(20);
                            break;
                        }
                        at += 1;
                    }
                    at += 7;
                }
            }
        }
        0x4BCC => {
            let status = v.status_id();
            if status != 0 {
                let (mut count, mut sum) = (0u8, 0u8);
                for c in foe..foe + 3 {
                    if v.alive(c) {
                        count = count.wrapping_add(1);
                        sum = sum.wrapping_add(v.rank(c, status));
                    }
                }
                if count >= sum {
                    s.plus(20);
                }
            }
        }
        0x4C13 => {
            let status = v.status_id();
            if !(foe..foe + 3).any(|c| v.alive(c) && v.rank(c, status) != 3) {
                s.reject();
            }
        }
        0x4D56 if strike_set(id) => {
            let attack = input.slots[me].attack;
            // `$7DBE` means to average the opponents' DEF but adds its running
            // total (0) back into each DEF, so the sum stays 0. One living
            // opponent keeps 0 and two halve it; otherwise `$1E0D` divides by
            // A, which still holds the sum's high byte (0): 0/0 = `$FFFF`.
            let living = (foe..foe + 3).filter(|&c| v.alive(c)).count();
            let average = if matches!(living, 1 | 2) { 0 } else { 0xffff };
            if attack >= average {
                s.plus(10);
            }
            let mut lowest = if v.alive(foe) {
                input.slots[foe].defense
            } else {
                0xffff
            };
            for (c, slot) in input.slots.iter().enumerate().skip(foe + 1).take(2) {
                if v.alive(c) && slot.defense < lowest {
                    lowest = slot.defense;
                }
            }
            if attack >= lowest {
                s.plus(5);
            }
        }
        0x4DF9 if desperate_set(id) => {
            let m = &input.slots[me];
            if m.max_hp.wrapping_mul(2) >= m.hp.wrapping_mul(3) {
                s.plus(5);
            }
            if m.max_mp < m.max_hp {
                s.plus(5);
            }
        }
        0x4E18 if spell_set(id) => {
            let m = &input.slots[me];
            if m.mp < m.max_mp >> 1 {
                s.plus(10);
            }
            if m.max_mp >= m.max_hp {
                s.plus(10);
            }
        }
        // The count loop never advances its slot: it tests the first
        // opponent three times.
        0x4E36 if matches!(id, 0x03..=0x13 | 0x4f | 0x57 | 0x59..=0x66) => {
            if v.alive(foe) {
                s.plus(20);
            }
        }
        0x4E76 if matches!(id, 0x3f | 0x40) => {
            // `$2FCC` runs with A still the opposing side base, so this is the
            // first opponent's ATK, not the actor's.
            let twice = input.slots[foe].attack.wrapping_mul(2);
            if (foe..foe + 3).any(|c| v.alive(c) && input.slots[c].defense >= twice) {
                s.plus(10);
            }
        }
        0x4EB9 if matches!(id, 0x30 | 0x31 | 0x95) => {
            if (own..own + 3).any(|c| input.slots[c].present && !v.alive(c)) {
                s.plus(45);
            }
        }
        0x4EE4 if matches!(id, 0x32 | 0x96) => {
            let count = usize::from(input.counts[own / 4]);
            let alone = count != 1 && !(own..own + count).any(|c| c != me && v.alive(c));
            let m = &input.slots[me];
            if alone && m.hp <= m.max_hp / 5 {
                s.plus(100);
            }
        }
        0x4F2E | 0x4F61 | 0x4F94 | 0x4FB3 => {
            let (skill, masks): (u8, &[u8]) = match at {
                0x4F2E => (0x33, &[0x01, 0x02]),
                0x4F61 => (0x34, &[0x40, 0x8c]),
                0x4F94 => (0x35, &[0x10]),
                _ => (0x36, &[0x20]),
            };
            if id == skill || id == 0x81 {
                for &mask in masks {
                    if (own..own + 3).any(|c| v.alive(c) && v.state(c, 0) & mask != 0) {
                        s.plus(15);
                    }
                }
            }
        }
        0x4FD2 if heal_set(id) => {
            let m = &input.slots[me];
            let low = !healthy(m.hp, m.max_hp);
            s.set(0xdb61, u8::from(low));
            if low && !matches!(id, 0x2d | 0x2f) {
                s.plus(5);
            }
        }
        0x502C if heal_set(id) => {
            let m = &input.slots[me];
            s.set(0xdb63, 0);
            if !above_half(m.hp, m.max_hp) {
                s.set(0xdb63, 1);
                s.plus(10);
                let low = m.max_hp / 4 >= m.hp;
                s.set(0xdb65, u8::from(low));
                if low {
                    s.plus(5);
                }
            }
        }
        0x50BC if heal_set(id) => {
            let m = &input.slots[me];
            let low = m.max_hp / 10 >= m.hp;
            s.set(0xdb67, u8::from(low));
            if low && id != 0x2e {
                s.plus(5);
            }
        }
        0x5113 if heal_set(id) => {
            let low = input.slots[me].hp == 1;
            s.set(0xdb69, u8::from(low));
            if low && id != 0x2e {
                s.plus(5);
            }
        }
        0x5149 | 0x51DA | 0x52DC | 0x536A if ally_heal_set(id) => {
            // `$6371`: the side's member count bounds each scan.
            let count = usize::from(input.counts[own / 4]);
            let others = |test: &dyn Fn(u16, u16) -> bool| {
                (own..own + count)
                    .filter(|&c| c != me && v.alive(c))
                    .filter(|&c| {
                        let m = &input.slots[c];
                        test(m.hp, m.max_hp)
                    })
                    .count() as u8
            };
            // `$7B35`/`$7B59` divide through `$2F4B` → `$1E0D`, which leaves
            // D = 0. These loops keep the actor's slot in D for the self-skip,
            // so after the first test it skips slot 0 instead.
            let divided = |divisor: u16| {
                let mut skip = me;
                (own..own + count)
                    .filter(|&c| {
                        if c == skip || !v.alive(c) {
                            return false;
                        }
                        skip = 0;
                        let m = &input.slots[c];
                        m.max_hp / divisor >= m.hp
                    })
                    .count() as u8
            };
            match at {
                0x5149 => {
                    let n = others(&|hp, max| !healthy(hp, max));
                    s.set(0xdb62, n);
                    if !matches!(id, 0x2d | 0x2f) && n != 0 {
                        s.plus(5);
                    }
                }
                0x51DA => {
                    let n = others(&|hp, max| !above_half(hp, max));
                    s.set(0xdb64, n);
                    if n != 0 {
                        s.plus(10);
                        let n = divided(4);
                        s.set(0xdb66, n);
                        if n != 0 {
                            s.plus(5);
                        }
                    }
                }
                0x52DC => {
                    let n = divided(10);
                    s.set(0xdb68, n);
                    if n != 0 && id != 0x2e {
                        s.plus(5);
                    }
                }
                _ => {
                    let n = others(&|hp, _| hp == 1);
                    s.set(0xdb6a, n);
                    if n != 0 && id != 0x2e {
                        s.plus(5);
                    }
                }
            }
        }
        0x53B6 if matches!(id, 0x2e | 0x2f | 0x94) => {
            if s.pair(0xdb61) >= 2 && id != 0x2f {
                s.plus(5);
            }
        }
        0x53DD if matches!(id, 0x2e | 0x2f | 0x94) => {
            if s.pair(0xdb63) >= 2 {
                s.plus(15);
                if s.pair(0xdb65) >= 2 {
                    s.plus(10);
                }
            }
        }
        0x5411 if id == 0x2f => {
            if s.pair(0xdb67) >= 2 {
                s.plus(10);
            }
        }
        0x5434 if id == 0x2f => {
            if s.pair(0xdb69) >= 2 {
                s.plus(10);
            }
        }
        // Charged up (`$DB06` bits 0-1) or doubled up (`$DB03` bits 2-3).
        0x5454 if matches!(id, 0x44..=0x4e | 0x50 | 0x51 | 0x55 | 0x57 | 0x67..=0x69 | 0xd6..=0xd8) => {
            if v.state(me, 4) & 0x03 != 0 || v.state(me, 1) & 0x0c != 0 {
                s.plus(20);
            }
        }
        0x5493 if matches!(id, 0x25 | 0x41) => unless_any_lacks(v, s, own, 1, 0x0c),
        // `$54BE` loads the actor into E, but `$62E0` reuses E as its loop
        // counter and leaves it one past the opponents: slot foe+3 is tested.
        0x54BE if class2(input) && matches!(id, 0x25 | 0x41 | 0x7a) => {
            if matched_attack(input, foe, foe + 3) {
                s.plus(20);
            }
        }
        // `$54E4` checks the whole side, fainted or absent slots included.
        0x54E4 if class2(input) && matches!(id, 0x1c | 0x1d | 0x25 | 0x7a | 0x82) => {
            if (own..own + 3).any(|e| matched_attack(input, foe, e)) {
                s.plus(10);
            }
        }
        0x551B if class2(input) && matches!(id, 0x18 | 0x1e | 0x1f | 0x72 | 0x73 | 0x77) => {
            let mut sum = 0u16;
            let mut count = 0;
            for (c, slot) in input.slots.iter().enumerate().skip(foe).take(3) {
                if v.alive(c) && (v.state(c, 1) & 0x02 != 0 || v.state(c, 5) & 0x03 != 0) {
                    sum = sum.wrapping_add(slot.attack);
                    count += 1;
                }
            }
            if count != 0 {
                // `$1E0D` divides the ATK sum by its own high byte (A still
                // holds it); 0 gives `$FFFF`. The own-side DEF "average" is
                // `$7DBE`'s 0 or `$FFFF`, doubled.
                let quotient = match sum >> 8 {
                    0 => 0xffff,
                    high => sum / high,
                };
                let living = (own..own + 3).filter(|&c| v.alive(c)).count();
                let average: u16 = if matches!(living, 1 | 2) { 0 } else { 0xffff };
                s.scratch.db58 = quotient;
                if average.wrapping_shl(1) < quotient {
                    s.plus(10);
                }
            }
        }
        0x55C4 if id == 0x24 => unless_any_unguarded(v, s, own),
        0x55D6 if class2(input) && matches!(id, 0x26 | 0x43 | 0x7f) => {
            unless_any_unguarded(v, s, foe)
        }
        // An opponent knows one of the group-1 spells 2, 5, 8, 11, 14, 17-19.
        0x55F6 if class2(input) && matches!(id, 0x17 | 0x26..=0x28 | 0x7f) => {
            let strong = |id: u8| matches!(id, 0x02 | 0x05 | 0x08 | 0x0b | 0x0e | 0x11..=0x13);
            if (foe..foe + 3).any(|c| {
                v.alive(c)
                    && input.slots[c]
                        .skills
                        .iter()
                        .map_while(|&k| (group_of(k) != 0).then_some(k))
                        .any(|k| group_of(k) == 1 && strong(k))
            }) {
                s.plus(10);
            }
        }
        0x5660 if class2(input) && matches!(id, 0x20..=0x23) => {
            // `$44F7` + `$1E0D`: a side's average AGL (`$FFFF` if all down).
            let average = |base: usize| {
                let living = (base..base + 3).filter(|&c| v.alive(c));
                let sum = living
                    .clone()
                    .fold(0u16, |t, c| t.wrapping_add(input.slots[c].agility));
                match living.count() as u16 {
                    0 => 0xffff,
                    n => sum / n,
                }
            };
            let theirs = average(foe);
            if (own..own + 3).any(|c| v.alive(c) && input.slots[c].agility < theirs) {
                s.plus(10);
            }
            // Compared with `$DB58`, which this handler never sets.
            if average(own) < s.scratch.db58 {
                s.plus(10);
            }
        }
        // `$5739` scales the actor's index twice, so it compares against the
        // stats of "slot 2·actor" (later slots read into the next array).
        // The max MP test skips its increment.
        0x5739 if id == 0x29 && class2(input) => {
            let e = 2 * me;
            let max_hp = v.word(0xdbb3, e);
            s.scratch.db58 = v.word(0xdbd3, e);
            let (attack, defense) = (v.word(0xdbe3, e), v.word(0xdbf3, e));
            let count: usize = (foe..foe + 3)
                .filter(|&c| v.alive(c))
                .map(|c| {
                    let m = &input.slots[c];
                    usize::from(m.max_hp >= max_hp)
                        + usize::from(m.attack >= attack)
                        + usize::from(m.defense >= defense)
                })
                .sum();
            if count >= 3 {
                s.plus(20);
            }
        }
        0x57FC if class2(input) && matches!(id, 0x1a | 0x1b | 0x76) => {
            // `$DB58` keeps the max MP word's address.
            s.scratch.db58 = 0xdbd3 + 2 * me as u16;
            let m = &input.slots[me];
            if m.max_mp / 10 < m.mp {
                s.plus(10);
            }
        }
        // Counts the opponents' wards, plus the actor's side flags once per
        // living opponent.
        0x5842 if id == 0x80 && class2(input) => {
            let side = v.ram(0xdb00 + (me as u16 >> 2 & 1));
            let count: u32 = (foe..foe + 3)
                .filter(|&c| v.alive(c))
                .map(|c| {
                    (v.state(c, 1) & 0x3f).count_ones()
                        + (v.state(c, 2) & 0x7f).count_ones()
                        + (v.state(c, 3) & 0xc0).count_ones()
                        + u32::from(v.state(c, 5) & 0xc0 != 0)
                        + u32::from(v.state(c, 5) & 0x0c != 0)
                        + u32::from(v.state(c, 6) & 0x40 != 0)
                        + (side & 0x2c).count_ones()
                })
                .sum();
            if count >= 3 {
                s.plus(20);
            }
        }
        0x593D if id == 0x83 && class2(input) => {
            let listed = |c: usize| input.slots[c].skills.into_iter().take_while(|&k| k != 0xff);
            let living = (own..own + 3).filter(|&c| v.alive(c));
            let spells: usize = living
                .clone()
                .map(|c| {
                    listed(c)
                        .filter(|&k| k < 0x3a || matches!(k, 0xd5 | 0xda | 0xdc))
                        .count()
                })
                .sum();
            if living.count() >= spells {
                let strong = |k: u8| matches!(k, 0x02 | 0x05 | 0x08 | 0x0b | 0x0e | 0x11..=0x13);
                let known: usize = (foe..foe + 3)
                    .filter(|&c| v.alive(c))
                    .map(|c| listed(c).filter(|&k| strong(k)).count())
                    .sum();
                if known >= 2 {
                    s.plus(20);
                }
            }
        }
        // Every opponent slot, down or absent too; the end-of-list `$FF`
        // also matches, so any list shorter than 8 qualifies.
        0x59F7
            if class2(input)
                && matches!(id, 0x26 | 0x7f)
                && (foe..foe + 3).any(|c| {
                    input.slots[c]
                        .skills
                        .iter()
                        .any(|&k| matches!(k, 0xff | 0x4f | 0x59 | 0x5b | 0x64 | 0x65 | 0xd9))
                }) =>
        {
            s.plus(10)
        }
        // Nearly full HP: rescue an ally near death, but give up at the first
        // ally whose HP is not below the actor's.
        0x5A4C if matches!(id, 0x88 | 0x89 | 0x8f) => {
            let m = &input.slots[me];
            if m.hp.wrapping_add(m.max_hp / 10) < m.max_hp {
                return;
            }
            let mut low = 0;
            for (c, ally) in input.slots.iter().enumerate().skip(own).take(3) {
                if c == me || !v.alive(c) {
                    continue;
                }
                if (ally.max_hp / 10).max(1) >= ally.hp {
                    low += 1;
                }
                if ally.hp >= m.hp {
                    return;
                }
            }
            if low != 0 {
                s.plus(20);
            }
        }
        0x5AEF if matches!(id, 0x8c | 0x8e | 0x90) => {
            let m = &input.slots[me];
            if m.max_hp / 10 >= m.hp {
                s.plus(20);
            }
        }
        0x5B34 if id == 0x41 && v.state(me, 1) & 0x04 != 0 => s.reject(),
        // Rejects unless an opponent without `$DB03` bit 0 knows a skill
        // below `$1B` or one of `$1C`, `$1D`, `$20`, `$21`, `$DA`.
        0x5B4A if class2(input) && matches!(id, 0x27 | 0x28) => {
            if !(foe..foe + 3).any(|c| {
                v.alive(c)
                    && v.state(c, 1) & 0x01 == 0
                    && input.slots[c]
                        .skills
                        .iter()
                        .take_while(|&&k| k != 0xff)
                        .any(|&k| k < 0x1b || matches!(k, 0x1c | 0x1d | 0x20 | 0x21 | 0xda))
            }) {
                s.reject();
            }
        }
        0x5BAE if matches!(id, 0x5c..=0x63) && v.state(me, 4) & 0x30 != 0 => s.plus(30),
        0x5BCD if id == 0x6f => unless_any_lacks(v, s, foe, 0, 0x20),
        0x5BF5 if matches!(id, 0x17 | 0x27 | 0x28) => unless_any_lacks(v, s, foe, 1, 0x01),
        0x5C25 if matches!(id, 0x24 | 0x8a | 0x8b | 0x8f | 0x92) => {
            unless_any_lacks(v, s, foe, 1, 0x80)
        }
        // Rejects when every opponent has `$DB03` bit 6. Class 2 then scans
        // opponents in order: a slot's list ends at `$FF` or any skill below
        // `$75` (bar `$6E`/`$71`), and a full list of 8 rejects at once.
        0x5C5D if id == 0x91 => {
            if !(foe..foe + 3).any(|c| v.alive(c) && v.state(c, 1) & 0x40 == 0) {
                s.reject();
                return;
            }
            if !class2(input) {
                return;
            }
            for (c, slot) in input.slots.iter().enumerate().skip(foe).take(3) {
                if !v.alive(c) {
                    continue;
                }
                let mut full = true;
                for &k in &slot.skills {
                    if k == 0xff {
                        full = false;
                        break;
                    }
                    if matches!(k, 0x6e | 0x71 | 0x75..=0x78 | 0x91 | 0x94 | 0x96) {
                        return;
                    }
                    if k < 0x75 {
                        full = false;
                        break;
                    }
                }
                if full {
                    break;
                }
            }
            s.reject();
        }
        0x5CC8 if class2(input) && matches!(id, 0x17 | 0x27 | 0x28) => {
            if !(foe..foe + 3).any(|c| {
                v.alive(c)
                    && input.slots[c]
                        .skills
                        .iter()
                        .take_while(|&&k| k != 0xff)
                        .any(|&k| k < 0x3a || matches!(k, 0xd5 | 0xda | 0xdc))
            }) {
                s.reject();
            }
        }
        // Rejects unless an ally carries an ailment or a removable state.
        0x5D16 if id == 0x81 => {
            if !(own..own + 3).any(|c| {
                v.alive(c)
                    && (v.state(c, 0) != 0
                        || v.state(c, 1) & 0xc3 != 0
                        || v.state(c, 3) & 0x80 != 0
                        || v.state(c, 5) & 0x03 != 0
                        || v.state(c, 6) & 0x80 != 0)
            }) {
                s.reject();
            }
        }
        // Rejects unless at least two of the side are in the battle.
        0x5D4D
            if matches!(
                id,
                0x14 | 0x30..=0x32 | 0x34 | 0x35 | 0x88 | 0x89 | 0x95 | 0x96
            ) =>
        {
            if (own..own + 3).filter(|&c| input.slots[c].present).count() < 2 {
                s.reject();
            }
        }
        // Against a lone opponent, group attacks lose 20 (`$57` is rejected).
        0x5D8E
            if matches!(id, 0x03..=0x11 | 0x13 | 0x14 | 0x4f | 0x57 | 0x59..=0x66 | 0x71)
                && (foe..foe + 3).filter(|&c| v.alive(c)).count() == 1 =>
        {
            if id == 0x57 {
                s.reject();
            } else {
                s.minus(20);
            }
        }
        0x5DE0 if matches!(id, 0x8a | 0x8b) && v.state(me, 2) & 0x48 != 0 => s.reject(),
        0x5DFA if id == 0x1b && v.state(me, 2) & 0x01 != 0 => s.reject(),
        // LegSweep/BigTrip need an opponent that cannot fly (`$DB8B` bit 4).
        0x5E10 if matches!(id, 0x7b | 0x7c) => {
            if !(foe..foe + 3).any(|c| v.alive(c) && !input.slots[c].flier) {
                s.reject();
            }
        }
        0x5E3E if id == 0x74 => {
            if !(foe..foe + 3)
                .any(|c| v.alive(c) && v.packed(c, 2) & 0x30 != 0x30 && v.state(c, 3) & 0x80 == 0)
            {
                s.reject();
            }
        }
        0x5E7E if id == 0x26 => unless_any_lacks(v, s, own, 3, 0x40),
        0x5EA4 if id == 0x77 && v.state(me, 5) & 0x0c != 0 => s.reject(),
        0x5EBB if matches!(id, 0x72 | 0x73) => unless_any_lacks(v, s, own, 5, 0x03),
        0x5EE5 if matches!(id, 0x00..=0x19 | 0x1c | 0x1d | 0x20 | 0x21 | 0xda) => {
            unless_any_lacks(v, s, foe, 2, 0x22)
        }
        // Rejects when every opponent is Iron (`$DB07` bits 6-7).
        0x5F1F
            if matches!(
                id,
                0x00..=0x19
                    | 0x1c
                    | 0x1d
                    | 0x20
                    | 0x21
                    | 0x2a
                    | 0x3b..=0x40
                    | 0x44
                    | 0x53
                    | 0x55..=0x7f
                    | 0x82
                    | 0x88
                    | 0x89
                    | 0x8c..=0x92
                    | 0xd6..=0xdb
                    | 0xdd
            ) =>
        {
            unless_any_lacks(v, s, foe, 5, 0xc0)
        }
        // Rejects unless an opponent is free (`$2F76`).
        0x5F91
            if matches!(
                id,
                0x15 | 0x16
                    | 0x19
                    | 0x2a
                    | 0x6a
                    | 0x6b
                    | 0x6e
                    | 0x70
                    | 0x72
                    | 0x73
                    | 0x77
                    | 0x78
                    | 0x7a..=0x7d
                    | 0x80..=0x82
                    | 0x88
                    | 0x89
                    | 0x8c
                    | 0x8e..=0x90
                    | 0xda
                    | 0xdc
            ) =>
        {
            if !(foe..foe + 3).any(|c| free(v, c)) {
                s.reject();
            }
        }
        // +20 when the free opponents' ranks sum to at most their count.
        0x5FFD
            if matches!(
                id,
                0x15 | 0x16 | 0x19 | 0x68..=0x6b | 0x6e | 0x70 | 0x78 | 0x79 | 0x7b..=0x7d | 0xda
            ) =>
        {
            rank_sum(v, s, 20, |c| free(v, c))
        }
        0x604A if matches!(id, 0x18 | 0x72 | 0x73) => rank_sum(v, s, 10, |c| {
            v.alive(c) && v.state(c, 1) & 0x02 == 0 && v.state(c, 5) & 0x03 == 0
        }),
        0x608E if id == 0x17 => rank_sum(v, s, 30, |c| {
            v.alive(c) && knows_spell(v, c) && v.state(c, 1) & 0x01 == 0
        }),
        0x60C8 if matches!(id, 0x17 | 0x75 | 0x76) => {
            rank_sum(v, s, 10, |c| v.alive(c) && input.slots[c].mp != 0)
        }
        0x6107 if matches!(id, 0x1c | 0x1d | 0x7a) => {
            rank_sum(v, s, 10, |c| v.alive(c) && input.slots[c].defense >= 2)
        }
        0x6180 if matches!(id, 0x67 | 0x6c | 0x6d) => {
            rank_sum(v, s, 10, |c| v.alive(c) && v.state(c, 0) & 0x03 == 0)
        }
        0x61BC if id == 0x6f => rank_sum(v, s, 10, |c| v.alive(c) && v.state(c, 0) & 0x20 == 0),
        // `$7EF4`: knows one of `$6E`, `$71`, `$75-$78`, `$91`, `$94`, `$96`.
        0x61F1 if id == 0x91 => rank_sum(v, s, 10, |c| {
            v.alive(c)
                && v.knows(c, |k| {
                    matches!(k, 0x6e | 0x71 | 0x75..=0x78 | 0x91 | 0x94 | 0x96)
                })
                && v.state(c, 1) & 0x40 == 0
        }),
        // `$7EC0`: knows `$43`, a breath (`$5C-$63`, `$6A-$6D`) or `$8F`.
        0x622C if id == 0x92 => rank_sum(v, s, 10, |c| {
            v.alive(c)
                && v.knows(c, |k| matches!(k, 0x43 | 0x5c..=0x63 | 0x6a..=0x6d | 0x8f))
                && v.state(c, 1) & 0x80 == 0
        }),
        0x6144 if matches!(id, 0x20 | 0x21) => {
            rank_sum(v, s, 10, |c| v.alive(c) && input.slots[c].agility >= 2)
        }
        // `$7D73` + `$7DA4`: the same tests as `$5FFD`-`$6144`, rejecting
        // unless a passing opponent is not immune (rank 3).
        0x6267
            if matches!(
                id,
                0x15 | 0x16 | 0x19 | 0x68..=0x6b | 0x6e | 0x70 | 0x78 | 0x79 | 0x7b..=0x7d | 0xda
            ) =>
        {
            unless_any_vulnerable(v, s, |c| free(v, c))
        }
        0x62A8 if matches!(id, 0x18 | 0x72 | 0x73) => unless_any_vulnerable(v, s, |c| {
            v.alive(c) && v.state(c, 1) & 0x02 == 0 && v.state(c, 5) & 0x03 == 0
        }),
        0x6382 if id == 0x17 => unless_any_vulnerable(v, s, |c| {
            v.alive(c) && knows_spell(v, c) && v.state(c, 1) & 0x01 == 0
        }),
        0x63B0 if matches!(id, 0x1a | 0x75 | 0x76) => {
            unless_any_vulnerable(v, s, |c| v.alive(c) && input.slots[c].mp != 0)
        }
        0x63E3 if matches!(id, 0x1c | 0x1d | 0x7a) => {
            unless_any_vulnerable(v, s, |c| v.alive(c) && input.slots[c].defense >= 2)
        }
        0x6414 if matches!(id, 0x20 | 0x21) => {
            unless_any_vulnerable(v, s, |c| v.alive(c) && input.slots[c].agility >= 2)
        }
        0x6444 if matches!(id, 0x67 | 0x6c | 0x6d) => {
            unless_any_vulnerable(v, s, |c| v.alive(c) && v.state(c, 0) & 0x03 == 0)
        }
        0x6474 if id == 0x6f => {
            unless_any_vulnerable(v, s, |c| v.alive(c) && v.state(c, 0) & 0x20 == 0)
        }
        0x649D if id == 0x91 => unless_any_vulnerable(v, s, |c| {
            v.alive(c)
                && v.knows(c, |k| {
                    matches!(k, 0x6e | 0x71 | 0x75..=0x78 | 0x91 | 0x94 | 0x96)
                })
                && v.state(c, 1) & 0x40 == 0
        }),
        0x64CC if id == 0x92 => unless_any_vulnerable(v, s, |c| {
            v.alive(c)
                && v.knows(c, |k| matches!(k, 0x43 | 0x5c..=0x63 | 0x6a..=0x6d | 0x8f))
                && v.state(c, 1) & 0x80 == 0
        }),
        // Means to compare each ally's HP with a quarter of its max HP, but
        // loads the max HP word's address instead, which no HP reaches. So it
        // rejects when all three slots are alive, and stops (keeping the
        // skill) at the first that is not.
        0x64FB if matches!(id, 0x14 | 0x32 | 0x96) => {
            let mut count = 0;
            for c in own..own + 3 {
                if !v.alive(c) {
                    s.set(0xdb66, count);
                    return;
                }
                count += 1;
            }
            s.set(0xdb66, count);
            s.reject();
        }
        // An Imitating opponent (`$4572`, `$DB08` bit 3) costs 30.
        0x6596
            if class2(input)
                && matches!(
                    id,
                    0x03..=0x11
                        | 0x13
                        | 0x14
                        | 0x16..=0x19
                        | 0x1d
                        | 0x21
                        | 0x3c
                        | 0x3e
                        | 0x4f
                        | 0x52
                        | 0x53
                        | 0x57
                        | 0x59..=0x66
                        | 0x6a..=0x6f
                        | 0x71
                        | 0x7c
                        | 0x7d
                        | 0xd5
                        | 0xd9
                        | 0xda
                        | 0xdc
                )
                && (foe..foe + 3).any(|c| v.alive(c) && v.state(c, 6) & 0x08 != 0) =>
        {
            s.minus(30)
        }
        // Costs 20 unless some living opponent is not Imitating.
        0x6619
            if class2(input)
                && matches!(
                    id,
                    0x00..=0x1a
                        | 0x1c
                        | 0x1d
                        | 0x20
                        | 0x21
                        | 0x3b..=0x40
                        | 0x42
                        | 0x44..=0x53
                        | 0x55..=0x76
                        | 0x78..=0x7d
                        | 0x82
                        | 0x91
                        | 0x92
                        | 0xd5..=0xda
                        | 0xdc
                )
                && !(foe..foe + 3).any(|c| v.alive(c) && v.state(c, 6) & 0x08 == 0) =>
        {
            s.minus(20)
        }
        0x667B
            if class2(input)
                && matches!(
                    id,
                    0x17 | 0x1a | 0x1b | 0x24 | 0x26
                        ..=0x28 | 0x75 | 0x76 | 0x8a | 0x8b | 0x8f | 0x92
                ) =>
        {
            if !(foe..foe + 3).any(|c| v.alive(c) && input.slots[c].mp != 0) {
                s.reject();
            }
        }
        0x66D4 if id == 0x33 => unless_any_has(v, s, own, 0, 0x03),
        // +20 when an opponent has more than 1.5 times the actor's HP.
        0x66FB if matches!(id, 0x3c | 0x3e) => {
            let hp = input.slots[me].hp;
            let mark = hp.wrapping_add(hp >> 1);
            if (foe..foe + 3).any(|c| v.alive(c) && mark < input.slots[c].hp) {
                s.plus(20);
            }
        }
        // The Calls reject once the side has called (side bit 2) and the
        // called slot, the side's fourth, is alive.
        0x6757
            if matches!(id, 0x84..=0x87)
                && v.ram(0xdb00 + own as u16 / 4) & 0x04 != 0
                && v.alive(own + 3) =>
        {
            s.reject()
        }
        0x67B1 if matches!(id, 0x30 | 0x31 | 0x95) => {
            if !(own..own + 3).any(|c| input.slots[c].present && !v.alive(c)) {
                s.reject();
            }
        }
        0x67D5 if id == 0x81 => {
            if (own..own + 3).any(|c| {
                v.alive(c)
                    && (v.state(c, 1) & 0xc3 != 0
                        || v.state(c, 5) & 0x03 != 0
                        || v.state(c, 6) & 0x80 != 0)
            }) {
                s.plus(15);
            }
        }
        0x6810
            if matches!(id, 0x00..=0x13 | 0x4f | 0x58..=0x66)
                && v.alive(me)
                && (v.state(me, 1) & 0x02 != 0 || v.state(me, 5) & 0x03 != 0) =>
        {
            s.plus(10)
        }
        // `$6848` jumps on the skill: `$48` needs a metal-bodied opponent
        // (`$DB8B` bit 0); the family slayers need an opponent of their
        // family (`$03:$0301` → `$DA33`).
        0x6848 if matches!(id, 0x48..=0x4e | 0xd6..=0xd8) => {
            let wanted = |c: usize| match id {
                0x48 => input.slots[c].metal,
                _ => {
                    let family = [1, 2, 3, 6, 7, 8, 0, 0, 5, 4][usize::from(match id {
                        0x49..=0x4e => id - 0x49,
                        _ => id - 0xd6 + 7,
                    })];
                    input.slots[c].family == family
                }
            };
            if !(foe..foe + 3).any(|c| v.alive(c) && wanted(c)) {
                s.reject();
            }
        }
        0x695E if id == 0x43 && v.state(me, 4) & 0x30 != 0 => s.reject(),
        0x6975 if id == 0x82 => {
            if !(foe..foe + 3).any(|c| {
                let m = &input.slots[c];
                v.alive(c)
                    && v.packed(c, 2) & 0x30 != 0x30
                    && (m.agility >= 2 || m.defense >= 2 || v.state(c, 1) & 0x02 == 0)
            }) {
                s.reject();
            }
        }
        0x69CB
            if id == 0x80
                && (foe..foe + 3).any(|c| {
                    v.alive(c)
                        && (v.state(c, 1) & 0xc2 != 0
                            || v.state(c, 2) & 0x10 != 0
                            || v.state(c, 5) & 0x03 != 0
                            || v.state(c, 6) & 0x80 != 0)
                }) =>
        {
            s.minus(20)
        }
        // Rejects when every opponent is airborne (`$DB06` bits 2-3).
        0x6A0D
            if matches!(
                id,
                0x3b..=0x40
                    | 0x44..=0x4e
                    | 0x50..=0x53
                    | 0x55..=0x57
                    | 0x67..=0x69
                    | 0x70
                    | 0x79..=0x7c
                    | 0xd6..=0xd9
            ) =>
        {
            unless_any_lacks(v, s, foe, 4, 0x0c)
        }
        // Rejects unless an opponent's AGL beats 3/10 of the actor's.
        0x6A67 if id == 0x55 => {
            let mark = input.slots[me].agility.wrapping_mul(3) / 10;
            if !(foe..foe + 3).any(|c| v.alive(c) && mark < input.slots[c].agility) {
                s.reject();
            }
        }
        // Rejects when MP is above three quarters of max MP (`h/2 + h/4`).
        0x6AB4 if matches!(id, 0x1a | 0x1b | 0x76) => {
            let m = &input.slots[me];
            let half = m.max_mp >> 1;
            if half + (half >> 1) < m.mp {
                s.reject();
            }
        }
        // Rejects unless an opponent knows a strong group-1 spell. The second
        // loop, meant to count the side's heals, compares the group byte
        // instead of the skill and never counts.
        0x6AF5 if id == 0x83 => {
            let strong = |k: u8| matches!(k, 0x02 | 0x05 | 0x08 | 0x0b | 0x0e | 0x11..=0x13);
            if !(foe..foe + 3).any(|c| {
                v.alive(c)
                    && input.slots[c]
                        .skills
                        .iter()
                        .map_while(|&k| (group_of(k) != 0).then_some(k))
                        .any(|k| group_of(k) == 1 && strong(k))
            }) {
                s.reject();
            }
        }
        // DEF/AGL boosts reject once every ally sits at its cap: four times
        // the stored base (twice from slot 3 on) or 999 DEF / 511 AGL.
        0x4890 | 0x4902 if matches!((at, id), (0x4890, 0x1e | 0x1f) | (0x4902, 0x22 | 0x23)) => {
            let room = (own..own + 3).any(|c| {
                if !v.alive(c) {
                    return false;
                }
                let m = &input.slots[c];
                let (value, base, ceiling) = if at == 0x4890 {
                    (m.defense, m.base_defense, 999)
                } else {
                    (m.agility, m.base_agility, 0x1ff)
                };
                let cap = if c < 3 {
                    base.wrapping_shl(2)
                } else {
                    base.wrapping_shl(1)
                };
                value < cap && value < ceiling
            });
            if !room {
                s.reject();
            }
        }
        // `$4C41` jumps on the skill: metal slayers favour any metal-bodied
        // opponent; the family slayers go through `$44A7`, whose loop steps
        // back to its increment and so only tests the first opponent.
        0x4C41 if matches!(id, 0x3f | 0x40 | 0x48..=0x4f | 0xd6..=0xd8) => {
            let family = match id {
                0x3f | 0x40 | 0x48 => None,
                0x49..=0x4f => Some([1, 2, 3, 6, 7, 8, 7][usize::from(id - 0x49)]),
                _ => Some([0, 5, 4][usize::from(id - 0xd6)]),
            };
            let hit = match family {
                None => (foe..foe + 3).any(|c| v.alive(c) && input.slots[c].metal),
                Some(f) => v.alive(foe) && input.slots[foe].family == f,
            };
            if hit {
                s.plus(20);
            }
        }
        // +20 at or below three quarters of max HP (`h/2 + h/4`).
        0x6B89 if matches!(id, 0x3b | 0x3d) => {
            let m = &input.slots[me];
            let half = m.max_hp >> 1;
            if half + (half >> 1) >= m.hp {
                s.plus(20);
            }
        }
        // Rejects unless the opponents' side or first opponent carries a
        // removable state (the slot loop never advances).
        0x6BCB if id == 0x80 => {
            let first = |k: u16, mask: u8| v.state(foe, k) & mask != 0;
            if v.ram(0xdb00 + foe as u16 / 4) & 0x2c == 0
                && !(first(1, 0x3c)
                    || first(2, 0x6f)
                    || first(3, 0x40)
                    || first(5, 0xcc)
                    || first(6, 0x40))
            {
                s.reject();
            }
        }
        // Rejects unless an opponent (down or absent too) knows a skill with
        // a damage class (record byte 6).
        0x6C0F if class2(input) && id == 0x26 => {
            if !(foe..foe + 3).any(|c| {
                input.slots[c]
                    .skills
                    .iter()
                    .take_while(|&&k| k != 0xff)
                    .any(|&k| SKILLS[usize::from(k)].damage_class != 0)
            }) {
                s.reject();
            }
        }
        // The party may not use these in a fixed battle (`$DB73` = 1).
        0x6C62
            if me < 4
                && input.battle_kind == 1
                && matches!(id, 0x12..=0x14 | 0x69 | 0x6b | 0x71) =>
        {
            s.reject()
        }
        // Opponents other than slot 7 favour attacks and spells by 20.
        0x6C8C
            if (4..7).contains(&me)
                && matches!(
                    id,
                    0x00..=0x14 | 0x3b..=0x40 | 0x42 | 0x44..=0x53 | 0x55..=0x69 | 0xd6..=0xd9
                ) =>
        {
            s.plus(20)
        }
        // Rejects unless an opponent knows a breath (`$5C-$63`).
        0x6CC0
            if id == 0x24
                && class2(input)
                && !(foe..foe + 3).any(|c| {
                    v.alive(c)
                        && input.slots[c]
                            .skills
                            .iter()
                            .any(|&k| matches!(k, 0x5c..=0x63))
                }) =>
        {
            s.reject()
        }
        _ => {}
    }
}

/// `$7D4D` + `$7D54`: sums the opponents' ranks for the skill's status over
/// those passing `test`, then adds `bonus` when the sum is at most their
/// count. `$7D4D` falls into `$7D54`, so the first opponent counts once
/// more, passing or not.
fn rank_sum(v: &View, s: &mut Script, bonus: u8, test: impl Fn(usize) -> bool) {
    let (foe, status) = (v.foe(), v.status_id());
    let mut count = 1u8;
    let mut sum = v.rank(foe, status);
    for c in foe..foe + 3 {
        if test(c) {
            count = count.wrapping_add(1);
            sum = sum.wrapping_add(v.rank(c, status));
        }
    }
    if sum <= count {
        s.plus(bonus);
    }
}
/// `$7E94`: knows a spell (below `$3A`, or `$D5`, `$DA`, `$DC`).
fn knows_spell(v: &View, c: usize) -> bool {
    v.knows(c, |k| k < 0x3a || matches!(k, 0xd5 | 0xda | 0xdc))
}
/// `$2F76`: alive and not asleep/paralysed/etc. (`$DB02 & $D0`, `$DB05 & $3F`,
/// `$DB07 & $C0` all clear).
fn free(v: &View, c: usize) -> bool {
    v.alive(c)
        && v.state(c, 0) & 0xd0 == 0
        && v.state(c, 3) & 0x3f == 0
        && v.state(c, 5) & 0xc0 == 0
}

/// `$7D73` + `$7DA4`: rejects unless an opponent passing `test` has a rank
/// below 3 for the skill's status.
fn unless_any_vulnerable(v: &View, s: &mut Script, test: impl Fn(usize) -> bool) {
    let status = v.status_id();
    if !(v.foe()..v.foe() + 3).any(|c| test(c) && v.rank(c, status) != 3) {
        s.reject();
    }
}
/// `$7C6E`: class 2 only.
fn class2(input: &AiInput) -> bool {
    input.class == 2
}
/// Record byte 1's high nibble (`$DC64`); 0 for an empty slot.
fn group_of(id: u8) -> u8 {
    if id == 0xff {
        0
    } else {
        SKILLS[usize::from(id)].category >> 4
    }
}
/// `$62E0` + `$6321`: slot `e`'s ATK is at least half the opponents' lowest
/// DEF, and half its ATK is below it. The lowest DEF starts from the first
/// opponent, or 0 when that one is down.
fn matched_attack(input: &AiInput, foe: usize, e: usize) -> bool {
    let mut lowest = if input.slots[foe].alive {
        input.slots[foe].defense
    } else {
        0
    };
    for slot in &input.slots[foe + 1..foe + 3] {
        if slot.alive && slot.defense < lowest {
            lowest = slot.defense;
        }
    }
    let attack = input.slots[e].attack;
    attack >= lowest >> 1 && attack >> 1 < lowest
}
/// `$634C`: rejects unless a living slot lacks rank 3 in both middle fields
/// of packed byte 4.
fn unless_any_unguarded(v: &View, s: &mut Script, base: usize) {
    if !(base..base + 3).any(|c| v.alive(c) && v.packed(c, 4) & 0x3c != 0x3c) {
        s.reject();
    }
}

/// Whether `at` is translated (an unported handler leaves the skill alone).
pub fn ported(at: u16) -> bool {
    PORTED.contains(&at)
}
/// Every address with a translation in [`handler`].
const PORTED: &[u16] = &[
    0x6784, 0x45F2, 0x4685, 0x4702, 0x4725, 0x4745, 0x4785, 0x47D9, 0x47F5, 0x4821, 0x4843, 0x4865,
    0x4969, 0x4983, 0x499D, 0x49B7, 0x4A5C, 0x4A94, 0x4ACC, 0x4AF6, 0x4B3D, 0x4B8C, 0x4BCC, 0x4C13,
    0x4D56, 0x4DF9, 0x4E18, 0x4E36, 0x4E76, 0x4EB9, 0x4EE4, 0x4F2E, 0x4F61, 0x4F94, 0x4FB3, 0x4FD2,
    0x502C, 0x50BC, 0x5113, 0x5149, 0x51DA, 0x52DC, 0x536A, 0x53B6, 0x53DD, 0x5411, 0x5434, 0x5454,
    0x5493, 0x54BE, 0x54E4, 0x551B, 0x55C4, 0x55D6, 0x55F6, 0x5660, 0x5739, 0x57FC, 0x5842, 0x593D,
    0x59F7, 0x5A4C, 0x5AEF, 0x5B34, 0x5B4A, 0x5BAE, 0x5BCD, 0x5BF5, 0x5C25, 0x5C5D, 0x5CC8, 0x5D16,
    0x5D4D, 0x5D8E, 0x5DE0, 0x5DFA, 0x5E10, 0x5E3E, 0x5E7E, 0x5EA4, 0x5EBB, 0x5EE5, 0x5F1F, 0x5F91,
    0x5FFD, 0x604A, 0x608E, 0x60C8, 0x6107, 0x6144, 0x6180, 0x61BC, 0x61F1, 0x622C, 0x6267, 0x62A8,
    0x6382, 0x63B0, 0x63E3, 0x6414, 0x6444, 0x6474, 0x649D, 0x64CC, 0x64FB, 0x6596, 0x6619, 0x667B,
    0x66D4, 0x66FB, 0x6757, 0x67B1, 0x67D5, 0x6810, 0x6848, 0x695E, 0x6975, 0x69CB, 0x6A0D, 0x6A67,
    0x6AB4, 0x6AF5, 0x4890, 0x4902, 0x4C41, 0x6B89, 0x6BCB, 0x6C0F, 0x6C62, 0x6C8C, 0x6CC0,
];

/// `$7865`: group `group`'s scripts for skill `id`, as the final `$DD26`
/// bonus and `$DD27` penalty. The list stops once the penalty is `$FF`.
pub fn totals(input: &AiInput, group: u8, id: u8, scratch: &mut Scratch) -> (u8, u8) {
    let mut s = Script {
        scratch: *scratch,
        ..Script::default()
    };
    let Some(list) = GROUP_SCRIPTS.get(usize::from(group).wrapping_sub(1)) else {
        return (0, 0);
    };
    let v = View { input, id };
    for &at in *list {
        if PORTED.contains(&at) {
            handler(&v, &mut s, at);
        }
        if s.penalty == 0xff {
            break;
        }
    }
    *scratch = s.scratch;
    (s.bonus, s.penalty)
}
/// One handler alone for skill `id`, from zeroed totals and scratch (for
/// the per-handler ROM oracle).
pub fn handler_totals(input: &AiInput, at: u16, id: u8) -> (u8, u8) {
    let mut s = Script::default();
    if PORTED.contains(&at) {
        handler(&View { input, id }, &mut s, at);
    }
    (s.bonus, s.penalty)
}
/// `$78A2`: `None` drops the skill (rejected, or the penalty exceeds the
/// bonus); otherwise the weight gains bonus − penalty.
pub fn run(input: &AiInput, group: u8, id: u8, scratch: &mut Scratch) -> Option<u8> {
    let (bonus, penalty) = totals(input, group, id, scratch);
    if penalty == 0xff {
        None
    } else {
        bonus.checked_sub(penalty)
    }
}
