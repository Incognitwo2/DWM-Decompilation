//! Keyboard/menu transitions, independent of SDL so they can be tested headlessly.
#![forbid(unsafe_code)]
use crate::{battle::available_skills, data::*, game::*};
pub const UP: i32 = 1073741906;
pub const DOWN: i32 = 1073741905;
pub const LEFT: i32 = 1073741904;
pub const RIGHT: i32 = 1073741903;
/// Track held directions independently of desktop keyboard repeat.
#[derive(Default)]
pub struct HeldMovement {
    keys: Vec<i32>,
}
impl HeldMovement {
    /// Route the same key event used by SDL and headless playthroughs.
    /// Dialogue choices and naming consume directions before walking does.
    pub fn key_down(&mut self, game: &mut Game, key: i32) {
        if game.field_control_available() && movement_direction(key).is_some() {
            self.press(key);
        } else if !(game.field_control_available() && game.walking_in_progress()) {
            game.handle_key(key);
            if !game.field_control_available() {
                self.clear();
            }
        }
    }
    pub fn press(&mut self, key: i32) {
        if movement_direction(key).is_some() {
            self.keys.retain(|&held| held != key);
            self.keys.push(key);
        }
    }
    pub fn direction(&self) -> Option<(i32, i32)> {
        self.keys.last().and_then(|&key| movement_direction(key))
    }
    pub fn release(&mut self, key: i32) {
        self.keys.retain(|&held| held != key);
    }
    pub fn clear(&mut self) {
        self.keys.clear();
    }
}
pub fn movement_direction(key: i32) -> Option<(i32, i32)> {
    match key {
        UP | 119 => Some((0, -1)),
        DOWN | 115 => Some((0, 1)),
        LEFT | 97 => Some((-1, 0)),
        RIGHT | 100 => Some((1, 0)),
        _ => None,
    }
}
pub(crate) fn confirm(key: i32) -> bool {
    matches!(key, 13 | 32 | 122)
}
pub(crate) fn up(key: i32) -> bool {
    key == UP || key == b'w' as i32
}
pub(crate) fn down(key: i32) -> bool {
    key == DOWN || key == b's' as i32
}
fn cancel(key: i32) -> bool {
    key == 27 || key == b'x' as i32
}
fn previous(i: usize, count: usize) -> usize {
    (i + count - 1) % count
}
impl Game {
    fn walk_key(&mut self, dx: i32, dy: i32) {
        if self.rom_room.is_some() {
            self.tick_walking(Some((dx, dy)));
        } else {
            self.move_player(dx, dy);
        }
    }
    pub fn open_field_menu(&mut self) {
        self.return_scene = self.scene;
        self.scene = Scene::FieldMenu;
        self.field_menu_choice = 0;
        self.field_options = false;
    }
    pub fn message_lines(&self) -> Vec<String> {
        let mut remaining = upper(self.battle_message.trim());
        let mut lines = vec![];
        while !remaining.is_empty() {
            let mut split = remaining
                .chars()
                .take(18)
                .map(char::len_utf8)
                .sum::<usize>();
            while !remaining.is_char_boundary(split) {
                split -= 1;
            }
            if split < remaining.len()
                && remaining.as_bytes()[split] != b' '
                && let Some(space) = remaining[..split].rfind(' ')
                && space > 0
            {
                split = space;
            }
            lines.push(remaining[..split].to_string());
            remaining = remaining[split..].trim_start_matches(' ').to_string();
        }
        lines
    }
    pub fn sync_message_page(&mut self) {
        if self.displayed_message != self.battle_message {
            self.displayed_message = self.battle_message.clone();
            self.message_page = 0;
        }
    }
    /// Leaves a message for the scene it returns to.
    pub fn close_message(&mut self) {
        self.scene = self.return_scene;
        if matches!(self.scene, Scene::Farm | Scene::Dungeon) {
            self.story.set(crate::story::BATTLE_SCREEN, 0);
        }
        self.play_music(if self.scene == Scene::Battle {
            0x27
        } else {
            self.field_music()
        });
        if self.scene == Scene::Dungeon {
            self.status = "KEEP MOVING. FIND THE EXIT.".into();
        }
        self.save_game();
    }
    pub fn handle_key(&mut self, key: i32) {
        // `$13:$7366` takes no input until the battle starts, nor does a
        // battle fading out to the field.
        if self.encounter_wipe.is_some() || self.story.get(crate::story::BATTLE_SCREEN) == 2 {
            return;
        }
        if self.scene == Scene::Title {
            self.front_end_input(key);
            return;
        }
        if self.scene == Scene::GameOver {
            if confirm(key) {
                self.start_new_game();
            }
            return;
        }
        if matches!(key, 13 | 32 | 122) {
            self.play_sound(0x59);
        }
        if self.story_input(key) {
            return;
        }
        if self.party.is_empty() && !self.story.enabled {
            return;
        }
        match self.scene {
            Scene::Shop => {
                self.shop_input(key);
                return;
            }
            Scene::FieldMenu => {
                if cancel(key) {
                    if self.field_options {
                        self.field_options = false;
                    } else {
                        self.scene = self.return_scene;
                    }
                    return;
                }
                if up(key) || down(key) {
                    self.field_menu_choice ^= 1;
                } else if matches!(key, LEFT | RIGHT | 97 | 100) {
                    self.field_menu_choice ^= 2;
                } else if confirm(key) {
                    match (self.field_options, self.field_menu_choice) {
                        (false, 0) => {
                            self.party_choice = self.active_index;
                            self.scene = Scene::Party;
                        }
                        (false, 1) => {
                            self.scene = Scene::FieldSkills;
                            self.field_caster = None;
                            self.target_choice = self.active_index;
                            self.skill_choice = 0;
                            self.in_target_menu = false;
                        }
                        (false, 2) => {
                            self.scene = Scene::Inventory;
                            self.item_choice = 0;
                            self.in_target_menu = false;
                        }
                        (false, _) => {
                            self.field_options = true;
                            self.field_menu_choice = 0;
                        }
                        (true, 0) => {
                            self.save_game();
                            self.battle_message = "YOUR JOURNEY HAS BEEN SAVED.".into();
                            self.scene = Scene::Message;
                        }
                        (true, 1) if self.return_scene == Scene::Dungeon => {
                            self.scene = Scene::MapOverview
                        }
                        (true, 1) => {
                            self.battle_message = "No dungeon map here.".into();
                            self.scene = Scene::Message;
                        }
                        (true, 2) if self.story.enabled => {
                            self.battle_message = "Use a WarpWing to return from a gate.".into();
                            self.scene = Scene::Message;
                        }
                        (true, 2) => {
                            self.return_to_farm();
                            self.return_scene = Scene::Farm;
                        }
                        _ => {
                            self.field_options = false;
                            self.field_menu_choice = 0;
                        }
                    }
                }
                return;
            }

            Scene::Party => {
                if cancel(key) || key == b'p' as i32 {
                    self.scene = self.return_scene;
                } else if self.party.is_empty() {
                    return;
                } else if up(key) {
                    self.party_choice = previous(self.party_choice, self.party.len());
                } else if down(key) {
                    self.party_choice = (self.party_choice + 1) % self.party.len();
                } else if confirm(key) {
                    if self.party[self.party_choice].hp == 0
                        || (self.return_scene == Scene::Battle
                            && self.round_acted & (1 << self.party_choice) != 0)
                    {
                        self.status = "THAT MONSTER CANNOT FIGHT.".into();
                    } else {
                        self.active_index = self.party_choice;
                        self.scene = self.return_scene;
                        self.status = format!(
                            "{} IS READY.",
                            upper(self.party[self.active_index].display_name())
                        );
                    }
                }
                return;
            }
            Scene::Message => {
                // `$50:$5EF9` holds the battle text until `DA82` reports
                // that the hit animation has finished.
                let last = (self.message_page + 1) * 3 >= self.message_lines().len();
                let stage = self.pending_join.as_ref().map(|j| j.stage);
                if last && !self.battle_anim.busy() {
                    match stage {
                        Some(JoinStage::Release | JoinStage::Swap) if up(key) || down(key) => {
                            self.move_join_cursor(down(key));
                            return;
                        }
                        // `$09:$6120`: letters fill the name; B deletes.
                        Some(JoinStage::Name) => {
                            match key {
                                97..=121 => self.type_join_name(Some(key as u8 as char)),
                                8 | 27 => self.type_join_name(None),
                                _ if confirm(key) => {
                                    self.battle_message = self.answer_join(true);
                                    self.message_page = 0;
                                }
                                _ => {}
                            }
                            return;
                        }
                        _ => {}
                    }
                }
                if (confirm(key) || cancel(key)) && !self.battle_anim.busy() {
                    self.sync_message_page();
                    if (self.message_page + 1) * 3 < self.message_lines().len() {
                        if confirm(key) {
                            self.message_page += 1;
                        }
                        return;
                    }
                    // The join prompt (`$51:$5D91`) waits for A (yes) or B (no).
                    if self.pending_join.is_some() {
                        let next = self.answer_join(confirm(key));
                        if !next.is_empty() {
                            self.battle_message = next;
                            self.message_page = 0;
                            return;
                        }
                    } else if !confirm(key) {
                        return;
                    }
                    self.message_page = 0;
                    // `$50:$6418`/`$55:$4DAB`: the battle fades to white
                    // before field mode (`C88A` = 1) fades the room in.
                    if self.story.enabled
                        && self.story.get(crate::story::BATTLE_SCREEN) == 1
                        && matches!(self.return_scene, Scene::Farm | Scene::Dungeon)
                    {
                        self.story.set(crate::story::BATTLE_SCREEN, 2);
                        self.start_rom_fade(4);
                        return;
                    }
                    self.close_message();
                }
                return;
            }
            Scene::Storage => {
                if cancel(key) || key == b'r' as i32 {
                    self.scene = Scene::Farm;
                    return;
                }
                let total = self.party.len() + self.reserve.len();
                if total == 0 {
                    return;
                }
                if up(key) {
                    self.storage_choice = previous(self.storage_choice, total);
                } else if down(key) {
                    self.storage_choice = (self.storage_choice + 1) % total;
                } else if confirm(key) {
                    if self.storage_choice < self.party.len() {
                        if self.party.len() > 1 {
                            self.reserve.push(self.party.remove(self.storage_choice));
                            if self.active_index == self.storage_choice {
                                self.active_index = 0;
                            } else if self.active_index > self.storage_choice {
                                self.active_index -= 1;
                            }
                        }
                    } else {
                        let i = self.storage_choice - self.party.len();
                        if self.reserve[i].egg {
                            // Eggs stay at the farm until hatched.
                        } else if self.party.len() < 3 {
                            self.party.push(self.reserve.remove(i));
                            if self.story.enabled && self.party.len() == 1 {
                                self.story.set_flag(7, true);
                            }
                        } else {
                            std::mem::swap(
                                &mut self.party[self.active_index],
                                &mut self.reserve[i],
                            );
                        }
                    }
                    self.storage_choice = 0;
                    self.party_choice = self.active_index;
                    self.save_game();
                }
                return;
            }
            Scene::Inventory => {
                if key == 27 || key == b'i' as i32 {
                    if self.in_target_menu {
                        self.in_target_menu = false;
                    } else {
                        self.scene = self.return_scene;
                    }
                    return;
                }
                if self.bag.is_empty() {
                    return;
                }
                if self.in_target_menu {
                    // In battle the choice indexes the item's targets: the
                    // party, then (`$31` items) the living opponents.
                    let targets = if self.return_scene == Scene::Battle {
                        self.battle_item_targets(self.bag[self.item_choice])
                    } else {
                        (0..self.party.len()).collect()
                    };
                    if up(key) {
                        self.target_choice = previous(self.target_choice, targets.len());
                    } else if down(key) {
                        self.target_choice = (self.target_choice + 1) % targets.len();
                    } else if confirm(key)
                        && let Some(&target) = targets.get(self.target_choice)
                    {
                        self.use_field_item(self.item_choice, target);
                    }
                } else if up(key) {
                    self.item_choice = previous(self.item_choice, self.bag.len());
                } else if down(key) {
                    self.item_choice = (self.item_choice + 1) % self.bag.len();
                } else if key == b'd' as i32 {
                    self.bag.remove(self.item_choice);
                    self.item_choice = self.item_choice.min(self.bag.len().saturating_sub(1));
                    self.save_game();
                } else if confirm(key) {
                    let id = self.bag[self.item_choice];
                    let battle = self.return_scene == Scene::Battle;
                    // Staffs aim at the opponents, not a party member.
                    let at_foe = battle && crate::battle::is_battle_staff(id);
                    if battle && crate::join_score::either_side(id) && !self.party.is_empty() {
                        // Meat starts on the first opponent, the rest on
                        // the monster whose turn it is.
                        self.in_target_menu = true;
                        self.target_choice =
                            if (19..=23).contains(&id) && !self.living_opponents().is_empty() {
                                self.party.len()
                            } else {
                                self.active_index
                            };
                    } else if !at_foe && matches!(ITEMS[id].target, 0 | 2 | 4) {
                        if self.party.is_empty() {
                            return;
                        }
                        self.in_target_menu = true;
                        self.target_choice = self.active_index;
                    } else if self.return_scene == Scene::Battle
                        && crate::battle::is_battle_staff(id)
                    {
                        let foe = self.current_opponent();
                        self.use_field_item(self.item_choice, foe);
                    } else {
                        self.use_field_item(self.item_choice, self.active_index);
                    }
                }
                return;
            }
            Scene::MapOverview => {
                if key == b'm' as i32 || key == 27 || confirm(key) {
                    self.scene = Scene::Dungeon;
                }
                return;
            }
            Scene::FieldSkills => {
                // `$07:$53E1`: the party list asks who casts first.
                if self.field_caster.is_none() {
                    if cancel(key) || self.party.is_empty() {
                        self.scene = self.return_scene;
                    } else if up(key) {
                        self.target_choice = previous(self.target_choice, self.party.len());
                    } else if down(key) {
                        self.target_choice = (self.target_choice + 1) % self.party.len();
                    } else if confirm(key) {
                        self.pick_field_caster(self.target_choice.min(self.party.len() - 1));
                    }
                    return;
                }
                let skills = self.field_skill_list();
                if cancel(key) || skills.is_empty() {
                    if self.in_target_menu {
                        self.in_target_menu = false;
                    } else {
                        // Back to the party list, on the caster.
                        self.target_choice = self.field_caster_index();
                        self.field_caster = None;
                    }
                    return;
                }
                self.skill_choice = self.skill_choice.min(skills.len() - 1);
                if self.in_target_menu {
                    if up(key) {
                        self.target_choice = previous(self.target_choice, self.party.len());
                    } else if down(key) {
                        self.target_choice = (self.target_choice + 1) % self.party.len();
                    } else if confirm(key) {
                        self.cast_field_skill(skills[self.skill_choice], self.target_choice);
                    }
                } else if up(key) {
                    self.skill_choice = previous(self.skill_choice, skills.len());
                } else if down(key) {
                    self.skill_choice = (self.skill_choice + 1) % skills.len();
                } else if confirm(key) {
                    let id = skills[self.skill_choice];
                    if crate::recovery::FIELD_USABLE.contains(&id)
                        && crate::recovery::needs_target(id)
                        && self.party.len() > 1
                    {
                        self.in_target_menu = true;
                        self.target_choice = self.field_caster_index();
                    } else {
                        self.cast_field_skill(id, self.field_caster_index());
                    }
                }
                return;
            }
            Scene::Breeding => {
                if self.breed_phase == crate::breeding::phase::NAME
                    && self.breed_page + 1 >= self.breed_pages.len()
                {
                    match key {
                        97..=121 => return self.type_breed_name(Some(key as u8 as char)),
                        8 => return self.type_breed_name(None),
                        _ => {}
                    }
                }
                let step = if up(key) {
                    -1
                } else if down(key) {
                    1
                } else {
                    0
                };
                self.breeding_key(confirm(key), cancel(key), step);
                return;
            }
            Scene::Arena => {
                self.arena_input(key);
                return;
            }
            Scene::Battle => {
                if self.arena_battle() {
                    if key == 27 || key == 120 {
                        self.menu_choice = 3;
                    } else if up(key) || down(key) || matches!(key, LEFT | RIGHT | 97 | 100) {
                        self.menu_choice ^= 3;
                    } else if confirm(key) {
                        if self.menu_choice == 3 {
                            let mut text = String::new();
                            self.finish_arena_match(false, &mut text);
                            self.battle_message = text;
                        } else {
                            self.arena_auto_round();
                        }
                    }
                    return;
                }
                if self.story.get(0xf7f0) != 0 {
                    let targets = self.living_opponents();
                    if cancel(key) {
                        self.story.set(0xf7f0, 0);
                        return;
                    }
                    let index = targets
                        .iter()
                        .position(|&i| i == self.target_choice)
                        .unwrap_or(0);
                    if !targets.is_empty() && (up(key) || down(key)) {
                        self.target_choice = targets
                            [(index + if up(key) { targets.len() - 1 } else { 1 }) % targets.len()];
                    } else if confirm(key) {
                        self.story.set(0xf7f0, 0);
                        if self.story.get(0xf7f1) == 0 {
                            self.submit_battle_action(PlannedAction {
                                kind: ActionKind::Fight,
                                id: 255,
                                target: self.target_choice,
                            });
                        } else {
                            let skills = available_skills(&self.party[self.active_index]);
                            if let Some(&id) = skills.get(self.skill_choice) {
                                self.use_skill(id, self.target_choice, false);
                            }
                        }
                    }
                    return;
                }
                if let Some(mut menu) = self.tactic_menu {
                    if cancel(key) {
                        // `$50:$4581`: B steps back to the scope window.
                        self.tactic_menu = match menu.each {
                            Some(_) if self.tactic_scope_open() => Some(TacticMenu {
                                each: None,
                                cursor: usize::from(self.tactic_each),
                            }),
                            _ => None,
                        };
                        return;
                    }
                    let options = if menu.each.is_none() { 2 } else { 4 };
                    if up(key) {
                        menu.cursor = previous(menu.cursor, options);
                    } else if down(key) {
                        menu.cursor = (menu.cursor + 1) % options;
                    } else if confirm(key) {
                        match menu.each {
                            None => {
                                self.tactic_each = menu.cursor == 1;
                                menu = TacticMenu {
                                    each: Some(self.tactic_each),
                                    cursor: self.tactic_cursor(),
                                };
                            }
                            Some(each) => {
                                self.choose_tactic(menu.cursor as u8, !each);
                                return;
                            }
                        }
                    }
                    self.tactic_menu = Some(menu);
                    return;
                }
                if key == b'i' as i32 && !self.in_skill_menu && !self.in_target_menu {
                    self.return_scene = Scene::Battle;
                    self.scene = Scene::Inventory;
                    self.item_choice = 0;
                    return;
                }
                if self.in_target_menu {
                    if cancel(key) {
                        self.in_target_menu = false;
                        self.in_skill_menu = true;
                        return;
                    }
                    if up(key) {
                        self.target_choice = previous(self.target_choice, self.party.len());
                    } else if down(key) {
                        self.target_choice = (self.target_choice + 1) % self.party.len();
                    } else if confirm(key) {
                        let skills = available_skills(&self.party[self.active_index]);
                        if let Some(&id) = skills.get(self.skill_choice) {
                            self.use_skill(id, self.target_choice, false);
                        }
                    }
                    return;
                }
                if self.in_skill_menu {
                    let skills = available_skills(&self.party[self.active_index]);
                    if cancel(key) || skills.is_empty() {
                        self.in_skill_menu = false;
                        return;
                    }
                    self.skill_choice = self.skill_choice.min(skills.len() - 1);
                    if up(key) {
                        self.skill_choice = previous(self.skill_choice, skills.len());
                    } else if down(key) {
                        self.skill_choice = (self.skill_choice + 1) % skills.len();
                    } else if confirm(key) {
                        let id = skills[self.skill_choice];
                        if SKILLS[id].target_mode == 0x11 && self.opponent_count() > 1 {
                            self.story.set(0xf7f0, 1);
                            self.story.set(0xf7f1, 1);
                            self.target_choice =
                                self.living_opponents().first().copied().unwrap_or(0);
                        } else if SKILLS[id].target_mode == 0x21 && self.party.len() > 1 {
                            self.in_target_menu = true;
                            self.target_choice = self.active_index;
                        } else {
                            self.use_skill(id, self.active_index, false);
                        }
                    }
                    return;
                }
                if key == b'p' as i32 {
                    self.return_scene = Scene::Battle;
                    self.party_choice = self.active_index;
                    self.scene = Scene::Party;
                    return;
                }
                if up(key) || down(key) {
                    self.menu_choice ^= 1;
                } else if matches!(key, LEFT | RIGHT | 97 | 100) {
                    self.menu_choice ^= 2;
                } else if confirm(key) {
                    if self.menu_choice == 0 && !self.resolving_round {
                        self.open_tactic_menu();
                    } else {
                        self.choose_battle();
                    }
                }
                return;
            }
            _ => {}
        }
        if matches!(self.scene, Scene::Farm | Scene::Dungeon) && matches!(key, 9 | 99 | 27) {
            self.return_scene = self.scene;
            self.scene = Scene::FieldMenu;
            self.field_menu_choice = 0;
            self.field_options = false;
            return;
        }
        if self.scene == Scene::Farm && !self.story.enabled && key == b'r' as i32 {
            self.scene = Scene::Storage;
            self.storage_choice = 0;
            return;
        }
        if matches!(self.scene, Scene::Farm | Scene::Dungeon) && key == b'i' as i32 {
            self.return_scene = self.scene;
            self.scene = Scene::Inventory;
            self.in_target_menu = false;
            self.item_choice = 0;
            return;
        }
        if self.scene == Scene::Dungeon && key == b'm' as i32 {
            self.return_scene = self.scene;
            self.scene = Scene::MapOverview;
            return;
        }
        if matches!(self.scene, Scene::Farm | Scene::Dungeon) && key == b'h' as i32 {
            self.field_caster = Some(self.active_index);
            if self.field_skill_list().is_empty() {
                self.status = "NO RECOVERY SKILLS. P CHANGES MONSTER.".into();
                self.battle_message = "No field skills. Choose another monster with INFO.".into();
                self.return_scene = self.scene;
                self.scene = Scene::Message;
            } else {
                self.return_scene = self.scene;
                self.scene = Scene::FieldSkills;
                self.skill_choice = 0;
                self.in_target_menu = false;
            }
            return;
        }
        if self.scene == Scene::Farm && !self.story.enabled && key == b'b' as i32 {
            self.open_breeding(Scene::Farm);
            self.status.clear();
        } else if key == b'p' as i32 && matches!(self.scene, Scene::Farm | Scene::Dungeon) {
            self.return_scene = self.scene;
            self.party_choice = self.active_index;
            self.scene = Scene::Party;
        } else if up(key) {
            self.walk_key(0, -1);
        } else if down(key) {
            self.walk_key(0, 1);
        } else if key == LEFT || key == b'a' as i32 {
            self.walk_key(-1, 0);
        } else if key == RIGHT || key == b'd' as i32 {
            self.walk_key(1, 0);
        } else if confirm(key) {
            self.interact();
        }
    }
}

#[cfg(test)]
mod held_movement_tests {
    use super::*;
    #[test]
    fn releasing_restores_the_previous_direction() {
        let mut held = HeldMovement::default();
        held.press(RIGHT);
        assert_eq!(held.direction(), Some((1, 0)));
        held.press(UP);
        assert_eq!(held.direction(), Some((0, -1)));
        held.release(UP);
        assert_eq!(held.direction(), Some((1, 0)));
        held.clear();
        assert_eq!(held.direction(), None);
        held.press(13);
        assert_eq!(held.direction(), None);
    }
}
