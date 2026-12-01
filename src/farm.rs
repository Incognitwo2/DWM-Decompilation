//! Pulio's farm menu: `$04` menu 3, `$12:$442D`.
//!
//! The cartridge keeps 20 roster records of `$95` bytes at `$CAC1` (status
//! byte 0: 0 empty, 1 at the farm, 2 travelling; `+$63` the egg flag) and the
//! party order at `$CA8E`. SLEEP swaps the farm with a second 20-record box
//! in cartridge RAM (`$B124`, `$12:$5FDE`). The port keeps the roster as the
//! party and reserve lists, with each monster's record index in
//! [`PartyMonster::slot`], and the sleeping box in [`Game::sleeping`].
//!
//! States follow the cartridge: `C905` is [`FarmMenu::state`] and `C906`
//! [`FarmMenu::sub`]. Texts are the script's base (`C8F0`) + n.
use crate::game::{Game, PartyMonster};

/// Roster records (`$CAC1`, 20 × `$95` bytes) and sleeping-box records
/// (`$B124`).
pub const ROSTER_SLOTS: usize = 20;
/// The unassigned record index of a monster the port has just created.
pub const NO_SLOT: u8 = 255;

/// A window the menu has drawn over the field, in drawing order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FarmWindow {
    /// `$710C` (column 0, row 0): DROP OFF, PICK UP, CHECK, SEPARATE,
    /// SLEEP, EXIT; cursor `C8DA`.
    Main,
    /// `$71AA` (column 13): WHO and the party's names; cursor `C8DB` or,
    /// when replacing from PICK UP, `C8DE`.
    Who(Cursor),
    /// `$759A` (column 9, row 10): the name, gender, level and a `P` for a
    /// party member of the row under a cursor (`$4682`/`$49E5`, redrawn as
    /// the cursor moves).
    NameBox(Cursor),
    /// `$71F4` (column 13): WHO and four farm names a page; cursor `C8E2`.
    Grid,
    /// `$77CD` (column 7, row 4): four eggs a page with their gender.
    EggGrid,
    /// `$7768` (column 0, row 4): the monster and egg counts, awake and
    /// asleep; cursor `C8DB`.
    Counts,
    /// `$7B42` (column 0, row 8): INFO / OK, or `$7B6C` for an egg.
    InfoOk(Cursor, bool),
    /// `$6F54` (column 0, row 8): YES / NO; cursor `C8DD`.
    YesNo,
    /// `$78AB` (column 14, row 8): SLEEP's YES / NO; cursor `C8E2`.
    SleepYesNo,
}

/// The cursor variable a window shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cursor {
    Main,
    Party,
    Confirm,
    Yes,
    Swap,
    Grid,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FarmMenu {
    /// `C905`: 0 set up, 1 redraw the menu after a text, 2 choose, 3 run the
    /// choice, 4 close.
    pub state: u8,
    /// `C906`: the choice's own state.
    pub sub: u8,
    /// `C8DA`: the main menu row; bit 7 once chosen.
    pub main: u8,
    /// `C8DB`: the party row (DROP OFF) or MONSTER/EGG (CHECK, SEPARATE).
    pub party: u8,
    /// `C8DC`: INFO/OK.
    pub confirm: u8,
    /// `C8DD`: YES/NO.
    pub yes: u8,
    /// `C8DE`: the party row PICK UP replaces, or SEPARATE's INFO/OK.
    pub swap: u8,
    /// `C8E2`: the row on the page; SLEEP's YES/NO.
    pub grid: u8,
    /// `C8E3`: the page of four.
    pub page: u8,
    /// `C0D8`: the listed record indices.
    pub list: Vec<u8>,
    /// `C90C`: the blink counter of the moving cursor.
    pub blink: u8,
    /// The cursor that takes input.
    pub active: Option<Cursor>,
    pub windows: Vec<FarmWindow>,
    /// The `$07:$6468` INFO screen: the listed records and the shown one.
    pub info: Option<(Vec<u8>, usize)>,
}

impl FarmMenu {
    pub fn cursor(&self, c: Cursor) -> u8 {
        match c {
            Cursor::Main => self.main,
            Cursor::Party => self.party,
            Cursor::Confirm => self.confirm,
            Cursor::Yes => self.yes,
            Cursor::Swap => self.swap,
            Cursor::Grid => self.grid,
        }
    }
    fn cursor_mut(&mut self, c: Cursor) -> &mut u8 {
        match c {
            Cursor::Main => &mut self.main,
            Cursor::Party => &mut self.party,
            Cursor::Confirm => &mut self.confirm,
            Cursor::Yes => &mut self.yes,
            Cursor::Swap => &mut self.swap,
            Cursor::Grid => &mut self.grid,
        }
    }
    /// The record under the grid cursor (`$49E5`: `C0D8[4 × C8E3 + C8E2]`).
    pub fn picked(&self) -> Option<u8> {
        self.list
            .get(usize::from(self.page) * 4 + usize::from(self.grid & 0x7f))
            .copied()
    }
    /// The rows on the shown page (`$4241`).
    pub fn page_rows(&self) -> u8 {
        let count = self.list.len() as u8;
        let pages = count.div_ceil(4).max(1);
        if self.page + 1 >= pages {
            count.saturating_sub(self.page * 4).max(1)
        } else {
            4
        }
    }
    /// `$41EF` restores the field under the windows.
    fn clear(&mut self) {
        self.windows.clear();
    }
    /// `$44CB`: the main menu (and the text window frame `$2E07`).
    fn main_menu(&mut self) {
        self.clear();
        self.windows.push(FarmWindow::Main);
    }
    fn draw(&mut self, w: FarmWindow) {
        self.windows.push(w);
    }
    /// `$43E2`/`$43C0` draw a cursor; `$4323` restarts its blink.
    fn take_input(&mut self, c: Cursor) {
        self.active = Some(c);
        self.blink = 0;
    }
}

