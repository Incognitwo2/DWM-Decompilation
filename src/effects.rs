//! CGB transitions: ROM0 $1688 and bank $17:$4410/$4478/$457F/$4662.
#![forbid(unsafe_code)]
use crate::{game::*, platform::Color};
pub fn fade_color(color: Color, amount: u8, additive: bool) -> Color {
    fn channel(value: u8, amount: u8, additive: bool) -> u8 {
        let raw = ((u16::from(value) * 31 + 127) / 255) as u8;
        let raw = if additive {
            raw.saturating_add(amount).min(31)
        } else {
            raw.max(amount)
        };
        (u16::from(raw) * 255 / 31) as u8
    }
    Color(
        channel(color.0, amount, additive),
        channel(color.1, amount, additive),
        channel(color.2, amount, additive),
    )
}
/// ROM0 `$036E` sets `C8A2` bit 0 while the VBlank handler runs; a VBlank
/// that finds it still set is a lag frame. Native: the byte counts the
/// VBlanks the running frame's work still overruns.
pub const VBLANK_BUSY: u16 = 0xc8a2;
/// Native: set when this frame has run the fade step (`$17EC`).
pub const FADE_STEPPED: u16 = 0xf347;
impl Game {
    pub fn start_rom_fade(&mut self, speed: u8) {
        let entering = speed & 128 != 0;
        let interval = if entering { (!speed) >> 2 } else { speed >> 2 };
        self.story.set(0xc850, speed);
        self.story.set(0xc856, if entering { 32 } else { 0 });
        self.story.set(0xc857, interval);
        self.story.set(0xc858, interval);
        self.story.set(0xf300, u8::from(entering));
        // ROM0 `$16BF`: the fade also starts a music fade with its interval.
        if !entering {
            self.start_music_fade(interval);
        }
    }
    /// $01:$41F8 and $0B:$405E: entering a map restores the DMG-style
    /// palette registers and restarts the field frame counter.
    pub(crate) fn reset_field_palette(&mut self) {
        self.story.set(0xc89b, 0xd2);
        self.story.set(0xc89c, 0xd2);
        self.story.set(0xc89d, 0xe2);
        self.story.set(0xc8a6, 0);
        self.story.set(0xc8a7, 0);
    }
    /// After the field frame counter advances, $01:$60E7 dispatches a per-map
    /// routine through $01:$6118. Only map 8, GreatTree's arrival hall, has
    /// one: $01:$6220 cycles the BG palette register so the hall repeatedly
    /// lights up and darkens. $D9CB selects the pattern.
    pub(crate) fn tick_field_palette(&mut self) {
        let counter = u16::from_le_bytes([self.story.get(0xc8a6), self.story.get(0xc8a7)]);
        // $01:$60E7: no cycling during fades, pending warps, the port's own
        // GreatTree transition or camera scrolling ($C8EB bit 2).
        if self.rom_room != Some(8)
            || self.story.get(0xc850) != 0
            || self.story.get(0xf310) != 0
            || self.story.get(0xc905) != 0
            || self.story.get(0xc8eb) & 0xee != 0
            || self.story.get(0xc8eb) & 0x10 != 0 && self.story.get(0xc8ef) == 0x0f
        {
            return;
        }
        const SLOW: [u8; 8] = [0xd2, 0xd2, 0xd2, 0xd1, 0xc1, 0xc1, 0xc1, 0xd1];
        const FAST: [u8; 32] = [
            0xe7, 0xe7, 0xe7, 0xe7, 0xe7, 0xe7, 0xe7, 0xe6, 0xe6, 0xe6, 0xd2, 0xd2, 0xd2, 0xd1,
            0xd1, 0xd1, 0xc1, 0xc1, 0xc1, 0xc1, 0xc1, 0xc1, 0xc1, 0xd1, 0xd1, 0xd1, 0xd2, 0xd2,
            0xd2, 0xe6, 0xe6, 0xe6,
        ];
        let register = match self.story.get(0xd9cb) {
            0 => SLOW[usize::from(counter >> 5) & 7],
            2 => return,
            _ => FAST[usize::from(counter.wrapping_mul(3) >> 5) & 31],
        };
        self.story.set(0xc89b, register);
    }
    pub fn queue_rom_warp(&mut self, map: usize, x: i32, y: i32, gate: u8) {
        self.set_rom_warp_destination(map, x, y, gate);
        self.story.set(0xf310, 1);
        self.start_rom_fade(3);
    }
    fn set_rom_warp_destination(&mut self, map: usize, x: i32, y: i32, gate: u8) {
        self.story.set(0xf311, map as u8);
        self.story.set(0xf312, gate);
        self.story.set(0xf313, x as u8);
        self.story.set(0xf314, y as u8);
        self.story.active = true;
    }
    pub fn queue_greattree_arrival(&mut self, map: usize, x: i32, y: i32) {
        self.set_rom_warp_destination(map, x, y, 0);
        self.story.set(0xc905, 1);
        self.story.set(0xc906, 30);
        self.story.set(0xc907, 0);
        self.story.set(0xc908, 0);
        // `$06:$6BDC`: stop the music (`$3331`), request track 2 (`$1AE1`)
        // and the wave sound `$52` (`$1B2C`).
        self.play_music(2);
        self.play_sound(0x52);
    }
    fn tick_greattree_arrival(&mut self) -> bool {
        // $06:$6BDC–$6E4E: shake, increase the wave, wash out the room,
        // load the destination, then restore the palette and unwind the wave.
        let phase = self.story.get(0xc905);
        let delay = self.story.get(0xc906);
        let amplitude = self.story.get(0xc907);
        let shade = self.story.get(0xc908);
        match phase {
            0 | 7..=u8::MAX => return false,
            1 | 6 => {
                self.story.set(0xc906, delay.saturating_sub(1));
                if delay <= 1 {
                    self.story.set(0xc905, if phase == 1 { 2 } else { 0 });
                    self.story.set(0xc907, u8::from(phase == 1));
                }
            }
            2 if self.story.frame & 7 == 0 => {
                let amount = amplitude.saturating_add((amplitude >> 4) + 1);
                self.story.set(0xc907, amount);
                if amount >= 0x38 {
                    self.story.set(0xc905, 3);
                }
            }
            3 if self.story.frame & 15 == 0 => {
                self.story.set(0xc908, shade.saturating_add(1).min(4));
                if shade >= 3 {
                    self.story.set(0xc905, 4);
                }
            }
            4 if self.story.frame & 15 == 0 => {
                if shade == 4 {
                    let map = usize::from(self.story.get(0xf311));
                    let x = i32::from(self.story.get(0xf313));
                    let y = i32::from(self.story.get(0xf314));
                    self.visit_rom_room(map, x, y);
                    if map == 8 {
                        self.story.hero.hidden = true;
                    }
                    // This transition restores its own palette in four steps.
                    self.story.set(0xc850, 0);
                    self.story.set(0xc856, 0);
                }
                self.story.set(0xc908, shade.saturating_sub(1));
                if shade <= 1 {
                    self.story.set(0xc905, 5);
                }
            }
            5 if self.story.frame & 7 == 0 => {
                let amount = amplitude.saturating_sub((amplitude >> 4) + 1);
                self.story.set(0xc907, amount);
                if amount == 0 {
                    self.story.set(0xc905, 6);
                    self.story.set(0xc906, 60);
                }
            }
            _ => {}
        }
        true
    }
    /// One frame of the `$1688` palette fade; false when none runs.
    pub(crate) fn step_rom_fade(&mut self) -> bool {
        let speed = self.story.get(0xc850);
        if speed == 0 {
            return false;
        }
        self.story.set(FADE_STEPPED, 1);
        let delay = self.story.get(0xc858);
        if delay != 0 {
            self.story.set(0xc858, delay - 1);
            return true;
        }
        let entering = speed & 128 != 0;
        let amount = self.story.get(0xc856);
        let amount = if entering {
            amount.saturating_sub(5)
        } else {
            amount.saturating_add(5).min(31)
        };
        self.story.set(0xc856, amount);
        self.story.set(0xc858, self.story.get(0xc857));
        // On a Game Boy Color the step (`$1705` → bank `$17`) waits for
        // HBlank (`$1AA6`) before each palette write and runs past the next
        // VBlank, which then only steps the sound driver (`$045C`).
        self.story
            .set(VBLANK_BUSY, self.story.get(VBLANK_BUSY).max(1));
        if entering && amount == 0 || !entering && amount == 31 {
            self.story.set(0xc850, 0);
        }
        true
    }
    pub fn tick_rom_fade(&mut self) -> bool {
        if self.tick_greattree_arrival() {
            return true;
        }
        if self.step_rom_fade() {
            return true;
        }
        if self.story.get(0xf310) == 3 {
            self.story.set(0xf310, 0);
            let scene = self.story.get(0xc88b);
            let mode4 = self.story.get(0xc88a) == 4;
            self.story
                .set(0xf7b0, if mode4 { 3 + 2 * scene } else { scene + 1 });
            // `$5F:$4039` plays the staff roll's music, `$4095` the save
            // prompt's; the mode 3 scenes start none.
            if mode4 {
                self.play_music(if scene == 0 { 0x21 } else { 0x31 });
            }
            // Each setup clears the scene scratch `C0D8`-`C0FF`.
            self.story
                .memory
                .retain(|&a, _| !(0xc0d8..0xc100).contains(&a));
            self.story.set(0xf7b1, 0);
            self.story.set(0xf7b2, 0);
            self.story.set(0xfff1, 5);
            self.scene = Scene::StoryCinema;
            self.start_rom_fade(0xfd);
            return true;
        }
        // ROM0 `$02E2`: once the fade-out ends, a mode switch the script
        // asked for (`C88E`) restarts mode `C88A`. The epilogue's last event
        // (`$0F:$6C02`) returns to the title menu this way.
        if self.story.get(0xf310) == 2 && self.story.get(0xc88e) != 0 && self.story.get(0xc88a) == 0
        {
            self.story.set(0xf310, 0);
            self.story.set(0xc88e, 0);
            self.story.active = false;
            self.enter_front_end(self.story.get(0xc88b) == 1);
            return true;
        }
        if self.story.get(0xf310) == 2 {
            // `$01:$41DC` (`C88F` = 2 after the reload): the palette
            // registers return to `D2`/`D2`/`E2`, then the room fades in.
            self.story.set(0xf310, 0);
            self.refresh_story_actors();
            for (at, value) in [(0xc89b, 0xd2), (0xc89c, 0xd2), (0xc89d, 0xe2)] {
                self.story.set(at, value);
            }
            self.start_rom_fade(0xfd);
            return true;
        }
        if self.story.get(0xf310) != 0 {
            let map = usize::from(self.story.get(0xf311));
            let gate = self.story.get(0xf312);
            let (x, y) = (
                i32::from(self.story.get(0xf313)),
                i32::from(self.story.get(0xf314)),
            );
            self.story.set(0xf310, 0);
            self.story.active = false;
            if gate == 1 {
                self.enter_gate(map);
                self.start_rom_fade(0xfd);
            } else {
                self.visit_rom_room(map, x, y);
            }
            return true;
        }
        false
    }
}

/// $17:$440C translates DMG shade codes into the ROM's CGB palette order.
pub fn palette_index(register: u8, index: u8) -> usize {
    [1, 2, 0, 3][usize::from((register >> (index * 2)) & 3)]
}
