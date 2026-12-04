//! ROM-derived screen layouts and native exploration/encounter flow.
#![forbid(unsafe_code)]
use crate::{data::*, game::*};
impl Game {
    pub fn map_tile(&self, x: i32, y: i32) -> u8 {
        if self.scene == Scene::Dungeon {
            self.dungeon_map[y as usize][x as usize]
        } else if self.rom_room.is_some() {
            if self.rom_walkable(x, y) { b'.' } else { b'#' }
        } else {
            FARM_MAP[y as usize][x as usize]
        }
    }
    pub fn walkable(&self, x: i32, y: i32) -> bool {
        if self.scene == Scene::Farm && self.rom_room.is_some() {
            return self.rom_walkable(x, y);
        }
        let (w, h) = if self.scene == Scene::Dungeon {
            (self.dungeon_map[0].len(), self.dungeon_map.len())
        } else {
            (10, 8)
        };
        x >= 0
            && y >= 0
            && (x as usize) < w
            && (y as usize) < h
            && !matches!(self.map_tile(x, y), b'#' | b'h' | b'K')
            && !(self.scene == Scene::Dungeon && self.gate_npc_blocks(x, y))
    }
    /// `$16:$5B4E` terrain selection, `$6E14` counter seed and `$605B` floor
    /// generation, in the ROM's call order on the cartridge RNG.
    pub fn build_dungeon_floor(&mut self) {
        self.select_gate_floor();
        self.seed_encounter_counter();
        let mut rng = self.rom_rng();
        let mut npc = self.floor_npc_state();
        let size = self.gate_pool().maze_size as u8;
        self.story.set(0xc93d, size);
        let contents = self.gate_config().floor_type3;
        let progress = self.story.get(0xcab4);
        let floor = crate::gates::generate_maze_floor(&mut rng, size, contents, progress, &mut npc);
        self.set_rom_rng(rng);
        self.set_floor_npc_state(npc);
        self.store_maze_floor(&floor);
        let cells = floor.cells;
        let pattern = floor.shape == 2;
        self.rom_maze_cells = Some(cells);
        self.rom_maze_pattern = pattern;
        self.reset_walking();
        self.follower_path.clear();
        let mut map = vec![vec![b'#'; 40]; 32];
        for (cell, &screen) in cells.iter().enumerate() {
            let tiles = if pattern {
                &MAZE_COLLISION_TILES_B[screen as usize]
            } else {
                &MAZE_COLLISION_TILES[screen as usize]
            };
            for y in 0..8 {
                for x in 0..10 {
                    let tile = tiles[y * 10 + x];
                    map[(cell / 4) * 8 + y][(cell % 4) * 10 + x] = if tile < 0x30 {
                        b'#'
                    } else if tile < 0x34 {
                        b'.'
                    } else if tile < 0x38 {
                        b'T'
                    } else {
                        b'D'
                    };
                }
            }
        }
        self.dungeon_map = map;
        let (sx, sy) =
            crate::gates::MazeFloor::absolute(floor.stairs.0, floor.stairs.1, floor.stairs.2);
        (self.stairs_x, self.stairs_y) = (sx, sy);
        self.dungeon_map[sy as usize][sx as usize] = b'S';
        (self.player_x, self.player_y) =
            crate::gates::MazeFloor::absolute(floor.arrival.0, floor.arrival.1, floor.arrival.2);
        self.reset_camera();
        self.mark_screen_explored(self.player_x, self.player_y);
        self.spawn_gate_npc();
        // Sub-kind 0 is gold, $FF an empty object; other values are item IDs.
        self.floor_items = floor
            .items
            .iter()
            .filter(|r| r[1] != 0xff && usize::from(r[1]) < ITEMS.len())
            .filter(|r| r[1] != 0 || self.story.enabled)
            .map(|r| GroundItem {
                x: i32::from(r[2]),
                y: i32::from(r[3]),
                item: usize::from(r[1]),
            })
            .collect();
    }
    pub fn enter_dungeon(&mut self) {
        if !self.party.iter().any(|m| m.hp > 0) {
            self.status = "TALK TO THE KING TO REST FIRST.".into();
            return;
        }
        self.play_music(0x34);
        self.scene = Scene::Dungeon;
        self.steps_since_fight = 0;
        // The cartridge RNG's state on entry depends on every earlier call;
        // the port draws it once here, then generation follows the ROM.
        let seed = self.rng.word();
        self.set_rom_rng(crate::rng::RomRng { state: seed });
        self.build_dungeon_floor();
        self.status = "THE GATE STIRS. FIND YOUR WAY THROUGH.".into();
        self.save_game();
    }
    pub fn return_to_farm(&mut self) {
        if self.boss_encounter {
            self.dungeon_depth = 1;
        }
        self.boss_encounter = false;
        self.scene = Scene::Farm;
        self.player_x = 7;
        self.player_y = 5;
        if self.rom_room.is_some() {
            self.visit_rom_room(4, 17, 13);
        }
        self.status = "YOU RETURN TO THE MONSTER FARM.".into();
        self.save_game();
    }
    pub fn seed_encounter_counter(&mut self) {
        let mut rng = self.rom_rng();
        self.encounter_counter = crate::gates::encounter_counter(&mut rng);
        self.set_rom_rng(rng);
    }
    /// `$16:$6F8F`: a wild fight is the `$01:$683E` formation of one to
    /// three pool monsters.
    pub fn start_gate_encounter(&mut self) {
        let ids = self.draw_wild_formation();
        if ids.len() == 1 {
            self.start_battle(Some(ids[0]), false);
        } else {
            self.start_formation(&ids);
        }
        self.open_encounter(true);
    }
    pub fn start_battle(&mut self, forced: Option<usize>, boss: bool) {
        self.dismiss_guest();
        self.battle_closing = None;
        self.story.set(0xf7f0, 0);
        self.story.set(0xf7f1, 0);
        self.story.set(0xf7f2, 0);
        self.story
            .memory
            .retain(|&a, _| !(0xf700..0xf770).contains(&a));
        if self.party.get(self.active_index).is_some_and(|m| m.hp == 0)
            && let Some(i) = self.party.iter().position(|m| m.hp > 0)
        {
            self.active_index = i;
        }
        let (low, high) = match self.dungeon_depth {
            1 => (2, 10),
            2 => (11, 29),
            3 => (31, 49),
            4 => (50, 79),
            _ => (80, 120),
        };
        self.boss_encounter = boss;
        self.first_round = 2;
        self.round_acted = 0;
        self.battle_round = 0;
        self.tactic_menu = None;
        // `$50:$5DC9` (bank entry 0) clears the menu bytes `$C8DA`-`$C8E1`,
        // the text state and the battle states `$D9EC`-`$D9FB` before `$51`
        // entry 0 sets the battle up; `$51:$42AE` clears `$D9FC`-`$DA01`,
        // PLAN's cursors among them.
        for address in 0xd9fc..=0xda01 {
            self.story.set(address, 0);
        }
        // `$51:$43B3`: each slot's order and skill cursors (`C1CD`) start
        // on ATK and the first skill.
        for address in 0xc1cd..0xc1d5 {
            self.story.set(address, 0x80);
        }
        self.story.set(0xc8da, 0);
        self.planned_actions = [PlannedAction::default(); 3];
        self.hero_action = PlannedAction::default();
        self.planned_enemy_target = None;
        self.last_round_order.clear();
        self.recruitment_score = 10;
        self.enemy_id = if let Some(id) = forced {
            id
        } else {
            let candidates: Vec<_> = (low..=high)
                .filter(|&id| ENEMIES[id].stats.hp > 0 && ENEMIES[id].species_id < SPECIES.len())
                .collect();
            if candidates.is_empty() {
                2
            } else {
                candidates[self.rng.index(candidates.len())]
            }
        };
        if self.enemy_id >= ENEMIES.len() {
            self.enemy_id = 2;
            self.boss_encounter = false;
        }
        self.enemy_hp = self.enemy().stats.hp.max(1);
        self.enemy_mp = self.enemy().stats.mp;
        self.enemy_ailments = Ailments::NONE;
        self.enemy_wards = Wards::default();
        self.enemy_accuracy_marks = 0;
        self.enemy_attack_stage = 0;
        self.enemy_defense_stage = 0;
        self.enemy_agility_stage = 0;
        self.enemy_battle_defense = self.enemy().stats.defense;
        self.enemy_battle_agility = self.enemy().stats.agility;
        for m in &mut self.party {
            m.reset_battle();
        }
        self.play_music(0x27);
        self.scene = Scene::Battle;
        self.story.set(crate::story::BATTLE_SCREEN, 1);
        self.menu_choice = 0;
        self.status.clear();
    }
    pub fn adjacent(&self, x: i32, y: i32) -> bool {
        (self.player_x - x).abs() + (self.player_y - y).abs() <= 1
    }
    pub fn move_player(&mut self, dx: i32, dy: i32) {
        if self.scene == Scene::Farm && self.rom_room.is_some() {
            self.move_rom_field(dx, dy);
            return;
        }
        self.player_facing = (dx, dy);
        let (nx, ny) = (self.player_x + dx, self.player_y + dy);
        if !self.walkable(nx, ny) {
            return;
        }
        self.walk_frame = !self.walk_frame;
        self.follower_path.insert(0, (self.player_x, self.player_y));
        self.follower_path.truncate(3);
        self.player_x = nx;
        self.player_y = ny;
        if self.scene != Scene::Dungeon {
            self.status = "THE KING'S GATE IS TO THE EAST.".into();
            return;
        }
        self.mark_screen_explored(nx, ny);
        let found = self.floor_items.iter().position(|i| i.x == nx && i.y == ny);
        let bag_full = self.bag.len() >= 20;
        let empty = self.step_floor_objects(nx, ny, bag_full);
        if empty && found.is_none() {
            // $01:$5B7B field text $0217, then $06:$6AD7 fights $6B0C[CAB4].
            let tier = usize::from(self.story.get(0xcab4)).min(MIMIC_ENEMIES.len() - 1);
            self.save_game();
            // `$6AD7` clears `DA09` like a wild encounter, so `$51:$43C9`
            // leaves `DB73` = 0 and `$50:$5D29` rolls the surprise rounds.
            self.start_battle(Some(MIMIC_ENEMIES[tier]), false);
            self.open_encounter(true);
            self.battle_message =
                format!("{} {}", MIMIC_TEXT.replace('\n', " "), self.battle_message);
            return;
        }
        if let Some(slot) = found {
            if self.floor_items[slot].item == 0 {
                // $01:$5AC5 reads wRNG1 as left by the last call; it draws nothing.
                let roll = self.rom_rng().high();
                let amount = crate::gates::ground_gold(
                    self.gate_config().depth_tier,
                    self.gate_pool_index(),
                    self.dungeon_depth as usize,
                    roll,
                );
                self.floor_items.remove(slot);
                self.set_gold(self.gold().saturating_add(amount));
                self.battle_message = format!("Found {amount}G!");
                self.scene = Scene::Message;
                self.return_scene = Scene::Dungeon;
                self.save_game();
                return;
            }
            if self.bag.len() >= 20 {
                self.status = "BAG FULL. I OPENS YOUR BAG.".into();
                self.battle_message = "Your bag is full.".into();
                self.return_scene = Scene::Dungeon;
                self.scene = Scene::Message;
                self.save_game();
                return;
            } else {
                let id = self.floor_items.remove(slot).item;
                self.bag.push(id);
                self.status = format!("FOUND {}. I OPENS BAG.", String::from(ITEMS[id].name));
                self.battle_message = format!("Found {}!", ITEMS[id].name);
                self.return_scene = Scene::Dungeon;
                self.scene = Scene::Message;
                self.save_game();
                return;
            }
        }
        self.steps_since_fight += 1;
        let tile = self.map_tile(nx, ny);
        let crossing = nx / 10 != (nx - dx) / 10 || ny / 8 != (ny - dy) / 8;
        if !crossing && tile != b'S' {
            let offset = match tile {
                b'T' => 2,
                b'D' => 4,
                _ => 0,
            };
            let base = i32::from(ENCOUNTER_RATE_DATA[self.floor_terrain()][offset]);
            if self.drain_encounter_counter(base) {
                return;
            }
            self.status = "YOU HEAR MOVEMENT IN THE DARK.".into();
        }
        // `$01:$5E19` after the encounter check: class `$0E` is a 'D' cell.
        if tile == b'D' {
            self.damage_floor_step(0x0e);
        }
    }
    pub fn interact(&mut self) {
        if self.scene == Scene::Farm && self.rom_room.is_some() {
            self.interact_rom_field();
            return;
        }
        if self.scene == Scene::Farm {
            if self.adjacent(3, 2) {
                for m in &mut self.party {
                    m.hp = m.stats.hp;
                    m.mp = m.stats.mp;
                    m.ailments = Ailments::NONE;
                    m.reset_battle();
                }
                self.status = "THE KING RESTORES HP AND MP.".into();
                self.save_game();
            } else if self.adjacent(7, 6) {
                self.enter_dungeon();
            } else {
                self.open_field_menu();
            }
        } else if self.scene == Scene::Dungeon {
            if self.talk_to_gate_npc() {
                return;
            }
            if self.adjacent(self.stairs_x, self.stairs_y) {
                self.advance_gate_floor();
            } else {
                self.open_field_menu();
            }
        }
    }
}
