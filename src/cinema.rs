//! The cinemas `$3E` starts: mode 3 runs a bank `$02` scene (`C88B` 0 the
//! Starry Night victory, 1 the starry sky, 3 GreatTree's tremor), mode 4 a
//! bank `$5F` one (0 the staff roll, 1 the save prompt). `F7B0` holds the
//! port's scene: 1, 2 and 4 for mode 3 scenes 0, 1 and 3, 3 for the staff
//! roll and 5 for the save prompt; `F7B1`/`F7B2` count its frames.
#![forbid(unsafe_code)]
use crate::{
    data::{
        ROM_CINEMA_SAVE_PROMPT, ROM_CINEMA_STARRY, ROM_CINEMA_TREMOR, ROM_CINEMA_VICTORY,
        ROM_SPARKLE_ANIMS,
    },
    game::*,
};

/// A recording of a cinema's own routines (tools/cinema_recorder.py): both
/// VRAM banks, the BG and OBJ palette buffers (`C797`, `C7D7`), the starting
/// scroll and LCDC, then one record per frame the mode's routine ran.
#[derive(Clone, Copy)]
pub struct Recording(pub &'static [u8]);
const VRAM: usize = 0x2000;
const START: usize = 2 * VRAM + 128;
const FRAMES: usize = START + 3;
const SOUND: u8 = 1;
const MUSIC: u8 = 2;
const FADE: u8 = 3;
const END: u8 = 4;

/// One frame: the scroll (`FFB7`/`FFBB`), LCDC (`C8A1`), the OAM entries
/// in use (Y, X, tile, attributes), the VRAM bytes written as (offset from
/// `$8000`, low, high... value) triples and the (kind, value) requests.
#[derive(Clone, Copy)]
pub struct CinemaFrame {
    pub scx: u8,
    pub scy: u8,
    pub lcdc: u8,
    pub oam: &'static [u8],
    pub writes: &'static [u8],
    pub events: &'static [u8],
}

impl Recording {
    pub fn vram(self, bank: usize) -> &'static [u8] {
        &self.0[bank * VRAM..(bank + 1) * VRAM]
    }
    pub fn bg_palettes(self) -> &'static [u8] {
        &self.0[2 * VRAM..2 * VRAM + 64]
    }
    pub fn obj_palettes(self) -> &'static [u8] {
        &self.0[2 * VRAM + 64..START]
    }
    /// The setup's scroll and LCDC, shown before the first frame runs.
    pub fn start(self) -> (u8, u8, u8) {
        (self.0[START], self.0[START + 1], self.0[START + 2])
    }
    pub fn len(self) -> usize {
        usize::from(u16::from_le_bytes([self.0[FRAMES], self.0[FRAMES + 1]]))
    }
    pub fn is_empty(self) -> bool {
        self.len() == 0
    }
    pub fn frames(self) -> impl Iterator<Item = CinemaFrame> {
        let data = self.0;
        let mut at = FRAMES + 2;
        (0..self.len()).map(move |_| {
            let (scx, scy, lcdc) = (data[at], data[at + 1], data[at + 2]);
            let entries = usize::from(data[at + 3]);
            at += 4;
            let oam = &data[at..at + 4 * entries];
            at += 4 * entries;
            let count = usize::from(u16::from_le_bytes([data[at], data[at + 1]]));
            at += 2;
            let writes = &data[at..at + 3 * count];
            at += 3 * count;
            let events = usize::from(data[at]);
            let requests = &data[at + 1..at + 1 + 2 * events];
            at += 1 + 2 * events;
            CinemaFrame {
                scx,
                scy,
                lcdc,
                oam,
                writes,
                events: requests,
            }
        })
    }
}

