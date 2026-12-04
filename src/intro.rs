//! The front end, ROM mode `$C88A` = 0 (bank `$15` entries 0/1): the boot
//! intro and title screen (`$C88B` = 0, bank `$5F` entries 2/3), then the
//! title menu (`$C88B` = 1, `$15:$42CA`).
//!
//! Each screen change raises `$C88E`. The main loop (`$02DB`) then waits for
//! the `$1688` fade-out, loads the new screen (`$15:$4009`) and fades it in
//! with speed `$FC`.
#![forbid(unsafe_code)]
use crate::{data::*, game::*};

/// `$5F:$46A6`: frames each logo of screen 0 holds (`$C88D` 0-2).
const LOGO_FRAMES: [u8; 3] = [0x3c, 0xb4, 0xb4];

/// What the screen shows now. `$C88C` changes before the reload, so the old
/// screen stays up while it fades out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    /// Intro screen `$C88C`, with the logo `$C88D` on screen 0.
    Intro(u8, u8),
    Menu,
}

/// A `$C0DC`/`$C0E2` record drawn by `$02:$6A78`: hidden once `done`, the
/// position, the animation frame and step, and frames left on the step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IntroObject {
    pub done: bool,
    pub x: u8,
    pub y: u8,
    pub frame: u8,
    pub step: u8,
    pub timer: u8,
}
impl IntroObject {
    const fn new(done: bool, x: u8, y: u8) -> Self {
        Self {
            done,
            x,
            y,
            frame: 0,
            step: 0,
            timer: 2,
        }
    }
}

/// One `$0D91` metasprite placed this frame: set `$FFC7`, tiles offset by
/// `$FFC9`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IntroSprite {
    pub x: u8,
    pub y: u8,
    pub set: u8,
    pub frame: u8,
    pub tile_base: u8,
}

/// The save the title menu offers (`$15:$44F2`–`$458A`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SaveSummary {
    pub name: String,
    /// `$CAB8` hours and `$CAB7` minutes of play.
    pub hours: u8,
    pub minutes: u8,
    /// The party's names and levels (`$CAC2`/`$CB0C` records).
    pub party: Vec<(String, i32)>,
}

#[derive(Clone, Debug)]
pub struct FrontEnd {
    /// `$C88B`: 0 the intro, 1 the menu.
    pub menu: bool,
    /// `$C88C` and `$C88D`.
    pub screen: u8,
    pub logo: u8,
    /// `$C88E`: screen loads still owed to the main loop.
    pub reloads: u8,
    pub shown: Shown,
    /// `$C0D8`: the logo hold count, or whether a star's sound has played.
    pub timer: u8,
    pub objects: [IntroObject; 2],
    /// The objects `$0D91` placed during the latest frame.
    pub sprites: Vec<IntroSprite>,
    /// Frames until the title music `$06` ends and `$5F:$49B3` restarts it.
    pub music_left: u16,
    /// `$C8D2`/`$C8D3`: the menu state and the CONTINUE step.
    pub menu_state: u8,
    pub step: u8,
    /// `$C8DA`: the cursor row; `$C8D9`: the blink counter.
    pub choice: u8,
    pub blink: u8,
    /// The cursor tile `$5FE8` last wrote: blank, `$E8` or `$E9` (chosen).
    pub cursor: u8,
    pub save: Option<SaveSummary>,
    pub save_error: bool,
    /// The CONTINUE window, and the page of the link notice.
    pub summary: bool,
    pub notice: Option<usize>,
    /// The choice to carry out once the menu has faded out.
    pub leaving: Option<bool>,
}
impl Default for FrontEnd {
    fn default() -> Self {
        Self {
            menu: false,
            screen: 0,
            logo: 0,
            reloads: 0,
            shown: Shown::Intro(0, 0),
            timer: 0,
            objects: [IntroObject::default(); 2],
            sprites: vec![],
            music_left: 0,
            menu_state: 0,
            step: 0,
            choice: 0,
            blink: 0,
            cursor: 0xe0,
            save: None,
            save_error: false,
            summary: false,
            notice: None,
            leaving: None,
        }
    }
}

/// Bank `$41` text `$021B` (`$15:$4422`): the notice for VS MODE and
/// BREEDING without a link partner on a Game Boy Color (`$C81C` = 0).
pub const LINK_NOTICE: [&str; 2] = ["Not ready for\nlink up.", "Check and\ntry again."];

