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
