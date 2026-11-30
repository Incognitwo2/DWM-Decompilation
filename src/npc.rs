//! Authored NPC behavior from bank $06, dispatch $4043 and paths $4100 onward.
#![forbid(unsafe_code)]
use crate::{data::*, game::*};
impl Game {
    /// The sprite and animation program (`$06:$4AA1`) an actor shows.
    pub fn actor_animation(&self, id: usize, actor: &crate::story::Actor) -> (usize, usize) {
        let sid = if id == 0 || actor.sprite == 0xe0 {
            0x5e
        } else {
            actor.sprite
        };
        let moving = self.story.moves.iter().any(|m| m.0 == id)
            || id > 0
                && matches!(actor.typ & 15, 2..=5 | 8..=10)
                && !self.story.active
                && self.story.get(0xf101 + (id - 1) as u16 * 4) == 0;
        // $01:$4F9D/$5212 uses a fixed player pose during scripted pauses
        // and when FF90.7 holds Terry in place.
        let fixed = self.story.get(0xf000 + id as u16) != 0
            || id == 0 && (!moving || self.story.get(0xff90) & 0x80 != 0);
        // `$06:$4AA1`: record +5 bit 6 picks the special set, bit 0 walking.
        let flags = if id > 0 {
            self.story.get(crate::story::ACTOR_FLAGS + id as u16)
        } else {
            0
        };
        let mode = [0, 1, 2, 1][actor.facing.min(3)]
            + if flags & 0x40 != 0 {
                6
            } else if flags & 1 != 0 {
                3
            } else if fixed {
                6
            } else if moving {
                3
            } else {
                0
            };
        (sid, mode)
    }

