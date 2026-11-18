//! ROM-derived screen layouts and native exploration/encounter flow.
#![forbid(unsafe_code)]
use crate::{data::*, game::*};
use std::collections::VecDeque;
const DX: [i32; 4] = [0, 0, -1, 1];
const DY: [i32; 4] = [-1, 1, 0, 0];
const BIT: [u8; 4] = [8, 4, 2, 1];
const OPPOSITE: [u8; 4] = [4, 8, 1, 2];
fn constraints(cells: &[u8; 16], cell: usize) -> (u8, u8) {
    let (mut required, mut forbidden) = (0, 0);
    for d in 0..4 {
        let (nx, ny) = (cell as i32 % 4 + DX[d], cell as i32 / 4 + DY[d]);
        if !(0..4).contains(&nx) || !(0..4).contains(&ny) {
            forbidden |= BIT[d];
            continue;
        }
        let neighbor = cells[(ny * 4 + nx) as usize];
        if neighbor == 255 {
            continue;
        }
        if MAZE_PIECES[(neighbor >> 4) as usize].openings & OPPOSITE[d] != 0 {
            required |= BIT[d];
        } else {
            forbidden |= BIT[d];
        }
    }
    (required, forbidden)
}
impl Game {
    fn pick_piece(&mut self, required: u8, forbidden: u8) -> u8 {
        let mut counts = [0; 5];
        for p in MAZE_PIECES {
            if p.openings & required == required && p.openings & forbidden == 0 {
                counts[p.weight_class as usize] += 1;
            }
        }
        let mut weights = [0; 16];
        let mut total = 0;
        for (i, p) in MAZE_PIECES.iter().enumerate() {
            if p.openings & required != required
                || p.openings & forbidden != 0
                || p.weight_class == 0
            {
                continue;
            }
            weights[i] = 20 * i32::from(p.weight_class) / counts[p.weight_class as usize];
            total += weights[i];
        }
        if total == 0 {
            return 15;
        }
        let mut roll = self.rng.range(0, total - 1);
        for (i, w) in weights.into_iter().enumerate() {
            if w == 0 {
                continue;
            }
            if roll <= w {
                return MAZE_PIECES[i].piece;
            }
            roll -= w;
        }
        15
    }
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
    }
    pub fn build_dungeon_floor(&mut self) {
        self.select_gate_floor();
        let mut map = vec![vec![b'#'; 40]; 32];
        let mut cells = [255; 16];
        let shape = MAZE_SHAPE_MODES[self.rng.index(5)];
        if shape == 2 {
            cells = MAZE_PATTERNS[self.rng.index(MAZE_PATTERNS.len())];
        } else {
            let count = self.gate_pool().maze_size.clamp(3, 15);
            let mut first = 0;
            if count < 8 {
                let mut roll = self.rng.range(0, 255);
                loop {
                    roll += 1;
                    first = (roll & 5) as u8;
                    if first != 0 {
                        break;
                    }
                }
            }
            cells[MAZE_CELL_ORDER[0] as usize] = self.pick_piece(first, 0) << 4;
            for &cell in MAZE_CELL_ORDER.iter().take(count + 1).skip(1) {
                let cell = cell as usize;
                let (r, f) = constraints(&cells, cell);
                if r != 0 {
                    cells[cell] = self.pick_piece(r, f) << 4;
                }
            }
            for cell in MAZE_CELL_ORDER {
                let (r, _) = constraints(&cells, cell as usize);
                if let Some(p) = MAZE_PIECES.iter().find(|p| p.openings == r) {
                    cells[cell as usize] = p.piece << 4;
                }
            }
            for cell in &mut cells {
                *cell = (*cell & 0xf0)
                    | if shape == 1 {
                        12
                    } else {
                        self.rng.range(0, 11) as u8
                    };
            }
        }
        self.rom_maze_cells = Some(cells);
        self.rom_maze_pattern = shape == 2;
        self.reset_walking();
        self.follower_path.clear();
        for cell in 0..16 {
            let tiles = if shape == 2 {
                &MAZE_COLLISION_TILES_B[cells[cell] as usize]
            } else {
                &MAZE_COLLISION_TILES[cells[cell] as usize]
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
        self.player_x = 0;
        self.player_y = 0;
        'arrival: for y in 0..32 {
            for x in 0..40 {
                if self.walkable(x, y) {
                    self.player_x = x;
                    self.player_y = y;
                    break 'arrival;
                }
            }
        }
        self.reset_camera();
        let mut reached = [[false; 40]; 32];
        let mut pending = VecDeque::from([(self.player_x, self.player_y)]);
        reached[self.player_y as usize][self.player_x as usize] = true;
        self.stairs_x = self.player_x;
        self.stairs_y = self.player_y;
        while let Some((x, y)) = pending.pop_front() {
            self.stairs_x = x;
            self.stairs_y = y;
            for d in 0..4 {
                let (nx, ny) = (x + DX[d], y + DY[d]);
                if !self.walkable(nx, ny) || reached[ny as usize][nx as usize] {
                    continue;
                }
                reached[ny as usize][nx as usize] = true;
                pending.push_back((nx, ny));
            }
        }
        self.dungeon_map[self.stairs_y as usize][self.stairs_x as usize] = b'S';
        self.floor_items.clear();
        let contents = FLOOR_TYPE_SELECTION3[self.gate_config().floor_type3];
        let count = i32::from(contents[9]) + self.rng.range(0, i32::from(contents[10]));
        let mut spots = vec![];
        for y in 1..31 {
            for x in 1..39 {
                if reached[y as usize][x as usize]
                    && (x, y) != (self.stairs_x, self.stairs_y)
                    && (x, y) != (self.player_x, self.player_y)
                {
                    spots.push((x, y));
                }
            }
        }
        self.rng.shuffle(&mut spots);
        let loot = FLOOR_LAYOUT_DATA[self.gate_config().floor_type3];
        for &(x, y) in spots.iter().take(count as usize) {
            if self.story.enabled
                && crate::gates::cumulative_index(&contents[..9], self.rng.word()) == 7
            {
                self.floor_items.push(GroundItem { x, y, item: 0 });
                continue;
            }
            let roll = self.rng.range(0, 99);
            for (id, &chance) in loot.iter().enumerate().take(ITEMS.len()).skip(1) {
                if chance == 0 || (i32::from(chance) < roll && chance != 100) {
                    continue;
                }
                self.floor_items.push(GroundItem { x, y, item: id });
                break;
            }
        }
    }
    pub fn enter_dungeon(&mut self) {
        if !self.party.iter().any(|m| m.hp > 0) {
            self.status = "TALK TO THE KING TO REST FIRST.".into();
            return;
        }
        self.play_music(0x34);
        self.scene = Scene::Dungeon;
        self.steps_since_fight = 0;
        self.build_dungeon_floor();
        self.seed_encounter_counter();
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
        let roll = self.rng.range(0, 100);
        self.encounter_counter = ENCOUNTER_COUNTERS
            .iter()
            .find(|e| e.threshold == 255 || roll < e.threshold)
            .unwrap_or(ENCOUNTER_COUNTERS.last().unwrap())
            .counter;
    }
    pub fn draw_chance_code(&mut self, chances: &[u8]) -> usize {
        let roll = self.rng.range(0, 99);
        let mut cumulative = 0;
        for (i, &code) in chances.iter().enumerate() {
            if code == 0 || code as usize >= ENCOUNTER_CHANCE_PERCENT.len() {
                continue;
            }
            cumulative += ENCOUNTER_CHANCE_PERCENT[code as usize];
            if cumulative >= 100 || cumulative >= roll {
                return i;
            }
        }
        chances.iter().rposition(|&c| c != 0).unwrap_or(0)
    }
    pub fn start_gate_encounter(&mut self) {
        let slot = self.draw_chance_code(&self.gate_pool().slot_chance);
        self.start_battle(Some(self.gate_pool().enemy_ids[slot]), false);
        self.open_encounter(true);
    }
    pub fn start_battle(&mut self, forced: Option<usize>, boss: bool) {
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
        self.planned_actions = [PlannedAction::default(); 3];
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
        let found = self.floor_items.iter().position(|i| i.x == nx && i.y == ny);
        if let Some(slot) = found {
            if self.floor_items[slot].item == 0 {
                let roll = self.rng.byte();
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
                self.status = format!("FOUND {}. I OPENS BAG.", upper(ITEMS[id].name));
                self.battle_message = format!("Found {}!", ITEMS[id].name);
                self.return_scene = Scene::Dungeon;
                self.scene = Scene::Message;
                self.save_game();
                return;
            }
        }
        self.steps_since_fight += 1;
        if nx / 10 != (nx - dx) / 10 || ny / 8 != (ny - dy) / 8 || self.map_tile(nx, ny) == b'S' {
            return;
        }
        let offset = match self.map_tile(nx, ny) {
            b'T' => 2,
            b'D' => 4,
            _ => 0,
        };
        let base = i32::from(ENCOUNTER_RATE_DATA[self.floor_terrain()][offset]);
        let code = self
            .gate_pool()
            .rate_code
            .min(ENCOUNTER_RATE_MODIFIERS.len() - 1);
        let drain = base * i32::from(ENCOUNTER_RATE_MODIFIERS[code]) / 64;
        if self.encounter_counter < drain {
            self.steps_since_fight = 0;
            self.seed_encounter_counter();
            self.start_gate_encounter();
        } else {
            self.encounter_counter -= drain;
            if found.is_none() {
                self.status = "YOU HEAR MOVEMENT IN THE DARK.".into();
            }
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
            if self.adjacent(self.stairs_x, self.stairs_y) {
                self.advance_gate_floor();
            } else {
                self.open_field_menu();
            }
        }
    }
}