/// `$42CA`: up/down wrap over `rows`; A sets bit 7.
enum Press {
    None,
    A,
    B,
}

impl Game {
    /// The roster's records, party first (`$CAC1` status 2), then the farm.
    fn by_slot(&self, slot: u8) -> Option<&PartyMonster> {
        self.party
            .iter()
            .chain(&self.reserve)
            .find(|m| m.slot == slot)
    }
    pub fn farm_monster(&self, slot: u8) -> Option<&PartyMonster> {
        self.by_slot(slot)
    }
    /// Gives each new monster the first free record, as the cartridge's
    /// creation routines take the first empty `$CAC1` record.
    pub fn normalize_roster(&mut self) {
        let mut used = [false; ROSTER_SLOTS];
        let mut missing = false;
        for m in self.party.iter_mut().chain(self.reserve.iter_mut()) {
            let s = usize::from(m.slot);
            if s < ROSTER_SLOTS && !used[s] {
                used[s] = true;
            } else {
                m.slot = NO_SLOT;
                missing = true;
            }
        }
        if missing {
            for m in self.party.iter_mut().chain(self.reserve.iter_mut()) {
                if m.slot == NO_SLOT
                    && let Some(free) = used.iter().position(|u| !u)
                {
                    used[free] = true;
                    m.slot = free as u8;
                }
            }
        }
        let mut used = [false; ROSTER_SLOTS];
        let mut missing = false;
        for m in &mut self.sleeping {
            let s = usize::from(m.slot);
            if s < ROSTER_SLOTS && !used[s] {
                used[s] = true;
            } else {
                missing = true;
                m.slot = NO_SLOT;
            }
        }
        if missing {
            for m in &mut self.sleeping {
                if m.slot == NO_SLOT
                    && let Some(free) = used.iter().position(|u| !u)
                {
                    used[free] = true;
                    m.slot = free as u8;
                }
            }
        }
    }
    /// `$4CB7`/`$4CE5`: the farm's records (status 1, no egg) in record order.
    fn farm_records(&self) -> Vec<u8> {
        let mut v: Vec<u8> = self
            .reserve
            .iter()
            .filter(|m| !m.egg)
            .map(|m| m.slot)
            .collect();
        v.sort_unstable();
        v
    }
    /// `$5670`/`$56A6` (CHECK, party included) and `$5AB4`/`$5AEE`
    /// (SEPARATE, farm only): the records holding monsters (`C8DB` = 0) or
    /// eggs (1).
    fn kind_records(&self, eggs: bool, with_party: bool) -> Vec<u8> {
        let party = self.party.iter().filter(|_| with_party);
        let mut v: Vec<u8> = party
            .chain(&self.reserve)
            .filter(|m| m.egg == eggs)
            .map(|m| m.slot)
            .collect();
        v.sort_unstable();
        v
    }
    /// The `$7768` counts: farm monsters, farm eggs, sleeping monsters and
    /// sleeping eggs (`$5504`; the last two only once the box exists,
    /// `$CA41` bit 7).
    pub fn farm_counts(&self) -> [usize; 4] {
        let farm = |egg: bool| self.reserve.iter().filter(|m| m.egg == egg).count();
        let asleep = |egg: bool| self.sleeping.iter().filter(|m| m.egg == egg).count();
        [farm(false), farm(true), asleep(false), asleep(true)]
    }
    /// The record a [`FarmWindow::NameBox`] shows.
    pub fn farm_name_slot(&self, c: Cursor) -> Option<u8> {
        let f = self.farm.as_ref()?;
        match c {
            Cursor::Grid => f.picked(),
            _ => self.party_slot(f.cursor(c)),
        }
    }
    fn party_slot(&self, row: u8) -> Option<u8> {
        self.party.get(usize::from(row & 0x7f)).map(|m| m.slot)
    }
    fn farm_text(&mut self, base: u16, n: u16) {
        self.story_say(usize::from(base + n));
    }
    fn farm_mut(&mut self) -> &mut FarmMenu {
        self.farm.get_or_insert_with(FarmMenu::default)
    }
    /// `$45EC`: no party, so only PICK UP applies.
    fn farm_no_party(&mut self) {
        self.story_say(0x6e1);
        self.farm_mut().state = 1;
    }
    /// The shared return to the main menu: "Anything else?" (`+1`).
    fn farm_back(&mut self, base: u16) {
        self.farm_text(base, 1);
        let f = self.farm_mut();
        f.state = 1;
        f.active = None;
    }
    /// `$01:$05`: the party's records become status 2, the others 1.
    fn farm_set_party(&mut self, row: usize, slot: Option<u8>) {
        // `CA8E[row]` = the record, or `$FF` to drop it.
        if row < self.party.len() {
            let old = self.party.remove(row);
            self.reserve.push(old);
        }
        if let Some(slot) = slot
            && let Some(i) = self.reserve.iter().position(|m| m.slot == slot)
        {
            let m = self.reserve.remove(i);
            let at = row.min(self.party.len());
            self.party.insert(at, m);
        }
        if self.active_index >= self.party.len() {
            self.active_index = 0;
        }
        self.party_choice = self.active_index;
    }
    /// Runs one frame of the menu while no text is printing; true once it
    /// has closed.
    pub fn farm_step(&mut self, base: u16) -> bool {
        self.normalize_roster();
        let f = self.farm_mut();
        f.blink = f.blink.wrapping_add(1);
        // `C8EC`: the INFO screen runs instead until B returns.
        if f.info.is_some() {
            return false;
        }
        match f.state {
            0 => {
                // `$443B`: clear `C8DA`-`C8E1`; the script has greeted.
                *f = FarmMenu {
                    state: 1,
                    ..FarmMenu::default()
                };
            }
            1 => {
                // `$44B4`: once the text has printed, draw the menu.
                f.state = 2;
                f.main_menu();
                f.take_input(Cursor::Main);
            }
            2 => {}
            3 => {
                let choice = f.main & 0x7f;
                match choice {
                    0 => self.farm_drop_off(base),
                    1 => self.farm_pick_up(base),
                    2 => self.farm_check(base),
                    3 => self.farm_separate(base),
                    4 => self.farm_sleep(base),
                    _ => self.farm_mut().state = 4,
                }
            }
            _ => {
                // `$4550`: restore the field and end the menu.
                self.farm = None;
                return true;
            }
        }
        false
    }
    /// The INFO screen `$07:$6468`: up/down step through the list, B
    /// returns with the shown index (`C934`).
    fn farm_info_input(&mut self, key: i32) {
        let Some(f) = self.farm.as_mut() else {
            return;
        };
        let Some((list, index)) = f.info.as_mut() else {
            return;
        };
        let count = list.len().max(1);
        if crate::input::up(key) {
            *index = (*index + count - 1) % count;
        } else if crate::input::down(key) {
            *index = (*index + 1) % count;
        } else if matches!(key, 27 | 120) {
            let index = *index as u8;
            f.info = None;
            // `C934` comes back as the row (party lists) or page and row.
            f.blink = 0;
            if f.windows
                .iter()
                .any(|w| matches!(w, FarmWindow::Grid | FarmWindow::EggGrid))
            {
                f.grid = (f.grid & 0x80) | (index & 3);
                f.page = index >> 2;
            } else if f.sub == 30 {
                f.swap = (f.swap & 0x80) | index;
            } else {
                f.party = (f.party & 0x80) | index;
            }
        }
    }
    /// Keys for the menu; true when it took the key.
    pub fn farm_input(&mut self, key: i32) -> bool {
        let Some(f) = self.farm.as_mut() else {
            return false;
        };
        if f.info.is_some() {
            self.farm_info_input(key);
            return true;
        }
        let Some(c) = f.active else {
            return true;
        };
        let press = if matches!(key, 13 | 32 | 122) {
            Press::A
        } else if matches!(key, 27 | 120) {
            Press::B
        } else {
            Press::None
        };
        if c == Cursor::Grid {
            let rows = f.page_rows();
            let pages = (f.list.len() as u8).div_ceil(4).max(1);
            let row = f.grid & 0x7f;
            if crate::input::up(key) {
                f.grid = (row + rows - 1) % rows;
            } else if crate::input::down(key) {
                f.grid = (row + 1) % rows;
            } else if matches!(key, 1073741904 | 97) || matches!(key, 1073741903 | 100) {
                // `$4241`: left/right turn the page with wraparound and keep
                // the row where the new page has it.
                let right = matches!(key, 1073741903 | 100);
                f.page = if right {
                    (f.page + 1) % pages
                } else {
                    (f.page + pages - 1) % pages
                };
                let rows = f.page_rows();
                f.grid = row.min(rows - 1);
            }
        } else if crate::input::up(key) || crate::input::down(key) {
            let rows = self.farm_rows(c);
            let f = self.farm.as_mut().unwrap();
            let v = f.cursor_mut(c);
            let row = *v & 0x7f;
            *v = if crate::input::up(key) {
                (row + rows - 1) % rows
            } else {
                (row + 1) % rows
            };
            f.blink = 0;
        }
        let f = self.farm.as_mut().unwrap();
        match press {
            Press::None => return true,
            Press::A => {
                if c != Cursor::Grid {
                    *f.cursor_mut(c) |= 0x80;
                }
            }
            Press::B => {}
        }
        self.farm_press(c, matches!(press, Press::A));
        true
    }
    fn farm_rows(&self, c: Cursor) -> u8 {
        let f = self.farm.as_ref().unwrap();
        // The party lists (DROP OFF's `C8DB`, PICK UP's `C8DE`) hold the
        // party; the others are two-row windows.
        match c {
            Cursor::Main => 6,
            Cursor::Party if f.main & 0x7f == 0 => self.party.len().max(1) as u8,
            Cursor::Swap if f.main & 0x7f == 1 => self.party.len().max(1) as u8,
            _ => 2,
        }
    }
    /// A (`$59`) or B on the active cursor.
    fn farm_press(&mut self, c: Cursor, a: bool) {
        let base = self.story_menu_base();
        if a {
            self.play_sound(0x59);
        }
        let f = self.farm.as_mut().unwrap();
        if c == Cursor::Main {
            if a {
                // `$4507`: run the choice from its state 0.
                f.state = 3;
                f.sub = 0;
                f.active = None;
                (f.party, f.confirm, f.yes, f.swap, f.grid, f.page) = (0, 0, 0, 0, 0, 0);
                f.list.clear();
            } else {
                // `$44F6`: B (or Start) closes the menu.
                f.state = 4;
                f.active = None;
            }
            return;
        }
        f.active = None;
        match f.main & 0x7f {
            0 => self.drop_off_press(base, a),
            1 => self.pick_up_press(base, a),
            2 => self.check_press(base, a),
            3 => self.separate_press(base, a),
            _ => self.sleep_press(base, a),
        }
    }
    /// The text base `C8F0` the `$04` command left.
    fn story_menu_base(&self) -> u16 {
        u16::from(self.story.get(0xc8f0)) | u16::from(self.story.get(0xc8f1)) << 8
    }
    fn farm_open_info(&mut self, list: Vec<u8>, index: u8) {
        let f = self.farm_mut();
        f.info = Some((list, usize::from(index)));
        f.sub += 1;
    }