impl Game {
    /// The recording behind the current cinema, if it has one.
    pub fn cinema_recording(&self) -> Option<Recording> {
        if self.scene != Scene::StoryCinema {
            return None;
        }
        Some(Recording(match self.story.get(0xf7b0) {
            1 => ROM_CINEMA_VICTORY,
            2 => ROM_CINEMA_STARRY,
            4 => ROM_CINEMA_TREMOR,
            5 => ROM_CINEMA_SAVE_PROMPT,
            _ => return None,
        }))
    }
    /// Frames of the cinema run so far (`F7B1`/`F7B2`).
    pub fn cinema_frame(&self) -> u16 {
        u16::from_le_bytes([self.story.get(0xf7b1), self.story.get(0xf7b2)])
    }
    fn set_cinema_frame(&mut self, frame: u16) {
        let [lo, hi] = frame.to_le_bytes();
        self.story.set(0xf7b1, lo);
        self.story.set(0xf7b2, hi);
    }
    /// ROM0 `$046B` → `$04FB`: a mode 3 scene's routine runs once a frame,
    /// also during a fade-in, but not while a fade-out runs. The port replays
    /// what it did on that frame and passes its requests on.
    pub(crate) fn tick_recorded_cinema(&mut self) {
        let mode = self.story.get(0xf7b0);
        if !matches!(mode, 1 | 2 | 4) {
            return;
        }
        let fade = self.story.get(0xc850);
        if fade != 0 && fade & 0x80 == 0 {
            return;
        }
        let Some(recording) = self.cinema_recording() else {
            return;
        };
        let frame = self.cinema_frame();
        let mut ended = true;
        if let Some(record) = recording.frames().nth(usize::from(frame)) {
            ended = false;
            for request in record.events.chunks(2) {
                match request[0] {
                    SOUND => self.play_sound(request[1]),
                    MUSIC => self.play_music(request[1]),
                    FADE => self.start_rom_fade(request[1]),
                    END => ended = true,
                    _ => {}
                }
            }
            self.set_cinema_frame(frame + 1);
        }
        if ended {
            self.end_story_cinema(mode);
        }
    }
    pub fn tick_story_cinema(&mut self) {
        match self.story.get(0xf7b0) {
            3 => {
                let tick = self.cinema_frame().saturating_add(1);
                self.set_cinema_frame(tick);
                if self.tick_staff_roll(tick) {
                    self.end_story_cinema(3);
                }
            }
            5 => self.tick_save_prompt(),
            _ => {}
        }
    }
    /// The mode switch back to the field (`C88A` = 1, `C88B` = 0).
    fn end_story_cinema(&mut self, mode: u8) {
        self.story.set(0xf7b0, 0);
        self.story.set(0xfff1, 0);
        self.story.set(0xc88a, 1);
        self.story.set(0xc88b, 0);
        self.set_cinema_frame(0);
        self.scene = Scene::Farm;
        if mode == 2 {
            // $02:$5D92: room 4, center ($00F8,$0038), without the party.
            self.stash_party();
            self.visit_rom_room(4, 15, 3);
        } else if mode == 3 {
            self.visit_rom_room(47, 3, 12);
        } else {
            // `$5BD5`/`$5F89` set `C8EA` bit 7: the suspended field event
            // carries on.
            self.start_rom_fade(0xfd);
        }
        self.save_game();
    }
    /// `$5F:$40F7` scene 1 (`$41DA`), state `C0D8`; it waits out every fade.
    /// State 0 prints "...TO BE CONTINUED" into the box the setup drew, state
    /// 1 clears `C88F`, state 2 waits for A, B, Select or Start (`C846` & `$0F`),
    /// then asks "Want to record your quest?" (`$41:$0256`) in the window
    /// `$2E07`. On YES (`C83C` = 0) state 3 saves (`$2128`), plays sound `$59`
    /// and says "Saved! Please turn off the power." (`$0257`); on NO "Thank
    /// you! Please turn off the power." (`$0258`). State 4 waits forever.
    fn tick_save_prompt(&mut self) {
        match self.story.get(0xc0d8) {
            0 => self.story.set(0xc0d8, 1),
            1 => {
                self.story.set(0xc88f, 0);
                self.story.set(0xc0d8, 2);
            }
            2 => {
                if self.story.get(0xc846) & 0x0f == 0 {
                    return;
                }
                // Recorded frame 1 draws the window.
                self.set_cinema_frame(2);
                self.story.set(crate::story::WINDOW_PLACEMENT, 1);
                self.story
                    .start_dialogue("Want to record\nyour quest?", true);
                self.story.answer = 0;
                self.story.set(0xc0d8, 3);
            }
            3 => {
                if !self.story.pages.is_empty() {
                    return;
                }
                self.story.set(crate::story::WINDOW_PLACEMENT, 1);
                if self.story.get(0xc83c) != 0 {
                    self.story
                        .start_dialogue("Thank you!\x0cPlease turn off\nthe power.", false);
                } else if self.try_save_game() {
                    self.play_sound(0x59);
                    self.story
                        .start_dialogue("Saved! Please turn\noff the power.", false);
                } else {
                    self.story
                        .start_dialogue("Could not save.\nPlease try again.", false);
                    self.story.set(0xc0d8, 5);
                    return;
                }
                self.story.set(0xc0d8, 4);
            }
            5 if self.story.pages.is_empty() => self.story.set(0xc0d8, 2),
            _ => {}
        }
    }
}

