//! Input and menu transitions, independent of SDL so they can be tested headlessly.
#![forbid(unsafe_code)]
use crate::{battle::available_skills, battle_menu::SkillChoice, data::*, game::*};
pub const UP: i32 = 1073741906;
pub const DOWN: i32 = 1073741905;
pub const LEFT: i32 = 1073741904;
pub const RIGHT: i32 = 1073741903;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputSource {
    Keyboard,
    ControllerButton(i32),
    ControllerStick(i32),
}

/// Track held directions independently of desktop keyboard repeat.
#[derive(Default)]
pub struct HeldMovement {
    keys: Vec<(InputSource, i32)>,
}
impl HeldMovement {
    /// Route the same key event used by SDL and headless playthroughs.
    /// Dialogue choices and naming consume directions before walking does.
    pub fn key_down(&mut self, game: &mut Game, key: i32) {
        self.key_down_from(game, InputSource::Keyboard, key);
    }
    pub fn key_down_from(&mut self, game: &mut Game, source: InputSource, key: i32) {
        if game.field_control_available() && movement_direction(key).is_some() {
            self.press_from(source, key);
        } else if !(game.field_control_available() && game.walking_in_progress()) {
            game.handle_key(key);
            if !game.field_control_available() {
                self.clear();
            }
        }
    }
    pub fn press(&mut self, key: i32) {
        self.press_from(InputSource::Keyboard, key);
    }
    fn press_from(&mut self, source: InputSource, key: i32) {
        if movement_direction(key).is_some() {
            self.release_from(source, key);
            self.keys.push((source, key));
        }
    }
    pub fn direction(&self) -> Option<(i32, i32)> {
        self.keys
            .last()
            .and_then(|&(_, key)| movement_direction(key))
    }
    pub fn release(&mut self, key: i32) {
        self.release_from(InputSource::Keyboard, key);
    }
    pub fn release_from(&mut self, source: InputSource, key: i32) {
        self.keys.retain(|&held| held != (source, key));
    }
    pub fn release_controller(&mut self, id: i32) {
        self.keys.retain(|&(source, _)| {
            !matches!(source, InputSource::ControllerButton(which) | InputSource::ControllerStick(which) if which == id)
        });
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
pub use crate::message::{MESSAGE_PAGE_LINES, MESSAGE_WAIT_FRAMES};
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
    /// Leaves a message for the scene it returns to.
    pub fn close_message(&mut self) {
        self.battle_closing = None;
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
        if self.naming.is_some() {
            self.naming_input(key);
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
                self.field_menu_input(key);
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
                            String::from(self.party[self.active_index].display_name())
                        );
                    }
                }
                return;
            }
            Scene::Message => {
                // `$50:$5EF9` holds the battle text until `DA82` reports
                // that the hit animation has finished.
                let last = self.message_last_page();
                let stage = self.pending_join.as_ref().map(|j| j.stage);
                if last && !self.battle_anim.busy() {
                    match stage {
                        Some(JoinStage::Release | JoinStage::Swap) if up(key) || down(key) => {
                            self.move_join_cursor(down(key));
                            return;
                        }
                        // `$51:$683D`: A on "Please name X" opens the naming
                        // screen (`$09:$6120`), which answers the join.
                        Some(JoinStage::Name) => {
                            if confirm(key) {
                                self.open_naming(crate::naming::NameTarget::Join);
                            }
                            return;
                        }
                        _ => {}
                    }
                }
                if (confirm(key) || cancel(key)) && !self.battle_anim.busy() {
                    self.sync_message_page();
                    // A button types the rest of the page at once (`$07CA`).
                    if !self.message_page_typed() {
                        self.typed_page = self.message_page;
                        self.message_frames = u16::MAX / 2;
                        return;
                    }
                    if self.message_runs_on() {
                        return;
                    }
                    self.advance_message(confirm(key));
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
                let battle = self.return_scene == Scene::Battle;
                let sided = battle
                    && self
                        .bag
                        .get(self.item_choice)
                        .is_some_and(|&id| crate::join_score::either_side(id));
                if key == 27 || key == b'i' as i32 {
                    if self.in_target_menu {
                        self.in_target_menu = false;
                        if sided {
                            self.item_side =
                                Some(usize::from(self.target_choice >= self.party.len()));
                        }
                    } else if self.item_side.is_some() {
                        self.item_side = None;
                    } else {
                        self.scene = self.return_scene;
                    }
                    return;
                }
                if self.bag.is_empty() {
                    return;
                }
                // `US` or `FOE` first, then a member or an opponent.
                if let Some(side) = self.item_side {
                    if up(key) || down(key) {
                        self.item_side = Some(side ^ 1);
                    } else if confirm(key) {
                        self.item_side = None;
                        // `$50:$5244`: meat thrown at the opponents takes
                        // `DB77` = 4 without the list. The port feeds the
                        // first opponent standing.
                        let id = self.bag[self.item_choice];
                        if side == 1 && (19..=23).contains(&id) {
                            let foe = self.living_opponents().first().copied().unwrap_or(0);
                            self.use_field_item(self.item_choice, 4 + foe);
                            return;
                        }
                        self.in_target_menu = true;
                        self.target_choice = if side == 0 {
                            self.active_index.min(self.party.len().saturating_sub(1))
                        } else {
                            self.party.len()
                        };
                    }
                    return;
                }
                if self.in_target_menu {
                    // In battle the choice indexes the item's targets: the
                    // party, then (`$31` items) the living opponents.
                    let targets = if battle {
                        self.battle_item_targets(self.bag[self.item_choice])
                    } else {
                        (0..self.party.len()).collect()
                    };
                    // A side's list keeps its cursor on that side.
                    let party = self.party.len().min(targets.len());
                    let (from, count) = if !sided {
                        (0, targets.len())
                    } else if self.target_choice < party {
                        (0, party)
                    } else {
                        (party, targets.len() - party)
                    };
                    if count == 0 {
                        return;
                    }
                    let at = self.target_choice.saturating_sub(from) % count;
                    if up(key) {
                        self.target_choice = from + previous(at, count);
                    } else if down(key) {
                        self.target_choice = from + (at + 1) % count;
                    } else if confirm(key)
                        && let Some(&target) = targets.get(self.target_choice)
                    {
                        self.use_field_item(self.item_choice, target);
                    }
                } else if battle
                    && let Some(next) = battle_list_move(self.item_choice, self.bag.len(), key)
                {
                    // `$50:$4FBB`: the battle list's pages.
                    self.item_choice = next;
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
                    // `$50:$5199`: an item with no battle target (`$54`
                    // entry 5 gives 0) prints page 0 `$F2`. The cartridge
                    // then reopens the list (`$56AC`); the port's message
                    // returns to the grid.
                    if battle && crate::battle_menu::battle_item_mode(id) == 0 {
                        self.battle_message = crate::battle::rom_text(0xf2, "", "", "");
                        self.scene = Scene::Message;
                        return;
                    }
                    // Staffs aim at the opponents, not a party member.
                    let at_foe = battle && crate::battle::is_battle_staff(id);
                    if battle && crate::join_score::either_side(id) && !self.party.is_empty() {
                        // WHO (`US`/`FOE`): meat starts on FOE, the rest
                        // on US.
                        self.item_side = Some(usize::from(
                            (19..=23).contains(&id) && !self.living_opponents().is_empty(),
                        ));
                    } else if !at_foe && matches!(ITEMS[id].target, 0 | 2 | 4) {
                        if self.party.is_empty() {
                            return;
                        }
                        self.in_target_menu = true;
                        self.target_choice = self.active_index;
                    } else if battle && id == 37 && self.living_opponents().len() > 1 {
                        // `$50:$5148`: FireStaff (`$11`) asks which opponent
                        // unless one stands alone (`$517B`).
                        self.in_target_menu = true;
                        self.target_choice = 0;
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
                if let Some(yes) = self.give_up {
                    if up(key) || down(key) {
                        self.give_up = Some(!yes);
                    } else if confirm(key) {
                        self.answer_give_up(yes);
                    } else if cancel(key) {
                        self.answer_give_up(false);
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
                if key == b'i' as i32
                    && self.tactic_menu.is_none()
                    && !self.arena_battle()
                    && !self.in_skill_menu
                    && !self.in_target_menu
                {
                    self.return_scene = Scene::Battle;
                    if let Some(text) = self.battle_item_refusal() {
                        self.battle_message = text;
                        self.scene = Scene::Message;
                        return;
                    }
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
                    if up(key) || down(key) {
                        self.target_choice = self.ally_list_step(self.target_choice, up(key));
                    } else if confirm(key) {
                        let skills = available_skills(&self.party[self.active_index]);
                        if let Some(&id) = skills.get(self.skill_choice) {
                            let target = &self.party[self.target_choice.min(self.party.len() - 1)];
                            // `$50:$4D23`: a fainted member only for Vivify
                            // and Revive; else `$4D9C` names it and the
                            // list opens again (`$4E98`).
                            if let Some(text) = (target.hp == 0)
                                .then(|| Game::fainted_target_refusal(id, target.display_name()))
                                .flatten()
                            {
                                self.battle_message = text;
                                self.in_target_menu = false;
                                self.return_scene = Scene::Battle;
                                self.scene = Scene::Message;
                                return;
                            }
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
                    if let Some(next) = battle_list_move(self.skill_choice, skills.len(), key) {
                        self.skill_choice = next;
                    } else if confirm(key) {
                        let id = skills[self.skill_choice];
                        // `$50:$4A65`: refusals and the targets the menu
                        // fixes itself; a refusal returns to the list.
                        match self.battle_skill_choice(id) {
                            SkillChoice::Refused(text) => {
                                self.battle_message = text;
                                self.return_scene = Scene::Battle;
                                self.scene = Scene::Message;
                            }
                            SkillChoice::PickFoe => {
                                self.story.set(0xf7f0, 1);
                                self.story.set(0xf7f1, 1);
                                self.target_choice =
                                    self.living_opponents().first().copied().unwrap_or(0);
                            }
                            SkillChoice::PickAlly => {
                                // `$50:$4CF9`: the cursor starts on slot 0,
                                // else 1, else 2, past fainted members.
                                self.in_target_menu = true;
                                self.target_choice = (0..2)
                                    .find(|&i| self.party.get(i).is_some_and(|m| m.hp > 0))
                                    .unwrap_or(2)
                                    .min(self.party.len().saturating_sub(1));
                            }
                            SkillChoice::Order(target) => self.use_skill(id, target, false),
                        }
                    }
                    return;
                }
                if let Some(mut menu) = self.tactic_menu {
                    let options = if menu.orders { 3 } else { 4 };
                    if cancel(key) {
                        if menu.orders {
                            // `$50:$48B7`: back to the list, on COMMAND.
                            self.tactic_menu = Some(TacticMenu {
                                orders: false,
                                cursor: 3,
                            });
                        } else {
                            self.plan_back();
                        }
                    } else if up(key) {
                        menu.cursor = previous(menu.cursor, options);
                        self.tactic_menu = Some(menu);
                    } else if down(key) {
                        menu.cursor = (menu.cursor + 1) % options;
                        self.tactic_menu = Some(menu);
                    } else if confirm(key) {
                        if menu.orders {
                            self.choose_order(menu.cursor);
                        } else {
                            self.choose_tactic(menu.cursor as u8);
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
                    // `$50:$4207`: FIGHT `$43C8`, PLAN `$441B`, ITEM `$4FBB`,
                    // RUN `$5712`.
                    match self.menu_choice {
                        0 if !self.resolving_round => self.fight_round(),
                        1 if !self.resolving_round => self.open_plan(),
                        _ => {
                            if !self.arena_command() {
                                self.choose_battle();
                            }
                        }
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

/// The battle SKIL and ITEM lists, four rows a page (checked on the
/// emulator): up and down wrap on the page; right and left turn it (both
/// ways round) and keep the row, or the page's last row if it is shorter.
pub fn battle_list_move(choice: usize, len: usize, key: i32) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let pages = len.div_ceil(4);
    let (page, row) = (choice / 4, choice % 4);
    let rows_on = |page: usize| (len - page * 4).min(4);
    if up(key) || down(key) {
        let rows = rows_on(page);
        let row = if up(key) {
            previous(row, rows)
        } else {
            (row + 1) % rows
        };
        Some(page * 4 + row)
    } else if matches!(key, LEFT | RIGHT | 97 | 100) {
        let page = if matches!(key, LEFT | 97) {
            (page + pages - 1) % pages
        } else {
            (page + 1) % pages
        };
        Some(page * 4 + row.min(rows_on(page) - 1))
    } else {
        None
    }
}
/// OPTN's list (`$07:$7A61`): TEXT SPD, CH ORDER, CH PLAN, JOURNAL.
pub const OPTN_ENTRIES: usize = 4;
impl Game {
    /// The field menu (`$07:$704D`), OPTN's list and its screens.
    fn field_menu_input(&mut self, key: i32) {
        match self.optn {
            Optn::Speed(cursor) => return self.text_speed_input(key, cursor),
            Optn::Order {
                placed,
                count,
                cursor,
            } => return self.ch_order_input(key, placed, count, cursor),
            Optn::Plan { member, cursor } => return self.ch_plan_input(key, member, cursor),
            Optn::List => {}
        }
        if cancel(key) {
            if self.field_options {
                self.field_options = false;
                self.field_menu_choice = 3;
            } else {
                self.scene = self.return_scene;
            }
            return;
        }
        if self.field_options {
            if up(key) {
                self.field_menu_choice = previous(self.field_menu_choice, OPTN_ENTRIES);
            } else if down(key) {
                self.field_menu_choice = (self.field_menu_choice + 1) % OPTN_ENTRIES;
            } else if confirm(key) {
                self.optn_choose();
            }
            return;
        }
        if up(key) || down(key) {
            self.field_menu_choice ^= 1;
        } else if matches!(key, LEFT | RIGHT | 97 | 100) {
            self.field_menu_choice ^= 2;
        } else if confirm(key) {
            match self.field_menu_choice {
                0 => {
                    self.party_choice = self.active_index;
                    self.scene = Scene::Party;
                }
                1 => {
                    self.scene = Scene::FieldSkills;
                    self.field_caster = None;
                    self.target_choice = self.active_index;
                    self.skill_choice = 0;
                    self.in_target_menu = false;
                }
                2 => {
                    self.scene = Scene::Inventory;
                    self.item_choice = 0;
                    self.in_target_menu = false;
                }
                _ => {
                    self.field_options = true;
                    self.field_menu_choice = 0;
                }
            }
        }
    }
    /// Closes the field menu from one of OPTN's screens (`C90D` = 1).
    fn close_optn(&mut self) {
        self.optn = Optn::List;
        self.field_options = false;
        self.scene = self.return_scene;
    }
    fn optn_choose(&mut self) {
        let members = self.party.len().min(3);
        match self.field_menu_choice {
            0 => self.optn = Optn::Speed(self.message_speed()),
            1 if members > 0 => {
                self.optn = Optn::Order {
                    placed: [0; 3],
                    count: 0,
                    cursor: 0,
                }
            }
            1 => {}
            // CH PLAN starts on the first member without the field-faint
            // mark (`$CB0B` bit 7), and with none stays on the list.
            2 => {
                if let Some(member) = self.next_planner(0) {
                    self.optn = Optn::Plan {
                        member,
                        cursor: self.party[usize::from(member)].tactic.min(3),
                    };
                }
            }
            // JOURNAL: the port saves to its own file.
            _ => {
                self.battle_message = if self.try_save_game() {
                    "Your journey has been saved."
                } else {
                    "Could not save. Please try again."
                }
                .into();
                self.message_page = 0;
                self.scene = Scene::Message;
            }
        }
    }
    /// `$07:$5D6D`: left and right pick the speed; A keeps it and closes the
    /// menu (`$5D9A`), B goes back to the list.
    fn text_speed_input(&mut self, key: i32, cursor: u8) {
        if cancel(key) {
            self.optn = Optn::List;
        } else if matches!(key, LEFT | 97) {
            self.optn = Optn::Speed(cursor.saturating_sub(1));
        } else if matches!(key, RIGHT | 100) {
            self.optn = Optn::Speed((cursor + 1).min(7));
        } else if confirm(key) {
            self.set_message_speed(cursor);
            self.play_sound(0x59);
            self.close_optn();
        }
    }
    /// The members not yet placed, in party order.
    pub fn ch_order_rest(&self, placed: [u8; 3], count: u8) -> Vec<u8> {
        let placed = &placed[..usize::from(count)];
        (0..self.party.len().min(3) as u8)
            .filter(|i| !placed.contains(i))
            .collect()
    }
    /// `$07:$5EDD`: A moves the member under the cursor to the next place
    /// (`$5F6C`, sound `$59`); once all are placed A stores the order and
    /// closes the menu (`$5FC9`). B takes the last placed back (`$5F06`),
    /// or with none placed returns to the list.
    fn ch_order_input(&mut self, key: i32, mut placed: [u8; 3], count: u8, cursor: u8) {
        let rest = self.ch_order_rest(placed, count);
        let members = self.party.len().min(3);
        if cancel(key) {
            self.optn = if count == 0 {
                Optn::List
            } else {
                Optn::Order {
                    placed,
                    count: count - 1,
                    cursor,
                }
            };
            return;
        }
        if usize::from(count) == members {
            if confirm(key) {
                self.play_sound(0x59);
                let order: Vec<usize> = placed[..members].iter().map(|&i| usize::from(i)).collect();
                let moved: Vec<_> = order.iter().map(|&i| self.party[i].clone()).collect();
                self.party.splice(..members, moved);
                if let Some(at) = order.iter().position(|&i| i == self.active_index) {
                    self.active_index = at;
                }
                self.close_optn();
            }
            return;
        }
        let rows = rest.len() as u8;
        let cursor = cursor.min(rows - 1);
        if up(key) {
            self.optn = Optn::Order {
                placed,
                count,
                cursor: (cursor + rows - 1) % rows,
            };
        } else if down(key) {
            self.optn = Optn::Order {
                placed,
                count,
                cursor: (cursor + 1) % rows,
            };
        } else if confirm(key) {
            self.play_sound(0x59);
            placed[usize::from(count)] = rest[usize::from(cursor)];
            // `$5FAC`: the cursor stays on its row while one is below it.
            let left = rows - 1;
            self.optn = Optn::Order {
                placed,
                count: count + 1,
                cursor: if left > 0 && cursor >= left {
                    cursor - 1
                } else {
                    cursor
                },
            };
        }
    }
    /// The first member from `from` that can take a plan.
    fn next_planner(&self, from: u8) -> Option<u8> {
        (from..self.party.len().min(3) as u8).find(|&i| self.party[usize::from(i)].hp > 0)
    }
    /// `$07:$63C3`: A gives the member the tactic (sound `$59`) and moves to
    /// the next one, or back to the list after the last; B goes back a
    /// member, or to the list from the first.
    fn ch_plan_input(&mut self, key: i32, member: u8, cursor: u8) {
        let plan = |g: &Game, member: u8| Optn::Plan {
            member,
            cursor: g.party[usize::from(member)].tactic.min(3),
        };
        if cancel(key) {
            self.optn = (0..member)
                .rev()
                .find(|&i| self.party[usize::from(i)].hp > 0)
                .map_or(Optn::List, |m| plan(self, m));
        } else if up(key) {
            self.optn = Optn::Plan {
                member,
                cursor: (cursor + 3) % 4,
            };
        } else if down(key) {
            self.optn = Optn::Plan {
                member,
                cursor: (cursor + 1) % 4,
            };
        } else if confirm(key) {
            self.play_sound(0x59);
            self.set_tactic(usize::from(member), cursor);
            self.optn = self
                .next_planner(member + 1)
                .map_or(Optn::List, |m| plan(self, m));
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

    #[test]
    fn releasing_one_input_keeps_the_other_held_directions() {
        use InputSource::{ControllerButton, ControllerStick};
        let mut held = HeldMovement::default();
        held.press(RIGHT);
        held.press_from(ControllerButton(7), UP);
        held.press_from(ControllerStick(7), RIGHT);
        held.release(RIGHT);
        assert_eq!(held.direction(), Some((1, 0)));

        held.press_from(ControllerButton(7), RIGHT);
        held.release_from(ControllerStick(7), RIGHT);
        assert_eq!(held.direction(), Some((1, 0)));
        held.release_from(ControllerButton(7), RIGHT);
        assert_eq!(held.direction(), Some((0, -1)));

        held.press(LEFT);
        held.press_from(ControllerStick(8), DOWN);
        held.release_controller(7);
        assert_eq!(held.direction(), Some((0, 1)));
        held.release_controller(8);
        assert_eq!(held.direction(), Some((-1, 0)));
        held.release(LEFT);
        assert_eq!(held.direction(), None);
    }
}
