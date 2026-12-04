//! The battle command menu's rules (bank `$50`, `$4017` and its states):
//! what a choice in the order menu's SKIL list leads to, the lines that
//! refuse one, and the targets the menu fixes without asking.
//!
//! The cartridge runs the menu as battle state 4 (`$6051` → `$6067` →
//! `$4017`), a state machine on `D9F4`; the port keeps the same choices in
//! [`Game`]'s menu fields (`menu_choice`, `tactic_menu`, `in_skill_menu`,
//! `in_target_menu`) and draws them in `render.rs`.
//!
//! - State 0, `$4031`: counts the monsters PLAN can order (`DB88`; the
//!   first in `C1C0`; `$5B07` and `DB02` bit 4 pass over the rest, as
//!   [`Game::plan_skips`] does), the opponents standing (`DB89`), and sets
//!   `C1CD` bit 7 for every slot. `$40BC` then stores a `DB61` pick that only
//!   dead PLAN code reads.
//! - State 1, `$40ED`: the grid (window `$6ED2`, cursor `$790B` at `C8DA`);
//!   state 2, `$4114` → `$782E`: up/down flip bit 0 and left/right bit 1
//!   (the input's `menu_choice ^= 1`/`^= 2`), A plays `$59`, sets bit 7 and
//!   clears `C8DB`-`C8E1`. State 9, `$41E0`: the grid again after a message.
//! - State 3, `$41EE` → `$4207`: FIGHT `$43C8` (`$43D0` marks every
//!   standing member `DD13` = 1 and clears the hero's item, `DB77`/`DB78` =
//!   `$FF`; `$4411` → state 4), PLAN `$441B`, ITEM `$4FBB`, RUN `$5712`,
//!   orders `$4794`.
//! - States 4-7, `$4215`/`$425E`/`$426E`/`$4301`: in link play the two Game
//!   Boys swap their commands (`C1DA`-`C1F0`, the `C86E` handshake); alone
//!   they only step on. Link play is not ported.
//! - State 10, `$59D6`: closes the windows (`$5708`), clears the name
//!   tiles at `DB58` (`$56F1`) and returns to the state saved in `DB5A`.
//! - State 8, `$43A7`: closes the windows, clears `DB88` and moves the
//!   battle on to the command phase (`D9EC` = 5), where the port's
//!   [`Game::resolve_battle_round`] starts.
//! - PLAN (`$441B` on `D9F5`): substates 0-2 (`$442B`, `$443A`, `$446E`, the
//!   two-line window `$6F1A`) are dead code, since `$4162` enters at 3 with
//!   `C8DB` = `$81`. 3, `$44B0`: the tactic list (`$6F60`; `$4550` writes NO
//!   SP SK in an arena match; `$453C` passes over monsters `$5B07` skips);
//!   4, `$456F`: B (`$4581`, back to the last monster ordered or to the grid
//!   through `$45D6`, `$4F6E` dropping its order), A (`$45F5`; `$4620`
//!   stores `DD13`/`DD03`, `$473D` the tactic in `C876`; `$46C6`/`$4707` let
//!   held monsters act on their own); 5, `$4751` → `$4764`: every member
//!   not yet marked acts on its own, then state 5. [`Game::open_plan`],
//!   `plan_next`, [`Game::plan_back`], [`Game::choose_tactic`].
//! - Orders (`$4794` on `D9F7`): 0 `$47BE` reads the slot's cursors from
//!   `C1CD`; 1 `$4816` draws ATK/SKIL/DEF (`$6F49` name window, `$74BA`);
//!   2 `$485E` (B `$48B7`: back to the list on COMMAND); 3 `$49AC` the SKIL
//!   list (`$74F4`, four names a page by `$49D8`/`$49FE` from text page 6,
//!   an empty slot page 8 line 0); 4 `$4A2C`; 5/6 `$4CD6`/`$4D23` the
//!   allies (`$70C9`); 7/8 `$4DCD`/`$4E18` the opponents (`$7113`);
//!   9/10 `$4E8A`/`$4E98` close a refusal; 11 `$4EAB` moves on. `$4F45`
//!   marks the monster ordered, `$4F80`/`$4F86`/`$4F95` store `DCEC`/`DCED`,
//!   `$4FA4` counts a side. [`Game::choose_order`], [`Game::battle_skill_choice`].
//! - ITEM (`$4FBB` on `D9F5`): 0 `$4FE2` ([`Game::battle_item_refusal`]);
//!   1 `$5040` the bag list (`$6FCE`; `$50AC` counts it, `$506F`/`$5089`
//!   name four a page from text page 8); 2 `$50C5` ([`battle_item_mode`]:
//!   `$517B` aims a one-opponent item at the only one standing); 3/4
//!   `$51CC`/`$5207` WHO (US/FOE, the cursor on FOE for meat); 5/6
//!   `$528E`/`$52D7` the allies (a fainted one only for WorldLeaf); 7/8
//!   `$5372`/`$5602` the opponents; 9 `$5697` marks every member ordered;
//!   10-13 `$56AC`/`$56BA`/`$56CB`/`$56D9` close a line printed by `$51AA`.
//! - The target windows: `$5B7A` moves the cursor over standing slots
//!   (`$5BB7`/`$5BBA` wrap, `$5BBC` tests a slot, `$5BC5` lets Vivify,
//!   Revive and WorldLeaf reach fainted ones: [`Game::ally_list_step`]);
//!   `$5BD7`/`$5C00` blank a fainted ally's name ([`Game::ally_list_shows`]);
//!   `$53DC` writes the opponents' names into tiles `$88C0`/`$8960`/`$8A00`
//!   (`$5530`/`$553D`/`$554A` → `$556A` through `$7D2E`, `$5557` for link
//!   play, `$547E`/`$5485`/`$548C` → `$5491` blank a fainted one, `$53BD`
//!   and `$53C9` decide which, `$55F9` the roster record); `$56EB`/`$56F1`
//!   clear those tiles and `$5708` closes the windows.
//! - RUN (`$5712` on `D9F5`): `$571E`, `$57A8`, then `$5831` waits for the
//!   line before the round; `$5AE5` prints a refusal (`$F4`, `$F5`) and
//!   returns to the grid. `$5B58`, the same for line `$E0`, is never called.
#![forbid(unsafe_code)]
use crate::{battle::fill_text, data::*, game::*};