/// The VBlanks each staff roll page's drawing (`$5F:$4140`, pages 1-26)
/// overruns on the cartridge, measured frame by frame in the SM83 emulator
/// (`tests/test_rom_staff_roll.py`).
pub const STAFF_ROLL_PAGE_LAGS: [u8; 26] = [
    14, 14, 14, 13, 14, 15, 15, 14, 13, 13, 14, 14, 15, 13, 15, 12, 13, 16, 16, 16, 14, 14, 14, 14,
    14, 15,
];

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
            // $4140 draws the next page; $4155 fades it in. The drawing
            // runs past the following VBlanks.
            1 => {
                let next = page.saturating_add(1).min(26);
                self.story.set(0xf7b4, next);
                self.story.set(0xf7b3, 2);
                let lags = STAFF_ROLL_PAGE_LAGS[usize::from(next.max(1)) - 1];
                self.story.set(crate::effects::VBLANK_BUSY, lags);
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
        // The sparkles are drawn into OAM afresh on each frame the scene runs.
        if self.story.get(SPARKLES_DRAWN) != 0 {
            self.story.set(SPARKLES_DRAWN, 0);
        }
        if self.rom_room != Some(8) || self.story.get(0xd951) != 7 {
            return false;
        }
        // $01:$6611 waits out fades and warps.
        if self.story.get(0xc850) != 0 || self.story.get(0xc88f) != 0 {
            return true;
        }
        let state = self.story.get(0xc0fc);
        let before = self.story.get(0xc0fd);
        let count = before.wrapping_add(1);
        self.story.set(0xc0fd, count);
        // States 8, 9 and 12 wait for a phase of the field frame counter,
        // `(counter × 3 >> 5) & 31` ($64A7/$64D4/$67F4).
        let counter = u16::from_le_bytes([self.story.get(0xc8a6), self.story.get(0xc8a7)]);
        let phase = (counter.wrapping_mul(3) >> 5) & 31;
        let done = match state {
            // $5FF8 counts 240 frames twice, using sparkle A's flag as the
            // half: `$5FA7` loads the sparkle tiles and hides all six (A = 1),
            // the first half raises it to 2 and the second clears `$D9CB`.
            0 => {
                if before == 0 && self.story.get(SPARKLES) == 0 {
                    for i in 0..6 {
                        self.sparkle_on(i, false);
                    }
                }
                if count < 240 {
                    false
                } else if self.story.get(SPARKLES) == 1 {
                    self.story.set(0xc0fd, 0);
                    self.story.set(SPARKLES, 2);
                    false
                } else {
                    self.story.set(SPARKLES, 0);
                    self.story.set(0xd9cb, 0);
                    true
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
                for at in [0xc0fc, 0xc0fd, 0xc0fe, SPARKLES] {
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
        self.tick_sparkles(state, before);
        if done {
            self.story.set(0xc0fd, 0);
            self.story.set(0xc0fc, state + 1);
            self.end_sparkles(state);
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
/// Sparkle records A–F at `$C0D8` + 6n: hidden flag, X, Y, metasprite
/// frame, animation step and timer.
const SPARKLES: u16 = 0xc0d8;
/// Native OAM snapshot: a count, then (X, Y, frame, kind | flip << 7).
pub const SPARKLES_DRAWN: u16 = 0xf800;
const A: usize = 0;
const B: usize = 1;
const C: usize = 2;
const D: usize = 3;
const E: usize = 4;
const F: usize = 5;
fn sparkle(i: usize, field: u16) -> u16 {
    SPARKLES + 6 * i as u16 + field
}
/// A falling star: the record, its X step, X-flip, the `(watched record,
/// X, record, shown)` switches checked after the move, and the burst it
/// draws next (`$604D` and its copies).
type Lane<'a> = (usize, u8, bool, &'a [(usize, u8, usize, bool)]);
impl Game {
    /// `$6A13`–`$6A55`: a record is drawn while its flag is 0.
    fn sparkle_on(&mut self, i: usize, on: bool) {
        self.story.set(sparkle(i, 0), u8::from(!on));
    }
    /// `$68A1`–`$69A6`: a record placed at frame `frame`, timer 2.
    fn sparkle_place(&mut self, i: usize, on: bool, x: u8, y: u8, frame: u8) {
        for (k, v) in [u8::from(!on), x, y, frame, 0, 2].into_iter().enumerate() {
            self.story.set(sparkle(i, k as u16), v);
        }
    }
    /// The paired inits: `i` shown at `p`, `i + 1` hidden at `q`.
    fn sparkle_pair(&mut self, i: usize, p: (u8, u8), q: (u8, u8)) {
        self.sparkle_place(i, true, p.0, p.1, 0);
        self.sparkle_place(i + 1, false, q.0, q.1, 0);
    }
    /// `$6A80`: draws a shown record with animation `kind` ($4E17), then
    /// steps the animation: `$FF` hides the record, `$FE` loops.
    fn sparkle_draw(&mut self, i: usize, kind: u8, flip: bool) {
        if self.story.get(sparkle(i, 0)) != 0 {
            return;
        }
        let n = self.story.get(SPARKLES_DRAWN);
        let at = SPARKLES_DRAWN + 1 + 4 * u16::from(n);
        let x = self.story.get(sparkle(i, 1));
        let y = self.story.get(sparkle(i, 2));
        let frame = self.story.get(sparkle(i, 3));
        for (k, v) in [x, y, frame, kind | u8::from(flip) << 7]
            .into_iter()
            .enumerate()
        {
            self.story.set(at + k as u16, v);
        }
        self.story.set(SPARKLES_DRAWN, n + 1);
        let timer = self.story.get(sparkle(i, 5)).wrapping_sub(1);
        self.story.set(sparkle(i, 5), timer);
        if timer != 0 {
            return;
        }
        let step = self.story.get(sparkle(i, 4)).wrapping_add(1);
        self.story.set(sparkle(i, 4), step);
        let anim = &ROM_SPARKLE_ANIMS[match kind {
            0 => 0,
            1 => 1,
            _ => 2,
        }];
        let at = usize::from(step) * 2;
        match anim[at] {
            0xff => self.sparkle_on(i, false),
            0xfe => {
                self.story.set(sparkle(i, 3), anim[0]);
                self.story.set(sparkle(i, 4), 0);
                self.story.set(sparkle(i, 5), anim[1]);
            }
            frame => {
                self.story.set(sparkle(i, 3), frame);
                self.story.set(sparkle(i, 5), anim[at + 1]);
            }
        }
    }
    /// One star and its burst: the star (kind 0) moves 2 down and `dx`
    /// across each frame, then the switches run and the burst (kind 1) draws.
    fn sparkle_lane(&mut self, (i, dx, flip, switches): Lane) {
        self.sparkle_draw(i, 0, flip);
        let x = self.story.get(sparkle(i, 1)).wrapping_add(dx);
        self.story.set(sparkle(i, 1), x);
        let y = self.story.get(sparkle(i, 2)).wrapping_add(2);
        self.story.set(sparkle(i, 2), y);
        for &(watch, value, target, on) in switches {
            if self.story.get(sparkle(watch, 1)) == value {
                self.sparkle_on(target, on);
            }
        }
        self.sparkle_draw(i + 1, 1, flip);
    }
    /// Lanes in order: from the first whose start the count has reached,
    /// each runs while the count is at least the next one's threshold.
    fn sparkle_lanes(&mut self, count: u8, lanes: &[(u8, Lane<'_>, u8)]) {
        let first = lanes.iter().rposition(|l| count >= l.0).unwrap_or(0);
        for &(_, lane, more) in &lanes[first..] {
            self.sparkle_lane(lane);
            if count < more {
                break;
            }
        }
    }
    /// The per-frame sparkle work of `$02:$5FD6` state `state` at count
    /// `count` (before its increment).
    fn tick_sparkles(&mut self, state: u8, count: u8) {
        const LEFT: u8 = 0xfe;
        const RIGHT: u8 = 2;
        let at = |n: u8| count == n;
        match state {
            // $604D, $60A9, $6105: one star; B bursts when A's X reaches it.
            2..=4 => {
                let burst = [0x60, 0x10, 0x70][usize::from(state - 2)];
                self.sparkle_lane((A, LEFT, false, &[(A, burst, B, true), (A, 0, A, false)]));
            }
            // $616A: C's star joins at count $10.
            5 => {
                self.sparkle_lane((A, LEFT, false, &[(A, 0x10, B, true), (A, 0, A, false)]));
                if count >= 0x10 {
                    if at(0x10) {
                        self.sparkle_on(C, true);
                    }
                    self.sparkle_lane((C, LEFT, false, &[(C, 0x70, D, true), (C, 0, C, false)]));
                }
            }
            // $623B: three stars restart on a schedule.
            6 => {
                if at(0x40) {
                    self.sparkle_pair(A, (0x40, 0), (0x20, 0x20));
                }
                if at(0x60) {
                    self.sparkle_pair(C, (0xa0, 0x30), (0x80, 0x50));
                }
                if at(0x70) {
                    self.sparkle_pair(E, (0x80, 0), (0x50, 0x30));
                    self.sparkle_place(F, false, 0x30, 0x50, 0);
                }
                for (n, i, on) in [
                    (0x40, A, false),
                    (0x60, C, false),
                    (0x70, E, false),
                    (0x10, C, true),
                    (0x20, E, true),
                    (0x40, A, true),
                    (0x60, C, true),
                    (0x70, E, true),
                ] {
                    if at(n) {
                        self.sparkle_on(i, on);
                    }
                }
                self.sparkle_lanes(
                    count,
                    &[
                        (
                            0,
                            (A, LEFT, false, &[(A, 0x10, B, true), (A, 0, A, false)]),
                            0x10,
                        ),
                        (
                            0x40,
                            (C, LEFT, false, &[(C, 0x60, D, true), (C, 0, C, false)]),
                            0x20,
                        ),
                        (
                            0x60,
                            (E, LEFT, false, &[(E, 0x70, F, true), (E, 0x30, E, false)]),
                            0x30,
                        ),
                        (
                            0x70,
                            (A, LEFT, false, &[(A, 0x10, B, true), (A, 0, A, false)]),
                            0x50,
                        ),
                        (
                            0x80,
                            (C, LEFT, false, &[(C, 0x70, D, true), (C, 0x30, C, false)]),
                            0x60,
                        ),
                        // `$6458` watches C's X here, not E's.
                        (
                            0xff,
                            (E, LEFT, false, &[(C, 0x20, F, true), (E, 0, E, false)]),
                            0xff,
                        ),
                    ],
                );
            }
            // $650D: A's star now falls to the right (X-flipped).
            10 => {
                if at(0x30) {
                    self.sparkle_pair(A, (0x20, 0), (0x50, 0x30));
                }
                if at(0x40) {
                    self.sparkle_pair(C, (0x80, 0), (0x50, 0x30));
                }
                if at(0x30) {
                    self.sparkle_on(A, false);
                }
                if at(0x40) {
                    self.sparkle_on(C, false);
                }
                if at(0x30) {
                    self.sparkle_place(B, false, 0x70, 0x50, 0);
                }
                if at(0x40) {
                    self.sparkle_place(D, false, 0x30, 0x50, 0);
                }
                for (n, i) in [(0x10, C), (0x30, A), (0x40, C)] {
                    if at(n) {
                        self.sparkle_on(i, true);
                    }
                }
                self.sparkle_lanes(
                    count,
                    &[
                        (
                            0,
                            (A, RIGHT, true, &[(A, 0x90, B, true), (A, 0xb0, A, false)]),
                            0x10,
                        ),
                        (
                            0x30,
                            (C, LEFT, false, &[(C, 0x10, D, true), (C, 0, C, false)]),
                            0x30,
                        ),
                        (
                            0x40,
                            (A, RIGHT, true, &[(A, 0x80, B, true), (A, 0xb0, A, false)]),
                            0x40,
                        ),
                        (
                            0xff,
                            (C, LEFT, false, &[(C, 0x20, D, true), (C, 0, C, false)]),
                            0xff,
                        ),
                    ],
                );
            }
            // $66AB: six motes rise from the floor (kind 5), each starting
            // the next at its count and hiding at Y $F0 and above.
            11 => {
                for (i, n, next) in [
                    (B, 0x14, Some(F)),
                    (F, 0x28, Some(D)),
                    (D, 0x3c, Some(C)),
                    (C, 0x50, Some(E)),
                    (E, 0x64, Some(A)),
                    (A, 0, None),
                ] {
                    if self.story.get(sparkle(i, 0)) != 0 {
                        continue;
                    }
                    self.sparkle_draw(i, 5, false);
                    let y = self.story.get(sparkle(i, 2)).wrapping_sub(2);
                    self.story.set(sparkle(i, 2), y);
                    if let Some(next) = next.filter(|_| at(n)) {
                        self.sparkle_on(next, true);
                    }
                    if y >= 0xf0 {
                        self.sparkle_on(i, false);
                    }
                }
            }
            _ => {}
        }
    }
    /// The records each state places as it ends.
    fn end_sparkles(&mut self, state: u8) {
        match state {
            // $6040: $68A1, then $68EB moves B.
            1 => {
                self.sparkle_pair(A, (0x80, 0), (0x50, 0x30));
                self.sparkle_place(B, false, 0x70, 0x10, 0);
            }
            2 => self.sparkle_pair(A, (0x40, 0), (0x20, 0x20)),
            3 => self.sparkle_pair(A, (0xa0, 0x30), (0x80, 0x50)),
            4 => {
                self.sparkle_pair(A, (0x40, 0), (0x20, 0x20));
                self.sparkle_pair(C, (0xa0, 0x30), (0x80, 0x50));
                self.sparkle_on(C, false);
            }
            5 => {
                self.sparkle_pair(A, (0x40, 0), (0x20, 0x20));
                self.sparkle_pair(C, (0x80, 0), (0x50, 0x30));
                self.sparkle_place(D, false, 0x70, 0x10, 0);
                self.sparkle_pair(E, (0xa0, 0x30), (0x80, 0x50));
                self.sparkle_on(C, false);
                self.sparkle_on(E, false);
                self.sparkle_on(A, true);
            }
            // $64FA: $695C, $6937, C hidden, A shown.
            9 => {
                self.sparkle_pair(A, (0x60, 0), (0x80, 0x20));
                self.sparkle_pair(C, (0x40, 0), (0x20, 0x20));
                self.sparkle_on(C, false);
                self.sparkle_on(A, true);
            }
            // $69A6: the six floor motes, B shown first.
            10 => {
                for (i, x) in [0x08, 0x18, 0x28, 0x78, 0x88, 0x98].into_iter().enumerate() {
                    self.sparkle_place(i, i == B, x, 0x90, 1);
                }
            }
            _ => {}
        }
    }
}
