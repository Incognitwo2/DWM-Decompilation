//! Arena registration $09:$5B64 and authored match setup $04:$5D5B.
#![forbid(unsafe_code)]
use crate::{data::*, game::*, input::*};
pub const CLASS_NAMES: [&str; 8] = ["G", "F", "E", "D", "C", "B", "A", "S"];
impl Game {
    pub fn arena_battle(&self) -> bool {
        self.story.get(0xf770) != 0
    }
    pub fn arena_classes(&self) -> Vec<usize> {
        let cleared = usize::from(self.story.get(0xcab4)).min(8);
        let last = if cleared < 4 { 3 } else { 7 };
        (cleared..=last).collect()
    }
    pub fn open_arena(&mut self) {
        self.story.set(0xfff1, 4);
        self.story.set(
            0xf780,
            self.arena_classes().first().copied().unwrap_or(7) as u8,
        );
        self.story.set(0xf781, 0);
        self.status.clear();
        self.scene = Scene::Arena;
        self.return_scene = Scene::Farm;
    }
    pub fn arena_input(&mut self, key: i32) {
        let classes = self.arena_classes();
        if matches!(key, 27 | 120) {
            if self.story.get(0xf781) != 0 {
                self.story.set(0xf781, 0);
            } else {
                self.story.set(0xd9cd, 255);
                self.story.set(0xfff1, 0);
                self.scene = Scene::Farm;
            }
            self.save_game();
            return;
        }
        if classes.is_empty() {
            return;
        }
        let current = usize::from(self.story.get(0xf780));
        if matches!(key, UP | 119 | DOWN | 115) && self.story.get(0xf781) == 0 {
            let at = classes.iter().position(|&i| i == current).unwrap_or(0);
            let delta = if matches!(key, UP | 119) {
                classes.len() - 1
            } else {
                1
            };
            self.story
                .set(0xf780, classes[(at + delta) % classes.len()] as u8);
            self.status.clear();
        } else if matches!(key, 13 | 32 | 122) {
            if !classes.contains(&current) {
                return;
            }
            if self.story.get(0xf781) == 0 {
                self.story.set(0xf781, 1);
            } else {
                let fee = u32::from(ROM_ARENA_FEES[current]);
                if !self.party.iter().any(|m| m.hp > 0) {
                    self.status = "TAKE MONSTERS FIRST.".into();
                } else if self.gold() < fee {
                    self.status = "NOT ENOUGH GOLD.".into();
                } else {
                    self.set_gold(self.gold() - fee);
                    self.story.set(0xd9ce, current as u8);
                    self.story.set(0xd9cd, 0);
                    self.story.set(0xfff1, 0);
                    self.story.set(0xf781, 0);
                    self.scene = Scene::Farm;
                }
            }
        }
        self.save_game();
    }
    pub fn arena_enemies(&self) -> [usize; 3] {
        if self.story.get(0xd9ce) == 9 {
            return [481, 482, 483];
        }
        let class = usize::from(self.story.get(0xd9ce)).min(8);
        // $1F is called after the last match too; no fourth roster is needed.
        let round = usize::from(self.story.get(0xd9cd)).min(2);
        let first = 224 + class * 9 + round * 3;
        [first, first + 1, first + 2]
    }
    /// `$50:$66D3`, after an arena battle (`$643D`, `D999` 0 or 1): the
    /// next match's team `$E0` + 3 × (class × 3 + match) (`DA03`-`DA08`,
    /// `DA02` = 2), its master `D7CA` from `$6778` (the same words as bank
    /// `$04`'s `$5E22`, which the port reads) and `$6766`'s species + `$10`
    /// for the field sprites (`D7CC`-`D7D1`, here the aliases at `$F790`).
    pub fn setup_arena_actors(&mut self) {
        let class = usize::from(self.story.get(0xd9ce)).min(9);
        let round = usize::from(self.story.get(0xd9cd)).min(2);
        let master = ROM_ARENA_MASTERS[class * 3 + round].to_le_bytes();
        self.story.set(0xd7ca, master[0]);
        self.story.set(0xd7cb, master[1]);
        let team = self.arena_enemies();
        for (i, id) in team.into_iter().enumerate() {
            // The field aliases E4..E6 are the opposing monster slots.
            self.story.set(0xf790 + i as u16 * 2, id as u8);
            self.story.set(0xf791 + i as u16 * 2, (id >> 8) as u8);
        }
    }
    pub fn start_arena_match(&mut self) {
        let class = usize::from(self.story.get(0xd9ce)).min(9);
        let round = usize::from(self.story.get(0xd9cd).saturating_sub(1)).min(2);
        let first = 224 + class.min(8) * 9 + round * 3;
        let team = if class == 9 {
            [481, 482, 483]
        } else {
            [first, first + 1, first + 2]
        };
        self.start_formation(&team);
        self.story.set(0xf770, 1);
        self.story.services = true;
    }
    /// `$50:$6435`-`$64DF`: in the arena hall (`C968` = `$5D`) the battle's
    /// end loads the next team (`$66D3`) while `D999` is 0 or 1. A loss
    /// (`DB55` = 1) at `D999` = 0 sets `D9CD` = `$FF` and warps to map 6
    /// (`C96C`-`C972`); at `D999` 1 or 2 (the story's arena run, 2 after
    /// its third match) it sets `D92B` = 8 and warps to map 0 (`$64AF`).
    pub fn finish_arena_match(&mut self, won: bool, result: &mut String) {
        self.story.set(0xf770, 0);
        self.story.services = false;
        self.story.set(0xc88b, u8::from(won));
        if won {
            result.push_str(" Your team wins the match!");
            self.visit_rom_room(93, 7, 5);
            self.setup_arena_actors();
        } else {
            result.push_str(" Your team withdraws from the tournament.");
            self.story.set(0xd9cd, 255);
            self.visit_rom_room(6, 14, 4);
        }
        self.story
            .memory
            .retain(|&a, _| !(0xf700..0xf770).contains(&a));
        self.scene = Scene::Message;
        self.return_scene = Scene::Farm;
        self.save_game();
    }
    /// ITEM and RUN in an arena match (`$DB73` = 2). `$50:$4FE2` refuses
    /// items (`$F4`). `$571E` asks "Give up the battle?" (page 2 line 5,
    /// YES/NO window `$7213` with the cursor on NO) in the arena hall,
    /// room `$5D`, and anywhere else refuses with `$F5`. Returns whether
    /// the command was handled here.
    pub fn arena_command(&mut self) -> bool {
        if !self.arena_battle() || self.resolving_round {
            return false;
        }
        let refusal = match self.menu_choice {
            2 => 0xf4,
            3 if self.rom_room == Some(0x5d) => {
                self.give_up = Some(false);
                return true;
            }
            3 => 0xf5,
            _ => return false,
        };
        self.battle_message = crate::battle::rom_text(refusal, "", "", "");
        self.scene = Scene::Message;
        self.return_scene = Scene::Battle;
        true
    }
    /// `$50:$583B`: YES prints page 2 line 6 with the master's name
    /// (`$CA42`), plays `$6D` and ends the match as a withdrawal; NO or B
    /// return to the grid on FIGHT (`$5895`).
    pub fn answer_give_up(&mut self, yes: bool) {
        self.give_up = None;
        if !yes {
            self.menu_choice = 0;
            return;
        }
        self.play_sound(0x6d);
        let text = crate::battle::fill_text(BATTLE_TEXT_2[6], &self.hero_text("{HERO}"), "", "");
        self.finish_arena_match(false, &mut String::new());
        self.battle_message = text;
    }
}