/// What choosing a skill in the battle SKIL list does (`$50:$4A65`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SkillChoice {
    /// A line in the message window (`$4CA4`, state 3 → 10), after which
    /// the list opens again (`$4E98`).
    Refused(String),
    /// The ally list (`$4CD6`, order state 5).
    PickAlly,
    /// The opponent list (`$4DCD`, order state 7).
    PickFoe,
    /// The order stands (`$4F95` stores the target, `$4F45` marks the
    /// monster ordered): an opponent slot for skills aimed at the
    /// opponents, else a party index.
    Order(usize),
}

/// `$50:$4B98`: field skills the battle list shows but refuses (StepGuard,
/// MapMagic, Whistle), with page 2 line 3.
pub fn field_only_skill(id: usize) -> bool {
    matches!(id, 0x37 | 0x38 | 0x7e)
}

/// `$50:$4BA4`: a skill's cost as the menu checks it (`$54` entry 0 with
/// `DB4E` = 4): the record's cost, 1 for the skills that spend all MP.
pub fn menu_skill_cost(id: usize) -> i32 {
    match SKILLS.get(id) {
        Some(s) if s.mp_cost >= 999 => 1,
        Some(s) => s.mp_cost,
        None => 0,
    }
}

impl Game {
    /// `$50:$4975`: whether the active monster has a skill the list would
    /// let it use (`DB55`): any listed skill but StepGuard, MapMagic and
    /// Whistle. Without one SKIL prints page 2 line 2 (`$4945`, state 9)
    /// and the order menu opens again (`$4E8A`).
    pub fn has_battle_skill(&self, k: usize) -> bool {
        self.party.get(k).is_some_and(|m| {
            crate::battle::available_skills(m)
                .iter()
                .any(|&id| !field_only_skill(id))
        })
    }
    /// `$50:$4B26`: the members on the side (slots 0 to `DB74` - 1 that are
    /// not empty, fainted ones counted).
    fn side_members(&self) -> usize {
        self.members().min(3)
    }
    /// `$50:$4FA4`: the living party members, and the last of them.
    fn living_allies(&self) -> (usize, usize) {
        let living: Vec<usize> = (0..self.members().min(3))
            .filter(|&i| self.party[i].hp > 0)
            .collect();
        (living.len(), living.last().copied().unwrap_or(0))
    }
    /// The SKIL list's choice `id` for the active monster (`$50:$4A65`):
    /// the refusals, then the targets of `$4BD1`'s special cases, then the
    /// record's target byte (`$54` entry 0, `DB4E` = 2): bit 0 asks for a
    /// target, bit 4 aims it at the opponents, bit 6 at the caster.
    pub fn battle_skill_choice(&mut self, id: usize) -> SkillChoice {
        let k = self.active_index;
        let Some(m) = self.party.get(k) else {
            return SkillChoice::Refused(String::new());
        };
        if id >= SKILLS.len() {
            return SkillChoice::Refused(String::new());
        }
        if field_only_skill(id) {
            return SkillChoice::Refused(fill_text(BATTLE_TEXT_2[3], "", "", ""));
        }
        // `$2F45`: the monster's MP (`DBC3`) below the cost.
        if m.mp < menu_skill_cost(id) {
            return SkillChoice::Refused(fill_text(BATTLE_TEXT_2[4], "", "", ""));
        }
        // `$4AAD`: the choice is remembered in `C1CD` bits 0-2.
        let at = 0xc1cd + k as u16;
        let index = crate::battle::available_skills(m)
            .iter()
            .position(|&s| s == id)
            .unwrap_or(0);
        let kept = self.story.get(at) & 0xf0;
        self.story.set(at, kept | index as u8 & 7);
        let refuse_alone = || SkillChoice::Refused(crate::battle::rom_text(0xfb, "", "", ""));
        let foe = self.living_opponents().first().copied().unwrap_or(0);
        match id {
            // Sacrifice, DeMagic, ThickFog: the opponents as a group.
            0x14 | 0x80 | 0x83 => return SkillChoice::Order(foe),
            // Barrier, MagicWall, Ironize, StormWind, SuckAll: the party.
            0x24 | 0x26 | 0x2a | 0x8b | 0x8f => return SkillChoice::Order(k),
            // Farewell, Guardian, LifeSong, LifeDance need a partner
            // (`$4C2A`, `$4B4D`: page 0 `$FB`).
            0x32 | 0x89 | 0x95 | 0x96 => {
                return if self.side_members() == 1 {
                    refuse_alone()
                } else {
                    SkillChoice::Order(k)
                };
            }
            // Chance and the summons (`$84`-`$87`): the caster.
            0x39 | 0x84..=0x87 => return SkillChoice::Order(k),
            // Massacre (`$58` entry 4, `$6379`) and QuadHits, CallHelp,
            // YellHelp (`$58` entry 5, `$642C`) take the target the
            // opponents' AI would.
            0x3f => return SkillChoice::Order(self.menu_massacre_target()),
            0x51..=0x53 => {
                let living = self.living_opponents();
                if living.is_empty() {
                    return SkillChoice::Order(foe);
                }
                // `$63FD`: a draw, then living slot `C899 % count`.
                let byte = self.rng.byte();
                return SkillChoice::Order(living[usize::from(byte) % living.len()]);
            }
            _ => {}
        }
        let mode = SKILLS[id].target_mode;
        if mode & 1 == 0 {
            // `$4B6B`: no target; `DCED` names the side.
            return SkillChoice::Order(if mode & 0x10 != 0 { foe } else { k });
        }
        if mode & 0x40 != 0 {
            // `$4B54`: the caster.
            return SkillChoice::Order(k);
        }
        let (count, only) = if mode & 0x10 != 0 {
            let living = self.living_opponents();
            (living.len(), living.last().copied().unwrap_or(0))
        } else {
            self.living_allies()
        };
        let pick = if mode & 0x10 != 0 {
            SkillChoice::PickFoe
        } else {
            SkillChoice::PickAlly
        };
        if count != 1 {
            return pick;
        }
        // `$4B05`: Vivify, Revive and Cover ask anyway (a fainted member may
        // be the target), unless the monster stands alone (`$4B4D`).
        if matches!(id, 0x30 | 0x31 | 0x88) {
            return if self.side_members() == 1 {
                refuse_alone()
            } else {
                pick
            };
        }
        SkillChoice::Order(only)
    }
    /// `$58:$6379` with the menu's `DB88` = the active monster: Massacre's
    /// slot from `C899`/`C89A` as they stand, without a draw. The port's
    /// party orders aim only at opponents, so a pick on the party's side
    /// falls back to the first opponent standing.
    fn menu_massacre_target(&self) -> usize {
        let state = self.rng.rom().state;
        let alive = |slot: u8| -> bool {
            match slot {
                0..=2 => self.party.get(usize::from(slot)).is_some_and(|m| m.hp > 0),
                4..=6 => {
                    let s = usize::from(slot - 4);
                    s < self.opponent_count() && self.opponent(s).hp > 0
                }
                _ => false,
            }
        };
        let slot = crate::combat_rules::massacre_slot(state, alive);
        match slot {
            4..=6 => usize::from(slot - 4),
            _ => self.living_opponents().first().copied().unwrap_or(0),
        }
    }
    /// `$50:$4D23`/`$4E18`: whether A on target `name`, fainted, is refused
    /// for skill `id`: page 0 `$FA` naming it (`$4D9C`), except for Vivify
    /// and Revive (`$4D7C`).
    pub fn fainted_target_refusal(id: usize, name: &str) -> Option<String> {
        (!matches!(id, 0x30 | 0x31)).then(|| crate::battle::rom_text(0xfa, name, "", ""))
    }
    /// The skill or item the target lists are for (`C1C2`, `DD76`).
    fn listed_id(&self) -> usize {
        crate::battle::available_skills(&self.party[self.active_index])
            .get(self.skill_choice)
            .copied()
            .unwrap_or(255)
    }
    /// `$50:$5BC5`/`$53C9`: Vivify, Revive and WorldLeaf (`$BB`) aim at
    /// fainted monsters too.
    pub fn lists_fainted(id: usize) -> bool {
        matches!(id, 0x30 | 0x31 | 0xbb)
    }
    /// `$50:$5BD7`: whether the ally list shows member `i`'s name: a
    /// fainted member's is blanked (`$5C00` writes `$E0` over it) unless
    /// the skill revives.
    pub fn ally_list_shows(&self, i: usize) -> bool {
        self.party.get(i).is_some_and(|m| m.hp > 0) || Self::lists_fainted(self.listed_id())
    }
    /// `$50:$5B7A`: the target cursor's next slot up or down, wrapping and
    /// passing over fainted members unless the skill revives.
    pub fn ally_list_step(&self, at: usize, up: bool) -> usize {
        let count = self.party.len().min(3);
        if count == 0 {
            return 0;
        }
        let mut next = at.min(count - 1);
        for _ in 0..count {
            next = if up {
                (next + count - 1) % count
            } else {
                (next + 1) % count
            };
            if self.ally_list_shows(next) {
                return next;
            }
        }
        at
    }
    /// `$50:$4FE9`: ITEM opens only when the bag (`CA51`, up to the first
    /// empty slot) holds an item the battle can use; otherwise page 0 `$F3`
    /// and back to the grid (`$56BA`).
    pub fn battle_item_refusal(&self) -> Option<String> {
        let usable = self.bag.iter().any(|&id| battle_item_listed(id));
        (!usable).then(|| crate::battle::rom_text(0xf3, "", "", ""))
    }
}

