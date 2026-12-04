//! The naming screen: `$04` menu 15, `$09:$6120`.
//!
//! The cartridge names the hero (`C8F4` = 0) or a roster record (`C8F4` =
//! species + `$10`, `C8F5` the species, `C8F6` bit 0 set for a female,
//! `C8F2` the record's name). The battle join (`$51:$683D`), the Monster
//! Namer (`$12:$6AA4`) and the shrine's newborn (`$0A:$5CE3`) fill them the
//! same way. States follow `C905` ([`NameEntry::state`]); the name is built
//! in `C0C8`, four letters at most.
use crate::data::{
    ROM_FAMILY_NAMES, ROM_FORBIDDEN_NAMES, ROM_NAMING_TEXT, ROM_SPECIES_FAMILY, ROM_WINDOWS,
};
use crate::game::Game;

/// Letters a name holds (`$6AAD` counts seven bytes; `$6540` stops at four).
pub const NAME_LENGTH: usize = 4;
/// The grid is 17 columns by 5 rows (`C8DA`/`C8DB`); a cell's code is
/// row × 17 + column.
pub const COLUMNS: u8 = 17;
/// Code `$40` is BACK (four tiles) and `$51` END (three).
pub const BACK: u8 = 0x40;
pub const END: u8 = 0x51;
/// `$688E`: the hero's default name, tiles `$D3`-`$D6`.
pub const HERO_DEFAULT: &str = "Terry";

/// Who the name is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameTarget {
    /// Menu 15 with no monster: the hero.
    Hero,
    /// Menu 15 for roster monster n (party first, then the farm).
    Roster(usize),
    /// The battle join's newcomer (`$51:$683D`).
    Join,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameEntry {
    pub target: NameTarget,
    /// `C8F5`; `None` for the hero (`C8F4` = 0).
    pub species: Option<usize>,
    /// `C8F6` bit 0.
    pub female: bool,
    /// `C905`.
    pub state: u8,
    /// `C8DA`/`C8DB`.
    pub column: u8,
    pub row: u8,
    /// `C0C8`.
    pub name: Vec<char>,
    /// `DF0E`: the hero's first B clears the whole default name.
    pub cleared: bool,
    /// `C90C`: the cursor's underline blinks on bit 4.
    pub blink: u8,
    /// `C8DE`: 0 YES, 1 NO.
    pub yes: u8,
    /// The open question: its pages, the page shown and whether the last
    /// one waits for a press (`$F7`).
    pub text: Option<(Vec<String>, usize, bool)>,
    /// The YES/NO window (`$09:$6EB0`) is open.
    pub asking: bool,
    /// State 10 wrote the name back.
    pub done: bool,
}

impl NameEntry {
    /// The cell under the cursor.
    pub fn code(&self) -> u8 {
        self.row * COLUMNS + self.column
    }
    pub fn text(&self) -> String {
        self.name.iter().collect()
    }
}

/// The character the letter page (`$09:$7DC9`) shows at `code`. Digits sit
/// at tiles `$04`-`$0D` of the naming font; `$64C8` reads them back through
/// a remap whose tiles print the same digits in the text font.
pub fn grid_letter(code: u8) -> Option<char> {
    let (row, column) = (code / COLUMNS, code % COLUMNS);
    // The BACK and END labels are commands, not letters.
    if row >= 5 || (BACK..BACK + 4).contains(&code) || (END..END + 3).contains(&code) {
        return None;
    }
    let window = ROM_WINDOWS
        .iter()
        .find(|w| w.bank == 9 && w.address == 0x7dc9)?;
    let x = usize::from(if column < 13 { 1 + column } else { 2 + column });
    let y = usize::from(1 + 2 * row);
    let tile = *window.tiles.get(y * usize::from(window.width) + x)?;
    Some(match tile {
        0x04..=0x0d => char::from(b'0' + tile - 4),
        0x24..=0x3d => char::from(b'A' + tile - 0x24),
        0x3e..=0x57 => char::from(b'a' + tile - 0x3e),
        0x5c => '\'',
        0x5e => ',',
        0x5f => '.',
        0x60 => ';',
        0x61 => '…',
        0x62 => ' ',
        0x63 => '!',
        0x64 => '?',
        _ => return None,
    })
}

/// A family name from bank `$41` mode 3: `index` picks one of the family's
/// sixteen.
pub fn family_name(species: usize, index: u8) -> &'static str {
    let family = usize::from(ROM_SPECIES_FAMILY.get(species).copied().unwrap_or(0));
    ROM_FAMILY_NAMES
        .get((family << 4) | usize::from(index & 15))
        .copied()
        .unwrap_or("")
}