    // DROP OFF (`$4588`, states `$45BA`-`$4BBA`).
    fn farm_drop_off(&mut self, base: u16) {
        let sub = self.farm_mut().sub;
        match sub {
            0 => match self.party.len() {
                0 => self.farm_no_party(),
                1 => {
                    // `+4`: the party would be empty; offer a swap when the
                    // farm has a monster.
                    self.farm_text(base, 4);
                    let any = !self.farm_records().is_empty();
                    let f = self.farm_mut();
                    if any {
                        f.yes = 0;
                        f.sub = 10;
                    } else {
                        f.sub = 7;
                    }
                }
                _ => {
                    self.farm_text(base, 3);
                    self.farm_mut().sub = 1;
                }
            },
            1 => {
                // `$4621`: the party list and the chosen monster's box.
                let f = self.farm_mut();
                f.main_menu();
                f.draw(FarmWindow::Who(Cursor::Party));
                f.draw(FarmWindow::NameBox(Cursor::Party));
                f.take_input(Cursor::Party);
                f.sub = 2;
            }
            3 => {
                self.farm_text(base, 5);
                self.farm_mut().sub = 4;
            }
            4 => {
                self.play_sound(0x5c);
                let f = self.farm_mut();
                f.draw(FarmWindow::InfoOk(Cursor::Confirm, false));
                f.take_input(Cursor::Confirm);
                f.sub = 5;
            }
            6 => {
                // `$4841`: `CA8E[C8DB]` = `$FF`, then `$01:$05`.
                let row = usize::from(self.farm_mut().party & 0x7f);
                self.farm_set_party(row, None);
                self.farm_text(base, 6);
                self.farm_mut().sub = 7;
            }
            7 | 20 => self.farm_back(base),
            8 => {
                let list: Vec<u8> = self.party.iter().map(|m| m.slot).collect();
                let i = self.farm_mut().party & 0x7f;
                self.farm_open_info(list, i);
            }
            9 => {
                // `$48AB`: back from INFO with the shown member.
                let f = self.farm_mut();
                f.party |= 0x80;
                f.main_menu();
                f.draw(FarmWindow::Who(Cursor::Party));
                f.draw(FarmWindow::NameBox(Cursor::Party));
                f.draw(FarmWindow::InfoOk(Cursor::Confirm, false));
                f.take_input(Cursor::Confirm);
                self.farm_text(base, 5);
                self.farm_mut().sub = 5;
            }
            10 => {
                self.farm_text(base, 7);
                self.farm_mut().sub = 11;
            }
            11 => {
                self.play_sound(0x5c);
                let f = self.farm_mut();
                f.draw(FarmWindow::YesNo);
                f.take_input(Cursor::Yes);
                f.sub = 12;
            }
            13 => {
                // `$4993`: the farm list, "with which one?" (`+8`).
                let list = self.farm_records();
                let f = self.farm_mut();
                f.list = list;
                f.grid = 0;
                f.page = 0;
                self.farm_text(base, 8);
                self.farm_mut().sub = 14;
            }
            14 => {
                self.farm_draw_grid(false, true);
                self.farm_mut().sub = 15;
            }
            16 => {
                self.farm_text(base, 9);
                self.farm_mut().sub = 17;
            }
            17 => {
                self.play_sound(0x5c);
                let f = self.farm_mut();
                f.draw(FarmWindow::InfoOk(Cursor::Confirm, false));
                f.take_input(Cursor::Confirm);
                f.sub = 18;
            }
            19 => {
                // `$4B1E`: the farm monster takes the only party place.
                let picked = self.farm_mut().picked();
                self.farm_names(self.party.first().map(|m| m.slot), picked);
                self.farm_set_party(0, picked);
                self.farm_text(base, 10);
                self.farm_mut().sub = 20;
            }
            21 => {
                let f = self.farm_mut();
                let i = f.page * 4 + (f.grid & 0x7f);
                let list = f.list.clone();
                self.farm_open_info(list, i);
            }
            22 => {
                self.farm_draw_grid(false, true);
                let f = self.farm_mut();
                f.draw(FarmWindow::InfoOk(Cursor::Confirm, false));
                f.take_input(Cursor::Confirm);
                self.farm_text(base, 9);
                self.farm_mut().sub = 18;
            }
            _ => {}
        }
    }
    fn drop_off_press(&mut self, base: u16, a: bool) {
        let f = self.farm_mut();
        match f.sub {
            2 if !a => {
                self.farm_back(base);
            }
            2 => {
                f.confirm = 0;
                f.sub = 3;
            }
            5 if !a => {
                let f = self.farm_mut();
                f.party &= 0x7f;
                f.main_menu();
                f.draw(FarmWindow::Who(Cursor::Party));
                f.draw(FarmWindow::NameBox(Cursor::Party));
                f.take_input(Cursor::Party);
                f.sub = 2;
                self.farm_text(base, 3);
            }
            5 => f.sub = if f.confirm == 0x81 { 6 } else { 8 },
            12 if !a || f.yes == 0x81 => self.farm_back(base),
            12 => f.sub = 13,
            15 if !a => {
                // `$4A5C`: back to the YES/NO under "Replace it?".
                let f = self.farm_mut();
                f.main_menu();
                f.yes &= 0x7f;
                f.draw(FarmWindow::YesNo);
                f.take_input(Cursor::Yes);
                f.sub = 12;
                self.farm_text(base, 7);
            }
            15 => {
                f.confirm = 0;
                f.sub = 16;
            }
            18 if !a => {
                self.farm_draw_grid(false, true);
                self.farm_text(base, 8);
                self.farm_mut().sub = 15;
            }
            18 => f.sub = if f.confirm == 0x81 { 19 } else { 21 },
            _ => {}
        }
    }
    /// `C180`/`C190` for "I replaced X with Y!".
    fn farm_names(&mut self, old: Option<u8>, new: Option<u8>) {
        let name = |g: &Self, s: Option<u8>| {
            s.and_then(|s| g.by_slot(s))
                .map(|m| m.display_name().to_string())
                .unwrap_or_default()
        };
        let (a, b) = (name(self, old), name(self, new));
        self.set_subject_text(0xc180, &a);
        self.set_subject_text(0xc190, &b);
    }
    /// `$49BA`/`$5083`: the main menu, the name box and the farm grid;
    /// `$4D32` adds no YES/NO, `$5083` (PICK UP's replace) the YES/NO.
    fn farm_draw_grid(&mut self, eggs: bool, name_box: bool) {
        let f = self.farm_mut();
        f.main_menu();
        if eggs {
            f.draw(FarmWindow::Counts);
            f.draw(FarmWindow::EggGrid);
        } else {
            if name_box {
                f.draw(FarmWindow::NameBox(Cursor::Grid));
            }
            f.draw(FarmWindow::Grid);
        }
        f.take_input(Cursor::Grid);
    }

