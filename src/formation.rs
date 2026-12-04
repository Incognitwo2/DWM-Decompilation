//! Native opposing teams. Slots are included in the existing story snapshot.
#![forbid(unsafe_code)]
use crate::{data::*, game::*, story::Story};
#[derive(Clone, Copy, Debug)]
pub struct Opponent {
    pub id: usize,
    pub hp: i32,
    pub mp: i32,
    /// Snapshot value 3, with value 4 = -1 marking the bitset; older
    /// snapshots hold the legacy (status, turns) pair there.
    pub ailments: Ailments,
    pub attack: i32,
    pub defense: i32,
    pub agility: i32,
    pub battle_defense: i32,
    pub battle_agility: i32,
    pub accuracy: u8,
    /// Snapshot values 11..15; older saves read them as zero.
    pub wards: Wards,
}
impl Opponent {
    fn values(self) -> [i32; 16] {
        [
            self.id as i32,
            self.hp,
            self.mp,
            self.ailments.0 as i16 as i32,
            -1,
            self.attack,
            self.defense,
            self.agility,
            self.battle_defense,
            self.battle_agility,
            i32::from(self.accuracy),
            i32::from(self.wards.guard),
            i32::from(self.wards.barrier)
                | i32::from(self.wards.magic_wall) << 1
                | i32::from(self.wards.twin) << 2
                | i32::from(self.wards.cover) << 4,
            (self.wards.states & 0xffff) as u16 as i16 as i32,
            (self.wards.states >> 16) as i32,
            i32::from(self.wards.iron),
        ]
    }
    fn write(self, story: &mut Story, slot: usize) {
        for (i, value) in self.values().into_iter().enumerate() {
            let at = 0xf710 + slot as u16 * 32 + i as u16 * 2;
            let bytes = (value as i16).to_le_bytes();
            story.set(at, bytes[0]);
            story.set(at + 1, bytes[1]);
        }
    }
}
impl Game {
    pub fn opponent_count(&self) -> usize {
        usize::from(self.story.get(0xf700)).clamp(1, 3)
    }
    pub fn current_opponent(&self) -> usize {
        usize::from(self.story.get(0xf701)).min(self.opponent_count() - 1)
    }
    fn captured_opponent(&self) -> Opponent {
        Opponent {
            id: self.enemy_id,
            hp: self.enemy_hp,
            mp: self.enemy_mp,
            ailments: self.enemy_ailments,
            attack: self.enemy_attack_stage,
            defense: self.enemy_defense_stage,
            agility: self.enemy_agility_stage,
            battle_defense: self.enemy_battle_defense,
            battle_agility: self.enemy_battle_agility,
            accuracy: self.enemy_accuracy_marks,
            wards: self.enemy_wards,
        }
    }
    pub fn opponent(&self, slot: usize) -> Opponent {
        if slot == self.current_opponent() {
            return self.captured_opponent();
        }
        let mut v = [0; 16];
        for (i, n) in v.iter_mut().enumerate() {
            let at = 0xf710 + slot as u16 * 32 + i as u16 * 2;
            *n = i32::from(i16::from_le_bytes([
                self.story.get(at),
                self.story.get(at + 1),
            ]));
        }
        Opponent {
            id: v[0] as usize,
            hp: v[1],
            mp: v[2],
            ailments: if v[4] == -1 {
                Ailments(v[3] as u16)
            } else {
                Ailments::from_legacy(v[3] as u8, v[4] as u8)
            },
            attack: v[5],
            defense: v[6],
            agility: v[7],
            battle_defense: v[8],
            battle_agility: v[9],
            accuracy: v[10] as u8,
            // Value 12 packs barrier/wall/twin (bits 0-2) and the cover slot.
            wards: Wards {
                cover: (v[12] >> 4) as u8 & 7,
                states: (u32::from(v[13] as u16) | (v[14] as u32) << 16) & ST_ALL,
                ..Wards::from_values(
                    [v[11], v[12] & 1, v[12] >> 1 & 1, v[12] >> 2 & 1, v[15]].map(|n| n as u8),
                )
            },
        }
    }
    pub fn select_opponent(&mut self, slot: usize) {
        if slot >= self.opponent_count() || slot == self.current_opponent() {
            return;
        }
        let previous = self.current_opponent();
        self.captured_opponent().write(&mut self.story, previous);
        let m = self.opponent(slot);
        self.enemy_id = m.id;
        self.enemy_hp = m.hp;
        self.enemy_mp = m.mp;
        self.enemy_ailments = m.ailments;
        self.enemy_attack_stage = m.attack;
        self.enemy_defense_stage = m.defense;
        self.enemy_agility_stage = m.agility;
        self.enemy_battle_defense = m.battle_defense;
        self.enemy_battle_agility = m.battle_agility;
        self.enemy_accuracy_marks = m.accuracy;
        self.enemy_wards = m.wards;
        self.story.set(0xf701, slot as u8);
    }
    /// `$50:$7D2E` → `$7D7F` and `$51` entry 4 (`$4CB3`): opponent `slot`'s
    /// name in battle lines and lists: its species name, followed by `1`-`3`
    /// (text tiles `$0B`-`$0D`, `$0B` + the earlier slots of its species)
    /// when another opponent, standing or not, shares the species. The
    /// encounter lines (`$7D7F` alone) use the bare name.
    pub fn opponent_name(&self, slot: usize) -> String {
        let species_of = |s: usize| ENEMIES[self.opponent(s).id].species_id;
        let mine = species_of(slot);
        let name = species(mine).name;
        let same: Vec<usize> = (0..self.opponent_count())
            .filter(|&s| species_of(s) == mine)
            .collect();
        if same.len() < 2 {
            return String::from(name);
        }
        let earlier = same.iter().filter(|&&s| s < slot).count();
        format!("{name}{}", earlier + 1)
    }
    /// The action's opening line (after `$58:$5806`, counted by
    /// `$58:$5955`) names a MultiCut or FREEZY (`$4F`/`$AC`) aimed at the
    /// opponents through `$50:$5A71`: one standing is named in full
    /// (`$5AC5`), one species is named without its number (`$5A89`), and
    /// a mixed group is "a gang" (`$5AAD`).
    pub fn opponents_group_name(&self) -> String {
        let living = self.living_opponents();
        let species_of = |s: usize| ENEMIES[self.opponent(s).id].species_id;
        match living.as_slice() {
            [] => String::new(),
            [one] => self.opponent_name(*one),
            [first, rest @ ..] if rest.iter().all(|&s| species_of(s) == species_of(*first)) => {
                String::from(species(species_of(*first)).name)
            }
            _ => String::from("a gang"),
        }
    }
    /// The current opponent's battle name ([`Game::opponent_name`]).
    pub fn enemy_name(&self) -> String {
        self.opponent_name(self.current_opponent())
    }
    pub fn living_opponents(&self) -> Vec<usize> {
        (0..self.opponent_count())
            .filter(|&i| self.opponent(i).hp > 0)
            .collect()
    }
    pub fn formation_snapshot(&self) -> Story {
        let mut snapshot = self.story.clone();
        // `$C899:$C89A` lives in [`Game::rng`]; story saves carry it here.
        let state = self.rng.rom().state;
        if state != 0 {
            let [high, low] = state.to_be_bytes();
            snapshot.set(0xc899, high);
            snapshot.set(0xc89a, low);
        }
        if self.story.get(0xf700) > 1 {
            self.captured_opponent()
                .write(&mut snapshot, self.current_opponent());
        }
        snapshot
    }
    /// Calls (`$51:$4D16`): a summoned monster takes the next free slot.
    pub fn add_opponent(&mut self, row: usize) -> bool {
        let count = if self.story.get(0xf700) == 0 {
            1
        } else {
            self.opponent_count()
        };
        if count >= 3 || row >= ENEMIES.len() {
            return false;
        }
        let current = self.current_opponent();
        if self.story.get(0xf700) == 0 {
            self.story.set(0xf700, 1);
        }
        self.captured_opponent().write(&mut self.story, current);
        let e = ENEMIES[row];
        Opponent {
            id: row,
            hp: e.stats.hp.max(1),
            mp: e.stats.mp,
            ailments: Ailments::NONE,
            attack: 0,
            defense: 0,
            agility: 0,
            battle_defense: e.stats.defense,
            battle_agility: e.stats.agility,
            accuracy: 0,
            wards: Wards::default(),
        }
        .write(&mut self.story, count);
        self.story.set(0xf700, count as u8 + 1);
        true
    }
    pub fn start_formation(&mut self, enemies: &[usize]) {
        if enemies.is_empty() || enemies.len() > 3 || enemies.iter().any(|&id| id >= ENEMIES.len())
        {
            return;
        }
        self.start_battle(Some(enemies[0]), false);
        self.story.set(0xf700, enemies.len() as u8);
        self.story.set(0xf7f2, 1);
        self.story.set(0xf701, 0);
        for (i, &id) in enemies.iter().enumerate() {
            let e = ENEMIES[id];
            Opponent {
                id,
                hp: e.stats.hp.max(1),
                mp: e.stats.mp,
                ailments: Ailments::NONE,
                attack: 0,
                defense: 0,
                agility: 0,
                battle_defense: e.stats.defense,
                battle_agility: e.stats.agility,
                accuracy: 0,
                wards: Wards::default(),
            }
            .write(&mut self.story, i);
        }
    }
}
