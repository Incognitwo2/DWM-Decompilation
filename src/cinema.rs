//! Native transitions back from the Starry Night scenes in bank $02.
#![forbid(unsafe_code)]
use crate::game::*;
impl Game {
    pub fn tick_story_cinema(&mut self) {
        let tick =
            u16::from_le_bytes([self.story.get(0xf7b1), self.story.get(0xf7b2)]).saturating_add(1);
        let bytes = tick.to_le_bytes();
        self.story.set(0xf7b1, bytes[0]);
        self.story.set(0xf7b2, bytes[1]);
        let mode = self.story.get(0xf7b0);
        if mode == 3 {
            if !self.tick_staff_roll(tick) {
                return;
            }
        } else if tick < 900 {
            return;
        }

        self.story.set(0xf7b0, 0);
        self.story.set(0xfff1, 0);
        self.story.set(0xc88a, 1);
        self.story.set(0xc88b, 0);
        self.scene = Scene::Farm;
        if mode == 2 {
            // $02:$5D92: room 4, center ($00F8,$0038).
            self.visit_rom_room(4, 15, 3);
        } else if mode == 3 {
            self.visit_rom_room(47, 3, 12);
        } else {
            // $02:$5F89 returns to the suspended field event.
            self.start_rom_fade(0xfd);
        }
        self.save_game();
    }
}

impl Game {
    /// `$5F:$40F7` staff roll (`$C88B` = 0): state `$F7B3` (`$C0D8`), page
    /// `$F7B4` (`$C0D9`) and the hold counter `$F7B1`. The ROM pauses while a
    /// fade runs, as `tick_story` does. Returns whether the roll has ended.
    fn tick_staff_roll(&mut self, tick: u16) -> bool {
        let hold = |g: &mut Game| {
            g.story.set(0xf7b1, 0);
            g.story.set(0xf7b2, 0);
        };
        let page = self.story.get(0xf7b4);
        // Saves from the flat 300-tick pages resume on their page.
        if self.story.get(0xf7b3) == 0 && page == 0 && tick > 300 {
            self.story.set(0xf7b4, (tick / 300).min(26) as u8);
            hold(self);
            return false;
        }
        match self.story.get(0xf7b3) {
            // $4120: 60 × 5 frames, then fade out at speed 4.
            0 => {
                if tick >= 300 {
                    hold(self);
                    self.story.set(0xf7b3, 1);
                    self.start_rom_fade(4);
                }
            }
            // $4140 draws the next page; $4155 fades it in.
            1 => {
                self.story.set(0xf7b4, page.saturating_add(1).min(26));
                self.story.set(0xf7b3, 2);
            }
            2 => {
                self.start_rom_fade(0xfc);
                self.story.set(0xf7b3, 3);
            }
            // $4163: back to the hold until page 26 ($1A).
            3 => {
                hold(self);
                self.story.set(0xf7b3, if page == 26 { 4 } else { 0 });
            }
            // $4178: the last page holds 300 frames, then fades out (speed 4)
            // before returning home.
            4 => {
                if tick >= 300 {
                    self.story.set(0xf7b3, 5);
                    self.start_rom_fade(4);
                }
            }
            _ => {
                for at in [0xf7b3, 0xf7b4] {
                    self.story.set(at, 0);
                }
                return true;
            }
        }
        false
    }
    /// $01:$6611 → $02:$5FD6 runs the spirit-birth scene while the shrine
    /// event is idle: state `$C0FC` and frame counter `$C0FD`.
    pub fn tick_shrine_birth(&mut self) -> bool {
        if self.rom_room != Some(8) || self.story.get(0xd951) != 7 {
            return false;
        }
        // $01:$6611 waits out fades and warps.
        if self.story.get(0xc850) != 0 || self.story.get(0xc88f) != 0 {
            return true;
        }
        let state = self.story.get(0xc0fc);
        let count = self.story.get(0xc0fd).wrapping_add(1);
        self.story.set(0xc0fd, count);
        // States 8, 9 and 12 wait for a phase of the field frame counter,
        // `(counter × 3 >> 5) & 31` ($64A7/$64D4/$67F4).
        let counter = u16::from_le_bytes([self.story.get(0xc8a6), self.story.get(0xc8a7)]);
        let phase = (counter.wrapping_mul(3) >> 5) & 31;
        let done = match state {
            // $5FF8 counts 240 frames twice (`$C0D8` 1 then 2; native
            // `$C0FE`), loading the effect tiles, then clears `$D9CB`.
            0 => {
                if count >= 240 && self.story.get(0xc0fe) == 0 {
                    self.story.set(0xc0fe, 1);
                    self.story.set(0xc0fd, 0);
                }
                if count >= 240 && self.story.get(0xc0fe) == 1 && self.story.get(0xc0fd) != 0 {
                    self.story.set(0xc0fe, 0);
                    self.story.set(0xd9cb, 0);
                    true
                } else {
                    false
                }
            }
            1..=7 => u16::from(count) >= SHRINE_BIRTH_FRAMES[usize::from(state)],
            8 => phase == 0,
            9 => phase == 15,
            10 | 11 => count >= 180,
            12 => phase == 16,
            // $681F flashes the BG palette registers every 6 frames.
            13 => {
                let lit = (count / 6) % 2 == 1;
                self.story.set(0xc89b, if lit { 0xc1 } else { 0 });
                self.story.set(0xc89c, if lit { 0xd2 } else { 0xff });
                count >= 30
            }
            _ => {
                // $6886: fade out, hold the warp and reload the field with
                // the shrine at stage 8.
                for at in [0xc0fc, 0xc0fd, 0xc0fe] {
                    self.story.set(at, 0);
                }
                self.story.set(0xd9cb, 0);
                self.story.set(0xd951, 8);
                self.story.set(0xf310, 2);
                self.start_rom_fade(3);
                self.start_rom_script(0);
                return true;
            }
        };
        if let Some(spirit) = self.story.actor_mut(3) {
            // Native: the spirit fades in by blinking and spins, standing in
            // for the ROM's sparkle objects ($C0D8–$C0F6), which are not drawn.
            spirit.hidden = state == 0 || state == 1 && count % 16 < 8;
            spirit.facing = usize::from(count / 8 % 4);
        }
        if done {
            self.story.set(0xc0fd, 0);
            self.story.set(0xc0fc, state + 1);
            // $D9CB selects the hall's light pattern: 1 from state 6, then
            // 2 from state 13.
            if state == 5 || state == 12 {
                self.story.set(0xd9cb, self.story.get(0xd9cb) + 1);
            }
            // $622E also restarts the field frame counter with the lights.
            if state == 5 {
                self.story.set(0xc8a6, 0);
                self.story.set(0xc8a7, 0);
            }
        }
        true
    }
}
/// `$02:$5FD6` states 1–7 in frames (state 0 is two 240-frame halves).
const SHRINE_BIRTH_FRAMES: [u16; 8] = [0, 120, 120, 120, 60, 200, 180, 170];
