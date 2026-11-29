//! The field-to-battle wipe, bank `$13:$7366` (`C8EB` bit 6, states in
//! `C905`): jingle `$4B` (`$4D` in authored rooms `$30` and up), one of
//! three tile wipes picked by `C899 % 3`, a wait for the jingle (`$779F`),
//! a `$1688` fade to white, then battle mode (`C88A` = 2), which fades in.
//! The fades only run in story mode, where the port draws them.
#![forbid(unsafe_code)]
use crate::{audio::AudioEvent, data::ROM_JINGLE_FRAMES, game::*};

/// A wipe in progress; the battle's own scenes resume when it ends.
#[derive(Clone, Debug)]
pub struct EncounterWipe {
    pub pattern: u8,
    pub frame: u32,
    jingle: u32,
    music: u8,
    /// `$13:$7402` faded to white (story mode, where fades are drawn).
    faded: bool,
    scene: Scene,
    return_scene: Scene,
}

/// Black tile `$E6` at (column, row), drawn on wipe frame `frame`.
type Tile = ((i32, i32), u32);

/// `$777F`/`$7788`: an offset into the 32×32 BG map, wrapped like the ROM's.
fn tile(offset: i32, frame: u32) -> Tile {
    let offset = offset.rem_euclid(0x400);
    ((offset & 31, offset >> 5), frame)
}

/// `$7420`: twenty frames of interleaved stripes, even rows from the left
/// and odd rows from the right.
fn stripes() -> Vec<Tile> {
    (0..20)
        .flat_map(|k: i32| {
            (0..9).flat_map(move |r| {
                [
                    tile(r * 0x40 + k, k as u32),
                    tile(0x20 + r * 0x40 + 0x13 - k, k as u32),
                ]
            })
        })
        .collect()
}

/// `$7486`: a spiral in from the bottom-right corner, then out from the
/// middle, six tiles a frame (`$B4` tiles each half).
fn spiral() -> Vec<Tile> {
    const UP: i32 = -0x20;
    const LEFT: i32 = -1;
    const DOWN: i32 = 0x20;
    const RIGHT: i32 = 1;
    // Each half's direction changes at these `C908` counts.
    let inward: [(u8, i32); 18] = [
        (0x11, UP),
        (0x23, LEFT),
        (0x33, DOWN),
        (0x43, RIGHT),
        (0x51, UP),
        (0x5f, LEFT),
        (0x6b, DOWN),
        (0x77, RIGHT),
        (0x81, UP),
        (0x8b, LEFT),
        (0x93, DOWN),
        (0x9b, RIGHT),
        (0xa1, UP),
        (0xa7, LEFT),
        (0xab, DOWN),
        (0xaf, RIGHT),
        (0xb1, UP),
        (0xb4, LEFT),
    ];
    let outward: [(u8, i32); 18] = [
        (0x02, LEFT),
        (0x04, UP),
        (0x08, RIGHT),
        (0x0c, DOWN),
        (0x12, LEFT),
        (0x18, UP),
        (0x20, RIGHT),
        (0x28, DOWN),
        (0x32, LEFT),
        (0x3c, UP),
        (0x48, RIGHT),
        (0x54, DOWN),
        (0x62, LEFT),
        (0x70, UP),
        (0x80, RIGHT),
        (0x90, DOWN),
        (0xa2, LEFT),
        (0xb4, UP),
    ];
    let mut tiles = Vec::new();
    let mut at = 0;
    for (half, (start, steps)) in [(0x233, inward), (0x12a, outward)].into_iter().enumerate() {
        for count in 0..0xb4u8 {
            let step = steps
                .iter()
                .find(|&&(end, _)| count < end)
                .map_or(UP, |s| s.1);
            // `$7537`/`$755C` restart the cursor at each half's first tile.
            if count == 0 {
                at = start;
            }
            let n = half as u32 * 0xb4 + u32::from(count);
            tiles.push(tile(at, n / 6));
            at += step;
        }
    }
    tiles
}

/// `$75D7`: nine rings closing in, one every other frame.
fn rings() -> Vec<Tile> {
    let mut tiles = Vec::new();
    for i in 0..9i32 {
        let (w, h) = (20 - 2 * i, 18 - 2 * i);
        for y in i..i + h {
            for x in i..i + w {
                if y == i || y == i + h - 1 || x == i || x == i + w - 1 {
                    tiles.push(tile(y * 0x20 + x, 2 * i as u32));
                }
            }
        }
    }
    tiles
}

