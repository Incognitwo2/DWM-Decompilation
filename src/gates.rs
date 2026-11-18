//! Gate selection and depth bands from $16:$70A6 and $01:$69E1.
#![forbid(unsafe_code)]
use crate::{data::*, game::*};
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
        self.story
            .set(0xc939, (self.dungeon_depth - 1).clamp(0, 98) as u8);
        self.story.set(0xc937, config.floor_type2 as u8);
        self.story.set(0xc938, config.floor_type3 as u8);
        self.story.set(0xc93a, config.last_floor as u8);
        self.story.set(0xc93b, config.boss_map_type as u8);
        self.story.set(0xc93c, config.depth_tier as u8);
        let row = FLOOR_TYPE_SELECTION1[config.floor_type1];
        let terrain = cumulative_index(&row, self.rng.word());
        self.story.set(0xc936, terrain as u8);
        self.story.set(0xc968, terrain as u8);
        self.story.set(0xc969, 1);
        self.story.set(0xca38, self.gate_pool_index() as u8);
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
        } else {
            self.build_dungeon_floor();
        }
        self.seed_encounter_counter();
        self.save_game();
    }
}
