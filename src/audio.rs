//! Game-facing audio IDs. Only the platform boundary owns decoder/device handles.
#![forbid(unsafe_code)]
use crate::{data::ROM_MUSIC_SLOT_FRAMES, game::*};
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
/// The music the driver plays (its slots `$DD80…`), the request `$1AE1`
/// leaves in `C8B7` for VBlank (stored + 1; 0: none) and the driver steps since the
/// music started (two bytes).
const DRIVER_MUSIC: u16 = 0xf342;
const MUSIC_REQUEST: u16 = 0xf343;
const DRIVER_STEPS: u16 = 0xf344;
impl Game {
    pub fn play_music(&mut self, id: u8) {
        if id < 160 && (self.story.get(0xc8b5) != id || self.audio_events.is_empty() && id == 0) {
            self.story.set(0xc8b5, id);
            self.audio_events.push(AudioEvent::Music(id));
            self.story.set(MUSIC_REQUEST, id + 1);
        }
    }
    /// The VBlank's driver work: `$3473` steps the playing music, then
    /// `$1BB1` starts the frame's request (`$1AE5`, after `$3331` frees every
    /// slot).
    pub(crate) fn tick_sound_driver(&mut self) {
        let steps = self.driver_steps().saturating_add(1);
        let request = self.story.get(MUSIC_REQUEST);
        let (music, steps) = if request != 0 {
            (request - 1, 0)
        } else {
            (self.story.get(DRIVER_MUSIC), steps)
        };
        self.story.set(MUSIC_REQUEST, 0);
        self.story.set(DRIVER_MUSIC, music);
        let [lo, hi] = steps.to_le_bytes();
        self.story.set(DRIVER_STEPS, lo);
        self.story.set(DRIVER_STEPS + 1, hi);
    }
    fn driver_steps(&self) -> u16 {
        u16::from_le_bytes([
            self.story.get(DRIVER_STEPS),
            self.story.get(DRIVER_STEPS + 1),
        ])
    }
    /// A lag frame's `$3473` alone: the music steps, a request waits.
    pub(crate) fn step_sound_driver(&mut self) {
        let [lo, hi] = self.driver_steps().saturating_add(1).to_le_bytes();
        self.story.set(DRIVER_STEPS, lo);
        self.story.set(DRIVER_STEPS + 1, hi);
    }
    /// Whether the driver still holds slots 2-5 (`$46`, `$04:$67FD`) or,
    /// with `effects`, slots 0-1 (`$65`, `$71D2`).
    pub fn music_slots_busy(&self, effects: bool) -> bool {
        let (music, effect) = ROM_MUSIC_SLOT_FRAMES[usize::from(self.story.get(DRIVER_MUSIC))];
        let free = if effects { effect } else { music };
        let steps = u16::from_le_bytes([
            self.story.get(DRIVER_STEPS),
            self.story.get(DRIVER_STEPS + 1),
        ]);
        free == u16::MAX || steps < free
    }
    /// `$3331` reinitialises the driver with every slot free; `music` then
    /// counts as just started.
    pub(crate) fn restart_sound_driver(&mut self, music: u8) {
        self.story.set(MUSIC_REQUEST, 0);
        self.story
            .set(DRIVER_MUSIC, if music < 160 { music } else { 0 });
        self.story.set(DRIVER_STEPS, 0);
        self.story.set(DRIVER_STEPS + 1, 0);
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
            // `$3331` stops the driver: every slot is free.
            self.restart_sound_driver(0);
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