impl EncounterWipe {
    /// Every black tile of the pattern with the frame it appears on.
    pub fn tiles(&self) -> Vec<Tile> {
        match self.pattern {
            0 => stripes(),
            1 => spiral(),
            _ => rings(),
        }
    }
    /// Frames until the last tile is down.
    pub fn length(&self) -> u32 {
        self.tiles().iter().map(|t| t.1 + 1).max().unwrap_or(0)
    }
    /// The visible black tiles (columns 0-19, rows 0-17) so far.
    pub fn covered(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        self.tiles()
            .into_iter()
            .filter(|&((x, y), f)| f < self.frame && x < 20 && y < 18)
            .map(|t| t.0)
    }
}

impl Game {
    /// Hands a battle just set up on `field` to the wipe: the field stays on
    /// screen and the battle's scene and music wait until the wipe ends.
    pub fn begin_encounter_wipe(&mut self, field: Scene) {
        // `$13:$7370`: `C969` = 0 marks a map (not a maze floor), `C968` its id.
        let jingle = if self.story.get(0xc969) == 0 && self.story.get(0xc968) >= 0x30 {
            0x4d
        } else {
            0x4b
        };
        let pattern = (self.rng.word() as u8) % 3;
        // The battle's own music request waits for the hand-over.
        let music = self
            .audio_events
            .iter()
            .rev()
            .find_map(|e| match e {
                AudioEvent::Music(id) => Some(*id),
                _ => None,
            })
            .unwrap_or(0x27);
        self.encounter_wipe = Some(EncounterWipe {
            pattern,
            frame: 0,
            jingle: u32::from(ROM_JINGLE_FRAMES[jingle]),
            music,
            faded: false,
            scene: self.scene,
            return_scene: self.return_scene,
        });
        self.scene = field;
        self.audio_events
            .retain(|e| !matches!(e, AudioEvent::Music(_)));
        self.story.set(0xc8b5, 0);
        self.play_music(jingle as u8);
    }
    /// One frame of the wipe; true while it runs. `$779F` holds the last
    /// state until the jingle ends.
    pub fn tick_encounter_wipe(&mut self) -> bool {
        let Some(w) = self.encounter_wipe.as_mut() else {
            return false;
        };
        w.frame += 1;
        let (frame, done) = (w.frame, w.length().max(w.jingle));
        if frame <= done {
            return true;
        }
        // `$13:$7402`: `$1688` fades the black screen to white, and the
        // battle (`$51:$4033`) fades in from it.
        if self.story.enabled {
            if !w.faded {
                w.faded = true;
                self.start_rom_fade(4);
                return true;
            }
            if self.step_rom_fade() {
                return true;
            }
        }
        let w = self.encounter_wipe.take().expect("wipe");
        self.scene = w.scene;
        self.return_scene = w.return_scene;
        self.play_music(w.music);
        if self.story.enabled {
            self.start_rom_fade(0xfc);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wipe(pattern: u8) -> EncounterWipe {
        EncounterWipe {
            pattern,
            frame: 0,
            jingle: 0,
            music: 0,
            faded: false,
            scene: Scene::Battle,
            return_scene: Scene::Battle,
        }
    }
    #[test]
    fn every_pattern_blacks_out_the_whole_screen() {
        // Stripes take 20 frames, the spiral 360 tiles at six a frame and
        // the rings nine draws two frames apart.
        for (pattern, frames) in [(0, 20), (1, 60), (2, 17)] {
            let mut w = wipe(pattern);
            assert_eq!(w.length(), frames, "pattern {pattern}");
            w.frame = frames;
            let covered: std::collections::HashSet<_> = w.covered().collect();
            assert_eq!(covered.len(), 20 * 18, "pattern {pattern}");
            w.frame = 1;
            assert!(w.covered().count() < 20 * 18 / 2);
        }
    }
    #[test]
    fn the_spiral_starts_bottom_right_and_its_second_half_in_the_middle() {
        let tiles = spiral();
        assert_eq!(tiles[0], ((19, 17), 0));
        assert_eq!(tiles[0xb4], ((10, 9), 30));
    }
}