    // PICK UP (`$4C2B`, states `$4C6D`-`$5450`).
    fn farm_pick_up(&mut self, base: u16) {
        let sub = self.farm_mut().sub;
        match sub {
            0 => {
                let farm = self.farm_records();
                if farm.is_empty() {
                    self.farm_text(base, 0x0c);
                    self.farm_mut().sub = 7;
                } else if self.party.len() == 3 {
                    self.farm_text(base, 0x0d);
                    let f = self.farm_mut();
                    f.yes = 0;
                    f.sub = 10;
                } else {
                    let f = self.farm_mut();
                    f.list = farm;
                    self.farm_text(base, 0x0b);
                    self.farm_mut().sub = 1;
                }
            }
            1 => {
                self.farm_draw_grid(false, true);
                self.farm_mut().sub = 2;
            }
            3 => {
                self.farm_text(base, 0x0e);
                self.farm_mut().sub = 4;
            }
            4 => {
                self.play_sound(0x5c);
                let f = self.farm_mut();
                f.draw(FarmWindow::InfoOk(Cursor::Confirm, false));
                f.take_input(Cursor::Confirm);
                f.sub = 5;
            }
            6 => {
                // `$4EB6`: with no party, record 0 joins and flag 7 is set
                // (`$26A0`); otherwise `CA90` = the pick, then `$01:$05`.
                let picked = if self.party.is_empty() {
                    let zero = self.reserve.iter().any(|m| m.slot == 0);
                    self.story.set_flag(7, true);
                    // Native: a farm without record 0 takes the pick.
                    if zero {
                        Some(0)
                    } else {
                        self.farm_mut().picked()
                    }
                } else {
                    self.farm_mut().picked()
                };
                let row = self.party.len();
                self.farm_set_party(row, picked);
                self.farm_text(base, 0x0f);
                self.farm_mut().sub = 7;
            }
            7 | 20 => self.farm_back(base),
            8 | 21 => {
                let f = self.farm_mut();
                let i = f.page * 4 + (f.grid & 0x7f);
                let list = f.list.clone();
                self.farm_open_info(list, i);
            }
            9 => {
                self.farm_draw_grid(false, true);
                let f = self.farm_mut();
                f.draw(FarmWindow::InfoOk(Cursor::Confirm, false));
                f.take_input(Cursor::Confirm);
                self.farm_text(base, 0x0e);
                self.farm_mut().sub = 5;
            }
            10 => {
                self.farm_text(base, 0x10);
                self.farm_mut().sub = 11;
            }
            11 => {
                self.play_sound(0x5c);
                let f = self.farm_mut();
                f.draw(FarmWindow::YesNo);
                f.take_input(Cursor::Yes);
                f.sub = 12;
            }
            13 => {
                // `$5059`: the farm list, "Replace with which one?" (`+$13`).
                let list = self.farm_records();
                let f = self.farm_mut();
                f.list = list;
                f.grid = 0;
                f.page = 0;
                self.farm_text(base, 0x13);
                self.farm_mut().sub = 14;
            }
            14 => {
                self.farm_draw_grid(false, true);
                self.farm_mut().draw(FarmWindow::YesNo);
                self.farm_mut().take_input(Cursor::Grid);
                self.farm_mut().sub = 15;
            }
            16 => {
                self.farm_text(base, 0x14);
                self.farm_mut().sub = 17;
            }
            17 => {
                self.play_sound(0x5c);
                let f = self.farm_mut();
                f.draw(FarmWindow::InfoOk(Cursor::Confirm, false));
                f.take_input(Cursor::Confirm);
                f.sub = 18;
            }
            19 => {
                // `$51A5`: `CA8E[C8DE]` = the pick.
                let f = self.farm_mut();
                let (row, picked) = (usize::from(f.swap & 0x7f), f.picked());
                let old = self.party_slot(row as u8);
                self.farm_names(old, picked);
                self.farm_set_party(row, picked);
                self.farm_text(base, 0x15);
                self.farm_mut().sub = 20;
            }
            22 => {
                self.farm_draw_grid(false, true);
                let f = self.farm_mut();
                f.draw(FarmWindow::YesNo);
                f.draw(FarmWindow::InfoOk(Cursor::Confirm, false));
                f.take_input(Cursor::Confirm);
                self.farm_text(base, 0x14);
                self.farm_mut().sub = 18;
            }
            23 => {
                self.farm_text(base, 0x11);
                self.farm_mut().sub = 24;
            }
            24 => {
                self.farm_draw_swap_party();
                self.farm_mut().sub = 25;
            }
            26 => {
                self.farm_text(base, 0x12);
                self.farm_mut().sub = 27;
            }
            27 => {
                self.play_sound(0x5c);
                let f = self.farm_mut();
                f.draw(FarmWindow::InfoOk(Cursor::Confirm, false));
                f.take_input(Cursor::Confirm);
                f.sub = 28;
            }
            29 => {
                let list: Vec<u8> = self.party.iter().map(|m| m.slot).collect();
                let i = self.farm_mut().swap & 0x7f;
                self.farm_open_info(list, i);
            }
            30 => {
                self.farm_draw_swap_party();
                let f = self.farm_mut();
                f.swap |= 0x80;
                f.draw(FarmWindow::InfoOk(Cursor::Confirm, false));
                f.take_input(Cursor::Confirm);
                self.farm_text(base, 0x12);
                self.farm_mut().sub = 28;
            }
            _ => {}
        }
    }
    /// `$52EE`: the party list (cursor `C8DE`), its name box and the YES/NO.
    fn farm_draw_swap_party(&mut self) {
        let f = self.farm_mut();
        f.main_menu();
        f.draw(FarmWindow::Who(Cursor::Swap));
        f.draw(FarmWindow::NameBox(Cursor::Swap));
        f.draw(FarmWindow::YesNo);
        f.take_input(Cursor::Swap);
    }
    fn pick_up_press(&mut self, base: u16, a: bool) {
        let f = self.farm_mut();
        match f.sub {
            2 if !a => self.farm_back(base),
            2 => {
                f.confirm = 0;
                f.sub = 3;
            }
            5 if !a => {
                self.farm_draw_grid(false, true);
                self.farm_text(base, 0x0b);
                self.farm_mut().sub = 2;
            }
            5 => f.sub = if f.confirm == 0x81 { 6 } else { 8 },
            12 if !a || f.yes == 0x81 => self.farm_back(base),
            12 => f.sub = 23,
            15 if !a => {
                self.farm_draw_swap_party();
                self.farm_text(base, 0x11);
                self.farm_mut().sub = 25;
            }
            15 => {
                f.confirm = 0;
                f.sub = 16;
            }
            18 if !a => {
                self.farm_draw_grid(false, true);
                self.farm_mut().draw(FarmWindow::YesNo);
                self.farm_mut().take_input(Cursor::Grid);
                self.farm_text(base, 0x13);
                self.farm_mut().sub = 15;
            }
            18 => f.sub = if f.confirm == 0x81 { 19 } else { 21 },
            25 if !a => {
                // `$5368`: back to "Replacing a monster?".
                let f = self.farm_mut();
                f.main_menu();
                f.yes &= 0x7f;
                f.draw(FarmWindow::YesNo);
                f.take_input(Cursor::Yes);
                f.sub = 12;
                self.farm_text(base, 0x10);
            }
            25 => {
                f.confirm = 0;
                f.sub = 26;
            }
            28 if !a => {
                self.farm_draw_swap_party();
                self.farm_mut().swap &= 0x7f;
                self.farm_text(base, 0x11);
                self.farm_mut().sub = 25;
            }
            28 => f.sub = if f.confirm == 0x81 { 13 } else { 29 },
            _ => {}
        }
    }

