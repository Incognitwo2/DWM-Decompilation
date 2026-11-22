//! Authored NPC behavior from bank $06, dispatch $4043 and paths $4100 onward.
#![forbid(unsafe_code)]
use crate::{data::*, game::*};
impl Game {
    fn actor_animation(&self, id: usize, actor: &crate::story::Actor) -> (usize, usize) {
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
        let mode = [0, 1, 2, 1][actor.facing.min(3)]
            + if fixed {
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
        let script = self.story.get(0xd8d7);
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