/// `$54` entry 0 with `DB4E` = `$0A` on item `id + $AF`: 1 marks the items
/// only the field uses (the seeds, LifeAcorn, MysticNut, WarpWing,
/// TinyMedal and the books), which leave ITEM shut when nothing else is in
/// the bag (`$50:$4FE9`). Read from the cartridge.
pub fn battle_item_listed(id: usize) -> bool {
    !matches!(id, 0 | 13..=18 | 29..=36)
}

/// `$54` entry 5 on item `id + $AF` (`$50:$5116`): the item's battle
/// target, `DB4C`: `$31` one monster on either side (WHO, `$51CC`), `$32`
/// a side, `$12` the opponents, `$11` one opponent, 0 not in battle
/// (page 0 `$F2`, `$5199`). Read from the cartridge.
pub fn battle_item_mode(id: usize) -> u8 {
    match id {
        1 | 2 | 5..=12 | 19..=23 => 0x31,
        3 | 4 => 0x32,
        24..=28 | 38 => 0x12,
        37 => 0x11,
        _ => 0,
    }
}

/// `$50:$7C4D`: the status icon (`$7C2A`, 0 for none) after a member's
/// name, by the first of fainted (7, `$2FA5`), paralysis (6), curse (5),
/// confusion (4), sleep (3), PoisonAir (2) and poison (1) in `DB02`.
/// `$7B8F` draws the tiles as the status window opens (`DA0A` = `$FF`
/// forces each load); the port picks the icon every frame.
pub fn status_icon(fainted: bool, ailments: Ailments) -> usize {
    if fainted {
        return 7;
    }
    [
        (Ailments::PARALYZED, 6),
        (Ailments::CURSED, 5),
        (Ailments::CONFUSED, 4),
        (Ailments::ASLEEP, 3),
        (Ailments::POISON_AIR, 2),
        (Ailments::POISON, 1),
    ]
    .into_iter()
    .find(|&(bit, _)| ailments.has(bit))
    .map_or(0, |(_, icon)| icon)
}