    pub fn tick_field_npcs(&mut self) {
        if !self.story.enabled
            || self.scene != Scene::Farm
            || self.story.active
            || !self.story.pages.is_empty()
        {
            return;
        }
        let phase = self.story.get(0xc8a6);
        let Some(screen) = self.selected_rom_screen(self.story.screen) else {
            return;
        };
        for id in 0..self.story.actors.len() {
            let actor = &self.story.actors[id];
            if actor.hidden {
                continue;
            }
            let behavior = actor.typ & 15;
            let slot = 0xf100 + id as u16 * 4;
            match behavior {
                // $4090: spin one facing every sixteen field updates.
                1 if phase & 15 == 0 => self.story.actors[id].facing = (actor.facing + 1) & 3,
                // $4309: restore authored facing after conversation.
                7 if phase & 7 == 0 => {
                    self.story.actors[id].facing = usize::from((actor.typ >> 4) & 3)
                }
                2..=5 | 8..=10 if phase & 1 == 0 => {
                    let cooldown = self.story.get(slot + 1);
                    if cooldown != 0 {
                        self.story.set(slot + 1, cooldown - 1);
                        continue;
                    }
                    let Some((_, steps)) = ROM_NPC_PATHS.iter().find(|(c, _)| *c == behavior)
                    else {
                        continue;
                    };
                    let step = usize::from(self.story.get(slot)) % steps.len();
                    let (vertical, delta, target) = steps[step];
                    let Some(origin) = screen.npcs.get(id) else {
                        continue;
                    };
                    let base = if vertical {
                        (self.story.screen / 4 * 8) as i32 + origin.y
                    } else {
                        (self.story.screen % 4 * 10) as i32 + origin.x
                    } * 16;
                    let a = &mut self.story.actors[id];
                    if vertical {
                        a.y += delta;
                        a.facing = if delta < 0 { 2 } else { 0 };
                    } else {
                        a.x += delta;
                        a.facing = if delta < 0 { 1 } else { 3 };
                    }
                    let at = if vertical { a.y } else { a.x };
                    if at - base == target {
                        self.story.set(slot, ((step + 1) % steps.len()) as u8);
                        // $49FE/$4A45: sixteen alternate-frame updates at a turn.
                        if behavior != 10 {
                            self.story.set(slot + 1, 16);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    /// $06:$4AA1 chooses a resting or walking metasprite independently for each NPC.
    pub fn npc_walk_frame(&self, id: usize) -> bool {
        let Some(a) = self.story.actors.get(id) else {
            return false;
        };
        let moving = self.story.moves.iter().any(|m| m.0 == id + 1)
            || matches!(a.typ&15,2..=5|8..=10) && self.story.get(0xf101 + id as u16 * 4) == 0;
        moving && (self.story.frame / 8) & 1 != 0
    }
}

impl Game {
    /// $06:$4AA1 selects the original $02:$40E3 program by sheet, facing
    /// and resting/walking/fixed mode. Slot state survives story saves.
    pub fn tick_actor_animations(&mut self) {
        if !self.story.enabled
            || self.scene != Scene::Farm
            || !self.story.pages.is_empty()
            || self.story.naming
            || self.story.get(0xc850) != 0
        {
            return;
        }
        for id in 0..=self.story.actors.len() {
            if id == 0 && !self.story.active && !self.story.moving {
                continue;
            }
            let Some(actor) = self.story.actor(id) else {
                continue;
            };
            let (sid, mode) = self.actor_animation(id, actor);
            let Some(programs) = ROM_NPC_ANIMATIONS.get(sid) else {
                continue;
            };
            // `$06:$4AAB`: record +5 bit 7 freezes the animation.
            if id > 0 && self.story.get(crate::story::ACTOR_FLAGS + id as u16) & 0x80 != 0 {
                continue;
            }
            let slot = 0xf520 + id as u16 * 8;
            let restart = self.story.get(slot) != mode as u8 + 1
                || self.story.get(slot + 1) != sid as u8
                || self.story.get(slot + 5) == 0;
            if restart {
                self.story.set(slot, mode as u8 + 1);
                self.story.set(slot + 1, sid as u8);
                self.story.set(slot + 2, 0);
                self.story.set(slot + 5, 1);
            } else {
                let delay = self.story.get(slot + 3);
                if delay == 255 {
                    continue;
                }
                if delay != 0 {
                    self.story.set(slot + 3, delay - 1);
                    continue;
                }
                self.story
                    .set(slot + 2, self.story.get(slot + 2).wrapping_add(1));
            }
            let (frame, delay) = programs[mode]
                .get(usize::from(self.story.get(slot + 2)))
                .copied()
                .unwrap_or((255, 255));
            if (frame, delay) == (255, 255) {
                // Terminators hold the previous frame for this tick, then
                // the next update restarts the sequence at entry zero.
                self.story.set(slot + 5, 0);
            } else if (frame, delay) == (254, 0) {
                self.story.set(slot + 4, 255);
                self.story.set(slot + 3, 255);
            } else {
                self.story.set(slot + 4, frame);
                self.story.set(slot + 3, delay);
            }
        }
    }
    pub fn scripted_actor_frame(&self, id: usize) -> Option<usize> {
        let actor = self.story.actor(id)?;
        if actor.hidden || actor.sprite == 255 {
            return None;
        }
        let (sid, mode) = self.actor_animation(id, actor);
        let slot = 0xf520 + id as u16 * 8;
        if let Some(programs) = ROM_NPC_ANIMATIONS.get(sid) {
            // The event can change pose after this tick's animation update.
            let frame = if self.story.get(slot) == mode as u8 + 1
                && self.story.get(slot + 1) == sid as u8
            {
                self.story.get(slot + 4)
            } else {
                programs[mode][0].0
            };
            return (frame < 254).then_some(usize::from(frame));
        }
        let base = match actor.facing {
            0 => 0,
            1 | 3 => 2,
            _ => 4,
        };
        Some(
            base + usize::from(if id == 0 {
                self.walk_frame
            } else {
                self.npc_walk_frame(id - 1)
            }),
        )
    }
}

/// The wandering gate NPC's actor slot (`D7D2`): +0 type, +1 sprite, +2/+3
/// home metatile, +4 script, +5 flags, +6 direction, +7 timer, +$18/+$1A pixels.
const GATE_NPC: u16 = 0xd7d2;
/// A visible wandering NPC: absolute pixel centre, sprite sheet, direction, walking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GateNpc {
    pub x: i32,
    pub y: i32,
    pub sprite: usize,
    pub direction: u8,
    pub walking: bool,
}
impl Game {
    fn slot_word(&self, offset: u16) -> u16 {
        u16::from_le_bytes([
            self.story.get(GATE_NPC + offset),
            self.story.get(GATE_NPC + offset + 1),
        ])
    }
    fn set_slot_word(&mut self, offset: u16, value: u16) {
        let [low, high] = value.to_le_bytes();
        self.story.set(GATE_NPC + offset, low);
        self.story.set(GATE_NPC + offset + 1, high);
    }
    /// `$0B:$42AC`/`$4737`: load the `$42C8` record for kind `C92B` at `C927`-`C92A`.
    pub fn spawn_gate_npc(&mut self) {
        let screen = self.story.get(0xc926);
        if screen == 0xff {
            self.story.set(GATE_NPC, 0xff);
            return;
        }
        let record = GATE_NPC_RECORDS[usize::from(self.story.get(0xc92b) & 7)];
        self.story.set(GATE_NPC, record[0]);
        self.story.set(GATE_NPC + 1, record[1]);
        self.story.set(GATE_NPC + 2, screen % 4 * 10 + record[2]);
        self.story.set(GATE_NPC + 3, screen / 4 * 8 + record[3]);
        self.story.set(GATE_NPC + 4, record[4]);
        self.story.set(GATE_NPC + 5, 0);
        self.story.set(GATE_NPC + 6, (record[0] >> 4) & 3);
        self.story.set(GATE_NPC + 7, 0);
        let (x, y) = (self.story.get(0xc927), self.story.get(0xc928));
        self.set_slot_word(0x18, u16::from_le_bytes([x, y]));
        let (x, y) = (self.story.get(0xc929), self.story.get(0xc92a));
        self.set_slot_word(0x1a, u16::from_le_bytes([x, y]));
    }
    pub fn gate_npc(&self) -> Option<GateNpc> {
        if self.scene != Scene::Dungeon
            || self.story.get(GATE_NPC) != 15
            || self.story.get(0xc926) == 0xff
        {
            return None;
        }
        Some(GateNpc {
            x: i32::from(self.slot_word(0x18)),
            y: i32::from(self.slot_word(0x1a)),
            sprite: usize::from(self.story.get(GATE_NPC + 1)),
            direction: self.story.get(GATE_NPC + 6) & 3,
            walking: self.story.get(GATE_NPC + 5) & 1 != 0,
        })
    }
    /// Whether the NPC stands on map cell (x, y); the player cannot enter it.
    pub fn gate_npc_blocks(&self, x: i32, y: i32) -> bool {
        self.gate_npc()
            .is_some_and(|n| (n.x >> 4, n.y >> 4) == (x, y))
    }
    /// Collision class (tile ID >> 2) of the metatile under an absolute pixel;
    /// the stamped stairs are class $0F.
    fn gate_pixel_class(&self, x: i32, y: i32) -> u8 {
        let (mx, my) = (x >> 4, y >> 4);
        if !(0..40).contains(&mx) || !(0..32).contains(&my) {
            return 0;
        }
        if (mx, my) == (self.stairs_x, self.stairs_y) {
            return 0x0f;
        }
        let Some(cells) = self.rom_maze_cells else {
            return 0;
        };
        let cell = usize::from(cells[(my / 8 * 4 + mx / 10) as usize]);
        let tiles = if self.rom_maze_pattern {
            &MAZE_COLLISION_TILES_B[cell]
        } else {
            &MAZE_COLLISION_TILES[cell]
        };
        tiles[(my % 8 * 10 + mx % 10) as usize] >> 2
    }
    /// `$06:$46F4`/`$472E`/`$4874`: one pixel along direction +6. Returns 0
    /// mid-step, 1 on reaching a metatile centre, 2 when blocked.
    fn gate_npc_step(&mut self) -> u8 {
        let direction = self.story.get(GATE_NPC + 6) & 3;
        let vertical = direction & 1 == 0;
        let delta: u16 = if matches!(direction, 0 | 3) {
            1
        } else {
            0xffff
        };
        let (axis, home, limit) = if vertical {
            (0x1a, self.story.get(GATE_NPC + 3), 0x50)
        } else {
            (0x18, self.story.get(GATE_NPC + 2), 0x70)
        };
        let snap = |g: &mut Self, timer: u8| {
            for offset in [0x18, 0x1a] {
                let v = g.slot_word(offset);
                g.set_slot_word(offset, (v & !0x0f) | 8);
            }
            g.story.set(GATE_NPC + 7, timer);
        };
        let at = self.slot_word(axis);
        if at & 15 == 8 {
            let (mut x, mut y) = (
                i32::from(self.slot_word(0x18)),
                i32::from(self.slot_word(0x1a)),
            );
            let ahead = i32::from(delta as i16) * 16;
            if vertical {
                y += ahead;
            } else {
                x += ahead;
            }
            if !(0x0c..=0x0e).contains(&self.gate_pixel_class(x, y)) {
                snap(self, 8);
                return 2;
            }
        }
        let next = at.wrapping_add(delta);
        let offset = next.wrapping_sub(u16::from(home) * 16 + 8);
        if offset >= limit {
            snap(self, 8);
            return 2;
        }
        self.set_slot_word(axis, next);
        if offset & 15 != 0 {
            return 0;
        }
        snap(self, 16);
        1
    }
    /// `$06:$4691`, the type-15 walker, once per field frame. It acts on even
    /// frames while Terry shares its screen and never draws a new RNG value:
    /// turns take the stale `C899 & 3`, and only when `C899 & $C0` is 0 at a centre.
    pub fn tick_gate_npc(&mut self) {
        let counter = u16::from_le_bytes([self.story.get(0xc8a6), self.story.get(0xc8a7)])
            .wrapping_add(1)
            .to_le_bytes();
        self.story.set(0xc8a6, counter[0]);
        self.story.set(0xc8a7, counter[1]);
        if self.gate_npc().is_none() {
            return;
        }
        let screen = (self.player_y / 8 * 4 + self.player_x / 10) as u8;
        if screen != self.story.get(0xc926) || counter[0] & 1 != 0 {
            return;
        }
        let flags = self.story.get(GATE_NPC + 5);
        let script = self.story.get(0xd8d7) | u8::from(self.gate_script_running());
        if self.story.get(GATE_NPC + 7) == 0 && flags & 0x40 == 0 && script == 0 {
            self.story.set(GATE_NPC + 5, flags | 1);
            let result = self.gate_npc_step();
            let roll = self.rom_rng().high();
            if result == 2 || result == 1 && roll & 0xc0 == 0 {
                self.story.set(GATE_NPC + 6, roll & 3);
            }
        }
        let timer = self.story.get(GATE_NPC + 7);
        if timer != 0 {
            self.story.set(GATE_NPC + 7, timer - 1);
            let flags = self.story.get(GATE_NPC + 5);
            self.story.set(GATE_NPC + 5, flags & !1);
        }
        if self.story.get(0xd8d7) == 0 {
            let flags = self.story.get(GATE_NPC + 5);
            self.story.set(GATE_NPC + 5, flags & !0x40);
        }
    }
}

/// Native text-buffer kind: a literal name ([`Game::set_subject_text`]).
const NAME_TEXT: u8 = 0xf1;
/// Gate NPC talk scripts: `$06:$6197` sets the script map `D8D3` to `$70`
/// whenever `C969` marks a maze floor, and the slot's +4 byte picks the script.
pub const GATE_SCRIPT_MAP: usize = 0x70;
/// `$0x:$2482` caps for max HP, max MP, attack, defense, agility, intelligence.
const STAT_CAPS: [u16; 6] = [999, 999, 999, 999, 511, 255];
/// `$04:$69A9` (event `$52`): three master opponents. The party's level sum
/// plus one, divided by 20 and capped at 7, picks a `$6A3C` base; each member
/// adds `C899 & 15` after its own `$12D0` call.
pub fn master_team(rng: &mut crate::rng::RomRng, levels: &[u8]) -> [usize; 3] {
    let sum: u16 = levels.iter().map(|&l| u16::from(l)).sum();
    let base = MASTER_TEAM_BASES[usize::from((sum + 1) / 20).min(7)];
    [(); 3].map(|_| base + usize::from(rng.next_high() & 15))
}
/// `$04:$6BDF` (event `$59`): the first stat whose weighted value (agility
/// doubled, intelligence quadrupled) is not above any later one.
pub fn medicine_stat(stats: [u16; 6]) -> usize {
    let w = |i: usize| u32::from(stats[i]) * [1, 1, 1, 1, 2, 4][i];
    (0..5)
        .find(|&i| (i + 1..6).all(|j| w(i) <= w(j)))
        .unwrap_or(5)
}
/// `$04:$6BA0` (event `$58`): the wizard's warp moves the floor index `C939`
/// 19 floors on, stopping two before the boss; the stairs flag then adds one.
pub fn warp_floor(floor: u8, last: u8) -> u8 {
    let stop = last.wrapping_sub(2);
    if floor == stop {
        return floor;
    }
    let next = floor.wrapping_add(0x13);
    if next < stop {
        next
    } else {
        stop.wrapping_sub(1)
    }
}
fn stats_array(s: &Stats) -> [u16; 6] {
    [s.hp, s.mp, s.attack, s.defense, s.agility, s.intelligence].map(|v| v.clamp(0, 0xffff) as u16)
}
impl Game {
    /// Talking to the wandering NPC in front of Terry starts its map `$70` script.
    pub fn talk_to_gate_npc(&mut self) -> bool {
        let (dx, dy) = self.player_facing;
        if !self.story.enabled || !self.gate_npc_blocks(self.player_x + dx, self.player_y + dy) {
            return false;
        }
        let id = usize::from(self.story.get(GATE_NPC + 4));
        let Some(script) = ROM_SCRIPTS
            .iter()
            .find(|s| s.map == GATE_SCRIPT_MAP && s.id == id)
        else {
            return false;
        };
        self.walking = None;
        self.story.set(0xf406, 0);
        self.story.set(0xf501, 0);
        self.story.active = true;
        self.story.map = GATE_SCRIPT_MAP;
        self.story.script = id;
        self.story.bank = script.bank;
        self.story.pc = script.pc;
        self.story.error = None;
        self.story.wait = 0;
        true
    }
    /// Whether a gate NPC script owns the Dungeon scene.
    pub fn gate_script_running(&self) -> bool {
        self.story.enabled && self.story.active && self.story.map == GATE_SCRIPT_MAP
    }
    /// Runs gate script words on the Dungeon scene. Every script ends with
    /// effect `$0D` on actor 1 (`$04:$4B27`), which flickers the NPC out and
    /// leaves it hidden; natively it is removed when the script ends.
    pub fn tick_gate_script(&mut self) {
        if !self.gate_script_running() || self.scene != Scene::Dungeon {
            return;
        }
        // `$04:$4170`: the window must be open (or closed) to take a word.
        if !self.text_window_idle() {
            return;
        }
        for _ in 0..128 {
            if !self.story.pages.is_empty()
                || self.story.naming
                || self.story.moving
                || self.story_waiting_for_direction()
                || self.story.get(crate::story::MUSIC_WAIT) != 0
            {
                return;
            }
            if self.story.wait > 0 {
                if self.story.get(0xfff2) != 0 || self.story.frame & 7 == 0 {
                    self.story.wait -= 1;
                }
                return;
            }
            // `$04:$41C4`: one word a frame unless its handler chains.
            let yields = self.story.next_word_yields();
            if let Err(error) = self.run_story_word() {
                self.story.error = Some(error);
                self.story.active = false;
            }
            if !self.story.active {
                if self.story.error.is_none() {
                    self.clear_gate_npc();
                }
                return;
            }
            if self.scene != Scene::Dungeon || yields {
                return;
            }
        }
    }
    /// Events `$52`-`$59`, used by the gate NPC scripts (dispatch `$04:$5620`).
    pub fn gate_event(&mut self, op: usize, arg: usize) {
        let mut rng = self.rom_rng();
        let roll = rng.high();
        match op {
            0x52 => {
                let levels: Vec<u8> = self
                    .party
                    .iter()
                    .map(|m| m.level.clamp(0, 255) as u8)
                    .collect();
                let team = master_team(&mut rng, &levels);
                self.set_rom_rng(rng);
                self.story.set(0xda02, 2);
                for (i, &id) in team.iter().enumerate() {
                    let [low, high] = (id as u16).to_le_bytes();
                    self.story.set(0xda03 + 2 * i as u16, low);
                    self.story.set(0xda04 + 2 * i as u16, high);
                }
                self.story.set(0xda09, 2);
                self.story.set(0xdb55, 0);
                self.start_formation(&team);
                self.open_encounter(false);
            }
            0x53 => {
                // $04:$6A61: face Terry, vertical offset first.
                if let Some(npc) = self.gate_npc() {
                    let (px, py) = (self.player_x * 16 + 8, self.player_y * 16 + 8);
                    let toward = if py >> 4 != npc.y >> 4 {
                        if py < npc.y { 0 } else { 2 }
                    } else if px >> 4 != npc.x >> 4 {
                        if px < npc.x { 3 } else { 1 }
                    } else {
                        return;
                    };
                    self.story.set(GATE_NPC + 6, (toward + 2) & 3);
                }
            }
            0x54 | 0x57 => {
                // $6ACE: item C899 % 37 + 1; $6B73: $13 + C899 % 5.
                let item = if op == 0x54 {
                    usize::from(crate::rng::div8(roll, 37).1) + 1
                } else {
                    usize::from(crate::rng::div8(roll, 5).1) + 0x13
                };
                if self.bag.len() < 20 {
                    self.bag.push(item);
                    self.story.set(0xc180, 0x08);
                    self.story.set(0xc181, item as u8);
                }
                if op == 0x57 {
                    // The merchant loop shows a text between gifts; the ROM's
                    // idle frames step the RNG there (one step natively).
                    rng.step();
                    self.set_rom_rng(rng);
                }
            }
            0x55 => {
                // $6AFA: a random bag item is taken.
                let count = self.bag.len().min(20) as u8;
                self.story.set(0xd8e1, count);
                if count > 0 {
                    let item = self
                        .bag
                        .remove(usize::from(crate::rng::div8(roll, count).1));
                    self.story.set(0xc180, 0x08);
                    self.story.set(0xc181, item as u8);
                }
            }
            0x56 => {
                // $6B3A: a tenth of the 24-bit purse.
                let tax = self.gold() / 10;
                self.story.set(0xd8e1, u8::from(tax != 0));
                if tax > 0 {
                    self.set_gold(self.gold() - tax);
                    self.story.set(0xc180, 0x01);
                    for (i, b) in tax.to_le_bytes()[..3].iter().enumerate() {
                        self.story.set(0xc181 + i as u16, *b);
                    }
                }
            }
            0x58 => {
                let floor = warp_floor(self.story.get(0xc939), self.story.get(0xc93a));
                self.story.set(0xc939, floor);
                self.dungeon_depth = i32::from(floor) + 1;
                self.story.active = false;
                self.story.pages.clear();
                self.clear_gate_npc();
                self.advance_gate_floor();
            }
            0x59 => {
                let Some(m) = self.party.get_mut(arg) else {
                    self.story.set(0xd8e1, 0xff);
                    return;
                };
                self.story.set(0xd8e1, arg as u8);
                let stat = medicine_stat(stats_array(&m.stats));
                let s = &mut m.stats;
                let field = [
                    &mut s.hp,
                    &mut s.mp,
                    &mut s.attack,
                    &mut s.defense,
                    &mut s.agility,
                    &mut s.intelligence,
                ];
                let value = field.into_iter().nth(stat).unwrap();
                *value = (*value + 20).min(i32::from(STAT_CAPS[stat]));
                self.story.set(0xc180, 0x02);
                self.story.set(0xc181, arg as u8);
                self.story.set(0xc190, 0x02);
                self.story.set(0xc191, stat as u8);
            }
            _ => {}
        }
    }
    /// Names in the `C180`/`C190` buffers that text code `$F9` prints, in order.
    /// The subject buffers `C180`/`C190`/`C1A0`/`C1B0` (text `$F9 n`,
    /// `n` = offset from `C180`), each consumed when read.
    /// Puts a monster's name in text buffer `at` (`C180`…`C1B0`), as
    /// `$0C80` copies one for the breeding texts.
    pub fn set_subject_text(&mut self, at: u16, name: &str) {
        self.set_subject_bytes(at, name.as_bytes());
    }
    /// Like `set_subject_text`, with the cartridge's gender glyphs `$A7`
    /// (♂) and `$A8` (♀) kept as single bytes.
    pub fn set_subject_bytes(&mut self, at: u16, name: &[u8]) {
        self.story.set(at, NAME_TEXT);
        for i in 1..16 {
            let b = name.get(usize::from(i) - 1).copied().unwrap_or(0);
            self.story.set(at + i, if i == 15 { 0 } else { b });
        }
    }
    pub fn text_subjects(&mut self) -> [Option<String>; 4] {
        let mut names = [None, None, None, None];
        for (slot, at) in [0xc180u16, 0xc190, 0xc1a0, 0xc1b0].into_iter().enumerate() {
            let kind = self.story.get(at);
            let value = |g: &Self, i: u16| g.story.get(at + i);
            let name = match kind {
                0x08 => ITEMS
                    .get(usize::from(value(self, 1)))
                    .map(|i| i.name.to_string()),
                0x01 => Some(
                    u32::from_le_bytes([value(self, 1), value(self, 2), value(self, 3), 0])
                        .to_string(),
                ),
                0x02 if at == 0xc180 => self.party.get(usize::from(value(self, 1))).map(|m| {
                    if m.nickname.is_empty() {
                        species(m.species).name.to_string()
                    } else {
                        m.nickname.clone()
                    }
                }),
                // Native: a name copied in by `set_subject_text` (the
                // cartridge copies the string itself with `$0C80`).
                NAME_TEXT => {
                    let text = (1..16)
                        .map(|i| value(self, i))
                        .take_while(|&b| b != 0)
                        .map(|b| match b {
                            0xa7 => '♂',
                            0xa8 => '♀',
                            b => char::from(b),
                        })
                        .collect();
                    Some(text)
                }
                // `$097A` with `h = 5`: a species name (event `$3F`).
                0x05 => Some(species(usize::from(value(self, 1))).name.to_string()),
                0x02 => STAT_NAMES
                    .get(usize::from(value(self, 1)))
                    .map(|s| s.to_string()),
                _ => None,
            };
            if name.is_some() {
                self.story.set(at, 0);
            }
            names[slot] = name;
        }
        names
    }
    /// `$50:$64F5`: `DA09 = 2` marks a master battle.
    pub fn master_battle(&self) -> bool {
        self.gate_script_running() && self.story.get(0xda09) == 2
    }
    /// `$50:$6502`: losing a master battle is no game over. A wiped party's
    /// first member gets 1 HP, and the script continues with `DB55 = 1`.
    pub fn finish_master_battle_loss(&mut self, _result: &mut String) -> bool {
        if !self.master_battle() {
            return false;
        }
        self.story.set(0xdb55, 1);
        self.story.set(0xda09, 0);
        if self.party.iter().all(|m| m.hp == 0)
            && let Some(m) = self.party.first_mut()
        {
            m.hp = 1;
            m.ailments = Ailments::NONE;
        }
        self.scene = Scene::Message;
        self.return_scene = Scene::Dungeon;
        true
    }
}
