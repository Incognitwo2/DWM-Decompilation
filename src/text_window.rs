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
        self.text_window_ready()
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
        if !self.text_window_open() {
            return;
        }
        let state = self.story.get(WINDOW_STATE);
        match state {
            0 => {
                let side = self.text_window_side();
                self.story.set(WINDOW_SIDE, side);
                self.story.set(WINDOW_STATE, 1);
            }
            1..OPEN => self.story.set(WINDOW_STATE, state + 1),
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