impl Game {
    /// Opens the screen for `target` (states 0-1: `$617D` loads the current
    /// name through `$621F`).
    pub fn open_naming(&mut self, target: NameTarget) {
        let monster = match target {
            NameTarget::Hero => None,
            NameTarget::Roster(i) => self.roster_mut(i).map(|m| m.clone()),
            NameTarget::Join => self.pending_join.as_ref().map(|j| j.monster.clone()),
        };
        let name: String = match &monster {
            None if self.story.name.is_empty() => HERO_DEFAULT.into(),
            None => self.story.name.clone(),
            Some(m) if !m.nickname.is_empty() => m.nickname.clone(),
            // The cartridge names every new record from its family
            // (`$01:$4D4B`, a random one of sixteen); the port's records
            // are unnamed until here.
            Some(m) => {
                let pick = self.rng.byte();
                family_name(m.species, pick).into()
            }
        };
        self.naming = Some(NameEntry {
            target,
            species: monster.as_ref().map(|m| m.species),
            female: monster.as_ref().is_some_and(|m| m.female),
            state: 2,
            column: 0,
            row: 0,
            name: name.chars().collect(),
            cleared: false,
            blink: 0,
            yes: 0,
            text: None,
            asking: false,
            done: false,
        });
    }

    /// One frame of the screen's states after the draw (`$626A`).
    pub fn tick_naming(&mut self) {
        // A save made while menu 15 was open starts it again.
        if self.naming.is_none() && self.story.naming {
            self.open_story_naming();
        }
        let Some(n) = self.naming.as_mut() else {
            return;
        };
        match n.state {
            2 => {
                n.state = 3;
                n.blink = 0;
            }
            3 => n.blink = n.blink.wrapping_add(1),
            // `$66B3`: END.
            4 => {
                n.blink = 0;
                let (species, female, empty) = (n.species, n.female, n.name.is_empty());
                // `$688E`: the hero's default, or a family name picked by the
                // generator's low three bits and the gender.
                let default: Option<Vec<char>> = match species {
                    _ if !empty => None,
                    None => Some(HERO_DEFAULT.chars().collect()),
                    Some(species) => {
                        let pick = self.rng.byte() & 7 | if female { 8 } else { 0 };
                        Some(family_name(species, pick).chars().collect())
                    }
                };
                let n = self.naming.as_mut().unwrap();
                if let Some(name) = default {
                    n.name = name;
                }
                if forbidden(&n.text()) {
                    // `$66D9`: "Please choose another name."
                    n.text = Some(naming_text(1, "", ""));
                    n.state = 5;
                } else {
                    n.state = 6;
                }
            }
            // `$66ED`: back to the grid once the text closes.
            5 => {
                if n.text.is_none() {
                    n.state = 2;
                }
            }
            // `$6702`: the question.
            6 => {
                let name = n.text();
                let (id, subject) = match n.species {
                    None => (0, String::new()),
                    Some(species) => {
                        let gender = if n.female { '♀' } else { '♂' };
                        let kind = format!("{}{gender}", crate::game::species(species).name);
                        let target = n.target;
                        let taken = self.name_taken(&name, target);
                        (if taken { 3 } else { 2 }, kind)
                    }
                };
                let n = self.naming.as_mut().unwrap();
                n.cleared = false;
                n.text = Some(naming_text(id, &name, &subject));
                n.yes = 0;
                n.state = 7;
            }
            // `$676B`: the YES/NO box once the last page is up.
            7 => {
                if n.text.as_ref().is_some_and(|(p, i, _)| i + 1 >= p.len()) {
                    n.asking = true;
                    n.state = 8;
                    self.play_sound(0x5c);
                }
            }
            // `$616F`: a frame before the name is written (`$67DD`).
            9 => n.state = 10,
            10 => {
                n.done = true;
                if n.target == NameTarget::Join {
                    self.finish_join_naming();
                } else if let Some(n) = self.naming.take() {
                    self.finish_story_naming(&n);
                }
            }
            _ => {}
        }
    }

    /// Input for the open screen; always consumes the key.
    pub fn naming_input(&mut self, key: i32) {
        let Some(n) = self.naming.as_mut() else {
            return;
        };
        let a = matches!(key, 13 | 32 | 122);
        let b = matches!(key, 27 | 120 | 8);
        // Pages of a question turn on a press.
        if let Some((pages, page, wait)) = &mut n.text {
            if n.asking {
                // Fall through to the YES/NO box.
            } else if (a || b) && *page + 1 < pages.len() {
                *page += 1;
                return;
            } else if (a || b) && *wait {
                n.text = None;
                return;
            } else {
                return;
            }
        }
        match n.state {
            3 => self.naming_grid_input(key),
            // `$678F`.
            8 => {
                if crate::input::up(key) || crate::input::down(key) {
                    n.yes ^= 1;
                } else if a || b {
                    if a {
                        self.play_sound(0x59);
                    }
                    let n = self.naming.as_mut().unwrap();
                    n.asking = false;
                    n.text = None;
                    n.state = if a && n.yes == 0 { 9 } else { 2 };
                }
            }
            _ => {}
        }
    }

