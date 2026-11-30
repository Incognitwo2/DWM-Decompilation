//! Early field rooms, NPC placements and doors read from the original ROM.
#![forbid(unsafe_code)]
use crate::{data::*, game::*};
impl Game {
    pub fn rom_location(&self) -> Option<&'static RomRoom> {
        self.rom_room
            .and_then(|id| ROM_ROOMS.iter().find(|r| r.id == id))
    }
    pub fn rom_screen(&self, x: i32, y: i32) -> Option<&'static RomScreen> {
        if x < 0 || y < 0 {
            return None;
        }
        self.selected_rom_screen((y / 8 * 4 + x / 10) as usize)
    }
    pub fn rom_walkable(&self, x: i32, y: i32) -> bool {
        let Some(room) = self.rom_location() else {
            return false;
        };
        if x < 0 || y < 0 || x >= room.width || y >= room.height {
            return false;
        }
        let Some(screen) = self.rom_screen(x, y) else {
            return false;
        };
        let (lx, ly) = (x % 10, y % 8);
        // A few initial-state soldiers occupy doors. Native early-room travel
        // allows these decoded exits while their original event scripts await translation.
        if !self.story.enabled && screen.exits.iter().any(|e| e.x == lx && e.y == ly) {
            return true;
        }
        screen.collision[(ly * 10 + lx) as usize]
            && if self.story.enabled {
                !self.story.actors.iter().any(|n| {
                    !n.hidden
                        && n.sprite != 0x4d
                        && n.x.div_euclid(16) == x
                        && n.y.div_euclid(16) == y
                })
            } else {
                !screen
                    .npcs
                    .iter()
                    .any(|n| n.typ & 0x40 == 0 && n.x == lx && n.y == ly)
            }
    }
    /// ROM0 $1E31 samples the actual 8x8 background tile at the probe point.
    /// A 16x16 cell's bottom-right sample is only suitable for route planning.
    pub fn rom_probe_walkable(&self, x: i32, y: i32) -> bool {
        let Some(room) = self.rom_location() else {
            return false;
        };
        if x < 0 || y < 0 || x >= room.width * 16 || y >= room.height * 16 {
            return false;
        }
        // `$1E59`-`$1E88`: with `C8EB` bit 2 (scrolling) or a probe outside
        // the visible 160x128 screen at `FFB7`/`FFBB`, the class is `$0F`, so
        // a step across a screen edge is never blocked by the next screen.
        let (cx, cy) = self.camera_position();
        if self.story.get(0xc8eb) & 4 != 0
            || !(0..160).contains(&(x - cx))
            || !(0..128).contains(&(y - cy))
        {
            return true;
        }
        let Some(screen) = self.rom_screen(x / 16, y / 16) else {
            return false;
        };
        let index = (y % 128 / 8 * 32 + x % 160 / 8) as usize;
        let tile = if self.story.enabled && screen.index == self.story.screen {
            self.story
                .memory
                .get(&(0xe000 + index as u16))
                .copied()
                .unwrap_or(screen.layout[index])
        } else {
            screen.layout[index]
        };
        tile >= room.threshold
    }
    pub fn visit_rom_room(&mut self, id: usize, x: i32, y: i32) {
        if let Some(room) = ROM_ROOMS.iter().find(|r| r.id == id) {
            self.reset_walking();
            // `$01:$4234`: loading a map clears StepGuard and Repellent.
            self.story.set(0xc93e, 0);
            self.story.set(0xc968, id as u8);
            self.rom_room = Some(id);
            self.play_music(self.rom_map_music(false, id));
            self.scene = Scene::Farm;
            self.return_scene = Scene::Farm;
            self.player_x = x.clamp(0, room.width - 1);
            self.player_y = y.clamp(0, room.height - 1);
            self.seed_follower_path();
            self.reset_camera();
            self.status = format!("{}  ENTER TALK  R FARM", room.name);
            if self.story.enabled {
                self.story.hero.hidden = false;
                self.reset_field_palette();
                self.refresh_story_actors();
                self.start_rom_script(0);
                self.start_rom_fade(0xfd);
            }
        }
    }
    /// Lines the party up behind Terry on arrival, stopping at the first cell
    /// behind that cannot be walked (followers there share the last cell).
    pub(crate) fn seed_follower_path(&mut self) {
        let (dx, dy) = self.player_facing;
        let mut at = (self.player_x, self.player_y);
        self.follower_path = (0..3)
            .map(|_| {
                let behind = (at.0 - dx, at.1 - dy);
                if self.walkable(behind.0, behind.1) {
                    at = behind;
                }
                at
            })
            .collect();
    }
    /// A pixel trail (newest first, one entry per pixel moved) leading from
    /// Terry back through `follower_path`, so followers keep their places
    /// when the walker restarts after a room change or a scripted move.
    pub(crate) fn follower_trail(&self, from: (i32, i32)) -> Vec<(i32, i32)> {
        let mut trail = Vec::with_capacity(48);
        let mut at = from;
        for &(x, y) in &self.follower_path {
            let target = (x * 16, y * 16);
            for k in 1..=16 {
                trail.push((
                    at.0 + (target.0 - at.0) * k / 16,
                    at.1 + (target.1 - at.1) * k / 16,
                ));
            }
            at = target;
        }
        trail
    }
    fn follow_rom_exit(&mut self, x: i32, y: i32) -> bool {
        let Some(screen) = self.rom_screen(x, y) else {
            return false;
        };
        let Some(exit) = screen.exits.iter().find(|e| e.x == x % 10 && e.y == y % 8) else {
            return false;
        };
        if exit.gate == 1 && exit.destination < GATE_FLOOR_CONFIGS.len() {
            if self.story.enabled {
                self.queue_rom_warp(exit.destination, 0, 0, 1);
            } else {
                self.enter_gate(exit.destination);
            }
            return true;
        }
        if exit.gate == 0x80 {
            self.resume_gate_dive();
            return true;
        }
        if exit.gate == 0 && ROM_ROOMS.iter().any(|r| r.id == exit.destination) {
            let index = exit.screen & 15;
            let nx = i32::from(index % 4) * 10 + i32::from(exit.spawn_x);
            let ny = i32::from(index / 4) * 8
                + i32::from(exit.spawn_y)
                + i32::from(exit.screen & 128 != 0);
            if self.story.enabled {
                self.queue_rom_warp(exit.destination, nx, ny, 0);
            } else {
                self.visit_rom_room(exit.destination, nx, ny);
            }
            self.save_game();
            return true;
        }
        self.status = "THIS DESTINATION IS NOT OPEN YET.".into();
        self.battle_message = "This destination is not open yet.".into();
        self.return_scene = Scene::Farm;
        self.scene = Scene::Message;
        true
    }
    pub fn move_rom_field(&mut self, dx: i32, dy: i32) {
        self.player_facing = (dx, dy);
        let (x, y) = (self.player_x + dx, self.player_y + dy);
        if !self.rom_walkable(x, y) {
            return;
        }
        self.commit_rom_step(dx, dy);
    }
    /// Commit a cell entry after the pixel walker has checked its ROM probe.
    pub(crate) fn commit_rom_step(&mut self, dx: i32, dy: i32) {
        let (x, y) = (self.player_x + dx, self.player_y + dy);
        self.follower_path.insert(0, (self.player_x, self.player_y));
        self.follower_path.truncate(3);
        self.player_x = x;
        self.player_y = y;
        self.walk_frame = !self.walk_frame;
        if self.story.enabled {
            self.story.hero.x = x * 16;
            self.story.hero.y = y * 16;
            self.story.hero.facing = match (dx, dy) {
                (0, 1) => 0,
                (-1, 0) => 1,
                (0, -1) => 2,
                _ => 3,
            };
            if self.follow_rom_exit(x, y) {
                return;
            }
            let index = (y / 8 * 4 + x / 10) as usize;
            if index != self.story.screen {
                if self.camera_scrolling() {
                    return;
                }
                self.refresh_story_actors();
                self.start_rom_script(0);
                return;
            }
            if let Some(spot) = self.rom_screen(x, y).and_then(|s| {
                s.spots
                    .iter()
                    .find(|s| s.typ == 0x90 && s.x == x % 10 && s.y == y % 8)
            }) {
                self.start_rom_script(spot.script as usize);
                return;
            }
            self.authored_gate_step(x, y);
        } else if !self.follow_rom_exit(x, y) {
            if (x / 10, y / 8) != ((x - dx) / 10, (y - dy) / 8) {
                return;
            }
            self.authored_gate_step(x, y);
        }
    }
    pub fn interact_rom_field(&mut self) {
        if self.story.enabled {
            let (dx, dy) = self.player_facing;
            let (x, y) = (self.player_x + dx, self.player_y + dy);
            if let Some(id) = self
                .story
                .actors
                .iter()
                .position(|n| !n.hidden && n.x.div_euclid(16) == x && n.y.div_euclid(16) == y)
            {
                let script = self.story.actors[id].script;
                if script != 255 {
                    self.story.actors[id].facing = match (dx, dy) {
                        (0, 1) => 2,
                        (-1, 0) => 3,
                        (0, -1) => 0,
                        _ => 1,
                    };
                    self.start_rom_script(script as usize);
                }
                return;
            }
            for (xx, yy) in [(self.player_x, self.player_y), (x, y)] {
                if let Some(spot) = self.rom_screen(xx, yy).and_then(|s| {
                    s.spots
                        .iter()
                        .find(|s| s.typ & 0xf0 == 0x80 && s.x == xx % 10 && s.y == yy % 8)
                }) {
                    self.start_rom_script(spot.script as usize);
                    return;
                }
            }
            self.open_field_menu();
            return;
        }
        let (dx, dy) = self.player_facing;
        let (x, y) = (self.player_x + dx, self.player_y + dy);
        let npc = self
            .rom_screen(x, y)
            .and_then(|s| s.npcs.iter().find(|n| n.x == x % 10 && n.y == y % 8));
        if npc.is_some() {
            if self.rom_room == Some(48) {
                self.start_battle(Some(GATE_BOSS_ENCOUNTERS[0].fight_eid), true);
                self.open_encounter(false);
                self.save_game();
                return;
            }
            if matches!(self.rom_room, Some(0 | 4)) {
                for m in &mut self.party {
                    m.hp = m.stats.hp;
                    m.mp = m.stats.mp;
                    m.ailments = Ailments::NONE;
                    m.reset_battle();
                }
                self.battle_message="YOUR MONSTERS REST. HP AND MP ARE RESTORED. R OPENS FARM STORAGE. B OPENS BREEDING.".into();
            } else {
                self.battle_message="WELCOME TO GREAT TREE. THE ROOM OF BEGINNING IS IN THE GATE HALL. PRESS ENTER IN THE HALL TO VISIT IT.".into();
            }
            self.return_scene = Scene::Farm;
            self.scene = Scene::Message;
            self.save_game();
        } else if self.rom_room == Some(3) {
            self.visit_rom_room(35, 7, 6);
            self.save_game();
        } else if self.rom_room == Some(35) && self.adjacent(8, 2) {
            self.enter_dungeon();
        } else if !self.follow_rom_exit(self.player_x, self.player_y) {
            self.open_field_menu();
        }
    }
}