    // CHECK (`$54AF`, states `$54C5`-`$59A2`).
    fn farm_check(&mut self, base: u16) {
        let sub = self.farm_mut().sub;
        match sub {
            0 if self.party.is_empty() => self.farm_no_party(),
            0 => {
                self.farm_text(base, 0x16);
                self.farm_mut().sub = 1;
            }
            1 => {
                let f = self.farm_mut();
                f.main_menu();
                f.draw(FarmWindow::Counts);
                f.take_input(Cursor::Party);
                f.sub = 2;
            }
            3 => {
                // `$5650`: every record of the kind, party included.
                let eggs = self.farm_mut().party & 1 != 0;
                let list = self.kind_records(eggs, true);
                if list.is_empty() {
                    self.farm_text(base, 0x17);
                    self.farm_mut().sub = 8;
                } else {
                    self.farm_mut().list = list;
                    self.farm_text(base, 0x18);
                    self.farm_mut().sub = 4;
                }
            }
            4 => {
                let eggs = self.farm_mut().party & 1 != 0;
                self.farm_draw_grid(eggs, true);
                if !eggs {
                    // `$56FD` keeps the counts under the farm grid.
                    let f = self.farm_mut();
                    f.windows.insert(1, FarmWindow::Counts);
                }
                self.farm_mut().sub = 5;
            }
            6 => {
                let f = self.farm_mut();
                let i = f.page * 4 + (f.grid & 0x7f);
                let list = f.list.clone();
                self.farm_open_info(list, i);
            }
            7 => {
                // `$5951`: back from INFO to the grid (`+$18`).
                let eggs = self.farm_mut().party & 1 != 0;
                self.farm_draw_grid(eggs, true);
                if !eggs {
                    self.farm_mut().windows.insert(1, FarmWindow::Counts);
                }
                self.farm_text(base, 0x18);
                self.farm_mut().sub = 5;
            }
            8 => self.farm_back(base),
            _ => {}
        }
    }
    fn check_press(&mut self, base: u16, a: bool) {
        let f = self.farm_mut();
        match f.sub {
            2 if !a => self.farm_back(base),
            2 => {
                (f.grid, f.page) = (0, 0);
                f.sub = 3;
            }
            5 if !a => {
                // `$58D7`: back to the counts (`+$16`, state 1).
                self.farm_text(base, 0x16);
                let f = self.farm_mut();
                f.party &= 0x7f;
                f.sub = 1;
            }
            5 => f.sub = 6,
            _ => {}
        }
    }

