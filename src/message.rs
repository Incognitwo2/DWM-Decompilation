//! The message window `$2E07` (20x5 at row 13): typed battle and result
//! text, as ROM0 `$0618` and the bank `$56` code table print it.
//!
//! Message text keeps the cartridge's control codes as marker characters
//! (`tools/extract_battle_text.py`): [`WINDOW`] starts a fresh window (each
//! message, and `$F2`), `\n` breaks a line (`$F1`), [`INSTANT`] prints the
//! rest of the window at once (`$ED`), [`PAUSE`] waits 16 frames (`$FC $10`)
//! and [`BUTTON`] waits for A with the `$EA` marker (`$FA`/`$F7`). Other
//! windows end with `$EC`: in battle a timed wait, elsewhere a button.
use crate::game::{Game, Scene};

/// `$F2` and every message's start: a cleared window.
/// Not whitespace, so trimming a message keeps it.
pub const WINDOW: char = '\u{3}';
/// `$ED`: the rest of the window prints at once (`C826` bit 7).
pub const INSTANT: char = '\u{1}';
/// `$FC $10`: a 16-frame pause (`C835`, `$0771`).
pub const PAUSE: char = '\u{2}';
/// `$FA`/`$F7`: the window waits for a button (`C825` bits 5 and 2).
pub const BUTTON: char = '\u{7}';
/// BeastTail's hold after its first line (`$54:$55A0`, `DA33`):
/// `$20` + 10 × speed frames, none at speed 7.
pub const HOLD_LONG: char = '\u{4}';
/// BeastTail's hold after its other lines (`$54:$5591`): 10 × (speed + 1)
/// frames, none at speed 7.
pub const HOLD_SHORT: char = '\u{5}';
/// A battle state's `DA33` = 5 hold before its next line (`$50:$6A5F`,
/// counted down in state 1, `$5F98`).
pub const HOLD_STATE: char = '\u{6}';
/// Lines in a page: the window prints on rows 14 and 16.
pub const MESSAGE_PAGE_LINES: usize = 2;
/// `C8EE`: the message speed, 4 from power-on (`$00:$0178`) until OPTN's
/// TEXT SPD changes it (`$07:$5D9A`). Kept in the saved story memory.
pub const MESSAGE_SPEED: u16 = 0xc8ee;
pub const DEFAULT_MESSAGE_SPEED: u8 = 4;
/// `$56:$45A0[C8EE]`: the `$EC` wait at each speed; speed 7 waits for a
/// button instead (`$56:$4574`).
pub const MESSAGE_WAITS: [u16; 7] = [6, 12, 20, 26, 32, 40, 48];
/// The `$EC` wait at the default speed.
pub const MESSAGE_WAIT_FRAMES: u16 = MESSAGE_WAITS[DEFAULT_MESSAGE_SPEED as usize];
/// `$FC $10`.
pub const MESSAGE_PAUSE_FRAMES: u16 = 0x10;
/// Letters on a line before the port's own text wraps: the window's 18
/// columns.
const LINE_LETTERS: usize = 18;

/// A page: up to two lines of one window, with the window's codes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MessagePage {
    /// Byte spans of the lines in the message.
    pub lines: Vec<(usize, usize)>,
    pub instant: bool,
    pub pause: bool,
    pub button: bool,
    /// A [`HOLD_LONG`], [`HOLD_SHORT`] or [`HOLD_STATE`] after the page.
    pub hold: Option<char>,
}

fn gap(c: char) -> bool {
    c == ' ' || c.is_control()
}

/// Column a tab (`$E8 8 y`) moves to.
const TAB_COLUMN: usize = 8;
/// The text a line shows: the markers drawn as nothing, a tab as the
/// spaces up to column 8.
pub fn shown_text(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c == '\t' {
            let column = out.chars().count();
            out.push_str(&" ".repeat(TAB_COLUMN.saturating_sub(column).max(1)));
        } else if !c.is_control() {
            out.push(c);
        }
    }
    out
}