impl Game {
    /// Power-on: `$15:$4009` loads the license screen and fades it in.
    pub fn boot_front_end(&mut self) {
        self.scene = Scene::Title;
        self.front_end = FrontEnd::default();
        self.load_front_end_screen();
    }
    /// ROM0 `$02E2`→`$030F` with `C88A` = 0: a script's mode switch back to
    /// the front end, the intro (`C88B` = 0) or the title menu (1).
    pub(crate) fn enter_front_end(&mut self, menu: bool) {
        self.scene = Scene::Title;
        self.front_end = FrontEnd {
            menu,
            ..FrontEnd::default()
        };
        self.load_front_end_screen();
    }
    fn front_end_fading(&self) -> bool {
        self.story.get(0xc850) != 0
    }
    /// `$1688` with speed 4, then `$C88E` asks the main loop for a reload.
    fn leave_front_end_screen(&mut self) {
        self.start_rom_fade(4);
        self.front_end.reloads = self.front_end.reloads.wrapping_add(1);
    }
    /// One frame of mode 0: the main loop's reload, else the frame handler.
    pub fn tick_front_end(&mut self) {
        self.front_end.sprites.clear();
        self.step_rom_fade();
        let speed = self.story.get(0xc850);
        // `$02E8`: the reload waits out a fade to white, not a fade in.
        if self.front_end.reloads != 0 && (speed == 0 || speed & 0x80 != 0) {
            self.front_end.reloads = 0;
            if let Some(continuing) = self.front_end.leaving.take() {
                self.leave_title_menu(continuing);
            } else {
                self.load_front_end_screen();
            }
            return;
        }
        if self.front_end.menu {
            self.tick_title_menu();
        } else {
            self.tick_intro();
        }
    }
    /// `$15:$4009` and `$5F:$441C`.
    fn load_front_end_screen(&mut self) {
        self.start_rom_fade(0xfc);
        let f = &mut self.front_end;
        if f.menu {
            // `$15:$40A0`: menu state 0, cursor row 0, music `$24`.
            f.shown = Shown::Menu;
            f.menu_state = 0;
            f.choice = 0;
            f.summary = false;
            f.notice = None;
            self.play_music(0x24);
            return;
        }
        f.shown = Shown::Intro(f.screen, f.logo);
        // `$4439`/`$4572`/`$45C0` clear `$C0D8`-`$C0FF`; the sky screens
        // (`$4520`) keep the objects set up before the reload.
        if matches!(f.screen, 0 | 4 | 6) {
            f.timer = 0;
            f.objects = [IntroObject::default(); 2];
        }
        if f.screen == 6 {
            self.story.set(0xc8b5, 0);
            self.play_music(6);
            self.front_end.music_left = ROM_JINGLE_FRAMES[6];
        }
    }
    /// `$5F:$4619` without the buttons, which `front_end_input` handles.
    fn tick_intro(&mut self) {
        let fading = self.front_end_fading();
        let f = &mut self.front_end;
        match f.screen {
            0 => {
                if fading {
                    return;
                }
                f.timer = f.timer.wrapping_add(1);
                if f.timer != LOGO_FRAMES[usize::from(f.logo.min(2))] {
                    return;
                }
                f.timer = 0;
                if f.logo < 2 {
                    f.logo += 1;
                } else {
                    // `$4713` → `$49CC`.
                    f.screen = 1;
                    f.objects = [
                        IntroObject::new(false, 0x80, 0x00),
                        IntroObject::new(true, 0x50, 0x30),
                    ];
                }
                self.leave_front_end_screen();
            }
            // `$471A`, `$47B0` and `$4841`: a star falls left and leaves a
            // trail of sparkles from the moment it reaches `trigger`.
            1..=3 => {
                if f.screen == 1 && fading {
                    return;
                }
                let (trigger, end) =
                    [(0x40, 0xe0), (0x10, 0xe0), (0x70, 0x20)][usize::from(f.screen - 1)];
                if f.timer == 0 {
                    self.play_sound(0x5d);
                }
                let f = &mut self.front_end;
                f.timer = 1;
                if !f.objects[0].done {
                    f.place_object(0, 0, 0);
                    let star = &mut f.objects[0];
                    star.x = star.x.wrapping_sub(2);
                    star.y = star.y.wrapping_add(2);
                    if star.x == trigger {
                        f.objects[1].done = false;
                    } else if star.x == end {
                        star.done = true;
                    }
                }
                if f.objects[1].done {
                    return;
                }
                f.place_object(1, 1, 4);
                // The pass ends on the frame the sparkles finish.
                if !f.objects[1].done || !f.objects[0].done {
                    return;
                }
                f.timer = 0;
                f.screen += 1;
                // `$49F1` and `$4A16` set the next pass; the third fades out.
                match f.screen {
                    2 => {
                        f.objects = [
                            IntroObject::new(false, 0x40, 0x00),
                            IntroObject::new(true, 0x20, 0x20),
                        ]
                    }
                    3 => {
                        f.objects = [
                            IntroObject::new(false, 0xa0, 0x30),
                            IntroObject::new(true, 0x80, 0x50),
                        ]
                    }
                    _ => self.leave_front_end_screen(),
                }
            }
            // `$48D5`: the logo holds 120 frames; `$4A3B` sets two stars.
            4 => {
                if fading {
                    return;
                }
                f.timer = f.timer.wrapping_add(1);
                if f.timer != 0x78 {
                    return;
                }
                f.timer = 0;
                f.screen = 5;
                f.objects = [
                    IntroObject::new(false, 0x86, 0xfe),
                    IntroObject::new(false, 0xa9, 0x04),
                ];
                self.leave_front_end_screen();
            }
            // `$4908`: both stars fall together.
            5 => {
                if fading {
                    return;
                }
                if f.timer == 0 {
                    self.play_sound(0x5d);
                }
                let f = &mut self.front_end;
                f.timer = 1;
                for (i, end) in [(0, 0x36), (1, 0x59)] {
                    if !f.objects[i].done {
                        f.place_object(i, 0, 0);
                        let star = &mut f.objects[i];
                        star.x = star.x.wrapping_sub(2);
                        star.y = star.y.wrapping_add(2);
                        if star.x == end {
                            star.done = true;
                        }
                    }
                }
                if f.objects.iter().all(|o| o.done) {
                    f.timer = 0;
                    f.screen = 6;
                    self.leave_front_end_screen();
                }
            }
            // `$49B3`: the title restarts music `$06` once it has ended.
            _ => {
                if !matches!(f.shown, Shown::Intro(6, _)) || f.music_left == 0 {
                    return;
                }
                f.music_left -= 1;
                if f.music_left == 0 {
                    self.story.set(0xc8b5, 0);
                    self.play_music(6);
                    self.front_end.music_left = ROM_JINGLE_FRAMES[6];
                }
            }
        }
    }
    /// The title menu's buttons, as the frame handlers read `$C846`/`$C847`.
    pub fn front_end_input(&mut self, key: i32) {
        let a = crate::input::confirm(key);
        let b = key == b'x' as i32;
        if !self.front_end.menu {
            // `$5F:$461E`: A, B or Start skips ahead, except on the license.
            if a || b {
                self.skip_intro();
            }
            return;
        }
        let fading = self.front_end_fading();
        let f = &mut self.front_end;
        // State 3 is already fading out to the field.
        if f.menu_state == 3 {
            return;
        }
        if let Some(page) = f.notice {
            // `$4436` waits for the text to close.
            if a || b {
                if page + 1 < LINK_NOTICE.len() {
                    f.notice = Some(page + 1);
                } else {
                    f.notice = None;
                    f.menu_state = 0;
                }
            }
            return;
        }
        if f.summary {
            // `$45FC`: A starts the journey, B returns to the menu.
            if a {
                self.play_sound(0x59);
                self.choose_title_entry(true);
            } else if b {
                self.front_end.summary = false;
                self.front_end.menu_state = 0;
            }
            return;
        }
        if f.menu_state != 1 || fading {
            return;
        }
        // `$15:$5F85`: up and down wrap through the rows.
        let rows = if f.save.is_some() { 4 } else { 1 };
        let up = crate::input::up(key);
        if rows > 1 && (up || crate::input::down(key)) {
            f.choice = if up {
                (f.choice + rows - 1) % rows
            } else {
                (f.choice + 1) % rows
            };
            // `$5FAA` restarts the blink with the cursor shown.
            f.blink = 0;
            f.cursor = 0xe8;
            return;
        }
        if !a {
            return;
        }
        // `$15:$4342`: the chosen row's cursor turns hollow.
        f.cursor = 0xe9;
        let row = f.choice + u8::from(f.save.is_none());
        if !matches!(f.choice, 2 | 3) {
            self.play_sound(0x59);
        }
        match row {
            // `$4445`: show the save before continuing.
            0 => self.front_end.summary = true,
            1 => self.choose_title_entry(false),
            // `$4677`/`$4698`: no link partner answers.
            _ => {
                self.play_sound(0x59);
                self.front_end.notice = Some(0);
                self.front_end.menu_state = 4;
            }
        }
    }
    /// `$5F:$463F`–`$46A5`.
    fn skip_intro(&mut self) {
        let f = &mut self.front_end;
        match (f.screen, f.logo) {
            (0, 0) => return,
            (0, 1) => f.logo = 2,
            (6.., _) => {
                f.menu = true;
                (f.screen, f.logo) = (0, 0);
            }
            _ => (f.screen, f.logo) = (6, 0),
        }
        f.timer = 0;
        self.leave_front_end_screen();
    }
    /// `$15:$43DF`: fade out, then field mode.
    fn choose_title_entry(&mut self, continuing: bool) {
        self.front_end.menu_state = 3;
        self.front_end.leaving = Some(continuing);
        self.front_end.save_error = false;
        self.leave_front_end_screen();
    }
    fn leave_title_menu(&mut self, continuing: bool) {
        if !continuing {
            // Refresh the menu if a save appeared after the player saw only New Game.
            if self.front_end.save.is_none() && self.read_save_summary().is_some() {
                self.load_front_end_screen();
                return;
            }
            self.start_new_game();
            if self.scene == Scene::Title {
                self.front_end.menu_state = 0;
                self.front_end.save_error = true;
                self.load_front_end_screen();
            }
            return;
        }
        if !self.load_game() {
            // The save became unavailable after the menu read it.
            self.front_end.menu_state = 0;
            self.front_end.save_error = true;
            self.load_front_end_screen();
            return;
        }
        if self.rom_room.is_none() {
            // Adopt the ROM town on loading an older journey. Existing
            // dungeon collision/maps remain intact until the next floor.
            self.rom_room = Some(4);
            if self.scene == Scene::Farm {
                self.visit_rom_room(4, 17, 13);
            }
        }
        if self.story.enabled && self.story.get(0xc850) == 0 {
            self.start_rom_fade(0xfc);
        }
    }
    /// `$15:$42F1`.
    fn tick_title_menu(&mut self) {
        let fading = self.front_end_fading();
        let f = &mut self.front_end;
        match f.menu_state {
            // `$4301`: draw the menu for the save on hand.
            0 => {
                let save = self.read_save_summary();
                let save_unavailable = save.is_none()
                    && self.save_enabled
                    && self.save_path.try_exists().unwrap_or(true);
                let f = &mut self.front_end;
                if save.is_none() {
                    f.choice = 0;
                }
                f.save = save;
                f.save_error |= save_unavailable;
                f.blink = 0;
                f.cursor = 0xe0;
                f.summary = false;
                f.menu_state = 1;
            }
            1 if !fading => f.blink_cursor(),
            _ => {}
        }
    }
    /// `$15:$44F2`: the hero's name, play time and party from the save.
    fn read_save_summary(&self) -> Option<SaveSummary> {
        let mut probe = Game {
            save_path: self.save_path.clone(),
            save_enabled: self.save_enabled,
            ..Game::default()
        };
        if !probe.load_game() {
            return None;
        }
        Some(SaveSummary {
            name: probe.story.name.clone(),
            hours: probe.story.get(0xcab8),
            minutes: probe.story.get(0xcab7),
            party: probe
                .party
                .iter()
                .take(3)
                .map(|m| (m.display_name().to_string(), m.level))
                .collect(),
        })
    }
    /// `$01:$67F8` (field) and `$50:$6D78` (battle): frames `$CAB5`,
    /// seconds `$CAB6`, minutes `$CAB7` and hours `$CAB8`, held at 99:59:59.
    pub fn tick_play_clock(&mut self) {
        for (at, limit) in [(0xcab5, 60), (0xcab6, 60), (0xcab7, 60)] {
            let value = self.story.get(at).wrapping_add(1);
            if value != limit {
                self.story.set(at, value);
                return;
            }
            self.story.set(at, 0);
        }
        let hours = self.story.get(0xcab8).wrapping_add(1);
        if hours == 100 {
            for (at, value) in [(0xcab8, 99), (0xcab7, 59), (0xcab6, 59), (0xcab5, 0)] {
                self.story.set(at, value);
            }
        } else {
            self.story.set(0xcab8, hours);
        }
    }
}

