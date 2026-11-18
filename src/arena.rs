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
    pub fn finish_arena_match(&mut self, won: bool, result: &mut String) {
        self.story.set(0xf770, 0);
        self.story.services = false;
        self.story.set(0xc88b, u8::from(won));
        if won {
            result.push_str(" YOUR TEAM WINS THE MATCH!");
            self.visit_rom_room(93, 7, 5);
            self.setup_arena_actors();
        } else {
            result.push_str(" YOUR TEAM WITHDRAWS FROM THE TOURNAMENT.");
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
    pub fn arena_auto_round(&mut self) {
        for i in 0..self.party.len() {
            if self.party[i].hp == 0 {
                continue;
            }
            self.active_index = i;
            let skill = self.choose_auto_skill(i);
            self.planned_actions[i] = PlannedAction {
                kind: if skill.is_some() {
                    ActionKind::Skill
                } else {
                    ActionKind::Fight
                },
                id: skill.unwrap_or(255),
                target: i,
            };
        }
        self.resolve_battle_round();
    }
    fn choose_auto_skill(&mut self, actor: usize) -> Option<usize> {
        let choices: Vec<_> = crate::battle::available_skills(&self.party[actor])
            .into_iter()
            .filter(|&id| {
                let s = SKILLS[id];
                self.party[actor].mp >= s.mp_cost
                    && (s.category >> 4 == 1
                        || s.category >> 4 == 2
                        || s.category >> 4 == 3
                            && self.party[actor].hp < self.party[actor].stats.hp / 2)
            })
            .collect();
        if choices.is_empty() || self.rng.range(0, 3) == 0 {
            None
        } else {
            Some(choices[self.rng.index(choices.len())])
        }
    }
}
