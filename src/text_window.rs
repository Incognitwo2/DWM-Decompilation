//! The field's text window (`C8EB` bit 0), stepped by `$06:$67B5` once per
//! field frame through `C915`.
//!
//! Opening (states 0-10): state 0 picks the top or bottom of the screen,
//! state 1 saves the five background rows underneath to `C100`, state 2 draws
//! the middle row, state 6 rows 1 and 3, state 9 the borders; states 3-5, 7-8
//! and 10 only count. State 11 is open: the script runner (`$04:$4167`) only
//! advances there, and a pending script text is printed into the open window
//! (`$56FA`). Once printing is done, a frame whose script word was not a text
//! starts the close (`$6AB9`), as does `$06` (`$5819`). Closing (states 12-20)
//! restores the borders, then rows 1 and 3, then row 2, and state 20 clears
//! `C8EB` bit 0. The script waits throughout.
use crate::game::{Game, Scene};

pub const WINDOW_FLAGS: u16 = 0xc8eb;
pub const WINDOW_STATE: u16 = 0xc915;
/// `FFD3` from state 0: 1 for the top of the screen, 2 for the bottom.
pub const WINDOW_SIDE: u16 = 0xffd3;
const OPEN: u8 = 11;
const CLOSED: u8 = 20;

/// Rows of the five-row window that are drawn in a state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowRows {
    None,
    Middle,
    Inner,
    Full,
}

