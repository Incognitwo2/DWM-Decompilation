//! The out-of-battle skill menu (bank `$07` states `$5362`, effects
//! `$14:$7BAC`/`$7D12`, messages bank `$41` page `$0E`).
//!
//! The grid lists every learned skill (`$CAEA`); only the twelve below can be
//! used (`$07:$5667`), others print "Cannot use now." (`$0E0A`). A cast
//! names the caster (`$0E00`, Whistle `$0E09`), then checks MP (`$0E02`) and
//! the target (`$14:$7BAC`): a cast that would do nothing prints "But
//! nothing happens!" (`$0E01`) and costs no MP. Otherwise the effect runs
//! and the MP is spent (`$07:$5B1E`).
use crate::{
    battle::fill_text,
    data::*,
    game::{Ailments, Game, Scene},
};

pub const HEAL: usize = 0x2b;
pub const HEAL_MORE: usize = 0x2c;
pub const HEAL_ALL: usize = 0x2d;
pub const HEAL_US: usize = 0x2e;
pub const HEAL_US_ALL: usize = 0x2f;
pub const VIVIFY: usize = 0x30;
pub const REVIVE: usize = 0x31;
pub const ANTIDOTE: usize = 0x33;
pub const CURSE_OFF: usize = 0x36;
pub const STEP_GUARD: usize = 0x37;
pub const MAP_MAGIC: usize = 0x38;
pub const WHISTLE: usize = 0x7e;
/// `$07:$5667`: the skills the field menu accepts.
pub const FIELD_USABLE: [usize; 12] = [
    HEAL,
    HEAL_MORE,
    HEAL_ALL,
    HEAL_US,
    HEAL_US_ALL,
    VIVIFY,
    REVIVE,
    ANTIDOTE,
    CURSE_OFF,
    STEP_GUARD,
    MAP_MAGIC,
    WHISTLE,
];
/// `$07:$58CC`: the skills that ask for a target.
pub fn needs_target(id: usize) -> bool {
    matches!(
        id,
        HEAL | HEAL_MORE | HEAL_ALL | VIVIFY | REVIVE | ANTIDOTE | CURSE_OFF
    )
}
/// `$07:$56E8`: the field MP cost (Ahhh's `$70` variant is not field-usable).
fn mp_cost(id: usize) -> i32 {
    SKILLS[id].mp_cost
}
/// Page `$0E` line `id`, which the ROM's page table places at `$0D` + `$30`.
fn text(id: usize, caster: &str, target: &str, skill: &str) -> String {
    fill_text(FIELD_TEXT[0x30 + id], caster, target, skill)
}

