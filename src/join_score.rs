//! The battle join score `DB83`/`DB84` and its writers in bank `$52`.
//!
//! The score starts at 10 (`$51:$432A`). Meat raises it (`$52:$5940`, see
//! [`crate::combat_rules::fed_join_score`]). The hero's items move it as well,
//! on either side: restoring an opponent's HP or MP raises it, curing its
//! poison with an Antidote adds 100, and every staff hit lowers it.
#![forbid(unsafe_code)]

/// `$52:$5BD1`: an unchecked 16-bit add.
pub fn raise(score: u16, by: u16) -> u16 {
    score.wrapping_add(by)
}
/// `$52:$5BE3`: a subtraction floored at 0.
pub fn lower(score: u16, by: u16) -> u16 {
    score.saturating_sub(by)
}
/// `$52:$5AF6`: the target's `DB09` bits 0-1 cut a staff hit, to a tenth with
/// bit 1 (`$1E0D`) or else to half (`$6B43`).
pub fn guarded(damage: u16, guard: u8) -> u16 {
    match guard & 3 {
        0 => damage,
        g if g & 2 != 0 => damage / 10,
        _ => damage / 2,
    }
}
/// `$52:$5AD4`: a staff hit. Nothing left after the guard costs 2
/// (`$5B98`); otherwise `$5B26` takes up to the target's HP and lowers the
/// score by half of what it took, whichever side the target is on.
/// Returns the score and the HP left.
pub fn staff_hit(score: u16, hp: u16, damage: u16, guard: u8) -> (u16, u16) {
    let damage = if damage == 0 {
        0
    } else {
        guarded(damage, guard)
    };
    if damage == 0 {
        return (lower(score, 2), hp);
    }
    let taken = damage.min(hp);
    (lower(score, taken / 2), hp - taken)
}
/// `$52:$5733`: HP restored to an opponent raises the score by half of it.
pub fn restored_hp(score: u16, opponent: bool, gained: u16) -> u16 {
    if opponent {
        raise(score, gained / 2)
    } else {
        score
    }
}
/// `$52:$5811`: MP restored to an opponent raises the score by all of it.
pub fn restored_mp(score: u16, opponent: bool, gained: u16) -> u16 {
    if opponent {
        raise(score, gained)
    } else {
        score
    }
}
/// `$52:$5852`-`$5868`: an Antidote that cures an opponent's poison
/// (`DB02` bits 0-1) adds 100. The other cures leave the score alone.
pub fn antidote(score: u16, opponent: bool) -> u16 {
    if opponent { raise(score, 100) } else { score }
}

use crate::{battle::rom_line, game::*};

/// Items whose record target mode is `$31`: one monster on either side.
/// WorldLeaf is left out because a fainted opponent leaves the battle.
pub fn either_side(id: usize) -> bool {
    matches!(id, 1 | 2 | 5..=11 | 19..=23)
}
impl Game {
    /// Battle targets of an item: the party, then for `$31` items the living
    /// opponents as `4 + slot` (the `DB89` numbering).
    pub fn battle_item_targets(&self, id: usize) -> Vec<usize> {
        // FireStaff (`$11`): the opponents' list alone (`$50:$5372`).
        if id == 37 {
            return self.living_opponents().into_iter().map(|s| 4 + s).collect();
        }
        let mut targets: Vec<usize> = (0..self.party.len()).collect();
        if either_side(id) {
            targets.extend(self.living_opponents().into_iter().map(|s| 4 + s));
        }
        targets
    }
    /// The hero's HP, MP and cure items on the selected opponent
    /// (`$52:$5672`-`$5903` with `DB89` bit 2 set), moving the join score as
    /// [`restored_hp`], [`restored_mp`] and [`antidote`] do. Returns whether
    /// it took effect and its line.
    pub(crate) fn item_on_opponent(&mut self, id: usize, power: i32) -> (bool, String) {
        let (max_hp, max_mp) = (self.enemy().stats.hp, self.enemy().stats.mp);
        let name = self.enemy_name();
        if self.enemy_hp == 0 {
            return (false, String::new());
        }
        match id {
            1 | 2 if self.enemy_hp < max_hp => {
                let gained = power.min(max_hp - self.enemy_hp);
                self.enemy_hp += gained;
                self.recruitment_score = restored_hp(self.recruitment_score, true, gained as u16);
                (true, rom_line(0x84, &name))
            }
            5 | 6 if self.enemy_mp < max_mp => {
                let gained = if id == 6 {
                    max_mp - self.enemy_mp
                } else {
                    power.min(max_mp - self.enemy_mp)
                };
                self.enemy_mp += gained;
                self.recruitment_score = restored_mp(self.recruitment_score, true, gained as u16);
                (true, rom_line(0x76, &name))
            }
            7..=11 => {
                let cures = [
                    Ailments::POISON | Ailments::POISON_AIR,
                    Ailments::PARALYZED,
                    Ailments::CONFUSED,
                    Ailments::CURSED,
                    Ailments::ASLEEP | Ailments::SLEEP_COUNTER,
                ][id - 7];
                if !self.enemy_ailments.has(cures) {
                    return (false, String::new());
                }
                self.enemy_ailments.clear(cures);
                if id == 7 {
                    self.recruitment_score = antidote(self.recruitment_score, true);
                }
                (
                    true,
                    rom_line([0x9c, 0x9d, 0xdc, 0x9f, 0xdb][id - 7], &name),
                )
            }
            _ => (false, String::new()),
        }
    }
}