/// The words of a message with its codes as spaces: what a player reads.
pub fn plain(text: &str) -> String {
    text.split(gap)
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Splits `message[from..to]` into lines of at most 18 letters, broken at
/// a space where one fits (the ROM's own lines always fit).
fn wrap(message: &str, from: usize, to: usize, out: &mut Vec<(usize, usize)>) {
    let text = &message[from..to];
    let mut at = from + (text.len() - text.trim_start_matches(gap).len());
    let end = from + text.trim_end_matches(gap).len();
    while at < end {
        let remaining = &message[at..end];
        let mut split = remaining
            .chars()
            .take(LINE_LETTERS)
            .map(char::len_utf8)
            .sum::<usize>();
        if split < remaining.len()
            && remaining.as_bytes()[split] != b' '
            && let Some(space) = remaining[..split].rfind(' ')
            && space > 0
        {
            split = space;
        }
        out.push((at, at + split));
        at += split;
        at += message[at..end].len() - message[at..end].trim_start_matches(gap).len();
    }
}

/// The pages of `message`: its windows, two lines at a time.
pub fn message_pages(message: &str) -> Vec<MessagePage> {
    let mut pages: Vec<MessagePage> = vec![];
    let mut start = 0;
    for window in message.split(WINDOW) {
        let from = start;
        start += window.len() + WINDOW.len_utf8();
        let mut lines = vec![];
        let mut at = from;
        for raw in window.split('\n') {
            wrap(message, at, at + raw.len(), &mut lines);
            at += raw.len() + 1;
        }
        let button = window.contains(BUTTON);
        let pause = window.contains(PAUSE);
        let hold = window
            .chars()
            .find(|&c| matches!(c, HOLD_LONG | HOLD_SHORT | HOLD_STATE));
        if lines.is_empty() {
            // A wait with no words of its own belongs to the window before.
            if let Some(last) = pages.last_mut() {
                last.button |= button;
                last.pause |= pause;
                last.hold = last.hold.or(hold);
            }
            continue;
        }
        let instant = window.contains(INSTANT);
        let count = lines.len().div_ceil(MESSAGE_PAGE_LINES);
        for (k, chunk) in lines.chunks(MESSAGE_PAGE_LINES).enumerate() {
            let last = k + 1 == count;
            pages.push(MessagePage {
                lines: chunk.to_vec(),
                instant,
                pause: pause && last,
                button: button && last,
                hold: hold.filter(|_| last),
            });
        }
    }
    pages
}

/// Every line's span, in order.
pub fn message_spans(message: &str) -> Vec<(usize, usize)> {
    message_pages(message)
        .into_iter()
        .flat_map(|p| p.lines)
        .collect()
}

impl Game {
    /// The TEXT SPD setting, 0 (FAST, shown as 1) to 7 (SLOW, shown as 8).
    pub fn message_speed(&self) -> u8 {
        self.story
            .memory
            .get(&MESSAGE_SPEED)
            .copied()
            .unwrap_or(DEFAULT_MESSAGE_SPEED)
            .min(7)
    }
    pub fn set_message_speed(&mut self, speed: u8) {
        self.story.set(MESSAGE_SPEED, speed.min(7));
    }
    /// The `$EC` wait at the current speed, or `None` at speed 7, where it
    /// waits for a button.
    pub fn message_wait_frames(&self) -> Option<u16> {
        MESSAGE_WAITS
            .get(usize::from(self.message_speed()))
            .copied()
    }
    pub fn message_pages(&self) -> Vec<MessagePage> {
        message_pages(&self.battle_message)
    }
    pub fn message_lines(&self) -> Vec<String> {
        message_spans(&self.battle_message)
            .into_iter()
            .map(|(from, to)| shown_text(&self.battle_message[from..to]))
            .collect()
    }
    fn current_page(&self) -> MessagePage {
        self.message_pages()
            .get(self.message_page)
            .cloned()
            .unwrap_or_default()
    }
    /// The page holding byte `offset` of the message.
    pub fn message_page_of(&self, offset: usize) -> usize {
        self.message_pages()
            .iter()
            .rposition(|p| p.lines.first().is_some_and(|l| l.0 <= offset))
            .unwrap_or(0)
    }
    /// How far into `battle_message` the shown page has typed.
    pub fn message_shown_offset(&self) -> usize {
        let spans = message_spans(&self.battle_message);
        let page = self.current_page();
        let Some(&(first, _)) = page.lines.first() else {
            return self.battle_message.len();
        };
        let index = spans.iter().position(|s| s.0 == first).unwrap_or(0);
        let mut typed = self.message_typed();
        let mut shown = first;
        for (i, &(from, to)) in spans.iter().enumerate().skip(index).take(page.lines.len()) {
            let line = &self.battle_message[from..to];
            let letters = line.chars().count();
            if typed >= letters {
                // A typed line covers the gap up to the next one.
                shown = spans
                    .get(i + 1)
                    .map_or(self.battle_message.len(), |next| next.0 - 1)
                    .max(to);
                typed -= letters;
            } else {
                shown = from + line.chars().take(typed).map(char::len_utf8).sum::<usize>();
                break;
            }
        }
        shown
    }
    pub fn sync_message_page(&mut self) {
        if self.displayed_message != self.battle_message {
            self.displayed_message = self.battle_message.clone();
            self.message_page = 0;
            self.restart_message_page();
        }
    }
    pub(crate) fn restart_message_page(&mut self) {
        self.typed_page = self.message_page;
        self.message_frames = 0;
        self.message_wait = 0;
    }
    /// The shown page's lines.
    pub fn message_page_lines(&self) -> Vec<String> {
        self.current_page()
            .lines
            .iter()
            .map(|&(from, to)| shown_text(&self.battle_message[from..to]))
            .collect()
    }
    pub fn message_last_page(&self) -> bool {
        self.message_page + 1 >= self.message_pages().len()
    }
    /// Letters typed so far on the page: one every other call of ROM0
    /// `$0618`, the first two calls after the start (`$07DB`); all of an
    /// `$ED` window at once.
    pub fn message_typed(&self) -> usize {
        if self.typed_page != self.message_page {
            0
        } else if self.current_page().instant {
            usize::MAX / 2
        } else {
            usize::from(self.message_frames / 2)
        }
    }
    pub fn message_page_typed(&self) -> bool {
        let letters: usize = self
            .message_page_lines()
            .iter()
            .map(|l| l.chars().count())
            .sum();
        self.message_typed() >= letters
    }
    /// Whether the page goes on by itself: battle text ending in `$EC`
    /// waits [`Game::message_wait_frames`] (`$56:$4574`), which buttons do not cut
    /// short. `$FA` pages, the last page of a battle's closing text and
    /// text outside battle wait for A.
    pub fn message_runs_on(&self) -> bool {
        if !self.battle_text_up()
            || self.current_page().button
            || self.message_wait_frames().is_none()
        {
            return false;
        }
        !self.message_last_page()
            || (self.return_scene == Scene::Battle && self.pending_join.is_none())
    }
    /// The shown page's BeastTail hold at the current speed.
    pub fn message_hold_frames(&self) -> u16 {
        let speed = u16::from(self.message_speed());
        match self.current_page().hold {
            Some(HOLD_STATE) => 5,
            _ if speed == 7 => 0,
            Some(HOLD_LONG) => 0x20 + 10 * speed,
            Some(_) => 10 * (speed + 1),
            None => 0,
        }
    }
    /// Whether the page is through its `$FC` pause.
    pub fn message_paused(&self) -> bool {
        self.current_page().pause && self.message_wait < MESSAGE_PAUSE_FRAMES
    }
    /// Called once per frame while a message shows: types the page and
    /// moves battle text on after its wait.
    pub fn tick_message(&mut self) {
        if self.scene != Scene::Message {
            return;
        }
        self.sync_message_page();
        if self.typed_page != self.message_page {
            self.restart_message_page();
        }
        let typed = self.message_page_typed();
        self.message_frames = self.message_frames.saturating_add(1);
        // `$50:$5EF9` holds the text until the hit animation is done.
        if !typed || self.battle_animation_pending() {
            return;
        }
        self.message_wait = self.message_wait.saturating_add(1);
        if !self.message_runs_on() {
            return;
        }
        let pause = if self.current_page().pause {
            MESSAGE_PAUSE_FRAMES
        } else {
            0
        };
        let wait = self.message_wait_frames().unwrap_or(MESSAGE_WAIT_FRAMES);
        if self.message_wait >= pause + wait + self.message_hold_frames() {
            self.advance_message(true);
        }
    }
    /// The next page, or the message's end.
    pub(crate) fn advance_message(&mut self, confirm: bool) {
        if !self.message_last_page() {
            if confirm {
                self.message_page += 1;
                self.restart_message_page();
            }
            return;
        }
        // The join prompt (`$51:$5D91`) waits for A (yes) or B (no).
        if self.pending_join.is_some() {
            let next = self.answer_join(confirm);
            if !next.is_empty() {
                self.battle_message = next;
                self.message_page = 0;
                return;
            }
        } else if !confirm {
            return;
        }
        self.message_page = 0;
        // `$50:$6418`/`$55:$4DAB`: the battle fades to white
        // before field mode (`C88A` = 1) fades the room in.
        if self.story.enabled
            && self.story.get(crate::story::BATTLE_SCREEN) == 1
            && matches!(self.return_scene, Scene::Farm | Scene::Dungeon)
        {
            self.story.set(crate::story::BATTLE_SCREEN, 2);
            self.start_rom_fade(4);
            return;
        }
        self.close_message();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_lines_and_codes_make_pages() {
        let text = format!(
            " {WINDOW}Slime\nattacks! {WINDOW}{INSTANT}Slib\nreceives{PAUSE}{WINDOW}4 damage\npts! {WINDOW}Terry knocks\nout Slime!{BUTTON}"
        );
        let pages = message_pages(&text);
        let lines: Vec<Vec<String>> = pages
            .iter()
            .map(|p| {
                p.lines
                    .iter()
                    .map(|&(a, b)| shown_text(&text[a..b]))
                    .collect()
            })
            .collect();
        assert_eq!(
            lines,
            [
                vec!["Slime", "attacks!"],
                vec!["Slib", "receives"],
                vec!["4 damage", "pts!"],
                vec!["Terry knocks", "out Slime!"]
            ]
        );
        assert!(pages[1].instant && pages[1].pause && !pages[2].instant);
        assert!(pages[3].button && !pages[0].button);
        assert_eq!(
            plain(&text),
            "Slime attacks! Slib receives 4 damage pts! Terry knocks out Slime!"
        );
    }

    #[test]
    fn a_tab_moves_to_the_second_column() {
        assert_eq!(shown_text("Slib\tMax HP +3"), "Slib    Max HP +3");
        assert_eq!(shown_text("Slimeborg\tATK +1"), "Slimeborg ATK +1");
    }

    #[test]
    fn the_ports_own_text_wraps_into_pages() {
        let text = "X".repeat(40);
        let pages = message_pages(&text);
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[0].lines, [(0, 18), (18, 36)]);
        assert_eq!(pages[1].lines, [(36, 40)]);
    }
}
