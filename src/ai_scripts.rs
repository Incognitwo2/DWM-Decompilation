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
#[derive(Default)]
struct Script {
    bonus: u8,
    penalty: u8,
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
            for c in foe + 1..foe + 3 {
                if v.alive(c) && input.slots[c].defense < lowest {
                    lowest = input.slots[c].defense;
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
            if !healthy(m.hp, m.max_hp) && !matches!(id, 0x2d | 0x2f) {
                s.plus(5);
            }
        }
        0x502C if heal_set(id) => {
            let m = &input.slots[me];
            if !above_half(m.hp, m.max_hp) {
                s.plus(10);
                if m.max_hp / 4 >= m.hp {
                    s.plus(5);
                }
            }
        }
        0x50BC if heal_set(id) => {
            let m = &input.slots[me];
            if m.max_hp / 10 >= m.hp && id != 0x2e {
                s.plus(5);
            }
        }
        0x5113 if heal_set(id) => {
            if input.slots[me].hp == 1 && id != 0x2e {
                s.plus(5);
            }
        }
        0x5149 | 0x51DA | 0x52DC | 0x536A if ally_heal_set(id) => {
            // `$6371`: the side's member count bounds each scan.
            let count = usize::from(input.counts[own / 4]);
            let others = |test: &dyn Fn(u16, u16) -> bool| {
                (own..own + count)
                    .filter(|&c| c != me && v.alive(c))
                    .any(|c| {
                        let m = &input.slots[c];
                        test(m.hp, m.max_hp)
                    })
            };
            // `$7B35`/`$7B59` divide through `$2F4B` → `$1E0D`, which leaves
            // D = 0. These loops keep the actor's slot in D for the self-skip,
            // so after the first test it skips slot 0 instead.
            let divided = |divisor: u16| {
                let mut skip = me;
                (own..own + count).any(|c| {
                    if c == skip || !v.alive(c) {
                        return false;
                    }
                    skip = 0;
                    let m = &input.slots[c];
                    m.max_hp / divisor >= m.hp
                })
            };
            match at {
                0x5149 => {
                    if !matches!(id, 0x2d | 0x2f) && others(&|hp, max| !healthy(hp, max)) {
                        s.plus(5);
                    }
                }
                0x51DA => {
                    if others(&|hp, max| !above_half(hp, max)) {
                        s.plus(10);
                        if divided(4) {
                            s.plus(5);
                        }
                    }
                }
                0x52DC => {
                    if divided(10) && id != 0x2e {
                        s.plus(5);
                    }
                }
                _ => {
                    if others(&|hp, _| hp == 1) && id != 0x2e {
                        s.plus(5);
                    }
                }
            }
        }
        _ => {}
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
    0x502C, 0x50BC, 0x5113, 0x5149, 0x51DA, 0x52DC, 0x536A,
];

/// `$7865`: group `group`'s scripts for skill `id`, as the final `$DD26`
/// bonus and `$DD27` penalty. The list stops once the penalty is `$FF`.
pub fn totals(input: &AiInput, group: u8, id: u8) -> (u8, u8) {
    let mut s = Script::default();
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
    (s.bonus, s.penalty)
}
/// `$78A2`: `None` drops the skill (rejected, or the penalty exceeds the
/// bonus); otherwise the weight gains bonus − penalty.
pub fn run(input: &AiInput, group: u8, id: u8) -> Option<u8> {
    let (bonus, penalty) = totals(input, group, id);
    if penalty == 0xff {
        None
    } else {
        bonus.checked_sub(penalty)
    }
}