impl Game {
    /// The monster casting field skills: the one picked from the party
    /// list, else the active monster (the native H shortcut).
    pub fn field_caster_index(&self) -> usize {
        self.field_caster.unwrap_or(self.active_index)
    }
    /// `$07:$53E1`: A on a party member opens its skill grid, unless it
    /// has fallen (`+$4A` bit 7), which prints `$0E0B`.
    pub fn pick_field_caster(&mut self, i: usize) {
        let Some(m) = self.party.get(i) else {
            return;
        };
        if m.hp == 0 {
            // Like a cast's lines, the message closes back to the field.
            self.battle_message = text(0x0b, "", "", "");
            self.scene = Scene::Message;
            return;
        }
        self.field_caster = Some(i);
        self.skill_choice = 0;
        self.in_target_menu = false;
    }
    /// The caster's learned skills, as the grid shows them; empty when the
    /// caster has fallen.
    pub fn field_skill_list(&self) -> Vec<usize> {
        let Some(m) = self.party.get(self.field_caster_index()) else {
            return vec![];
        };
        if m.hp == 0 {
            return vec![];
        }
        m.learned_skills
            .iter()
            .copied()
            .filter(|&id| id < SKILLS.len())
            .collect()
    }
    /// `$14:$7BAC`: whether the cast would change anything.
    fn field_cast_works(&self, id: usize, target: usize) -> bool {
        let living_hurt = |i: usize| {
            self.party
                .get(i)
                .is_some_and(|m| m.hp > 0 && m.hp != m.stats.hp)
        };
        let target_m = self.party.get(target);
        match id {
            HEAL | HEAL_MORE | HEAL_ALL => living_hurt(target),
            HEAL_US | HEAL_US_ALL => (0..self.party.len()).any(living_hurt),
            VIVIFY | REVIVE => target_m.is_some_and(|m| m.hp == 0),
            ANTIDOTE => target_m.is_some_and(|m| m.hp > 0 && m.ailments.poisoned()),
            CURSE_OFF => target_m.is_some_and(|m| m.hp > 0 && m.ailments.has(Ailments::CURSED)),
            STEP_GUARD => self.story.get(0xc93e) & 1 == 0,
            // `$7CE5` tests a flag no instruction set, so the `jp z` that
            // got here returns at once: MapMagic never fails.
            MAP_MAGIC => true,
            WHISTLE => self.story.get(0xc969) != 0,
            _ => false,
        }
    }
    /// Uses field skill `id` from the caster on `target`.
    pub fn cast_field_skill(&mut self, id: usize, target: usize) {
        let actor = self.field_caster_index();
        if id >= SKILLS.len() || actor >= self.party.len() {
            return;
        }
        let target = if needs_target(id) { target } else { actor };
        if target >= self.party.len() {
            return;
        }
        let caster = String::from(self.party[actor].display_name());
        let skill = String::from(SKILLS[id].name);
        let target_name = String::from(self.party[target].display_name());
        let message = if !FIELD_USABLE.contains(&id) {
            text(0x0a, "", "", "")
        } else {
            let opening = if id == WHISTLE { 0x09 } else { 0x00 };
            let mut out = text(opening, &caster, &target_name, &skill);
            let cost = mp_cost(id);
            if self.party[actor].mp < cost {
                out.push(' ');
                out.push_str(&text(0x02, "", "", ""));
            } else if !self.field_cast_works(id, target) {
                // `$5B0C`: MapMagic's own line `$0E08` is unreachable.
                out.push(' ');
                out.push_str(&text(0x01, "", "", ""));
            } else {
                let result = self.apply_field_skill(id, target);
                self.party[actor].mp -= cost;
                if !result.is_empty() {
                    out.push(' ');
                    out.push_str(&result);
                }
            }
            out
        };
        self.in_skill_menu = false;
        self.in_target_menu = false;
        self.field_caster = None;
        if self.scene != Scene::Battle {
            self.battle_message = message;
            self.scene = Scene::Message;
        }
        self.save_game();
    }
    /// `$14:$7D12` and its messages (`$07:$5AC8`, HealUs states `$0C`–`$0E`).
    fn apply_field_skill(&mut self, id: usize, target: usize) -> String {
        let name = |g: &Game, i: usize| String::from(g.party[i].display_name());
        match id {
            HEAL | HEAL_MORE | HEAL_ALL => {
                self.field_heal(id, target);
                text(0x03, "", &name(self, target), "")
            }
            HEAL_US | HEAL_US_ALL => {
                // The lines name each living member below full HP before
                // the heal; every living member is then healed.
                let mut lines = Vec::new();
                for i in 0..self.party.len() {
                    let m = &self.party[i];
                    if m.hp > 0 && m.hp != m.stats.hp {
                        lines.push(text(0x03, "", &name(self, i), ""));
                    }
                }
                for i in 0..self.party.len() {
                    if self.party[i].hp > 0 {
                        self.field_heal(id, i);
                    }
                }
                lines.join(" ")
            }
            VIVIFY => {
                // `$7E1E`: bit 0 of the last RNG byte fails the revival.
                if self.rng.byte() & 1 != 0 {
                    return text(0x05, "", &name(self, target), "");
                }
                let m = &mut self.party[target];
                m.ailments = Ailments::NONE;
                // `srl b; rr c`: half the maximum, rounded down.
                m.hp = (m.stats.hp / 2).max(1);
                text(0x04, "", &name(self, target), "")
            }
            REVIVE => {
                let m = &mut self.party[target];
                m.ailments = Ailments::NONE;
                m.hp = m.stats.hp;
                text(0x04, "", &name(self, target), "")
            }
            ANTIDOTE => {
                self.party[target]
                    .ailments
                    .clear(Ailments::POISON | Ailments::POISON_AIR);
                text(0x06, "", &name(self, target), "")
            }
            CURSE_OFF => {
                self.party[target].ailments.clear(Ailments::CURSED);
                text(0x07, "", &name(self, target), "")
            }
            STEP_GUARD => {
                // `$C93E` bit 0 skips the damage-floor check (`$01:$5E34`)
                // until the next floor loads (`$01:$4234`).
                let flags = self.story.get(0xc93e);
                self.story.set(0xc93e, flags | 1);
                String::new()
            }
            MAP_MAGIC => {
                // `$7E8A`: every `C950` screen counts as explored.
                for i in 0..16 {
                    self.story.set(0xc950 + i, 1);
                }
                String::new()
            }
            WHISTLE => {
                // `$7E96` → `$01:$0B` starts an encounter on this floor.
                self.start_battle(None, false);
                String::new()
            }
            _ => String::new(),
        }
    }
    /// `$7D55`/`$7D6D`/`$7DB7`: 30 + r % 11, 75 + r % 16, 90 + r % 31;
    /// HealAll and HealUsAll restore everything. `$22A0` caps at the maximum.
    fn field_heal(&mut self, id: usize, i: usize) {
        let s = SKILLS[id];
        let byte = self.rng.byte();
        let m = &mut self.party[i];
        let heal = if s.party_min >= 999 {
            m.stats.hp
        } else {
            crate::combat_rules::skill_power(s.party_min, s.party_range, byte)
        };
        m.hp = (m.hp + heal).min(m.stats.hp);
    }
}