impl Game {
    pub fn text_window_open(&self) -> bool {
        self.story.get(WINDOW_FLAGS) & 1 != 0
    }
    /// Whether a page may print: the window has opened, or (for the native
    /// service screens) it is not in use.
    pub fn text_window_ready(&self) -> bool {
        !self.text_window_open() || self.story.get(WINDOW_STATE) == OPEN
    }
    /// Whether the script runner may take a word (`$04:$4170`).
    pub fn text_window_idle(&self) -> bool {
        self.text_window_ready() && !self.story.text_ending()
    }
    /// Field mode (`C88A` = 1): a room, or a maze floor while a gate NPC's
    /// script runs (`$06:$6197`, script map `$70`).
    fn field_window_scene(&self) -> bool {
        self.scene == Scene::Farm || self.scene == Scene::Dungeon && self.gate_script_running()
    }
    /// A field script's text opens the window if it is closed.
    pub(crate) fn open_text_window(&mut self) {
        // The farm menu prints into its own bottom window (`$2E07`).
        if !self.field_window_scene() || self.text_window_open() || self.farm.is_some() {
            return;
        }
        self.story
            .set(WINDOW_FLAGS, self.story.get(WINDOW_FLAGS) | 1);
        self.story.set(WINDOW_STATE, 0);
    }
    fn shut_text_window(&mut self) {
        self.story
            .set(WINDOW_FLAGS, self.story.get(WINDOW_FLAGS) & !1);
        self.story.set(WINDOW_STATE, 0);
    }
    /// The frame's work runs past `n` VBlanks (ROM0 `$045C`), which then
    /// only step the music; the port shows the work's result on the first.
    fn lag_frames(&mut self, n: u8) {
        let busy = self.story.get(crate::effects::VBLANK_BUSY);
        self.story.set(crate::effects::VBLANK_BUSY, busy.max(n));
    }
    /// `$06` (`$5819`): close the window if it is open.
    pub(crate) fn close_text_window(&mut self) {
        if self.text_window_open() && self.story.get(WINDOW_STATE) == OPEN {
            self.story.set(WINDOW_STATE, OPEN + 1);
        }
    }
    /// The window's top edge in screen pixels.
    pub fn text_window_y(&self) -> i32 {
        if self.story.get(WINDOW_SIDE) == 2 {
            104
        } else {
            0
        }
    }
    pub fn text_window_rows(&self) -> WindowRows {
        if !self.text_window_open() {
            return WindowRows::None;
        }
        match self.story.get(WINDOW_STATE) {
            2..=5 | 15..=18 => WindowRows::Middle,
            6..=8 | 12..=14 => WindowRows::Inner,
            9..=OPEN => WindowRows::Full,
            _ => WindowRows::None,
        }
    }
    /// One step of `$06:$67B5`, after the frame's script words.
    pub fn tick_text_window(&mut self) {
        let ending = self.story.get(TEXT_ENDING);
        if ending != 0 {
            self.story.set(TEXT_ENDING, ending - 1);
            return;
        }
        if !self.text_window_open() {
            return;
        }
        let state = self.story.get(WINDOW_STATE);
        match state {
            0 => {
                let side = self.text_window_side();
                self.story.set(WINDOW_SIDE, side);
                // State 1's row save runs past the next VBlank, so the
                // frame after shows state 2.
                self.story.set(WINDOW_STATE, 2);
                self.lag_frames(1);
            }
            1..OPEN => {
                self.story.set(WINDOW_STATE, state + 1);
                // The step that opens it runs past two VBlanks.
                if state + 1 == OPEN {
                    self.lag_frames(2);
                }
            }
            OPEN => {
                if let Some(page) = self.story.pages.get(self.story.page) {
                    self.story.window_page = page.clone();
                    return;
                }
                // A native service screen took over: drop the window.
                if !self.field_window_scene()
                    || self.story.naming
                    || self.story.get(crate::story::PICKER) != 0
                    || self.library_page().is_some()
                    || self.gate_list_page().is_some()
                    || self.farm.is_some()
                {
                    self.shut_text_window();
                    return;
                }
                // `$69D0`: a fade (`C850`) holds the window open.
                if self.story.get(0xc850) == 0 {
                    self.story.set(WINDOW_STATE, OPEN + 1);
                }
            }
            CLOSED.. => self.shut_text_window(),
            _ => self.story.set(WINDOW_STATE, state + 1),
        }
    }
    /// `$06:$6858`: during a script, `$3C`/`$3D` (`D8D8` bits 0/1) choose the
    /// bottom/top once; otherwise the bottom when Terry is above screen
    /// row `$50`, else the top.
    fn text_window_side(&mut self) -> u8 {
        let forced = self.story.get(0xd8d8);
        if self.story.active && forced & 3 != 0 {
            self.story.set(0xd8d8, forced & !3);
            return if forced & 1 != 0 { 2 } else { 1 };
        }
        let placement = self.story.forced_window_top();
        self.story.set(crate::story::WINDOW_PLACEMENT, 0);
        match placement {
            Some(top) => {
                if top {
                    1
                } else {
                    2
                }
            }
            None => {
                if self.player_y % 8 >= 5 {
                    1
                } else {
                    2
                }
            }
        }
    }
}

/// ROM0 `$0853`: the letter delay, counted on every call of the text
/// routine (`$03:$441B` calls it each field frame while `C825` is set) and
/// zeroed by a text's start (`$05F2`) and each letter (`$07F1`).
pub const TEXT_DELAY: u16 = 0xc839;
/// `C825` bit 7's countdown (`$0794`): a scroll's wait.
pub const TEXT_WAIT: u16 = 0xc836;
/// Native: the window line the cursor is on (0 for the first line).
const TEXT_LINE: u16 = 0xf503;
/// Native: newlines taken before the next character.
const TEXT_NEWLINES: u16 = 0xf504;
/// Native: set once the text routine has run for the current text.
const TEXT_STARTED: u16 = 0xf505;
/// Native: a press while a page types, which `$07D6` turns into `C826`
/// bit 7 as that frame's letter is typed.
const RUSH_ARMED: u16 = 0xf507;
/// Native: frames until a finished text's last page goes (see `end_text`).
const TEXT_ENDING: u16 = 0xf509;
/// `C826` bit 7: `$0618` prints the rest of the page.
const RUSH: u8 = 0x80;
/// A rushed page: `$0618` prints the whole rest in one pass of the main
/// loop, running past about one VBlank per this many letters (the rest of
/// the opening's first page, 25 letters, overruns one).
const RUSH_LETTERS: usize = 13;
/// `$56:$4640`: a newline on the second line scrolls the window. The copy
/// runs past a VBlank and waits 4 frames (`C836`), then `$EE` (`$45AD`)
/// clears the bottom line, past another VBlank.
const SCROLL_WAIT: u8 = 4;
/// Native: the `$EE` after a scroll is still to run.
const TEXT_CLEAR: u16 = 0xf508;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextItem {
    Newline,
    Letter,
    Done,
}

