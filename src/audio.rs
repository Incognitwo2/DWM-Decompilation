//! Game-facing audio IDs. Only the platform boundary owns decoder/device handles.
#![forbid(unsafe_code)]
use crate::{data::*, game::*};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioEvent {
    Music(u8),
    Sound(u8),
}
impl Game {
    pub fn play_music(&mut self, id: u8) {
        if id < 160 && (self.story.get(0xc8b5) != id || self.audio_events.is_empty() && id == 0) {
            self.story.set(0xc8b5, id);
            self.audio_events.push(AudioEvent::Music(id));
        }
    }
    pub fn play_sound(&mut self, id: u8) {
        if id < 160 {
            self.audio_events.push(AudioEvent::Sound(id));
        }
    }
    pub fn field_music(&self) -> u8 {
        if self.in_dungeon() {
            0x34
        } else {
            self.rom_room
                .and_then(|id| ROM_ROOM_MUSIC.get(id).copied())
                .unwrap_or(9)
        }
    }
}
