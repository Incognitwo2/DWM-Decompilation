//! Screen-based field camera: $0B:$40CE initializes 160x128 panes;
//! $01:$4EFA requests edge scrolling and $06:$62F6 advances eight pixels.
#![forbid(unsafe_code)]
use crate::game::*;
impl Game {
    fn camera_word(&self, at: u16) -> i32 {
        i32::from(u16::from_le_bytes([
            self.story.get(at),
            self.story.get(at + 1),
        ]))
    }
    fn set_camera_word(&mut self, at: u16, value: i32) {
        let b = (value as u16).to_le_bytes();
        self.story.set(at, b[0]);
        self.story.set(at + 1, b[1]);
    }
    pub fn camera_position(&self) -> (i32, i32) {
        if self.story.get(0xf600) != 0 {
            (self.camera_word(0xffb7), self.camera_word(0xffbb))
        } else {
            (self.player_x / 10 * 160, self.player_y / 8 * 128)
        }
    }
    pub fn camera_scrolling(&self) -> bool {
        self.story.get(0xf601) != 0
    }
    pub fn reset_camera(&mut self) {
        self.set_camera_word(0xffb7, self.player_x / 10 * 160);
        self.set_camera_word(0xffbb, self.player_y / 8 * 128);
        self.story.set(0xf600, 1);
        self.story.set(0xf601, 0);
        self.story.set(0xc91e, 0);
        self.story.set(0xc91f, 0);
        self.story.set(0xc8eb, self.story.get(0xc8eb) & !4);
    }
    pub fn tick_camera(&mut self) {
        if self.rom_room.is_none() || self.story.get(0xc850) != 0 {
            return;
        }
        // A battle's messages (`return_scene` Battle) hide the field; tracking
        // there read the town hero and scrolled the gate view away.
        let field = matches!(self.scene, Scene::Farm | Scene::Dungeon)
            || self.scene == Scene::Message
                && matches!(self.return_scene, Scene::Farm | Scene::Dungeon);
        if !field {
            return;
        }
        if self.story.get(0xf600) == 0 {
            self.reset_camera();
        }
        let (mut x, mut y) = self.camera_position();
        if self.camera_scrolling() {
            let phase = self.story.get(0xc91e);
            if phase < 3 {
                self.story.set(0xc91e, phase + 1);
                return;
            }
            let dir = self.story.get(0xc91d);
            match dir {
                0 => x -= 8,
                1 => x += 8,
                2 => y -= 8,
                _ => y += 8,
            }
            self.set_camera_word(0xffb7, x);
            self.set_camera_word(0xffbb, y);
            let count = self.story.get(0xc91f) + 1;
            self.story.set(0xc91f, count);
            if count == if dir < 2 { 20 } else { 16 } {
                self.story.set(0xf601, 0);
                self.story.set(0xc8eb, self.story.get(0xc8eb) & !4);
                if self.scene == Scene::Farm && self.story.enabled {
                    let index = (self.player_y / 8 * 4 + self.player_x / 10) as usize;
                    if index != self.story.screen {
                        self.refresh_story_actors();
                        self.start_rom_script(0);
                    }
                }
            }
            return;
        }
        // Scripted actors can cross the screen without dragging the camera.
        if self.story.enabled && (self.story.active || !self.story.pages.is_empty()) {
            return;
        }
        let (hx, hy) = self.field_position();
        let (cx, cy) = (hx + 8 - x, hy + 8 - y);
        let (width, height) = if self.in_dungeon() {
            (
                self.dungeon_map[0].len() as i32 * 16,
                self.dungeon_map.len() as i32 * 16,
            )
        } else {
            let Some(r) = self.rom_location() else {
                return;
            };
            (r.width * 16, r.height * 16)
        };
        let dir = if cx < 7 && x > 0 {
            Some(0)
        } else if cx >= 153 && x + 160 < width {
            Some(1)
        } else if cy < 7 && y > 0 {
            Some(2)
        } else if cy >= 121 && y + 128 < height {
            Some(3)
        } else {
            None
        };
        if let Some(dir) = dir {
            self.story.set(0xc91d, dir);
            self.story.set(0xc91e, 0);
            self.story.set(0xc91f, 0);
            self.story.set(0xf601, 1);
            self.story.set(0xc8eb, self.story.get(0xc8eb) | 4);
        }
    }
}