    // SEPARATE (`$59C6`, states `$59E4`-`$5D8E`).
    fn farm_separate(&mut self, base: u16) {
        let sub = self.farm_mut().sub;
        match sub {
            0 if self.party.is_empty() => self.farm_no_party(),
            0 => {
                self.farm_text(base, 0x1a);
                self.farm_mut().sub = 1;
            }
            1 => {
                let f = self.farm_mut();
                f.main_menu();
                f.draw(FarmWindow::Counts);
                f.take_input(Cursor::Party);
                f.sub = 2;
            }
            3 => {
                // `$5A94`: the farm's records of the kind.
                let eggs = self.farm_mut().party & 1 != 0;
                let list = self.kind_records(eggs, false);
                if list.is_empty() {
                    self.farm_text(base, 0x1b);
                    self.farm_mut().sub = 10;
                } else {
                    self.farm_mut().list = list;
                    self.farm_text(base, 0x1c);
                    self.farm_mut().sub = 4;
                }
            }
            4 => {
                self.farm_separate_grid();
                self.farm_mut().sub = 5;
            }
            6 => {
                self.farm_text(base, 0x1d);
                self.farm_mut().sub = 7;
            }
            7 => {
                // `$5C68`: INFO/OK, or `$7B6C` for an egg.
                self.play_sound(0x5c);
                let eggs = self.farm_mut().party & 1 != 0;
                let f = self.farm_mut();
                f.draw(FarmWindow::InfoOk(Cursor::Swap, eggs));
                f.take_input(Cursor::Swap);
                f.sub = 8;
            }
            9 => {
                // `$5CD9`: the record empties; an egg prints `$0B1D`.
                let Some(slot) = self.farm_mut().picked() else {
                    self.farm_mut().sub = 10;
                    return;
                };
                let name = self
                    .by_slot(slot)
                    .map(|m| m.display_name().to_string())
                    .unwrap_or_default();
                self.set_subject_text(0xc180, &name);
                let egg = self.by_slot(slot).is_some_and(|m| m.egg);
                self.reserve.retain(|m| m.slot != slot);
                if egg {
                    self.story
                        .start_dialogue("Returns the egg\nto the wild.", false);
                } else {
                    self.farm_text(base, 0x1e);
                }
                self.farm_mut().sub = 10;
            }
            10 => self.farm_back(base),
            11 => {
                let f = self.farm_mut();
                let i = f.page * 4 + (f.grid & 0x7f);
                let list = f.list.clone();
                self.farm_open_info(list, i);
            }
            12 => {
                self.farm_separate_grid();
                let eggs = self.farm_mut().party & 1 != 0;
                let f = self.farm_mut();
                f.swap |= 0x80;
                f.draw(FarmWindow::InfoOk(Cursor::Swap, eggs));
                f.take_input(Cursor::Swap);
                self.farm_text(base, 0x1d);
                self.farm_mut().sub = 8;
            }
            _ => {}
        }
    }
    /// `$5B4F`: the counts, then the grid of the chosen kind.
    fn farm_separate_grid(&mut self) {
        let eggs = self.farm_mut().party & 1 != 0;
        self.farm_draw_grid(eggs, true);
        if !eggs {
            self.farm_mut().windows.insert(1, FarmWindow::Counts);
        }
    }
    fn separate_press(&mut self, base: u16, a: bool) {
        let f = self.farm_mut();
        match f.sub {
            2 if !a => self.farm_back(base),
            2 => {
                (f.grid, f.page) = (0, 0);
                f.sub = 3;
            }
            5 if !a => {
                self.farm_text(base, 0x1a);
                let f = self.farm_mut();
                f.party &= 0x7f;
                f.sub = 1;
            }
            5 => {
                f.swap = 0;
                f.sub = 6;
            }
            8 if !a => {
                self.farm_separate_grid();
                self.farm_text(base, 0x1c);
                self.farm_mut().sub = 5;
            }
            8 => f.sub = if f.swap == 0x81 { 9 } else { 11 },
            _ => {}
        }
    }