impl FrontEnd {
    /// `$02:$6A78`: queue object `index` with metasprite set `set`, then step
    /// its animation (`$02:$4E17`); a list without a loop hides it at its end.
    fn place_object(&mut self, index: usize, set: u8, tile_base: u8) {
        let o = &mut self.objects[index];
        if o.done {
            return;
        }
        self.sprites.push(IntroSprite {
            x: o.x,
            y: o.y,
            set,
            frame: o.frame,
            tile_base,
        });
        o.timer = o.timer.wrapping_sub(1);
        if o.timer != 0 {
            return;
        }
        o.step = o.step.wrapping_add(1);
        let (steps, loops) = ROM_INTRO_ANIMATIONS[usize::from(set)];
        match steps.get(usize::from(o.step)) {
            Some(&(frame, frames)) => {
                o.frame = frame;
                o.timer = frames;
            }
            None if loops => {
                (o.frame, o.timer) = steps[0];
                o.step = 0;
            }
            None => o.done = true,
        }
    }
    /// `$15:$5FE8`: the cursor redraws every 16 frames, shown while bit 4 of
    /// the advanced count is clear.
    fn blink_cursor(&mut self) {
        let before = self.blink;
        self.blink = self.blink.wrapping_add(1);
        if before & 15 == 0 {
            self.cursor = if self.blink & 16 == 0 { 0xe8 } else { 0xe0 };
        }
    }
}