impl crate::story::Story {
    /// What the text routine takes next on the current page.
    pub fn next_text_item(&self) -> TextItem {
        let Some(page) = self.pages.get(self.page) else {
            return TextItem::Done;
        };
        let k = self.dialogue_visible();
        let len: usize = page.lines().map(|line| line.chars().count()).sum();
        let due = self
            .breaks
            .get(self.page)
            .and_then(|b| b.iter().find(|&&(at, _)| at == k))
            .map_or(0, |&(_, n)| n);
        if self.get(TEXT_NEWLINES) < due {
            TextItem::Newline
        } else if k < len {
            TextItem::Letter
        } else {
            TextItem::Done
        }
    }
    /// `$05B6`: a new text starts on the window's first line.
    pub(crate) fn restart_text(&mut self) {
        self.set(0xf502, 1);
        self.set(TEXT_NEWLINES, 0);
        self.set(TEXT_LINE, 0);
        self.set(TEXT_STARTED, 0);
        self.set(TEXT_WAIT, 0);
        self.set(TEXT_CLEAR, 0);
        self.set(TEXT_ENDING, 0);
        self.set(RUSH_ARMED, 0);
        self.set(0xc826, self.get(0xc826) & !RUSH);
    }
    /// A press on a page that is still typing rushes it from the next frame.
    /// A second press before then (only possible natively) shows the page at
    /// once.
    pub(crate) fn rush_text(&mut self) {
        let flags = self.get(0xc826);
        if flags & RUSH != 0 || self.get(RUSH_ARMED) != 0 {
            self.set(0xf502, 0);
            self.set(TEXT_WAIT, 0);
            self.set(TEXT_CLEAR, 0);
            self.set(RUSH_ARMED, 0);
            self.set(0xc826, flags & !RUSH);
        } else {
            self.set(RUSH_ARMED, 1);
        }
    }
    /// The press that continues to the next page (already selected) is the
    /// frame's work (`$076D`); the next byte runs on the following frame.
    pub(crate) fn next_text_page(&mut self) {
        self.set(0xf502, 1);
        self.set(TEXT_NEWLINES, 0);
        self.set(TEXT_WAIT, 1);
        self.set(TEXT_CLEAR, 0);
        self.set(RUSH_ARMED, 0);
        self.set(0xc826, self.get(0xc826) & !RUSH);
    }
    /// Types the next tile. Bank `$56` draws a contraction (`'l`, `'t`,
    /// `'s` … `'T`, codes `$66`-`$71`) as one tile, which the extracted text
    /// spells with two characters; a plain apostrophe between letters is
    /// rare (3 in the cartridge's texts against 1,867 contractions).
    /// The press on the last page ends the text. The routine takes the
    /// `$F0` on the next frame, and the script goes on (closing the window)
    /// on the one after; until then the script and the window wait.
    pub(crate) fn end_text(&mut self) {
        self.pages.clear();
        self.page = 0;
        self.set(TEXT_ENDING, 2);
    }
    /// A scroll's `$EE` has yet to run.
    pub fn text_clearing(&self) -> bool {
        self.get(TEXT_CLEAR) != 0
    }
    pub fn text_ending(&self) -> bool {
        self.get(TEXT_ENDING) != 0
    }
    fn type_letter(&mut self) {
        let k = self.dialogue_visible();
        let chars: Vec<char> = self
            .pages
            .get(self.page)
            .map(|p| p.lines().flat_map(str::chars).collect())
            .unwrap_or_default();
        let contraction = chars.get(k) == Some(&'\'')
            && k > 0
            && chars[k - 1].is_alphabetic()
            && chars
                .get(k + 1)
                .is_some_and(|c| "ltsrmyvdecnT".contains(*c));
        let step = if contraction { 2 } else { 1 };
        self.set(0xf502, self.get(0xf502).saturating_add(step));
        self.set(TEXT_NEWLINES, 0);
    }
    /// Takes a newline; true when it scrolls.
    fn take_newline(&mut self) -> bool {
        self.set(TEXT_NEWLINES, self.get(TEXT_NEWLINES) + 1);
        if self.get(TEXT_LINE) == 0 {
            self.set(TEXT_LINE, 1);
            false
        } else {
            true
        }
    }
}