    /// `$62FC`: the d-pad, then A, B and Start on the letter grid.
    fn naming_grid_input(&mut self, key: i32) {
        use crate::input::{DOWN, LEFT, RIGHT, UP};
        let left = matches!(key, LEFT | 97);
        let right = matches!(key, RIGHT | 100);
        let up = matches!(key, UP | 119);
        let down = matches!(key, DOWN | 115);
        let a = matches!(key, 13 | 32 | 122);
        let b = matches!(key, 27 | 120 | 8);
        let start = key == 9;
        let Some(n) = self.naming.as_mut() else {
            return;
        };
        if left || right || up || down {
            if left {
                // Rows 3 and 4 wrap to BACK and END.
                n.column = match n.column.checked_sub(1) {
                    Some(c) => c,
                    None if n.row >= 3 => 13,
                    None => 16,
                };
            } else if right {
                n.column = if n.column + 1 >= COLUMNS {
                    0
                } else {
                    n.column + 1
                };
            } else if up {
                n.row = match (n.column, n.row.checked_sub(1)) {
                    (_, Some(r)) => r,
                    (0..=5, None) => 4,
                    (6..=12, None) => 3,
                    (_, None) => {
                        n.column = 13;
                        4
                    }
                };
            } else {
                n.row = match n.column {
                    0..=5 => (n.row + 1) % 5,
                    6..=12 => (n.row + 1) % 4,
                    _ if n.row < 2 => n.row + 1,
                    _ => {
                        n.column = 13;
                        (n.row + 1) % 5
                    }
                };
            }
            n.blink = 0;
            // `$63F5`: cells off the page skip to their neighbours.
            match n.code() {
                0x4a => n.column = if right { 13 } else { 6 },
                0x50 => n.column = if left { 5 } else { 13 },
                0x41..=0x43 | 0x52..=0x54 => n.column = if right { 0 } else { 10 },
                _ => {}
            }
            return;
        }
        if b || a && n.code() == BACK {
            // `$6460`: the hero's untouched name goes all at once.
            if n.name.is_empty() {
                return;
            }
            if !n.cleared && n.species.is_none() {
                n.cleared = true;
                n.name.clear();
            } else {
                n.name.pop();
            }
            return;
        }
        if a {
            let code = n.code();
            if code == END {
                n.state = 4;
                return;
            }
            if n.name.len() >= NAME_LENGTH {
                // `$6540`: a full name sends the cursor to END.
                n.column = 13;
                n.row = 4;
                return;
            }
            let Some(letter) = grid_letter(code) else {
                return;
            };
            n.name.push(letter);
            if n.name.len() >= NAME_LENGTH {
                n.column = 13;
                n.row = 4;
            }
            self.play_sound(0x59);
            return;
        }
        if start {
            // `$65F3`: Start jumps to END.
            n.column = 13;
            n.row = 4;
        }
    }

    /// `$692A`: another roster record already has the name.
    fn name_taken(&self, name: &str, target: NameTarget) -> bool {
        let skip = match target {
            NameTarget::Roster(i) => Some(i),
            _ => None,
        };
        self.party
            .iter()
            .chain(&self.reserve)
            .enumerate()
            .any(|(i, m)| Some(i) != skip && m.nickname == name)
    }

    /// The join's newcomer takes the name and the exchange moves on.
    fn finish_join_naming(&mut self) {
        let Some(n) = self.naming.take() else {
            return;
        };
        if let Some(join) = &mut self.pending_join {
            join.monster.nickname = n.text();
        }
        self.battle_message = self.answer_join(true);
        self.message_page = 0;
    }
}

/// `$68EF`: four identical letters, or an entry of `$09:$6985`.
pub fn forbidden(name: &str) -> bool {
    let letters: Vec<char> = name.chars().collect();
    letters.len() == NAME_LENGTH && letters.iter().all(|&c| c == letters[0])
        || ROM_FORBIDDEN_NAMES.contains(&name)
}

/// Question `id` of [`ROM_NAMING_TEXT`] with the name (`C180`) and the
/// species (`C190`) filled in.
fn naming_text(id: usize, name: &str, species: &str) -> (Vec<String>, usize, bool) {
    let (pages, wait) = ROM_NAMING_TEXT[id];
    (
        pages
            .iter()
            .map(|p| p.replace("{0}", name).replace("{1}", species))
            .collect(),
        0,
        wait,
    )
}
