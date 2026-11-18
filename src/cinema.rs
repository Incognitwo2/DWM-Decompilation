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
        if tick < if mode == 3 { 8400 } else { 900 } {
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
    /// $01:$6611 runs the spirit-birth scene while the shrine event is idle.
    pub fn tick_shrine_birth(&mut self) -> bool {
        if self.rom_room != Some(8) || self.story.get(0xd951) != 7 {
            return false;
        }
        let tick =
            u16::from_le_bytes([self.story.get(0xf7d0), self.story.get(0xf7d1)]).saturating_add(1);
        let bytes = tick.to_le_bytes();
        self.story.set(0xf7d0, bytes[0]);
        self.story.set(0xf7d1, bytes[1]);
        if let Some(spirit) = self.story.actor_mut(3) {
            spirit.hidden = tick < 120 || tick < 300 && tick % 16 < 8;
            spirit.facing = usize::from(tick / 8 % 4);
        }
        if tick >= 900 {
            self.story.set(0xd951, 8);
            self.story.set(0xd9cb, 0);
            self.story.set(0xf7d0, 0);
            self.story.set(0xf7d1, 0);
            self.refresh_story_actors();
            self.start_rom_script(0);
        }
        true
    }
}
