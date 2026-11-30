//! Game-facing audio IDs. Only the platform boundary owns decoder/device handles.
#![forbid(unsafe_code)]
use crate::game::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioEvent {
    Music(u8),
    Sound(u8),
    /// NR50 master volume (`$FF24`), both nibbles 0–7, during a fade.
    Volume(u8),
}
/// ROM0 `$1BD5`/`$1C18` music fade state: `$C894` the step interval,
/// `$C895` its countdown, `$C896` steps left and `$C897` the NR50 value.
const FADE_SPEED: u16 = 0xc894;
const FADE_WAIT: u16 = 0xc895;
const FADE_STEPS: u16 = 0xc896;
const FADE_VOLUME: u16 = 0xc897;
impl Game {
    pub fn play_music(&mut self, id: u8) {
        if id < 160 && (self.story.get(0xc8b5) != id || self.audio_events.is_empty() && id == 0) {
            self.story.set(0xc8b5, id);
            self.audio_events.push(AudioEvent::Music(id));
        }
    }
    /// ROM0 `$1B2C` keeps one request (`$C8B8`) that `$1BC4` starts once
    /// per frame, so a later request in the same frame replaces an earlier
    /// one. The events drain every frame.
    pub fn play_sound(&mut self, id: u8) {
        if id < 160 {
            self.audio_events
                .retain(|e| !matches!(e, AudioEvent::Sound(_)));
            self.audio_events.push(AudioEvent::Sound(id));
        }
    }
    /// `$1BD5`, called by the screen fades with their frame interval: the
    /// music fades unless a warp holds it (`$C88F`), the interval is 0 or
    /// above `$7F`, or NR50 is already silent. The driver's init (`$3331`)
    /// leaves NR50 at `$77`, which the port assumes while music plays.
    pub fn start_music_fade(&mut self, interval: u8) {
        if self.story.get(0xc88f) != 0 || interval == 0 || interval & 0x80 != 0 {
            return;
        }
        let volume = if self.story.get(FADE_STEPS) != 0 || self.story.get(FADE_SPEED) != 0 {
            self.story.get(FADE_VOLUME)
        } else {
            0x77
        };
        if volume == 0 || volume & 0x88 != 0 {
            return;
        }
        // `$C81C` is the Super Game Boy flag (`$01A7`/`$1024`), 0 on a Game
        // Boy Color, so the interval is halved. Interval 1 becomes 0 and the
        // fade never steps (`$1C25`).
        let interval = interval >> 1;
        self.story.set(FADE_SPEED, interval);
        self.story.set(FADE_WAIT, interval);
        self.story.set(FADE_STEPS, 8);
        self.story.set(FADE_VOLUME, volume);
    }
    /// `$1C18`, once per frame: every interval + 1 frames both NR50 volumes
    /// drop by one, for at most eight steps; reaching 0 stops the music
    /// (`$3331`).
    pub fn tick_music_fade(&mut self) {
        let speed = self.story.get(FADE_SPEED);
        if speed == 0 {
            return;
        }
        if self.story.get(0xc88f) != 0 || speed & 0x80 != 0 {
            self.story.set(FADE_SPEED, 0);
            return;
        }
        let wait = self.story.get(FADE_WAIT);
        if wait != 0 {
            self.story.set(FADE_WAIT, wait - 1);
            return;
        }
        let volume = self.story.get(FADE_VOLUME);
        let step = |n: u8| if n & 8 == 0 { n.saturating_sub(1) } else { n };
        let volume = step(volume >> 4) << 4 | step(volume & 15);
        self.story.set(FADE_VOLUME, volume);
        self.audio_events.push(AudioEvent::Volume(volume));
        if volume == 0 {
            self.story.set(FADE_SPEED, 0);
            self.story.set(FADE_STEPS, 0);
            self.story.set(0xc8b5, 0);
            self.audio_events.push(AudioEvent::Music(0));
            return;
        }
        let steps = self.story.get(FADE_STEPS).saturating_sub(1);
        self.story.set(FADE_STEPS, steps);
        if steps == 0 {
            self.story.set(FADE_SPEED, 0);
        } else {
            self.story.set(FADE_WAIT, speed);
        }
    }
    pub fn field_music(&self) -> u8 {
        match self.rom_room {
            Some(id) if !self.in_dungeon() => self.rom_map_music(false, id),
            _ if self.in_dungeon() => self.rom_map_music(true, 0),
            _ => 9,
        }
    }
}
