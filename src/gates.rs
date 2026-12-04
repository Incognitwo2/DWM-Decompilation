//! Gate selection and depth bands from $16:$70A6 and $01:$69E1.
#![forbid(unsafe_code)]
use crate::{data::*, game::*, rng::RomRng};
pub fn cumulative_index(row: &[u8], word: u16) -> usize {
    let roll = (word % 100) as u8;
    row.iter()
        .position(|&n| n != 0 && (n == 100 || n >= roll))
        .unwrap_or(0)
}
/// Pickup amounts from $01:$5AC5; roll is the original RNG's low byte.
pub fn ground_gold(tier: usize, pool: usize, depth: usize, roll: u8) -> u32 {
    match tier {
        1 => 7 + u32::from(roll % 13),
        2 => 40 + u32::from(roll % 30),
        _ => ((pool + 10) * depth * (50 + usize::from(roll % 50)) / 100) as u32,
    }
}
impl Game {
    /// `$C899:$C89A`, shared with battles through [`Game::rng`].
    pub fn rom_rng(&self) -> RomRng {
        self.rng.rom()
    }
    pub fn set_rom_rng(&mut self, rng: RomRng) {
        self.rng.set_rom(rng);
    }
    pub fn floor_npc_state(&self) -> FloorNpcState {
        FloorNpcState {
            kind: self.story.get(0xc92b),
            sub_kind: self.story.get(0xc92c),
            performance: self.story.get(0xc92d),
            steps: self.story.get(0xc92e),
        }
    }
    pub fn set_floor_npc_state(&mut self, npc: FloorNpcState) {
        self.story.set(0xc92b, npc.kind);
        self.story.set(0xc92c, npc.sub_kind);
        self.story.set(0xc92d, npc.performance);
        self.story.set(0xc92e, npc.steps);
    }
    /// The `D793` floor-object list as `[kind, sub_kind, x, y]` records.
    pub fn floor_objects(&self) -> Vec<[u8; 4]> {
        (0..32u16)
            .map(|i| std::array::from_fn(|b| self.story.get(0xd793 + i * 4 + b as u16)))
            .take_while(|r: &[u8; 4]| r[0] != 0xff)
            .collect()
    }
    /// `$01:$53AF`'s per-tile pass on a maze floor: `$5A66` marks the `D793`
    /// object here taken (bit 7; objects with kind bits $78 also get bit 5 and
    /// sub-kind $20) unless a bag item does not fit, then `$5A29` and `$5A4D`
    /// update the performance code. Returns whether the object was empty ($FF).
    pub fn step_floor_objects(&mut self, x: i32, y: i32, bag_full: bool) -> bool {
        if self.story.get(0xc969) == 0 {
            return false;
        }
        let objects = self.floor_objects();
        let mut empty = false;
        if let Some(i) = objects
            .iter()
            .position(|r| r[0] & 0x80 == 0 && (i32::from(r[2]), i32::from(r[3])) == (x, y))
        {
            let at = 0xd793 + i as u16 * 4;
            let [kind, sub_kind, ..] = objects[i];
            self.story.set(0xc92e, 0);
            empty = sub_kind == 0xff;
            let item = sub_kind != 0 && !empty;
            if !(item && bag_full) {
                self.story.set(at, kind | 0x80);
                if kind & 0x78 != 0 {
                    self.story.set(at, kind | 0xa0);
                    self.story.set(at + 1, 0x20);
                }
            } else if kind & 0x78 != 0 {
                self.story.set(at, kind | 0x20);
            }
        }
        let objects = self.floor_objects();
        if !objects.is_empty() && objects.iter().all(|r| r[0] & 0x80 != 0) {
            self.story.set(0xc92d, 4);
        }
        let steps = self.story.get(0xc92e).wrapping_add(1);
        if steps >= 200 {
            self.story.set(0xc92e, 0);
            self.story.set(0xc92d, 7);
        } else {
            self.story.set(0xc92e, steps);
        }
        empty
    }
    /// `$01:$5FC5`–`$5FDC`: a taken chest (bit 7 with kind bits `$78`) counts
    /// its sub-kind down from `$20` each frame, unless `C8EB` bit 0 or 6
    /// pauses it; the renderer shows it while the count is odd.
    pub fn tick_floor_objects(&mut self) {
        if self.story.get(0xc969) == 0 || self.story.get(0xc8eb) & 0x41 != 0 {
            return;
        }
        for (i, [kind, sub_kind, ..]) in self.floor_objects().into_iter().enumerate() {
            if kind & 0x80 != 0 && kind & 0x78 != 0 && sub_kind != 0 {
                self.story.set(0xd794 + i as u16 * 4, sub_kind - 1);
            }
        }
    }
    /// Records a maze floor in the ROM's WRAM layout.
    pub fn store_maze_floor(&mut self, floor: &MazeFloor) {
        self.story.set(0xc93f, floor.shape);
        for (i, &cell) in floor.cells.iter().enumerate() {
            self.story.set(0xc940 + i as u16, cell);
            self.story.set(0xc950 + i as u16, 0);
        }
        let origin = |screen: u8| (u16::from(screen % 4) * 160, u16::from(screen / 4) * 128);
        let pixel = |screen: u8, x: u8, y: u8| {
            let (ox, oy) = origin(screen);
            (ox + u16::from(x) * 16 + 8, oy + u16::from(y) * 16 + 8)
        };
        let (screen, x, y) = floor.stairs;
        self.story.set(0xc960, screen);
        let offset = (u16::from(y) * 2) * 32 + u16::from(x) * 2;
        let (px, py) = pixel(screen, x, y);
        for (at, word) in [(0xc962, offset), (0xc964, px), (0xc966, py)] {
            self.story.set(at, word as u8);
            self.story.set(at + 1, (word >> 8) as u8);
        }
        self.story.set(0xc926, floor.npc_screen);
        let (px, py) = pixel(floor.npc.0, floor.npc.1, floor.npc.2);
        let (screen, x, y) = floor.arrival;
        let (ax, ay) = pixel(screen, x, y);
        for (at, word) in [(0xc927, px), (0xc929, py), (0xc96f, ax), (0xc971, ay)] {
            self.story.set(at, word as u8);
            self.story.set(at + 1, (word >> 8) as u8);
        }
        for (i, record) in floor.items.iter().enumerate() {
            for (b, &v) in record.iter().enumerate() {
                self.story.set(0xd793 + (i * 4 + b) as u16, v);
            }
        }
        self.story.set(0xd793 + floor.items.len() as u16 * 4, 0xff);
    }
    pub fn active_gate(&self) -> usize {
        usize::from(self.story.get(0xc935)).min(GATE_FLOOR_CONFIGS.len() - 1)
    }
    pub fn gate_config(&self) -> &'static GateFloorConfig {
        &GATE_FLOOR_CONFIGS[self.active_gate()]
    }
    pub fn gate_boss(&self) -> &'static GateBossEncounter {
        &GATE_BOSS_ENCOUNTERS[self.active_gate()]
    }
    pub fn gate_pool_index(&self) -> usize {
        let gate = self.active_gate();
        let depth = self.dungeon_depth.clamp(1, 99) as u8;
        let band = ROM_GATE_ENCOUNTER_DEPTHS[gate]
            .iter()
            .take_while(|&&n| depth >= n)
            .count();
        (usize::from(ROM_GATE_ENCOUNTER_BASES[gate]) + band).min(ENCOUNTER_POOLS.len() - 1)
    }
    pub fn gate_pool(&self) -> &'static EncounterPool {
        &ENCOUNTER_POOLS[self.gate_pool_index()]
    }
    pub fn floor_terrain(&self) -> usize {
        self.story
            .memory
            .get(&0xc936)
            .copied()
            .map(usize::from)
            .unwrap_or(13)
            .min(15)
    }
    pub fn select_gate_floor(&mut self) {
        let config = *self.gate_config();
        // `$16:$5B5E`: a new floor clears StepGuard and Repellent.
        self.story.set(0xc93e, 0);
        self.story
            .set(0xc939, (self.dungeon_depth - 1).clamp(0, 98) as u8);
        self.story.set(0xc937, config.floor_type2 as u8);
        self.story.set(0xc938, config.floor_type3 as u8);
        self.story.set(0xc93a, config.last_floor as u8);
        self.story.set(0xc93b, config.boss_map_type as u8);
        self.story.set(0xc93c, config.depth_tier as u8);
        let row = FLOOR_TYPE_SELECTION1[config.floor_type1];
        let mut rng = self.rom_rng();
        let terrain = cumulative_index(&row, rng.next_swapped());
        self.set_rom_rng(rng);
        self.story.set(0xc936, terrain as u8);
        self.story.set(0xc968, terrain as u8);
        self.story.set(0xc969, 1);
        self.story.set(0xca38, self.gate_pool_index() as u8);
        self.play_music(self.rom_map_music(true, 0));
    }
    /// `$01:$432D`, run by every map load (`$42FE`). Authored rooms below
    /// `$50`, the coliseum `$52` and `$5D`-`$60` play their `$4373` entry.
    /// Maze floors and the other gate rooms play `$34`, except on the floor
    /// before the boss (`C939 = C93A - 2`), which plays the boss map's entry.
    pub fn rom_map_music(&self, maze: bool, room: usize) -> u8 {
        if !maze && (room < 0x50 || room == 0x52 || (0x5d..0x61).contains(&room)) {
            return ROM_ROOM_MUSIC.get(room).copied().unwrap_or(9);
        }
        if self.story.get(0xc939) != self.story.get(0xc93a).wrapping_sub(2) {
            return 0x34;
        }
        ROM_ROOM_MUSIC
            .get(usize::from(self.story.get(0xc93b)))
            .copied()
            .unwrap_or(0x34)
    }
    pub fn enter_gate(&mut self, gate: usize) {
        if gate >= GATE_FLOOR_CONFIGS.len() || !self.party.iter().any(|m| m.hp > 0) {
            self.status = "YOUR PARTY NEEDS REST FIRST.".into();
            return;
        }
        self.story.set(0xc935, gate as u8);
        self.dungeon_depth = 1;
        self.boss_encounter = false;
        self.enter_dungeon();
    }
    pub fn advance_gate_floor(&mut self) {
        self.note_floor_exploration();
        self.dungeon_depth += 1;
        self.steps_since_fight = 0;
        let config = *self.gate_config();
        if self.dungeon_depth >= config.last_floor as i32 {
            self.status = "THE GATE BOSS IS HERE.".into();
            self.story.set(0xc969, 0);
            if self.rom_room.is_some() {
                self.visit_rom_room(
                    config.boss_map_type,
                    config.boss_x as i32,
                    config.boss_y as i32,
                );
            } else {
                self.start_battle(Some(self.gate_boss().fight_eid), true);
                self.open_encounter(false);
            }
            self.seed_encounter_counter();
            self.clear_gate_npc();
        } else if !self.enter_special_room() {
            self.build_dungeon_floor();
        }
        self.save_game();
    }
    /// `$0B:$4207`/`$422D`: loading a maze screen marks it explored in `C950`.
    pub fn mark_screen_explored(&mut self, x: i32, y: i32) {
        if self.story.get(0xc969) != 0 && (0..40).contains(&x) && (0..32).contains(&y) {
            self.story.set(0xc950 + (y / 8 * 4 + x / 10) as u16, 1);
        }
    }
    /// `$0B:$46DA` on the stairs: with every used screen explored, `C92D` becomes
    /// 5 for a 16-screen floor or 6 for a 2-screen floor.
    pub fn note_floor_exploration(&mut self) {
        if self.story.get(0xc969) == 0 {
            return;
        }
        let mut used = 0;
        for i in 0..16 {
            if self.story.get(0xc940 + i) & 0xf0 != 0xf0 {
                if self.story.get(0xc950 + i) == 0 {
                    return;
                }
                used += 1;
            }
        }
        match used {
            16 => self.story.set(0xc92d, 5),
            2 => self.story.set(0xc92d, 6),
            _ => {}
        }
    }
    /// `$16:$5FE4` with `C969 = 0`: no wandering NPC in authored rooms.
    pub fn clear_gate_npc(&mut self) {
        self.story.set(0xc926, 0xff);
        self.set_floor_npc_state(FloorNpcState::default());
    }
    /// `$16:$5BA9`: on floors 3, 6, 9... of gates other than 0, a set bit 4 in
    /// the stale `C899` sends the dive to a `$5C1C` special room instead of a maze.
    /// Returns false (after the ROM's rolls) when the room is not yet supported.
    pub fn enter_special_room(&mut self) -> bool {
        let floor = (self.dungeon_depth - 1).clamp(0, 98) as u8;
        let mut rng = self.rom_rng();
        if self.active_gate() == 0 || rng.high() & 0x10 == 0 || floor % 3 != 2 {
            return false;
        }
        let config = *self.gate_config();
        let room = special_room(&mut rng, config.floor_type2, config.floor_type3);
        self.set_rom_rng(rng);
        self.story.set(0xc939, floor);
        self.story.set(0xc937, room.kind);
        if !room.supported() || self.rom_room.is_none() {
            return false;
        }
        self.story.set(0xc938, config.floor_type3 as u8);
        self.story.set(0xca38, self.gate_pool_index() as u8);
        self.story.set(0xc968, room.map as u8);
        self.story.set(0xc969, 0);
        if let Some(chests) = room.chests {
            for (i, item) in chests.into_iter().enumerate() {
                self.story.set(0xd9cf + i as u16, item);
            }
        }
        if room.kind == 5 {
            self.open_coliseum();
        }
        self.visit_rom_room(room.map, room.x, room.y);
        self.seed_encounter_counter();
        self.clear_gate_npc();
        true
    }
    /// An authored-room `$80` exit (stairs down) continues the dive.
    pub fn resume_gate_dive(&mut self) {
        self.scene = Scene::Dungeon;
        self.play_music(0x34);
        self.advance_gate_floor();
    }
}
impl Game {
    /// `$01:$54EB`: the authored rooms where the gate step passes run (the
    /// forest entrance `$53`, conveyor rooms `$54`-`$56`, maze rooms
    /// `$57`-`$59` and the forest `$61`-`$64`); `C969` = 0 marks authored.
    pub fn authored_gate_room(&self) -> bool {
        self.story.get(0xc969) == 0 && matches!(self.rom_room, Some(0x53..=0x59 | 0x61..=0x64))
    }
    /// Where a battle started on this field returns.
    pub fn gate_field_scene(&self) -> Scene {
        if self.authored_gate_room() {
            Scene::Farm
        } else {
            Scene::Dungeon
        }
    }
    /// `$16:$6F05`: Repellent (`C93E` bit 1) stops the check; otherwise the
    /// base rate times the pool's `$702B` modifier / 64 drains `CA39`, and a
    /// drain larger than the counter starts an encounter (`$01:$0B`).
    pub fn drain_encounter_counter(&mut self, base: i32) -> bool {
        if self.story.get(0xc93e) & 2 != 0 {
            return false;
        }
        let code = self
            .gate_pool()
            .rate_code
            .min(ENCOUNTER_RATE_MODIFIERS.len() - 1);
        let drain = base * i32::from(ENCOUNTER_RATE_MODIFIERS[code]) / 64;
        if self.encounter_counter < drain {
            self.steps_since_fight = 0;
            self.seed_encounter_counter();
            let field = self.scene;
            self.start_gate_encounter();
            // `$16:$6F93` sets `C8EB` bit 6: the battle starts behind the wipe.
            if matches!(field, Scene::Farm | Scene::Dungeon) {
                self.begin_encounter_wipe(field);
            }
            true
        } else {
            self.encounter_counter -= drain;
            false
        }
    }
    /// `$0B:$4674` on an authored gate-room step: `$50` for the conveyor
    /// rooms `$54`-`$56`, `$64` elsewhere, then the damage-floor pass.
    pub fn authored_gate_step(&mut self, x: i32, y: i32) {
        if !self.authored_gate_room() {
            return;
        }
        let base = if matches!(self.rom_room, Some(0x54..=0x56)) {
            0x50
        } else {
            0x64
        };
        if !self.drain_encounter_counter(base) {
            let class = self.rom_cell_tile(x, y).map_or(0, |t| t >> 2);
            self.damage_floor_step(class);
        }
    }
    /// `$01:$5D9C`: in an authored gate room, tile classes `$0F`-`$12` set
    /// a 1-pixel-per-frame velocity (`$A1`/`$A3` = ±`$0100`) right, left,
    /// down or up; `$5D6D` re-tests it at every new cell.
    pub fn conveyor_at(&self, x: i32, y: i32) -> Option<(i32, i32)> {
        if !self.authored_gate_room() || self.story.get(0xc850) != 0 {
            return None;
        }
        match self.rom_cell_tile(x, y)? >> 2 {
            0x0f => Some((1, 0)),
            0x10 => Some((-1, 0)),
            0x11 => Some((0, 1)),
            0x12 => Some((0, -1)),
            _ => None,
        }
    }
    /// The tile `$AA` the step passes test: the bottom-right 8x8 tile of the
    /// cell, as the maze collision tables sample it.
    pub fn rom_cell_tile(&self, x: i32, y: i32) -> Option<u8> {
        let screen = self.rom_screen(x, y)?;
        let index = ((y % 8 * 2 + 1) * 32 + x % 10 * 2 + 1) as usize;
        let live = self.story.enabled && screen.index == self.story.screen;
        let tile = live.then(|| self.story.memory.get(&(0xe000 + index as u16)).copied());
        tile.flatten().or_else(|| screen.layout.get(index).copied())
    }
    /// `$01:$5E19` and `$5EA9`: a class-`$0E` tile takes `$5E7D[C968]` HP
    /// from each living member unless StepGuard set `C93E` bit 0 (sound
    /// `$6C`). Members it fells are named (`$0218`/`$0219`); with none left
    /// `$021A` and music `$4F` end the dive. Returns whether a message opened.
    pub fn damage_floor_step(&mut self, class: u8) -> bool {
        if class != 0x0e || self.story.get(0xc93e) & 1 != 0 {
            return false;
        }
        let room = usize::from(self.story.get(0xc968));
        let damage = FLOOR_DAMAGE.get(room).copied().unwrap_or(0);
        if damage == 0 {
            return false;
        }
        let mut fainted = vec![];
        for m in &mut self.party {
            if m.hp > 0 {
                m.hp = (m.hp - i32::from(damage)).max(0);
                if m.hp == 0 {
                    fainted.push(String::from(m.display_name()));
                }
            }
        }
        self.play_sound(0x6c);
        if fainted.is_empty() {
            return false;
        }
        let back = self.gate_field_scene();
        if self.party.iter().all(|m| m.hp == 0) {
            self.play_music(0x4f);
            let mut result = String::new();
            self.wipe_out(&mut result);
            self.battle_message = result.trim().to_string();
            self.return_scene = Scene::Farm;
        } else {
            let text = FLOOR_FAINT_TEXT[fainted.len().min(2) - 1];
            let second = fainted.get(1).cloned().unwrap_or_default();
            self.battle_message = text.replace("{0}", &fainted[0]).replace("{1}", &second);
            self.return_scene = back;
        }
        self.scene = Scene::Message;
        self.message_page = 0;
        self.save_game();
        true
    }
}
/// `$01:$69AD`: running totals of chance codes through `$69C0`.
fn chance_totals(codes: &[u8]) -> Vec<u8> {
    let mut total = 0u8;
    codes
        .iter()
        .map(|&c| {
            total = total.wrapping_add(ENCOUNTER_CHANCE_PERCENT[usize::from(c & 7)] as u8);
            total
        })
        .collect()
}
/// `$01:$6989`: `C899:C89A` (swapped) % 100 picks the first total at or
/// above the roll, skipping zero totals; a total of 100 always ends the walk.
fn pick_total(rng: &mut RomRng, totals: &[u8]) -> usize {
    let roll = (rng.next_swapped() % 100) as u8;
    totals
        .iter()
        .position(|&t| t != 0 && (t == 100 || t >= roll))
        .unwrap_or(totals.len() - 1)
}
/// `$01:$683E`: a wild formation's pool slots. The first slot's
/// `max_count` of 1 forces a lone monster; later slots are drawn again
/// while their slot occurs more often than its `max_count` (`$6941`) or
/// that count is 1.
pub fn wild_formation(rng: &mut RomRng, pool: &EncounterPool) -> Vec<usize> {
    let group = pick_total(rng, &chance_totals(&pool.group_chance));
    let totals = chance_totals(&pool.slot_chance);
    let mut slots = vec![pick_total(rng, &totals)];
    if pool.max_counts[slots[0]] == 1 || group == 0 {
        return slots;
    }
    for _ in 0..group.min(2) {
        loop {
            let slot = pick_total(rng, &totals);
            let max = pool.max_counts[slot];
            let seen = slots.iter().filter(|&&s| s == slot).count() as u8 + 1;
            if max >= seen && max != 1 {
                slots.push(slot);
                break;
            }
        }
    }
    slots
}
impl Game {
    /// `$16:$6F8F` → `$01:$683E`: draws the gate pool's formation from the
    /// cartridge generator and stores it in `DA02`-`DA08` as the ROM does.
    pub fn draw_wild_formation(&mut self) -> Vec<usize> {
        let pool = self.gate_pool();
        let mut rng = self.rom_rng();
        let slots = wild_formation(&mut rng, pool);
        self.set_rom_rng(rng);
        // `$688C` marks all three slots empty with a low byte of `$FF`; only
        // the drawn slots get both id bytes (`$68E9`-`$693F`).
        for k in 0..3u16 {
            self.story.set(0xda03 + 2 * k, 0xff);
            if let Some(&slot) = slots.get(usize::from(k)) {
                let [lo, hi] = (pool.enemy_ids[slot] as u16).to_le_bytes();
                self.story.set(0xda03 + 2 * k, lo);
                self.story.set(0xda04 + 2 * k, hi);
            }
        }
        self.story.set(0xda02, slots.len() as u8 - 1);
        slots.iter().map(|&s| pool.enemy_ids[s]).collect()
    }
}
/// `$14:$4869`: a joining monster's id passes through the `$4893` pairs,
/// so a defeated boss joins as its own record (`$0B` → `$0C`, ...).
pub fn join_swap(eid: usize) -> usize {
    JOIN_SWAPS
        .iter()
        .find(|p| p[0] == eid)
        .map_or(eid, |p| p[1])
}
impl Game {
    /// The joining record for a boss fight: the first opponent the swap
    /// table lists (a `$5B` formation's leader), else the gate's boss row.
    pub fn boss_join_eid(&self) -> usize {
        (0..self.opponent_count())
            .map(|i| self.opponent(i).id)
            .find(|&id| JOIN_SWAPS.iter().any(|p| p[0] == id))
            .map_or(self.gate_boss().join_eid, join_swap)
    }
}
/// `$16:$5E38`/`$04:$6EB3`: the coliseum team for a party level. The
/// thresholds 4, 10, 16 ... 46 pick a base and range; each of the three ids is
/// `base + C899 % range` after a `$12D0` step (`$5EC9`, `$1DFB`).
pub fn coliseum_team(rng: &mut RomRng, level: u8) -> [usize; 3] {
    const BANDS: [(u8, u8, u8); 8] = [
        (4, 0x02, 9),
        (10, 0x0d, 0x12),
        (16, 0x21, 0x12),
        (22, 0x39, 0x12),
        (28, 0x51, 0x12),
        (34, 0x69, 0x12),
        (40, 0x81, 0x12),
        (46, 0x9d, 0x12),
    ];
    let (base, range) = BANDS
        .iter()
        .find(|b| level < b.0)
        .map_or((0xb5, 0x12), |b| (b.1, b.2));
    std::array::from_fn(|_| usize::from(base + rng.next_high() % range))
}
impl Game {
    /// `$16:$5D2E`: no wins or reward yet, three teams for the party's
    /// average level, and the first match next (`D9CD` = 0).
    pub fn open_coliseum(&mut self) {
        self.story.set(0xd9cf, 0);
        self.story.set(0xd9d0, 0);
        self.store_coliseum_teams(self.coliseum_average_level());
        self.story.set(0xd9cd, 0);
    }
    /// `$16:$5E91`: the party's summed levels over its size (`$1E0D`).
    pub fn coliseum_average_level(&self) -> u8 {
        let n = self.party.len().max(1) as i32;
        let sum: i32 = self.party.iter().map(|m| m.level.clamp(0, 255)).sum();
        (sum / n) as u8
    }
    /// The three `coliseum_team` calls in ROM order: the second match's team
    /// to `D9D1`, the third's to `D9D9`, the first's to `DA02`-`DA08` with its
    /// room sprites. Also used by event `$5C` with the highest level.
    pub fn store_coliseum_teams(&mut self, level: u8) {
        let mut rng = self.rom_rng();
        let second = coliseum_team(&mut rng, level);
        let third = coliseum_team(&mut rng, level);
        let first = coliseum_team(&mut rng, level);
        self.set_rom_rng(rng);
        for (at, team) in [(0xd9d1, second), (0xd9d9, third)] {
            for (i, &id) in team.iter().enumerate() {
                let [low, high] = (id as u16).to_le_bytes();
                self.story.set(at + 2 * i as u16, low);
                self.story.set(at + 1 + 2 * i as u16, high);
            }
        }
        self.load_coliseum_match(first);
    }
    /// `DA02` = 2 and `DA03`-`DA08` for the fight, and `$5DC6`'s `D7CA`
    /// records: species + `$10` (`$14:$01` → `DA18`) and flag 1 for each.
    fn load_coliseum_match(&mut self, team: [usize; 3]) {
        self.story.set(0xda02, 2);
        for (i, &id) in team.iter().enumerate() {
            let [low, high] = (id as u16).to_le_bytes();
            self.story.set(0xda03 + 2 * i as u16, low);
            self.story.set(0xda04 + 2 * i as u16, high);
            let species = ENEMIES.get(id).map_or(0, |e| e.species_id);
            self.story
                .set(0xd7ca + 2 * i as u16, (species + 0x10) as u8);
            self.story.set(0xd7cb + 2 * i as u16, 1);
        }
    }
    /// `$50:$64E7` → `$67AE` after any battle in room `$52`: `D9CD` moves to
    /// the next match and its team (`D9D1`, then `D9D9`) is loaded, or to 3
    /// after the third. A win reloads the room so its script 0 reruns.
    pub fn coliseum_battle_end(&mut self, won: bool) {
        if self.rom_room != Some(0x52) || self.story.get(0xc969) != 0 {
            return;
        }
        let word = |g: &Game, at: u16| {
            usize::from(u16::from_le_bytes([g.story.get(at), g.story.get(at + 1)]))
        };
        let next = |g: &Game, at: u16| std::array::from_fn(|i| word(g, at + 2 * i as u16));
        match self.story.get(0xd9cd) {
            0 => {
                self.story.set(0xd9cd, 1);
                self.load_coliseum_match(next(self, 0xd9d1));
            }
            1 => {
                self.story.set(0xd9cd, 2);
                self.load_coliseum_match(next(self, 0xd9d9));
            }
            _ => {
                self.story.set(0xd9cd, 3);
                for i in 0..3 {
                    self.story.set(0xd7ca + 2 * i, 0xff);
                    self.story.set(0xd7cb + 2 * i, 0);
                }
            }
        }
        if won && self.story.enabled {
            self.visit_rom_room(0x52, self.player_x, self.player_y);
        }
    }
}
/// A `$16:$5C32` special room: map, spawn metatile and `D9CF` chest contents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpecialRoom {
    pub kind: u8,
    pub map: usize,
    pub x: i32,
    pub y: i32,
    pub chests: Option<[u8; 8]>,
}
impl SpecialRoom {
    /// Every kind opens its authored room; the forest (kind 2) is room `$53`
    /// and its static rooms `$61`-`$64`.
    pub fn supported(&self) -> bool {
        true
    }
}
/// `$5C1C` and handlers `$5C42`-`$5F4C`. Rooms with three layouts choose by
/// the stale `C899 % 3`, after any chest rolls.
pub fn special_room(rng: &mut RomRng, row: usize, contents: usize) -> SpecialRoom {
    let kind = select_index(rng, &FLOOR_TYPE_SELECTION2[row]);
    let mut chests = None;
    let three = |rng: &RomRng, rooms: [(usize, i32, i32); 3]| rooms[usize::from(rng.high() % 3)];
    let (map, x, y) = match kind {
        0 | 1 => {
            let mut c = [0xff; 8];
            if kind == 0 {
                for chest in &mut c {
                    *chest = select_index(rng, &FLOOR_LAYOUT_DATA[contents]);
                }
            } else {
                let slot = usize::from(rng.next_high() & 3);
                c[slot] = RARE_CHEST_ITEMS[usize::from(rng.next_high() & 15)];
            }
            chests = Some(c);
            three(rng, [(0x5a, 4, 4), (0x5b, 4, 4), (0x5c, 6, 4)])
        }
        2 => (0x53, 4, 6),
        3 => (0x51, 4, 6),
        4 => (0x50, 4, 6),
        5 => (0x52, 6, 6),
        6 => three(rng, [(0x57, 15, 11), (0x58, 1, 2), (0x59, 1, 2)]),
        _ => three(rng, [(0x54, 13, 13), (0x55, 4, 22), (0x56, 14, 11)]),
    };
    SpecialRoom {
        kind,
        map,
        x,
        y,
        chests,
    }
}
/// Wandering-NPC bytes `C92B`-`C92E`: kind, sub-kind, the floor-performance
/// code read by the next floor (4 all objects taken, 5/6 exploration, 7 200
/// steps without a pickup) and the step counter behind code 7.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FloorNpcState {
    pub kind: u8,
    pub sub_kind: u8,
    pub performance: u8,
    pub steps: u8,
}
/// One `$16:$605B` floor: grid `C940`, placements, and the `D793` object list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MazeFloor {
    pub shape: u8,
    pub cells: [u8; 16],
    /// (screen, metatile x, metatile y) within the screen.
    pub stairs: (u8, u8, u8),
    /// `C926`; $FF when no NPC is kept.
    pub npc_screen: u8,
    /// The picked NPC spot; `C927`-`C92A` keep it even when the NPC is dropped.
    pub npc: (u8, u8, u8),
    pub arrival: (u8, u8, u8),
    /// `[kind, sub_kind, absolute x, absolute y]` records.
    pub items: Vec<[u8; 4]>,
}
impl MazeFloor {
    pub fn absolute(screen: u8, x: u8, y: u8) -> (i32, i32) {
        (
            i32::from(screen % 4) * 10 + i32::from(x),
            i32::from(screen / 4) * 8 + i32::from(y),
        )
    }
}
/// `$16:$5FC0`: the first index whose cumulative entry is 100 or reaches the roll.
fn select_index(rng: &mut RomRng, row: &[u8]) -> u8 {
    cumulative_index(row, rng.next_swapped()) as u8
}
/// `$16:$6744`: required (B) and forbidden (C) openings from placed neighbours.
fn cell_constraints(cells: &[u8; 16], cell: u8) -> (u8, u8) {
    let (mut required, mut forbidden) = (0, 0);
    let opens = |v: u8, bit: u8| MAZE_PIECES[usize::from(v & 15)].openings & bit != 0;
    let mut side = |neighbor: Option<u8>, own: u8, theirs: u8| match neighbor {
        Some(n) if cells[usize::from(n)] == 0xff => {}
        Some(n) if opens(cells[usize::from(n)], theirs) => required |= own,
        _ => forbidden |= own,
    };
    side(cell.checked_sub(4), 8, 4);
    side(Some(cell + 4).filter(|&n| n < 16), 4, 8);
    side((cell & 3 != 0).then(|| cell - 1), 2, 1);
    side((cell & 3 != 3).then_some(cell + 1), 1, 2);
    (required, forbidden)
}
/// `$16:$6800`: weighted piece choice; always draws one RNG value.
fn pick_piece(rng: &mut RomRng, required: u8, forbidden: u8) -> u8 {
    let rows: Vec<_> = MAZE_PIECES
        .iter()
        .filter(|p| p.openings & forbidden == 0 && p.openings & required == required)
        .collect();
    let mut counts = [0u8; 5];
    for p in &rows {
        counts[usize::from(p.weight_class)] += 1;
    }
    let mut shares = [0u8; 5];
    for class in 1..5 {
        shares[class] = crate::rng::div8(20 * class as u8, counts[class]).0;
    }
    let mut sum = 0u8;
    let running: Vec<_> = rows
        .iter()
        .map(|p| {
            sum = sum.wrapping_add(shares[usize::from(p.weight_class)]);
            (p.piece, sum)
        })
        .collect();
    let word = rng.next_swapped();
    let roll = if sum == 0 {
        0
    } else {
        (word % u16::from(sum)) as u8
    };
    for (piece, total) in running {
        if total == 0xff {
            break;
        }
        if total >= roll {
            return piece;
        }
    }
    15
}
fn tile_class(floor: &MazeFloor, screen: u8, x: u8, y: u8) -> u8 {
    let tiles = if floor.shape == 2 {
        &MAZE_COLLISION_TILES_B
    } else {
        &MAZE_COLLISION_TILES
    };
    tiles[usize::from(floor.cells[usize::from(screen)])][usize::from(y) * 10 + usize::from(x)] >> 2
}
fn screen_used(floor: &MazeFloor, screen: u8) -> bool {
    floor.cells[usize::from(screen)] & 0xf0 != 0xf0
}
/// The spot pickers `$66AE` (stairs), `$6585` (NPC), `$661B` (arrival) and `$63AF` (items).
/// `limited` pickers move to the next used screen after 64 rejected positions.
fn pick_spot(
    rng: &mut RomRng,
    floor: &MazeFloor,
    span: (u8, u8, u8),
    top_class: u8,
    limited: bool,
) -> Option<(u8, u8, u8)> {
    let (x_span, y_span, base) = span;
    let mut b = rng.next_high();
    for _ in 0..64 {
        let screen = loop {
            b = b.wrapping_add(1);
            if screen_used(floor, b & 15) {
                break b & 15;
            }
        };
        // The item picker has no limit; the cap only stops a native hang.
        for _ in 0..if limited { 64 } else { 1 << 16 } {
            let x = crate::rng::div8(rng.next_high(), x_span).1 + base;
            let y = crate::rng::div8(rng.next_high(), y_span).1 + base;
            if (0x0c..=top_class).contains(&tile_class(floor, screen, x, y)) {
                return Some((screen, x, y));
            }
        }
        if !limited {
            return None;
        }
        b = screen;
    }
    None
}
/// `$16:$6C96`: the 3x3 around a blocking spot must stay passable.
fn passable(floor: &MazeFloor, screen: u8, x: u8, y: u8) -> bool {
    let b = |dx: i8, dy: i8| {
        let class = tile_class(
            floor,
            screen,
            x.wrapping_add_signed(dx),
            y.wrapping_add_signed(dy),
        );
        !(0x0c..=0x0e).contains(&class)
    };
    let n = [
        b(-1, -1),
        b(0, -1),
        b(1, -1),
        b(-1, 0),
        b(0, 0),
        b(1, 0),
        b(-1, 1),
        b(0, 1),
        b(1, 1),
    ];
    !(n[3] && (n[2] || n[5] || n[8])
        || n[7] && (n[0] || n[1] || n[2])
        || n[1] && (n[6] || n[7] || n[8])
        || n[5] && (n[0] || n[3] || n[6])
        || n[0] && (!n[1] && n[2] || !n[3] && n[6] || n[8])
        || n[2] && (!n[1] && n[0] || !n[5] && n[8] || n[6])
        || n[6] && (!n[3] && n[0] || !n[7] && n[8] || n[2])
        || n[8] && (!n[5] && n[2] || !n[7] && n[6] || n[0]))
}
fn carve(rng: &mut RomRng, size: u8) -> MazeFloor {
    let mut floor = MazeFloor {
        shape: MAZE_SHAPE_MODES[usize::from(rng.next_high() % 5)],
        cells: [0xff; 16],
        ..MazeFloor::default()
    };
    if floor.shape == 2 {
        floor.cells = MAZE_PATTERNS[usize::from(rng.next_high() % 21)];
        return floor;
    }
    let count = size.wrapping_add(1);
    let mut first = 0;
    if count < 9 {
        first = rng.high();
        loop {
            first = first.wrapping_add(1);
            if first & 5 != 0 {
                break;
            }
        }
        first &= 5;
    }
    let piece = loop {
        let p = pick_piece(rng, first, 0);
        if p != 15 {
            break p;
        }
    };
    floor.cells[usize::from(MAZE_CELL_ORDER[0])] = piece;
    for &cell in &MAZE_CELL_ORDER[1..=usize::from(size).min(15)] {
        let (r, f) = cell_constraints(&floor.cells, cell);
        floor.cells[usize::from(cell)] = if r == 0 { 0xff } else { pick_piece(rng, r, f) };
    }
    for &cell in &MAZE_CELL_ORDER {
        let (r, _) = cell_constraints(&floor.cells, cell);
        floor.cells[usize::from(cell)] = if r == 0 {
            15
        } else {
            pick_piece(rng, r, r ^ 15)
        };
    }
    for cell in &mut floor.cells {
        let variant = if floor.shape == 1 {
            12
        } else {
            rng.next_high() % 12
        };
        *cell = cell.rotate_left(4).wrapping_add(variant);
    }
    floor
}
/// `$16:$605B`-`$63AE`. `size` is the pool's maze size (`C93D`), `contents`
/// the floor_type_3 row (`C938`), `progress` the arena tier `CAB4`.
pub fn generate_maze_floor(
    rng: &mut RomRng,
    size: u8,
    contents: usize,
    progress: u8,
    npc: &mut FloorNpcState,
) -> MazeFloor {
    let size = size.clamp(3, 15);
    'build: loop {
        let mut floor = carve(rng, size);
        let mut tries = 64u8;
        floor.stairs = loop {
            tries -= 1;
            if tries == 0 {
                continue 'build;
            }
            let Some(s) = pick_spot(rng, &floor, (6, 4, 2), 0x0e, true) else {
                continue 'build;
            };
            if passable(&floor, s.0, s.1, s.2) {
                break s;
            }
        };
        tries = 64;
        let spot = loop {
            tries -= 1;
            if tries == 0 {
                continue 'build;
            }
            let Some(s) = pick_spot(rng, &floor, (8, 6, 1), 0x0e, true) else {
                continue 'build;
            };
            if s.0 != floor.stairs.0 {
                break s;
            }
        };
        floor.npc_screen = spot.0;
        floor.npc = spot;
        if progress <= 1 {
            npc.performance = 0;
        }
        npc.kind = npc.performance;
        let keep = if (4..=7).contains(&npc.performance) {
            rng.next_high() & 1 == 0
        } else if rng.next_high() < MAZE_NPC_CHANCE[contents] {
            npc.sub_kind = rng.next_high() % 5;
            npc.kind = rng.next_high() & 3;
            true
        } else {
            false
        };
        if !keep {
            *npc = FloorNpcState::default();
            floor.npc_screen = 0xff;
        }
        npc.performance = 0;
        tries = 64;
        floor.arrival = loop {
            tries -= 1;
            if tries == 0 {
                continue 'build;
            }
            let Some(mut s) = pick_spot(rng, &floor, (8, 6, 1), 0x0d, true) else {
                continue 'build;
            };
            if s.0 == floor.stairs.0 {
                let Some(again) = pick_spot(rng, &floor, (8, 6, 1), 0x0d, true) else {
                    continue 'build;
                };
                s = again;
            }
            if s != floor.stairs && s.0 != floor.npc_screen {
                break s;
            }
        };
        place_items(rng, &mut floor, contents);
        return floor;
    }
}
fn place_items(rng: &mut RomRng, floor: &mut MazeFloor, contents: usize) {
    let row = FLOOR_TYPE_SELECTION3[contents];
    let mut count = row[9].wrapping_add(crate::rng::div8(rng.high(), row[10].wrapping_add(1)).1);
    if floor.cells.iter().filter(|&&c| c & 0xf0 != 0xf0).count() < 6 {
        count = (count >> 1) & 0x7f;
    }
    let mut per_screen = [0u8; 16];
    for _ in 0..count {
        let mut kind = select_index(rng, &row);
        if ((rng.next_swapped() % 100) as u8) < row[11] {
            kind += 0x10;
        }
        for _ in 1..16 {
            let pick = |rng: &mut RomRng| pick_spot(rng, floor, (8, 6, 1), 0x0d, false);
            let Some(mut s) = pick(rng) else { return };
            for avoid in [floor.stairs.0, floor.arrival.0] {
                if s.0 == avoid {
                    let Some(again) = pick(rng) else { return };
                    s = again;
                }
            }
            if per_screen[usize::from(s.0)] != 0 {
                let Some(again) = pick(rng) else { return };
                s = again;
            }
            let (x, y) = MazeFloor::absolute(s.0, s.1, s.2);
            if kind & 0xf0 != 0 && !passable(floor, s.0, s.1, s.2)
                || s == floor.stairs
                || s == floor.arrival
                || floor
                    .items
                    .iter()
                    .any(|i| (i[2] / 10) + (i[3] / 8) * 4 == s.0 && i[3] % 8 == s.2)
                || s.0 == floor.npc_screen
                || per_screen[usize::from(s.0)] == 3
            {
                continue;
            }
            per_screen[usize::from(s.0)] += 1;
            let mut sub_kind = MAZE_ITEM_SUB_KIND[usize::from(kind & 15)];
            if sub_kind == 1 {
                sub_kind = select_index(rng, &FLOOR_LAYOUT_DATA[contents]);
            }
            floor.items.push([kind, sub_kind, x as u8, y as u8]);
            break;
        }
    }
}
/// `$16:$6E14`: re-seeds the random-encounter counter at every gate room load.
pub fn encounter_counter(rng: &mut RomRng) -> i32 {
    let roll = (rng.next_swapped() % 101) as i32;
    ENCOUNTER_COUNTERS
        .iter()
        .find(|e| roll <= e.threshold)
        .unwrap_or(ENCOUNTER_COUNTERS.last().unwrap())
        .counter
}