impl Game {
    /// `$56FA` → `$05B6` with the window open: the script's pass starts the
    /// text, makes the routine's first call (`$03BF`) and runs past a VBlank.
    pub(crate) fn begin_story_text(&mut self) {
        if self.story.pages.is_empty() || !self.text_window_ready() {
            return;
        }
        self.story.set(TEXT_STARTED, 1);
        self.story.set(TEXT_DELAY, 1);
        self.lag_frames(1);
    }
    /// One call of ROM0 `$0618` for the open window's text: one byte a
    /// frame, a letter once the delay reaches 2, a scroll's wait, or (after
    /// a press) the rest of the page.
    pub(crate) fn step_story_text(&mut self) {
        let s = &mut self.story;
        let mut lag = 0;
        if s.get(TEXT_STARTED) == 0 {
            // The start runs past a VBlank; the routine then takes its
            // first call in the same pass.
            s.set(TEXT_STARTED, 1);
            s.set(TEXT_DELAY, 0);
            lag = 1;
        }
        let mut typed = false;
        if s.get(0xc826) & RUSH != 0 {
            s.set(TEXT_WAIT, 0);
            s.set(TEXT_CLEAR, 0);
            let mut letters = 0;
            loop {
                match s.next_text_item() {
                    TextItem::Done => break,
                    TextItem::Newline => {
                        s.take_newline();
                    }
                    TextItem::Letter => {
                        s.type_letter();
                        letters += 1;
                    }
                }
            }
            typed = letters > 0;
            lag = (letters / RUSH_LETTERS) as u8;
            s.set(0xc826, s.get(0xc826) & !RUSH);
        } else if s.get(TEXT_WAIT) > 0 {
            s.set(TEXT_WAIT, s.get(TEXT_WAIT) - 1);
        } else if s.get(TEXT_CLEAR) != 0 {
            s.set(TEXT_CLEAR, 0);
            lag = 1;
        } else {
            match s.next_text_item() {
                TextItem::Done => {}
                TextItem::Newline => {
                    if s.take_newline() {
                        s.set(TEXT_WAIT, SCROLL_WAIT);
                        s.set(TEXT_CLEAR, 1);
                        lag = 1;
                    }
                }
                TextItem::Letter => {
                    if s.get(TEXT_DELAY) >= 2 {
                        s.type_letter();
                        s.set(TEXT_DELAY, 0);
                        typed = true;
                    }
                }
            }
        }
        s.set(TEXT_DELAY, s.get(TEXT_DELAY).wrapping_add(1));
        if s.get(RUSH_ARMED) != 0 {
            s.set(RUSH_ARMED, 0);
            if s.next_text_item() != TextItem::Done {
                s.set(0xc826, s.get(0xc826) | RUSH);
            }
        }
        // ROM0 `$0805`–`$0818`: a typed letter plays the voice.
        if typed && s.get(0xc826) & 1 != 0 {
            let voice = s.get(0xc840);
            self.play_sound(voice);
        }
        if lag > 0 {
            self.lag_frames(lag);
        }
    }
}
