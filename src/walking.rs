//! Original field stepping: $01:$4F70/$5277. Input and collision are
//! sampled at cell centers; the 8.8 velocity is $00C0 pixels per VBlank.
#![forbid(unsafe_code)]
use crate::{
    data::{ROM_HERO_IDLE, ROM_HERO_WALK},
    game::*,
};

fn direction_code(direction: Option<(i32, i32)>) -> u8 {
    match direction {
        Some((0, 1)) => 1,
        Some((-1, 0)) => 2,
        Some((0, -1)) => 3,
        Some((1, 0)) => 4,
        _ => 0,
    }
}
fn direction_from(code: u8) -> Option<(i32, i32)> {
    match code {
        1 => Some((0, 1)),
        2 => Some((-1, 0)),
        3 => Some((0, -1)),
        4 => Some((1, 0)),
        _ => None,
    }
}
#[derive(Clone, Debug)]
pub struct Walking {
    pub x: i32,
    pub y: i32,
    pub trail: Vec<(i32, i32)>,
    cell: (i32, i32),
    room: Option<usize>,
    dungeon: bool,
    depth: i32,
    frames: u32,
    direction: Option<(i32, i32)>,
    step: Option<(i32, i32)>,
    turn_wait: u8,
    /// A conveyor step (`$FF90` bits 0-1): 256 instead of 192 per frame.
    slide: bool,
}
impl Walking {
    fn animate(&mut self, direction: Option<(i32, i32)>) -> bool {
        if self.direction != direction {
            self.frames = 0;
            self.direction = direction;
        }
        let sequence = if direction.is_some() {
            ROM_HERO_WALK
        } else {
            ROM_HERO_IDLE
        };
        let first = u32::from(sequence[0][1]) + 1;
        // The terminator takes one update before the engine restarts, holding
        // the last pose for that tick ($02:$4057/$401E).
        let period = first + u32::from(sequence[1][1]) + 2;
        let index = usize::from(self.frames % period >= first);
        self.frames = self.frames.wrapping_add(1);
        sequence[index][0] & 1 != 0
    }
}
impl Game {
    pub fn field_control_available(&self) -> bool {
        self.field_timing_available() && !self.camera_scrolling()
    }
    fn field_timing_available(&self) -> bool {
        matches!(self.scene, Scene::Farm | Scene::Dungeon)
            && (!self.story.enabled
                || (!self.story.active
                    && self.story.pages.is_empty()
                    && !self.story.naming
                    && self.story.get(0xc850) == 0
                    && self.story.get(0xf310) == 0))
    }
    pub fn walking_in_progress(&self) -> bool {
        self.walking.as_ref().is_some_and(|w| w.step.is_some()) || self.story.get(0xf408) != 0
    }
    /// ROM0 $1E31, sampled only when beginning a step. The coordinates
    /// are sprite origins, eight pixels before the original center registers.
    pub fn can_walk_from(&self, x: i32, y: i32, dx: i32, dy: i32) -> bool {
        if dx.abs() + dy.abs() != 1 {
            return false;
        }
        let (qx, qy) = (x + 8 + dx * 16, y + 8 + dy * 16);
        if self.scene == Scene::Farm && self.rom_room.is_some() {
            self.rom_probe_walkable(qx, qy)
                && !self.story.actors.iter().any(|n| {
                    !n.hidden
                        && n.sprite != 0x4d
                        && qx >= n.x
                        && qx < n.x + 16
                        && qy >= n.y
                        && qy < n.y + 16
                })
        } else {
            self.walkable(qx.div_euclid(16), qy.div_euclid(16))
        }
    }
    fn walking_matches(&self, w: &Walking) -> bool {
        w.cell == (self.player_x, self.player_y)
            && w.room == self.rom_room
            && w.depth == self.dungeon_depth
            && w.dungeon == self.in_dungeon()
            && (!self.story.enabled
                || w.dungeon
                || (self.story.hero.x, self.story.hero.y)
                    == (w.x.div_euclid(256), w.y.div_euclid(256)))
    }
    fn saved_walk_position(&self) -> Option<(i32, i32)> {
        if self.story.get(0xf406) != 1 {
            return None;
        }
        let x = i32::from(u16::from_le_bytes([
            self.story.get(0xf402),
            self.story.get(0xf403),
        ]));
        let y = i32::from(u16::from_le_bytes([
            self.story.get(0xf404),
            self.story.get(0xf405),
        ]));
        let (cx, cy) = (self.player_x * 16, self.player_y * 16);
        let valid = if let Some((dx, dy)) = direction_from(self.story.get(0xf408)) {
            (x - cx) * dx + (y - cy) * dy >= 0 && (x - cx).abs() + (y - cy).abs() <= 16
        } else {
            ((x + 8) / 16, (y + 8) / 16) == (self.player_x, self.player_y)
        };
        (valid
            && (!self.story.enabled
                || self.in_dungeon()
                || (x, y) == (self.story.hero.x, self.story.hero.y)))
            .then_some((x, y))
    }
    pub fn field_position(&self) -> (i32, i32) {
        if let Some(w) = self.walking.as_ref().filter(|w| self.walking_matches(w)) {
            return (w.x.div_euclid(256), w.y.div_euclid(256));
        }
        if self.story.enabled && self.story.active && !self.in_dungeon() {
            return (self.story.hero.x, self.story.hero.y);
        }
        if let Some(p) = self.saved_walk_position() {
            return p;
        }
        if self.story.enabled && !self.in_dungeon() {
            (self.story.hero.x, self.story.hero.y)
        } else {
            (self.player_x * 16, self.player_y * 16)
        }
    }
    pub fn walking_trail(&self) -> Option<&[(i32, i32)]> {
        self.walking
            .as_ref()
            .filter(|w| self.walking_matches(w))
            .map(|w| w.trail.as_slice())
    }
    pub fn reset_walking(&mut self) {
        self.walking = None;
        for a in [
            0xf400, 0xf401, 0xf406, 0xf407, 0xf408, 0xf409, 0xf40a, 0xf40b, 0xf40c,
        ] {
            self.story.set(a, 0);
        }
    }
    fn store_walking(&mut self, w: Walking) {
        let (x, y) = (w.x.div_euclid(256), w.y.div_euclid(256));
        if self.story.enabled && !w.dungeon {
            self.story.hero.x = x;
            self.story.hero.y = y;
        }
        self.story.set(0xf400, w.x.rem_euclid(256) as u8);
        self.story.set(0xf401, w.y.rem_euclid(256) as u8);
        for (i, b) in (x as u16)
            .to_le_bytes()
            .into_iter()
            .chain((y as u16).to_le_bytes())
            .enumerate()
        {
            self.story.set(0xf402 + i as u16, b);
        }
        self.story.set(0xf406, 1);
        self.story.set(0xf407, w.turn_wait);
        self.story.set(0xf408, direction_code(w.step));
        self.story.set(0xf409, direction_code(w.direction));
        self.story.set(0xf40a, w.frames as u8);
        self.story.set(0xf40b, (w.frames >> 8) as u8);
        self.story.set(0xf40c, u8::from(w.slide));
        self.walking = Some(w);
    }
    /// Finish the current cell even after release; direction changes take
    /// effect at the next center. Rechecking art mid-step traps carpet walkers.
    pub fn tick_walking(&mut self, input: Option<(i32, i32)>) {
        if self.encounter_wipe.is_some() {
            return;
        }
        // Back in control on the field: no battle screen is left to fade.
        if matches!(self.scene, Scene::Farm | Scene::Dungeon)
            && self.story.get(crate::story::BATTLE_SCREEN) == 1
        {
            self.story.set(crate::story::BATTLE_SCREEN, 0);
        }
        // Gate NPC scripts run on the Dungeon scene (see src/npc.rs).
        if self.scene == Scene::Dungeon && self.gate_script_running() {
            self.tick_gate_script();
            return;
        }
        if !self.field_timing_available() {
            return;
        }
        if self.scene == Scene::Dungeon {
            self.tick_gate_npc();
            self.tick_floor_objects();
        }
        if self
            .walking
            .as_ref()
            .is_some_and(|w| !self.walking_matches(w))
        {
            self.reset_walking();
        }
        if self.walking.is_none()
            && self
                .follower_path
                .first()
                .is_none_or(|&(x, y)| (x - self.player_x).abs() + (y - self.player_y).abs() > 1)
        {
            self.seed_follower_path();
        }
        let mut w = self.walking.take().unwrap_or_else(|| {
            let (x, y) = self.field_position();
            Walking {
                x: x * 256 + i32::from(self.story.get(0xf400)),
                y: y * 256 + i32::from(self.story.get(0xf401)),
                trail: self.follower_trail((x, y)),
                cell: (self.player_x, self.player_y),
                room: self.rom_room,
                dungeon: self.scene == Scene::Dungeon,
                depth: self.dungeon_depth,
                frames: u32::from(u16::from_le_bytes([
                    self.story.get(0xf40a),
                    self.story.get(0xf40b),
                ])),
                direction: direction_from(self.story.get(0xf409)),
                step: direction_from(self.story.get(0xf408)),
                turn_wait: self.story.get(0xf407),
                slide: self.story.get(0xf40c) != 0,
            }
        });
        if self.camera_scrolling() && w.step.is_none() {
            self.store_walking(w);
            return;
        }
        if w.turn_wait != 0 {
            w.turn_wait -= 1;
            self.store_walking(w);
            return;
        }
        // A belt carries Terry regardless of input; a blocked cell ends it.
        if w.step.is_none() {
            w.slide = false;
        }
        if w.step.is_none()
            && let Some((dx, dy)) = self.conveyor_at(w.cell.0, w.cell.1)
            && self.walkable_bounds(w.cell.0 + dx, w.cell.1 + dy)
            && self.can_walk_from(w.cell.0 * 16, w.cell.1 * 16, dx, dy)
        {
            w.x = w.cell.0 * 4096 + w.x.rem_euclid(256);
            w.y = w.cell.1 * 4096 + w.y.rem_euclid(256);
            w.step = Some((dx, dy));
            w.slide = true;
        }
        if w.step.is_none() {
            let Some((dx, dy)) = input.filter(|&(x, y)| x.abs() + y.abs() == 1) else {
                self.walk_frame = w.animate(None);
                self.store_walking(w);
                return;
            };
            self.walk_frame = w.animate(Some((dx, dy)));
            if self.player_facing != (dx, dy) {
                self.player_facing = (dx, dy);
                if self.story.enabled {
                    self.story.hero.facing = usize::from(direction_code(Some((dx, dy))) - 1);
                }
                // $01:$500A: five ticks on a turn, including this one.
                w.turn_wait = 4;
                self.store_walking(w);
                return;
            }
            let (tx, ty) = (w.cell.0 + dx, w.cell.1 + dy);
            if !self.walkable_bounds(tx, ty)
                || !self.can_walk_from(w.cell.0 * 16, w.cell.1 * 16, dx, dy)
            {
                self.store_walking(w);
                return;
            }
            // Adopt centered coordinates from saves written by the former
            // free-pixel implementation before starting a new original step.
            w.x = w.cell.0 * 4096 + w.x.rem_euclid(256);
            w.y = w.cell.1 * 4096 + w.y.rem_euclid(256);
            w.step = Some((dx, dy));
        } else if !w.slide {
            self.walk_frame = w.animate(w.step);
        }
        let (dx, dy) = w.step.unwrap();
        // $01:$5277 applies the velocity twice during a pane transition.
        for _ in 0..if self.camera_scrolling() { 2 } else { 1 } {
            let (oldx, oldy) = (w.x.div_euclid(256), w.y.div_euclid(256));
            let speed = if w.slide { 256 } else { 192 };
            w.x += dx * speed;
            w.y += dy * speed;
            let (px, py) = (w.x.div_euclid(256), w.y.div_euclid(256));
            if (px, py) != (oldx, oldy) {
                w.trail.insert(0, (oldx, oldy));
                w.trail.truncate(48);
            }
            let target = (w.cell.0 * 16 + dx * 16, w.cell.1 * 16 + dy * 16);
            if (px, py) == target {
                w.step = None;
                let frame = self.walk_frame;
                if w.dungeon || self.rom_room.is_none() {
                    self.move_player(dx, dy);
                } else {
                    self.commit_rom_step(dx, dy);
                }
                self.walk_frame = frame;
                if self.rom_room != w.room
                    || self.dungeon_depth != w.depth
                    || !(if w.dungeon {
                        self.in_dungeon()
                    } else {
                        self.scene == Scene::Farm
                    })
                {
                    self.reset_walking();
                    return;
                }
                w.cell = (self.player_x, self.player_y);
                break;
            } else if (px, py) == (w.cell.0 * 16, w.cell.1 * 16) {
                // $01:$534C: the first fractional-only tick still has an
                // aligned integer coordinate, so its velocity is cleared too.
                w.step = None;
                break;
            }
        }
        self.store_walking(w);
    }
    fn walkable_bounds(&self, x: i32, y: i32) -> bool {
        let (width, height) = if self.scene == Scene::Dungeon {
            (
                self.dungeon_map[0].len() as i32,
                self.dungeon_map.len() as i32,
            )
        } else {
            self.rom_location()
                .map(|r| (r.width, r.height))
                .unwrap_or((10, 8))
        };
        x >= 0 && y >= 0 && x < width && y < height
    }
}