    // SLEEP (`$5DEC`, states `$5DFE`-`$5FF7`).
    fn farm_sleep(&mut self, base: u16) {
        let sub = self.farm_mut().sub;
        match sub {
            0 if self.party.is_empty() => self.farm_no_party(),
            0 => {
                if !self.reserve.is_empty() {
                    self.farm_text(base, 0x22);
                    self.farm_mut().sub = 1;
                } else if !self.sleeping.is_empty() {
                    self.farm_text(base, 0x25);
                    self.farm_mut().sub = 1;
                } else {
                    // `$06CC`: "No monsters here to take."
                    self.story_say(0x6cc);
                    self.farm_mut().sub = 6;
                }
            }
            1 => {
                let f = self.farm_mut();
                f.main_menu();
                f.draw(FarmWindow::SleepYesNo);
                // `$5E81` moves `C8E2` while `$5E65` drew `C8DC`; both are
                // 0 here, so one variable serves.
                f.yes = 0;
                f.take_input(Cursor::Yes);
                f.sub = 2;
            }
            3 => {
                let n = if self.reserve.is_empty() {
                    0x26
                } else if !self.sleeping.is_empty() {
                    0x24
                } else {
                    0x23
                };
                self.farm_text(base, n);
                self.farm_mut().sub = 5;
            }
            5 => {
                self.farm_swap_sleeping();
                self.farm_mut().clear();
                self.farm_save_without_script();
                self.farm_back(base);
            }
            6 => self.farm_back(base),
            _ => {}
        }
    }
    fn sleep_press(&mut self, base: u16, a: bool) {
        let f = self.farm_mut();
        if f.sub != 2 {
            return;
        }
        if !a || f.yes == 0x81 {
            self.farm_back(base);
        } else {
            f.sub = 3;
        }
    }
    /// `$5F4F`: the k-th record outside the party trades places with
    /// sleeping record k, then `$01:$05` sets the statuses.
    pub fn farm_swap_sleeping(&mut self) {
        self.normalize_roster();
        let mut awake: Vec<Option<PartyMonster>> = vec![None; ROSTER_SLOTS];
        let mut asleep: Vec<Option<PartyMonster>> = vec![None; ROSTER_SLOTS];
        for m in self.reserve.drain(..) {
            let s = usize::from(m.slot);
            awake[s] = Some(m);
        }
        for m in self.sleeping.drain(..) {
            let s = usize::from(m.slot);
            asleep[s] = Some(m);
        }
        let party: Vec<usize> = self.party.iter().map(|m| usize::from(m.slot)).collect();
        let outside = (0..ROSTER_SLOTS).filter(|s| !party.contains(s));
        for (k, s) in outside.enumerate() {
            std::mem::swap(&mut awake[s], &mut asleep[k]);
        }
        for (s, m) in awake.into_iter().enumerate() {
            if let Some(mut m) = m {
                m.slot = s as u8;
                self.reserve.push(m);
            }
        }
        for (s, m) in asleep.into_iter().enumerate() {
            if let Some(mut m) = m {
                m.slot = s as u8;
                self.sleeping.push(m);
            }
        }
    }
    /// `$5F71` saves (`$2128`) with no script or menu running (`C8EB`,
    /// `C905`, `D8D7` and `C8EC` cleared), so loading resumes on the field.
    fn farm_save_without_script(&self) {
        let mut copy = self.clone();
        copy.farm = None;
        copy.story.active = false;
        copy.story.pages.clear();
        copy.save_game();
    }
    /// The menu input dispatch for keys that reach the field while it runs.
    pub fn farm_open(&self) -> bool {
        self.farm.is_some()
    }
}
