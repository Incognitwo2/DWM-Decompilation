//! Presentation at the original port's 160×144 logical resolution.
#![forbid(unsafe_code)]
use crate::{
    battle::available_skills,
    data::*,
    game::*,
    platform::{Color, Platform},
    text_window::WindowRows,
};
const INK: Color = Color(0, 0, 0);
const PAPER: Color = Color(255, 255, 213);
struct Canvas<'a>(&'a mut Platform, u8, bool, u8, u8);
/// The letter sheet a screen loads next to the shared window tiles.
#[derive(Clone, Copy)]
enum LetterSheet {
    Field,
    Shop,
    /// `$2E:$10` at `$8800` (the farm menu, `$12:$442D`).
    Farm,
    /// `$2E:$1E`-`$20` at `$9000`/`$8800`/`$8A00` (the naming screen).
    Naming,
}
impl Canvas<'_> {
    fn ui_color(&self, index: u8) -> Color {
        let c = ROM_UI_COLORS[crate::effects::palette_index(self.3, index)];
        Color(c[0], c[1], c[2])
    }
    fn indexed_bitmap(
        &mut self,
        position: (i32, i32),
        size: (usize, usize),
        indices: &[u8],
        colors: &[[u8; 3]],
        register: u8,
        flip: bool,
    ) {
        let (x, y) = position;
        let (w, h) = size;
        for yy in 0..h {
            for xx in 0..w {
                let index = indices[yy * w + if flip { w - 1 - xx } else { xx }];
                if index == 255 {
                    continue;
                }
                let c = colors
                    [usize::from(index & !3) + crate::effects::palette_index(register, index & 3)];
                self.fill(x + xx as i32, y + yy as i32, 1, 1, Color(c[0], c[1], c[2]));
            }
        }
    }
    fn ui_tile(&mut self, x: i32, y: i32, tiles: &[u8], tile: usize) {
        for yy in 0..8 {
            for xx in 0..8 {
                let at = tile * 16 + yy * 2;
                let color =
                    ((tiles[at] >> (7 - xx)) & 1) | (((tiles[at + 1] >> (7 - xx)) & 1) << 1);
                if color >= 2 {
                    self.fill(x + xx, y + yy as i32, 1, 1, self.ui_color(3));
                }
            }
        }
    }
    fn ui_text(&mut self, x: i32, y: i32, text: impl AsRef<str>) {
        for (i, ch) in text.as_ref().chars().enumerate() {
            let code = match ch {
                '0'..='9' => ch as usize - '0' as usize,
                'A'..='Z' => 0x24 + ch as usize - 'A' as usize,
                'a'..='z' => 0x3e + ch as usize - 'a' as usize,
                ' ' => 0x62,
                '\'' => 0x5c,
                '>' => 0x5d,
                ',' => 0x5e,
                '.' => 0x5f,
                '!' => 0x63,
                '?' => 0x64,
                '-' => 0x9c,
                '/' => 0x9e,
                '+' => 0xa2,
                ':' => 0xa3,
                ';' => 0x60,
                '"' => 0x65,
                '[' => 0x96,
                ']' => 0x97,
                '&' => 0xb6,
                '*' => 0x9f,
                '~' => 0x9d,
                '(' => 0xa0,
                ')' => 0xa1,
                '♂' => 0xa7,
                '♀' => 0xa8,
                '★' => 0xac,
                '…' => 0x61,
                _ => 0x64,
            };
            if x + i as i32 * 8 + 8 <= 160 {
                self.ui_tile(x + i as i32 * 8, y, ROM_TEXT_FONT, code);
            }
        }
    }
    /// Menu text from the screen's own letter sheet, then the shared window
    /// sheet (`$2E:$00` at tile `$D0`), then the dialogue font.
    fn menu_text(&mut self, x: i32, y: i32, sheet: LetterSheet, text: impl AsRef<str>) {
        // `$D4`–`$FF`: Y E S, G L V, H M P, ':', '/', the `$E8` cursor, 0–9.
        const SHARED: [(char, usize); 12] = [
            ('Y', 0x04),
            ('E', 0x05),
            ('S', 0x06),
            ('G', 0x0d),
            ('L', 0x0e),
            ('V', 0x0f),
            ('H', 0x11),
            ('M', 0x12),
            ('P', 0x13),
            (':', 0x14),
            ('/', 0x15),
            ('>', 0x18),
        ];
        for (i, ch) in text.as_ref().chars().enumerate() {
            let x = x + i as i32 * 8;
            if ch == ' ' || x + 8 > 160 {
                continue;
            }
            let (tiles, letters) = match sheet {
                LetterSheet::Field => (ROM_FIELD_MENU_LETTERS, "ACDFHIKMNORTUWJX!B"),
                // Shop sheet tiles `$A4`–`$AB`.
                LetterSheet::Shop => (ROM_SHOP_LETTERS, ""),
                LetterSheet::Farm => (ROM_FARM_LETTERS, ""),
                LetterSheet::Naming => (ROM_NAME_FONT, ""),
            };
            let own = match sheet {
                LetterSheet::Field => letters.find(ch),
                LetterSheet::Shop => "BILONTUX".find(ch).map(|i| 0x24 + i),
                // `$90`-`$9D`, then X at `$A2`.
                LetterSheet::Farm => "ACDFHIKLRTUWON"
                    .find(ch)
                    .map(|i| 0x10 + i)
                    .or((ch == 'X').then_some(0x22)),
                LetterSheet::Naming => None,
            };
            if let Some(tile) = own {
                self.ui_tile(x, y, tiles, tile);
            } else if let Some(&(_, tile)) = SHARED.iter().find(|(c, _)| *c == ch) {
                self.ui_tile(x, y, ROM_WINDOW_TILES, tile);
            } else if let Some(digit) = ch.to_digit(10) {
                self.ui_tile(x, y, ROM_WINDOW_TILES, 0x20 + digit as usize);
            } else {
                self.ui_text(x, y, ch.to_string());
            }
        }
    }
    /// Draws ROM window stream `bank:address` (`$40C9`) and returns its
    /// pixel origin. Tiles the game fills in at runtime (names, numbers and
    /// item lists) are left blank for the caller to draw.
    fn rom_window(&mut self, bank: u8, address: u16, sheet: LetterSheet) -> (i32, i32) {
        let Some(w) = ROM_WINDOWS
            .iter()
            .find(|w| w.bank == bank && w.address == address)
        else {
            return (0, 0);
        };
        let (x, y) = (i32::from(w.column) * 8, i32::from(w.row) * 8);
        let width = usize::from(w.width);
        self.fill(
            x,
            y,
            i32::from(w.width) * 8,
            i32::from(w.height) * 8,
            self.ui_color(1),
        );
        for (i, &tile) in w.tiles.iter().enumerate() {
            let (tx, ty) = (x + (i % width) as i32 * 8, y + (i / width) as i32 * 8);
            let t = usize::from(tile);
            match (sheet, tile) {
                (_, 0xe0) => {}
                (_, 0xd0..) => self.ui_tile(tx, ty, ROM_WINDOW_TILES, t - 0xd0),
                (LetterSheet::Field, 0..=0x16) => self.ui_tile(tx, ty, ROM_FIELD_MENU_LETTERS, t),
                (LetterSheet::Shop, 0xa4..=0xab) => {
                    self.ui_tile(tx, ty, ROM_SHOP_LETTERS, t - 0x80)
                }
                (LetterSheet::Farm, 0x90..=0xaf) => {
                    self.ui_tile(tx, ty, ROM_FARM_LETTERS, t - 0x80)
                }
                (LetterSheet::Naming, 0..=0xa3) => self.ui_tile(tx, ty, ROM_NAME_FONT, t),
                _ => {}
            }
        }
        (x, y)
    }
    fn window(&mut self, x: i32, y: i32, cols: i32, rows: i32) {
        self.fill(x, y, cols * 8, rows * 8, self.ui_color(1));
        for row in 0..rows {
            for col in 0..cols {
                let tile = match (col, row) {
                    (0, 0) => 42,
                    (c, 0) if c == cols - 1 => 43,
                    (0, r) if r == rows - 1 => 44,
                    (c, r) if c == cols - 1 && r == rows - 1 => 45,
                    (_, 0) => 31,
                    (_, r) if r == rows - 1 => 30,
                    (0, _) => 46,
                    (c, _) if c == cols - 1 => 47,
                    _ => continue,
                };
                self.ui_tile(x + col * 8, y + row * 8, ROM_WINDOW_TILES, tile);
            }
        }
    }
    /// Digits from the shared window sheet (`$F0`-`$F9`); spaces stay blank.
    fn window_digits(&mut self, x: i32, y: i32, text: &str) {
        for (i, ch) in text.chars().enumerate() {
            if let Some(d) = ch.to_digit(10) {
                self.ui_tile(x + i as i32 * 8, y, ROM_WINDOW_TILES, 0x20 + d as usize);
            }
        }
    }
    /// A battle menu cursor `$E8` that blinks (`$50:$784D`).
    fn battle_cursor(&mut self, g: &Game, x: i32, y: i32) {
        if g.battle_cursor.shown() {
            self.ui_tile(x, y, ROM_WINDOW_TILES, 0x18);
        }
    }
    /// PLAN's 6x3 name window (`$50:$6F49`): four letters fit; a longer
    /// species name (the port's records may have no name) widens it.
    fn name_window(&mut self, x: i32, y: i32, name: &str) {
        let cols = (name.chars().count() as i32 + 2).clamp(6, 10);
        self.window(x, y, cols, 3);
        self.ui_text(x + 8, y + 8, truncate(name, 8));
    }
    /// Rows `rows` of the five-row text window at `y` without its top and
    /// bottom borders (`$06:$6939`: `$FE`, blanks, `$FF`).
    fn text_window_rows(&mut self, y: i32, rows: std::ops::Range<i32>) {
        for row in rows {
            let y = y + row * 8;
            self.fill(0, y, 160, 8, self.ui_color(1));
            self.ui_tile(0, y, ROM_WINDOW_TILES, 46);
            self.ui_tile(152, y, ROM_WINDOW_TILES, 47);
        }
    }
    fn field_hud(&mut self, g: &Game) {
        self.fill(0, 128, 160, 16, self.ui_color(1));
        for (i, m) in g.party.iter().take(3).enumerate() {
            let x = i as i32 * 56;
            self.ui_text(x, 128, truncate(m.display_name(), 5));
            self.ui_text(x, 136, format!("H{:>3}", m.hp));
        }
    }
    fn field_menu(&mut self, g: &Game) {
        let mut backdrop = g.clone();
        backdrop.scene = g.return_scene;
        self.map(&backdrop);
        // `$07:$704D`: 12×5, labels in columns 2 and 7 of rows 1 and 3.
        self.window(0, 0, 12, 5);
        self.rom_window(7, 0x704d, LetterSheet::Field);
        if !g.field_options {
            let i = g.field_menu_choice as i32;
            self.menu_text(8 + (i / 2) * 40, 8 + (i % 2) * 16, LetterSheet::Field, ">");
            return;
        }
        // OPTN (`$07:$5CB0`): the list `$7A61` (11×11 from column 5), its
        // cursor in column 6 of rows 3, 5, 7 and 9.
        self.rom_window(7, 0x7a61, LetterSheet::Field);
        // An open entry keeps the dimmed cursor `$E9`.
        let y = 24 + g.field_menu_choice as i32 * 16;
        if g.optn != Optn::List {
            self.ui_tile(48, y, ROM_WINDOW_TILES, 0x19);
        }
        match g.optn {
            Optn::List => self.menu_text(48, y, LetterSheet::Field, ">"),
            // TEXT SPD (`$5D4D`): `$7AE7` (18×5 at row 11), FAST to SLOW
            // over the digits 1-8 in columns 4-18 of row 14, the cursor
            // before one.
            Optn::Speed(speed) => {
                self.rom_window(7, 0x7ae7, LetterSheet::Field);
                self.menu_text(24 + i32::from(speed) * 16, 112, LetterSheet::Field, ">");
            }
            // CH ORDER (`$5DBD`): `$7B48` and `$7B89` (8×7 at row 11,
            // columns 4 and 12). The rest keep their old numbers (column 5,
            // names from 7, the cursor in 6); the placed ones take their
            // new places (column 13, names from 15). Once all are placed
            // the cursor goes.
            Optn::Order {
                placed,
                count,
                cursor,
            } => {
                self.window(32, 88, 8, 7);
                self.window(96, 88, 8, 7);
                let rest = g.ch_order_rest(placed, count);
                for (row, &i) in rest.iter().enumerate() {
                    let y = 96 + row as i32 * 16;
                    self.window_digits(40, y, &(i + 1).to_string());
                    if let Some(m) = g.party.get(usize::from(i)) {
                        self.ui_text(56, y, truncate(m.display_name(), 4));
                    }
                    if row == usize::from(cursor) {
                        self.menu_text(48, y, LetterSheet::Field, ">");
                    }
                }
                for (row, &i) in placed[..usize::from(count)].iter().enumerate() {
                    let y = 96 + row as i32 * 16;
                    self.window_digits(104, y, &(row + 1).to_string());
                    if let Some(m) = g.party.get(usize::from(i)) {
                        self.ui_text(120, y, truncate(m.display_name(), 4));
                    }
                }
            }
            // CH PLAN (`$6385`): the name window `$7CD7` (6×3 at row 6) and
            // the tactics `$7C69` (11×9 at row 9), the cursor in column 1
            // of rows 10-16 (`$644C`), as battle PLAN draws them.
            Optn::Plan { member, cursor } => {
                let name = g
                    .party
                    .get(usize::from(member))
                    .map_or(String::new(), |m| m.display_name().to_string());
                self.name_window(0, 48, &name);
                self.window(0, 72, 11, 9);
                for (row, label) in ["CHARGE", "MIXED", "CAUTIOUS", "COMMAND"]
                    .iter()
                    .enumerate()
                {
                    let y = 80 + row as i32 * 16;
                    self.ui_text(16, y, *label);
                    if row == usize::from(cursor) {
                        self.menu_text(8, y, LetterSheet::Field, ">");
                    }
                }
            }
        }
    }
    fn shop(&mut self, g: &Game) {
        let mut backdrop = g.clone();
        backdrop.scene = Scene::Farm;
        self.map(&backdrop);
        // `$09:$465A`: the menu (`$6F3C`, 8×7) and gold (`$6F1F`, 8×3: a
        // "G" tile, then the amount from column 14) stay under the list.
        self.rom_window(9, 0x6f3c, LetterSheet::Shop);
        if g.shop_phase() == 0 {
            self.menu_text(8, 8 + g.shop_cursor() as i32 * 16, LetterSheet::Shop, ">");
        }
        self.rom_window(9, 0x6f1f, LetterSheet::Shop);
        self.menu_text(112, 8, LetterSheet::Shop, format!("{:>5}", g.gold()));
        if g.shop_phase() == 0 {
            return;
        }
        // `$6F7D` (19×9 from column 1, row 4): four rows of names from
        // column 3, prices from column 13 with a "G" tile (`$4824`).
        self.rom_window(9, 0x6f7d, LetterSheet::Shop);
        let stock = g.shop_stock();
        let first = g.shop_cursor() / crate::shop::SHOP_PAGE * crate::shop::SHOP_PAGE;
        for (row, &id) in stock
            .iter()
            .skip(first)
            .take(crate::shop::SHOP_PAGE)
            .enumerate()
        {
            let y = 40 + row as i32 * 16;
            self.ui_text(24, y, truncate(ITEMS[id].name, 9));
            self.menu_text(
                104,
                y,
                LetterSheet::Shop,
                format!("{:>5}G", g.shop_unit_price(id)),
            );
            if first + row == g.shop_cursor() {
                self.menu_text(16, y, LetterSheet::Shop, ">");
            }
        }
        if g.shop_phase() >= 2 {
            // `$7033` (buy, 4×3) or `$7044` (sell, 7×3) at row 10: two
            // digits, the edited one underlined (`$456D`).
            let selling = g.shop_selling();
            // The sell box's `$E5` tile is the "/" of the shared sheet.
            self.rom_window(9, if selling { 0x7044 } else { 0x7033 }, LetterSheet::Shop);
            let quantity = g.shop_quantity();
            self.menu_text(8, 88, LetterSheet::Shop, format!("{:02}", quantity));
            if selling {
                self.menu_text(
                    32,
                    88,
                    LetterSheet::Shop,
                    format!("{:02}", g.shop_max_quantity()),
                );
            }
            if g.story.frame & 16 == 0 {
                self.ui_text(8 + g.shop_digit() as i32 * 8, 94, "_");
            }
        }
    }
    fn story_overlay(&mut self, g: &Game) {
        if let Some(error) = &g.story.error {
            self.window(0, 96, 20, 6);
            self.ui_text(8, 104, "Event needs work:");
            self.ui_text(8, 120, truncate(error, 18));
            return;
        }
        if g.naming.is_some() {
            return;
        }
        if let Some(f) = &g.farm
            && self.farm_menu(g, f)
        {
            return;
        }
        if g.story.pages.is_empty()
            && let Some(id) = g.library_page()
        {
            // The Library page (`$12:$63D0`): portrait, name, the two
            // breeding parents (bank `$4D` group 0; a family's icon is font
            // tile `$10` + family), three lines of description (group 1)
            // and the species' three skills. The layout is the port's.
            self.window(0, 0, 20, 18);
            self.monster_portrait(8, 8, id);
            let s = species(id);
            self.ui_text(64, 12, s.name);
            if let Some(parents) = ROM_LIBRARY_PARENTS.get(id) {
                for (row, &(family, name)) in parents.iter().enumerate() {
                    let (x, y) = (64, 28 + row as i32 * 12);
                    if family == 0 {
                        self.ui_text(x, y, name);
                    } else {
                        self.ui_tile(x, y, ROM_TEXT_FONT, 0x10 + usize::from(family - 1));
                        self.ui_text(x + 8, y, name);
                    }
                }
            }
            for (row, line) in ROM_LIBRARY_TEXT
                .get(id)
                .copied()
                .unwrap_or("")
                .lines()
                .enumerate()
            {
                self.ui_text(8, 64 + row as i32 * 10, line);
            }
            for (row, &skill) in s.skills.iter().enumerate() {
                if let Some(k) = SKILLS.get(skill) {
                    self.ui_text(16, 100 + row as i32 * 11, truncate(k.name, 12));
                }
            }
            return;
        }
        if g.story.pages.is_empty()
            && let Some(page) = g.gate_list_page()
        {
            // `$09:$5F24`: eight gates a page, each name followed by its
            // boss's species name once cleared (`$6004`: bank `$41` string
            // group 5; group 2 entry `$6F`, an empty string, otherwise), and
            // a `$E7` marker whenever more than eight gates are listed. The
            // ROM's 9-tile strip shows up to nine letters; 8-pixel text fits 7.
            let gates = g.gate_list();
            self.window(0, 0, 20, 18);
            for (row, (name, boss)) in gates.iter().skip(page * 8).take(8).enumerate() {
                let y = 8 + row as i32 * 16;
                self.ui_text(8, y, format!("{name}:"));
                if let Some(id) = *boss {
                    self.ui_text(96, y, truncate(species(id).name, 7));
                }
            }
            if gates.len() > 8 {
                self.ui_text(144, 136, ">");
            }
            return;
        }
        if g.story.pages.is_empty()
            && let Some(prompt) = g.picker_prompt()
        {
            // The service menus' list beside their question, in the text
            // window's place (`$06:$6858`, rows 13-17).
            self.window(0, 104, 20, 5);
            for (row, line) in prompt.lines().take(2).enumerate() {
                self.ui_text(8, 112 + row as i32 * 16, line);
            }
            if g.story.get(crate::story::PICKER) == crate::story::picker::NUMBER {
                let (value, digits, digit) = g.picker_number();
                let text = format!("{value:0width$}", width = usize::from(digits));
                self.window(0, 0, digits as i32 + 4, 5);
                self.ui_text(16, 8, &text);
                let x = 16 + (i32::from(digits) - 1 - i32::from(digit)) * 8;
                self.ui_text(x, 20, "^");
                return;
            }
            let options = g.picker_options();
            let cursor = usize::from(g.story.get(crate::story::PICKER_CURSOR));
            let top = cursor.saturating_sub(4);
            let shown = options.len().clamp(1, 5) as i32;
            self.window(0, 0, 12, shown * 2 + 2);
            for (row, line) in options.iter().enumerate().skip(top).take(5) {
                let y = 8 + (row - top) as i32 * 16;
                self.ui_text(16, y, truncate(line, 9));
                if row == cursor {
                    self.ui_text(8, y, ">");
                }
            }
            return;
        }
        if g.text_window_open() {
            let y = g.text_window_y();
            match g.text_window_rows() {
                WindowRows::None => return,
                WindowRows::Middle => {
                    self.text_window_rows(y, 2..3);
                    return;
                }
                WindowRows::Inner => {
                    self.text_window_rows(y, 1..4);
                    // Closing keeps the last page in rows 1 and 3.
                    if g.story.get(crate::text_window::WINDOW_STATE) > 11 {
                        for (row, line) in g.story.window_page.lines().take(2).enumerate() {
                            self.ui_text(8, y + 8 + row as i32 * 16, line);
                        }
                    }
                    return;
                }
                WindowRows::Full => {
                    self.window(0, y, 20, 5);
                    if !g.text_window_ready() {
                        return;
                    }
                }
            }
        }
        if let Some(page) = g.story.pages.get(g.story.page) {
            let y = if g.farm.is_some() {
                // `$12:$44CB` keeps the `$2E07` window at rows 13-17.
                self.window(0, 104, 20, 5);
                104
            } else if g.text_window_open() {
                g.text_window_y()
            } else {
                let top = g.story.forced_window_top().unwrap_or(g.player_y % 8 >= 5);
                let y = if top { 0 } else { 104 };
                self.window(0, y, 20, 5);
                y
            };
            let mut remaining = g.story.dialogue_visible();
            for (row, line) in page.lines().take(2).enumerate() {
                let visible = truncate(line, remaining);
                remaining -= visible.chars().count();
                self.ui_text(8, y + 8 + row as i32 * 16, visible);
            }
            if !g.story.dialogue_ready() {
                return;
            }
            // ROM0 `$0657`: `$EA` blinks against the border tile `$EE` at
            // column 10 of the bottom border (`C8A4` bit 4).
            if g.story.frame & 16 == 0 {
                self.ui_tile(80, y + 32, ROM_WINDOW_TILES, 0xea - 0xd0);
            }
            if g.story.choice && g.story.page + 1 == g.story.pages.len() && g.scene == Scene::Shop {
                // `$09:$6EFA`: the shop's own YES/NO box, column 14 of row 8.
                self.rom_window(9, 0x6efa, LetterSheet::Shop);
                self.menu_text(120, 72 + g.story.answer as i32 * 16, LetterSheet::Shop, ">");
            } else if g.story.choice && g.story.page + 1 == g.story.pages.len() {
                self.window(104, 56, 7, 5);
                self.ui_text(120, 64, "YES");
                self.ui_text(120, 80, "NO");
                self.ui_text(112, 64 + g.story.answer as i32 * 16, ">");
            }
        }
    }
    fn bitmap(
        &mut self,
        x: i32,
        y: i32,
        size: (usize, usize),
        pixels: &[u8],
        alpha: bool,
        flip: bool,
    ) {
        let (w, h) = size;
        let stride = if alpha { 4 } else { 3 };
        for yy in 0..h {
            let py = y + yy as i32;
            if !(0..144).contains(&py) {
                continue;
            }
            for xx in 0..w {
                let px = x + xx as i32;
                if !(0..160).contains(&px) {
                    continue;
                }
                let at = (yy * w + if flip { w - 1 - xx } else { xx }) * stride;
                if !alpha || pixels[at + 3] != 0 {
                    self.fill(
                        px,
                        py,
                        1,
                        1,
                        Color(pixels[at], pixels[at + 1], pixels[at + 2]),
                    );
                }
            }
        }
    }
    fn rom_sprite(&mut self, x: i32, y: i32, id: usize, frame: usize, monster: bool, flip: bool) {
        let sprites = if monster {
            ROM_MONSTER_SPRITES
        } else {
            ROM_NPC_SPRITES
        };
        if let Some(sprite) = sprites.iter().find(|s| s.id == id) {
            let x = x + if flip { sprite.flip_x } else { sprite.x };
            let y = y + sprite.y;
            let size = (sprite.width, sprite.height);
            let frame = frame % sprite.frames.len();
            if self.4 == 0xd2 {
                self.bitmap(x, y, size, sprite.frames[frame], true, flip);
            } else {
                self.indexed_bitmap(
                    (x, y),
                    size,
                    sprite.indices[frame],
                    &ROM_OBJECT_COLORS,
                    self.4,
                    flip,
                );
            }
        }
    }
    /// The spirit birth's sparkles (`$02:$6A80` via `$0D91`): pieces of
    /// (dy, dx, tile) on OBJ tiles `$70`/`$74` with palette 2, X-mirrored
    /// about the record when flipped.
    fn shrine_sparkles(&mut self, g: &Game, vx: i32, vy: i32) {
        let at = crate::cinema::SPARKLES_DRAWN;
        for n in 0..u16::from(g.story.get(at)) {
            let entry = |k: u16| g.story.get(at + 1 + 4 * n + k);
            let (x, y, frame, kind) = (entry(0), entry(1), entry(2), entry(3));
            let flip = kind & 0x80 != 0;
            let (table, base) = if kind & 0x7f == 1 { (1, 4) } else { (0, 0) };
            let Some(pieces) = ROM_SPARKLE_FRAMES[table].get(usize::from(frame)) else {
                continue;
            };
            for &(dy, dx, tile, _) in pieces.iter() {
                let start = (base + usize::from(tile)) * 16;
                let Some(pattern) = ROM_SPARKLE_TILES.get(start..start + 16) else {
                    continue;
                };
                let indices: Vec<u8> = (0..64)
                    .map(|p| {
                        let (row, bit) = (p / 8 * 2, 7 - p % 8);
                        let c = (pattern[row] >> bit) & 1 | ((pattern[row + 1] >> bit) & 1) << 1;
                        if c == 0 { 255 } else { 8 + c }
                    })
                    .collect();
                let dx = i32::from(dx);
                let px = i32::from(x) - vx + if flip { -8 - dx } else { dx };
                let py = i32::from(y) - vy + i32::from(dy);
                self.indexed_bitmap((px, py), (8, 8), &indices, &ROM_OBJECT_COLORS, self.4, flip);
            }
        }
    }
    fn story_actor(&mut self, g: &Game, npc: &crate::story::Actor, vx: i32, vy: i32, frame: usize) {
        let (id, monster) = match npc.sprite {
            0xe0 => (0x5e, false),
            0xe1..=0xe3 => {
                let Some(m) = g.party.get(npc.sprite - 0xe1) else {
                    return;
                };
                (m.species, true)
            }
            0xf0 => {
                let id = usize::from(g.story.get(0xd7ca));
                if g.story.get(0xd7cb) != 0 {
                    (id.saturating_sub(16), true)
                } else {
                    (id, false)
                }
            }
            // `D7CA` + 2k holds sprite `$F0` + k: the coliseum's teams in room
            // `$52` and the breeding parents on the altar in room 8. The
            // native arena keeps its monsters at `$F790` instead.
            0xf1..=0xf3 if matches!(g.rom_room, Some(0x52 | 8)) => {
                let at = 0xd7ca + (npc.sprite - 0xf0) as u16 * 2;
                if g.story.get(at + 1) == 0 {
                    return;
                }
                (usize::from(g.story.get(at)).saturating_sub(16), true)
            }
            0xf1..=0xf3 => {
                let at = 0xf790 + (npc.sprite - 0xf1) as u16 * 2;
                let id = usize::from(u16::from_le_bytes([g.story.get(at), g.story.get(at + 1)]));
                (ENEMIES[id.min(ENEMIES.len() - 1)].species_id, true)
            }
            id => (id, false),
        };
        self.rom_sprite(npc.x - vx, npc.y - vy, id, frame, monster, npc.facing == 1);
    }
    fn room_tile(&mut self, screen: &RomScreen, origin: (i32, i32), index: usize, tile: u8) {
        self.room_tile_with(screen, origin, index, tile, None);
    }

    /// Event `$62`'s tile `$DA`: every pixel colour 3 of the cell's palette.
    fn blank_room_tile(
        &mut self,
        screen: &RomScreen,
        origin: (i32, i32),
        index: usize,
        attribute: Option<u8>,
    ) {
        let (tx, ty) = (index % 32, index / 32);
        let packed = screen.attrs[ty * 16 + tx / 2];
        let pal = usize::from(attribute.unwrap_or(if tx % 2 == 0 {
            packed >> 4
        } else {
            packed & 15
        }));
        if let Some(rgb) = screen
            .colors
            .get(pal * 4 + crate::effects::palette_index(self.3, 3))
        {
            self.fill(
                origin.0 + tx as i32 * 8,
                origin.1 + ty as i32 * 8,
                8,
                8,
                Color(rgb[0], rgb[1], rgb[2]),
            );
        }
    }

    /// Colour 3 of the BG palette under screen pixel (`x`, `y`) of the field
    /// or maze, black where no room screen is drawn.
    fn field_shade(&self, g: &Game, x: i32, y: i32) -> Color {
        let (vx, vy) = g.camera_position();
        let (wx, wy) = ((vx + x).max(0) as usize, (vy + y).max(0) as usize);
        let (tx, ty) = ((wx % 160) / 8, (wy % 128) / 8);
        let nibble = |attrs: &[u8]| {
            let packed = attrs[ty * 16 + tx / 2];
            usize::from(if tx % 2 == 0 {
                packed >> 4
            } else {
                packed & 15
            })
        };
        let shade = crate::effects::palette_index(self.3, 3);
        let rgb = if g.scene == Scene::Dungeon {
            g.rom_maze_cells.and_then(|cells| {
                let cell = *cells.get((wy / 128) * 4 + wx / 160)? as usize;
                let screen = if g.rom_maze_pattern {
                    &ROM_MAZE_B[cell]
                } else {
                    &ROM_MAZE_A[cell]
                };
                ROM_MAZE_PALETTES[g.floor_terrain()]
                    .get(nibble(screen.attrs) * 4 + shade)
                    .copied()
            })
        } else {
            g.rom_location().and_then(|room| {
                let index = (wy / 128) * 4 + wx / 160;
                let screen = room.screens.iter().find(|s| {
                    s.index == index
                        && g.selected_rom_screen(s.index)
                            .is_some_and(|active| active.state == s.state)
                })?;
                let pal = g
                    .story
                    .enabled
                    .then(|| g.story.memory.get(&(0xe200 + (ty * 32 + tx) as u16)))
                    .flatten()
                    .filter(|_| screen.index == g.story.screen)
                    .map_or_else(|| nibble(screen.attrs), |&a| usize::from(a));
                screen.colors.get(pal * 4 + shade).copied()
            })
        };
        rgb.map_or(Color(0, 0, 0), |c| Color(c[0], c[1], c[2]))
    }

    /// `attribute` overrides the screen's packed attribute nibble (event `$61`).
    fn room_tile_with(
        &mut self,
        screen: &RomScreen,
        origin: (i32, i32),
        index: usize,
        tile: u8,
        attribute: Option<u8>,
    ) {
        let (tx, ty) = (index % 32, index / 32);
        if tx >= 20 || ty >= 16 {
            return;
        }
        let start = usize::from(tile) * 16;
        let Some(pattern) = screen.tiles.get(start..start + 16) else {
            return;
        };
        let packed = screen.attrs[ty * 16 + tx / 2];
        let pal = usize::from(attribute.unwrap_or(if tx % 2 == 0 {
            packed >> 4
        } else {
            packed & 15
        }));
        for y in 0..8 {
            for x in 0..8 {
                let bit = 7 - x;
                let c = ((pattern[y * 2] >> bit) & 1) | (((pattern[y * 2 + 1] >> bit) & 1) << 1);
                if let Some(rgb) = screen
                    .colors
                    .get(pal * 4 + crate::effects::palette_index(self.3, c))
                {
                    self.fill(
                        origin.0 + (tx * 8 + x) as i32,
                        origin.1 + (ty * 8 + y) as i32,
                        1,
                        1,
                        Color(rgb[0], rgb[1], rgb[2]),
                    );
                }
            }
        }
    }

    fn greattree_transition(&mut self, g: &Game, screen: &RomScreen) {
        // $06:$6CA3 maps the wave to pairs of scanlines using this table.
        const WAVE: [i32; 16] = [
            0, 96, 182, 236, 255, 236, 182, 96, 0, -96, -182, -236, -255, -236, -182, -96,
        ];
        let register = [0xd2, 0x81, 0x40, 0, 0][usize::from(g.story.get(0xc908).min(4))];
        let amplitude = i32::from(g.story.get(0xc907));
        let phase = g.story.get(0xc905);
        let shake = phase == 1 || phase == 6;
        let dy = if shake && g.story.get(0xc906) & 1 != 0 {
            2
        } else {
            0
        };
        let paper = screen.colors[crate::effects::palette_index(register, 1)];
        self.fill(0, 0, 160, 144, Color(paper[0], paper[1], paper[2]));
        let indices = if g.story.get(0xfff0) != 0 {
            screen.open_indices
        } else {
            screen.indices
        };
        for y in 0..128 {
            let wave_index = ((g.story.frame / 4) as usize + y / 8 + 1) & 15;
            let dx = amplitude * WAVE[wave_index] / 256;
            for x in 0..160 {
                let px = x as i32 - dx;
                if !(0..160).contains(&px) {
                    continue;
                }
                let index = indices[y * 160 + x];
                let rgb = screen.colors
                    [usize::from(index & !3) + crate::effects::palette_index(register, index & 3)];
                self.fill(px, y as i32 + dy, 1, 1, Color(rgb[0], rgb[1], rgb[2]));
            }
        }
    }

    fn rom_field(&mut self, g: &Game) {
        let room = g.rom_location().unwrap();
        if g.story.get(0xc905) != 0
            && let Some(screen) = g.selected_rom_screen(g.story.screen)
        {
            self.greattree_transition(g, screen);
            return;
        }
        self.fill(0, 0, 160, 144, self.ui_color(3));
        let (hx, hy) = g.field_position();
        let (vx, vy) = g.camera_position();
        for screen in room.screens.iter().filter(|s| {
            g.selected_rom_screen(s.index)
                .is_some_and(|active| active.state == s.state)
        }) {
            let (sx, sy) = (
                (screen.index % 4) as i32 * 160,
                (screen.index / 4) as i32 * 128,
            );
            if sx + 160 <= vx || sx >= vx + 160 || sy + 128 <= vy || sy >= vy + 128 {
                continue;
            }
            if self.3 == 0xd2 {
                self.bitmap(
                    sx - vx,
                    sy - vy,
                    (160, 128),
                    if g.story.enabled && g.story.get(0xfff0) != 0 {
                        screen.open_pixels
                    } else {
                        screen.pixels
                    },
                    false,
                    false,
                );
            } else {
                self.indexed_bitmap(
                    (sx - vx, sy - vy),
                    (160, 128),
                    if g.story.get(0xfff0) != 0 {
                        screen.open_indices
                    } else {
                        screen.indices
                    },
                    screen.colors,
                    self.3,
                    false,
                );
            }
            // The fireplace uses the adjacent flame patterns from the bedroom sheet.
            if room.id == 47 && screen.index == 4 && (g.story.frame.wrapping_add(29) / 32) & 1 != 0
            {
                for index in [3 * 32 + 9, 3 * 32 + 10] {
                    if screen.layout[index] == 0x4e {
                        self.room_tile(screen, (sx - vx, sy - vy), index, 0x4f);
                    }
                }
            }
            if g.story.enabled && screen.index == g.story.screen {
                // Event `$24` patches tiles ($E000+) and `$61` their
                // attribute nibbles ($E200+); either redraws the cell.
                let mut cells: Vec<usize> = g
                    .story
                    .memory
                    .range(0xe000..0xe400)
                    .map(|(&address, _)| usize::from(address - 0xe000) % 0x200)
                    .collect();
                cells.sort_unstable();
                cells.dedup();
                for index in cells {
                    let tile = g
                        .story
                        .memory
                        .get(&(0xe000 + index as u16))
                        .copied()
                        .unwrap_or_else(|| screen.layout.get(index).copied().unwrap_or(0));
                    let attribute = g.story.memory.get(&(0xe200 + index as u16)).copied();
                    self.room_tile_with(screen, (sx - vx, sy - vy), index, tile, attribute);
                }
            }
            if g.story.enabled && g.story.get(crate::story::BG_BLANK) != 0 {
                for index in (0..16).flat_map(|ty| (0..20).map(move |tx| ty * 32 + tx)) {
                    let attribute = g.story.memory.get(&(0xe200 + index as u16)).copied();
                    self.blank_room_tile(screen, (sx - vx, sy - vy), index, attribute);
                }
            }
            for npc in screen
                .npcs
                .iter()
                .filter(|n| n.typ & 0x40 == 0 && !g.story.enabled)
            {
                let frame = match npc.facing {
                    0 => 0,
                    1 | 3 => 2,
                    _ => 4,
                };
                self.rom_sprite(
                    sx + npc.x * 16 - vx,
                    sy + npc.y * 16 - vy,
                    npc.sprite,
                    frame,
                    false,
                    npc.facing == 1,
                );
            }
        }
        if g.story.enabled {
            for (id, npc) in g.story.actors.iter().enumerate().filter(|(_, a)| !a.hidden) {
                if let Some(frame) = g.scripted_actor_frame(id + 1) {
                    self.story_actor(g, npc, vx, vy, frame);
                }
            }
        }
        self.shrine_sparkles(g, vx, vy);
        self.rom_followers(g, vx, vy);
        let facing = if g.story.enabled {
            match g.story.hero.facing {
                1 => (-1, 0),
                2 => (0, -1),
                3 => (1, 0),
                _ => (0, 1),
            }
        } else {
            g.player_facing
        };
        let frame = match facing {
            (0, -1) => 4,
            (-1, 0) | (1, 0) => 2,
            _ => 0,
        } + usize::from(g.walk_frame);
        let frame = if g.story.enabled && (g.story.active || g.story.moving) {
            g.scripted_actor_frame(0)
        } else {
            Some(frame)
        };
        if let Some(frame) = frame.filter(|_| !g.story.enabled || !g.story.hero.hidden) {
            self.rom_sprite(hx - vx, hy - vy, 0x5e, frame, false, facing == (-1, 0));
        }
        self.field_hud(g);
    }
    fn rom_followers(&mut self, g: &Game, vx: i32, vy: i32) {
        if let Some(trail) = g.walking_trail() {
            for i in (0..g.party.len().min(3)).rev() {
                let Some(&(x, y)) = trail.get((i + 1) * 16 - 1) else {
                    continue;
                };
                let Some(m) = g.party.get(i).filter(|m| m.hp > 0) else {
                    continue;
                };
                let &(nx, ny) = &trail[(i + 1) * 16 - 2];
                let facing = (nx - x, ny - y);
                let frame = match facing {
                    (0, -1) => 4,
                    (-1, 0) | (1, 0) => 2,
                    _ => 0,
                } + usize::from(g.walk_frame);
                self.rom_sprite(x - vx, y - vy, m.species, frame, true, facing.0 < 0);
            }
            return;
        }
        for (i, &(x, y)) in g.follower_path.iter().enumerate().rev() {
            if let Some(monster) = g.party.get(i).filter(|m| m.hp > 0) {
                let next = if i == 0 {
                    (g.player_x, g.player_y)
                } else {
                    g.follower_path[i - 1]
                };
                let facing = (next.0 - x, next.1 - y);
                let frame = match facing {
                    (0, -1) => 4,
                    (-1, 0) | (1, 0) => 2,
                    _ => 0,
                } + usize::from(g.walk_frame);
                self.rom_sprite(
                    x * 16 - vx,
                    y * 16 - vy,
                    monster.species,
                    frame,
                    true,
                    facing == (-1, 0),
                );
            }
        }
    }
    /// `$01:$5FA0`: each `D793` record not yet taken, and a taken chest while
    /// its countdown is odd, as a 16×16 object (`$04:$402C`: tiles +0..3
    /// top-left, top-right, bottom-left, bottom-right).
    fn floor_objects(&mut self, g: &Game, vx: i32, vy: i32) {
        let mut records = g.floor_objects();
        if records.is_empty() {
            // Saves from before the port kept `D793`.
            records = g
                .floor_items
                .iter()
                .map(|i| [0, i.item as u8, i.x as u8, i.y as u8])
                .collect();
        }
        for [kind, sub_kind, x, y] in records {
            let taken = kind & 0x80 != 0;
            if taken && (kind & 0x78 == 0 || sub_kind & 1 == 0) {
                continue;
            }
            // Without the story, gold is not placed (see `build_dungeon_floor`).
            if !taken && sub_kind == 0 && kind & 0x7f < 8 && !g.story.enabled {
                continue;
            }
            let mut icon = usize::from(kind & 0x7f);
            if icon < 8 {
                icon = usize::from(ROM_FLOOR_OBJECT_ICON[usize::from(sub_kind)]) & 0x7f;
            }
            let tile = usize::from(ROM_FLOOR_OBJECT_TILE[icon]);
            let palette = ROM_FLOOR_OBJECT_PALETTE[icon] & 7;
            let (px, py) = (i32::from(x) * 16 - vx, i32::from(y) * 16 - vy);
            for (k, (dx, dy)) in [(0, 0), (8, 0), (0, 8), (8, 8)].into_iter().enumerate() {
                let Some(pattern) =
                    ROM_FLOOR_OBJECT_TILES.get((tile + k) * 16..(tile + k + 1) * 16)
                else {
                    continue;
                };
                let indices: Vec<u8> = (0..64)
                    .map(|p| {
                        let (row, bit) = (p / 8 * 2, 7 - p % 8);
                        let c = (pattern[row] >> bit) & 1 | ((pattern[row + 1] >> bit) & 1) << 1;
                        if c == 0 { 255 } else { palette * 4 + c }
                    })
                    .collect();
                let colors = &ROM_OBJECT_COLORS;
                self.indexed_bitmap((px + dx, py + dy), (8, 8), &indices, colors, self.4, false);
            }
        }
    }
    fn rom_dungeon(&mut self, g: &Game) {
        let cells = g.rom_maze_cells.unwrap();
        let tiles = ROM_MAZE_TILESETS[g.floor_terrain()];
        let colors = ROM_MAZE_PALETTES[g.floor_terrain()];
        let (hx, hy) = g.field_position();
        let (vx, vy) = g.camera_position();
        self.fill(0, 0, 160, 144, PAPER);
        for y in 0..128usize {
            for x in 0..160usize {
                let (wx, wy) = (vx as usize + x, vy as usize + y);
                let cell = cells[(wy / 128) * 4 + wx / 160] as usize;
                let screen = if g.rom_maze_pattern {
                    &ROM_MAZE_B[cell]
                } else {
                    &ROM_MAZE_A[cell]
                };
                let (tx, ty) = ((wx % 160) / 8, (wy % 128) / 8);
                let tile = if wx / 16 == g.stairs_x as usize && wy / 16 == g.stairs_y as usize {
                    0x3c + (wy / 8 % 2) * 2 + wx / 8 % 2
                } else {
                    screen.layout[ty * 32 + tx] as usize
                };
                let packed = screen.attrs[ty * 16 + tx / 2];
                let pal = ((packed >> if tx % 2 == 0 { 4 } else { 0 }) & 3) as usize;
                let at = tile * 16 + (wy % 8) * 2;
                let bit = 7 - wx % 8;
                let index = ((tiles[at] >> bit) & 1) | (((tiles[at + 1] >> bit) & 1) << 1);
                let c = colors[pal * 4 + crate::effects::palette_index(self.3, index)];
                self.fill(x as i32, y as i32, 1, 1, Color(c[0], c[1], c[2]));
            }
        }
        self.floor_objects(g, vx, vy);
        if let Some(npc) = g.gate_npc() {
            // $06:$4AA1 poses: down 0, sideways 2 (left mirrored), up 4.
            let walk = npc.walking && g.story.get(0xc8a6) & 8 != 0;
            let frame = [0, 2, 4, 2][usize::from(npc.direction)] + usize::from(walk);
            self.rom_sprite(
                npc.x - 8 - vx,
                npc.y - 8 - vy,
                npc.sprite,
                frame,
                false,
                npc.direction == 1,
            );
        }
        self.rom_followers(g, vx, vy);
        let frame = match g.player_facing {
            (0, -1) => 4,
            (-1, 0) | (1, 0) => 2,
            _ => 0,
        } + usize::from(g.walk_frame);
        self.rom_sprite(
            hx - vx,
            hy - vy,
            0x5e,
            frame,
            false,
            g.player_facing == (-1, 0),
        );
        self.field_hud(g);
    }
    fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, c: Color) {
        self.0.fill(
            x,
            y,
            w,
            h,
            if self.1 != 0 {
                crate::effects::fade_color(c, self.1, self.2)
            } else {
                c
            },
        );
    }
    fn outline(&mut self, x: i32, y: i32, w: i32, h: i32, c: Color) {
        self.0.outline(x, y, w, h, c);
    }
    fn text(&mut self, x: i32, y: i32, s: impl AsRef<str>) {
        self.0.text(x, y, s.as_ref(), INK);
    }
    fn center(&mut self, y: i32, s: &str, c: Color) {
        let width = self.0.text_width(s);
        self.0.text(((160 - width) / 2).max(2), y, s, c);
    }
    fn menu_background(&mut self, title: &str) {
        self.fill(0, 0, 160, 144, PAPER);
        self.window(0, 0, 20, 18);
        self.menu_text(8, 8, LetterSheet::Field, truncate(title, 18));
    }
    fn mark(&mut self, x: i32, y: i32, body: Color, seed: usize) {
        self.fill(x + 4, y + 10, 24, 15, body);
        self.fill(x + 7, y + 4, 18, 12, body);
        self.fill(x + 9, y + 1, 5, 7, body);
        self.fill(x + 19, y + 1, 5, 7, body);
        self.fill(x + 10, y + 10, 3, 3, PAPER);
        self.fill(x + 20, y + 10, 3, 3, PAPER);
        self.fill(x + 11, y + 11, 1, 2, INK);
        self.fill(x + 21, y + 11, 1, 2, INK);
        if seed & 1 != 0 {
            self.fill(x + 1, y + 19, 6, 4, body);
        }
        if seed & 2 != 0 {
            self.fill(x + 25, y + 19, 6, 4, body);
        }
    }
    fn monster_portrait(&mut self, x: i32, y: i32, id: usize) {
        if let Some(index) = PORTRAIT_SPECIES.iter().position(|&species| species == id) {
            let palette = MONSTER_PORTRAIT_COLORS[index].map(|c| Color(c[0], c[1], c[2]));
            for (offset, &pixel) in MONSTER_PORTRAITS[index].iter().enumerate() {
                // These BG portraits use index 1 for the empty paper area;
                // index 0 is a visible species color (for example Hale's head).
                if pixel != 1 {
                    // BG shades pass through BGP (`$17:$440C`).
                    let shade = crate::effects::palette_index(self.3, pixel);
                    self.fill(
                        x + (offset % 48) as i32,
                        y + (offset / 48) as i32,
                        1,
                        1,
                        palette[shade],
                    );
                }
            }
        } else if ROM_MONSTER_SPRITES.iter().any(|s| s.id == id) {
            self.rom_sprite(x + 16, y + 16, id, 0, true, false);
        } else {
            self.mark(x + 8, y + 12, family_color(species(id).family), id);
        }
    }
    /// The front end (`$C88A` = 0): intro screens, their objects, the
    /// title screen and the title menu.
    fn title(&mut self, g: &Game) {
        use crate::intro::Shown;
        let f = &g.front_end;
        let (screen, logo) = match f.shown {
            Shown::Menu => {
                self.title_menu(g);
                return;
            }
            Shown::Intro(screen, logo) => (screen, logo),
        };
        let image = match (screen, logo) {
            (0, 0) => Some(ROM_INTRO_LICENSE),
            (0, 1) => Some(ROM_INTRO_EIDOS),
            (0, _) => Some(ROM_INTRO_ENIX),
            (4, _) => Some(ROM_INTRO_LOGO),
            (6.., _) => Some(ROM_INTRO_TITLE),
            _ => None,
        };
        match image {
            Some(pixels) => self.bitmap(0, 0, (160, 144), pixels, false, false),
            None => {
                let [r, gr, b] = ROM_INTRO_SKY;
                self.fill(0, 0, 160, 144, Color(r, gr, b));
            }
        }
        // `$0D91`: OAM X is x + dx + 8 and Y is y + dy + 16, both 16-bit;
        // entries outside $00-$B7 / $00-$A7 are not placed.
        for sprite in &f.sprites {
            let parts = ROM_INTRO_METASPRITES[usize::from(sprite.set)][usize::from(sprite.frame)];
            for &(dy, dx, tile, attr) in parts {
                let ox = i32::from(sprite.x) + i32::from(dx) + 8;
                let oy = i32::from(sprite.y) + i32::from(dy) + 16;
                if !(0..0xb8).contains(&ox) || !(0..0xa8).contains(&oy) {
                    continue;
                }
                let at = usize::from(tile.wrapping_add(sprite.tile_base)) * 16;
                let Some(pattern) = ROM_INTRO_OBJ_TILES.get(at..at + 16) else {
                    continue;
                };
                for row in 0..8 {
                    let yy = if attr & 0x40 != 0 { 7 - row } else { row };
                    for col in 0..8 {
                        let bit = if attr & 0x20 != 0 { col } else { 7 - col };
                        let c =
                            (pattern[yy * 2] >> bit) & 1 | ((pattern[yy * 2 + 1] >> bit) & 1) << 1;
                        if c != 0 {
                            let [r, gr, b] = ROM_INTRO_OBJ_COLORS[usize::from(c)];
                            self.fill(ox - 8 + col, oy - 16 + row as i32, 1, 1, Color(r, gr, b));
                        }
                    }
                }
            }
        }
    }
    /// Title menu tiles: letters from `$2E:$1E` below `$80`, the shared
    /// window sheet from `$D0`.
    fn title_menu_tiles(&mut self, x: i32, y: i32, tiles: &[u8]) {
        for (i, &tile) in tiles.iter().enumerate() {
            let x = x + i as i32 * 8;
            match tile {
                0..0x80 => self.ui_tile(x, y, &ROM_TITLE_MENU_FONT, usize::from(tile)),
                0xd0.. => self.ui_tile(x, y, ROM_WINDOW_TILES, usize::from(tile - 0xd0)),
                _ => {}
            }
        }
    }
    /// `$15:$4301` (windows `$15:$6454`/`$647D`), the `$5FE8` cursor, the
    /// CONTINUE window `$15:$673B` and the `$2E07` link notice.
    fn title_menu(&mut self, g: &Game) {
        let f = &g.front_end;
        // `$5E8B` fills the map with `$E0`, colour 1 of palette 7.
        self.fill(0, 0, 160, 144, self.ui_color(1));
        let labels: &[&[u8]] = if f.save.is_some() {
            &[
                &[0x26, 0x32, 0x31, 0x37, 0x2c, 0x31, 0x38, 0x28],
                &[0x31, 0x28, 0x3a, 0xe0, 0x2a, 0x24, 0x30, 0x28],
                &[0x39, 0x36, 0xe0, 0x30, 0x32, 0x27, 0x28],
                &[0x25, 0x35, 0x28, 0x28, 0x27, 0x2c, 0x31, 0x2a],
            ]
        } else {
            &[&[0x31, 0x28, 0x3a, 0xe0, 0x2a, 0x24, 0x30, 0x28]]
        };
        self.window(0, 0, 12, labels.len() as i32 * 2 + 1);
        for (row, label) in labels.iter().enumerate() {
            self.title_menu_tiles(16, 8 + row as i32 * 16, label);
        }
        if f.cursor != 0xe0 {
            self.title_menu_tiles(8, 8 + i32::from(f.choice) * 16, &[f.cursor]);
        }
        if let (true, Some(save)) = (f.summary, &f.save) {
            self.window(0, 72, 19, 6);
            // MASTER: name  hh:mm
            self.title_menu_tiles(8, 80, &[0x30, 0x24, 0x36, 0x37, 0x28, 0x35, 0xe4]);
            // `$15:$5E2E` sets the name `$CA42` in four tiles. Field entry
            // (`$01:$427D`) stores `$D3`-`$D6`, the font's squeezed "TERRY".
            if save.name.eq_ignore_ascii_case("Terry") {
                for i in 0..4 {
                    self.ui_tile(64 + i * 8, 80, ROM_TEXT_FONT, 0xd3 + i as usize);
                }
            } else {
                self.ui_text(64, 80, truncate(&save.name, 4));
            }
            let digits = |n: u8| [0xf0 + n / 10 % 10, 0xf0 + n % 10];
            self.title_menu_tiles(104, 80, &digits(save.hours));
            self.title_menu_tiles(120, 80, &[0xe4]);
            self.title_menu_tiles(128, 80, &digits(save.minutes));
            for (i, (name, level)) in save.party.iter().enumerate() {
                // Each name follows a slot tile `$DA`-`$DC`, blank in `$2E:$00`.
                let x = 8 + i as i32 * 48;
                self.ui_text(x + 8, 96, truncate(name, 4));
                self.title_menu_tiles(x + 8, 104, &[0x65, 0xe4]);
                // `$2082`: a leading zero is left blank.
                let level = (*level).clamp(0, 99) as u8;
                let tens = if level >= 10 { 0xf0 + level / 10 } else { 0xe0 };
                self.title_menu_tiles(x + 24, 104, &[tens, 0xf0 + level % 10]);
            }
        }
        if let Some(page) = f.notice {
            self.window(0, 104, 20, 5);
            for (row, line) in crate::intro::LINK_NOTICE[page].lines().enumerate() {
                self.ui_text(8, 112 + row as i32 * 16, line);
            }
        } else if f.save_error {
            self.center(137, "SAVE PATH UNAVAILABLE", self.ui_color(3));
        }
    }
    fn map(&mut self, g: &Game) {
        if g.scene == Scene::Dungeon
            && g.rom_maze_cells.is_some()
            && g.dungeon_map.len() == 32
            && g.dungeon_map[0].len() == 40
        {
            self.rom_dungeon(g);
            return;
        }
        if g.scene == Scene::Farm && g.rom_room.is_some() {
            self.rom_field(g);
            return;
        }
        self.fill(0, 0, 160, 144, PAPER);
        self.text(
            4,
            10,
            if g.scene == Scene::Dungeon {
                format!("STARRY GATE  FLOOR {}", g.dungeon_depth)
            } else {
                "MONSTER FARM".into()
            },
        );
        // One collision cell is a 16×16-pixel room tile in the ROM. Follow
        // the player smoothly instead of showing the old undersized minimap.
        let (vx, vy) = if g.scene == Scene::Dungeon {
            (
                (g.player_x - 5).clamp(0, (g.dungeon_map[0].len() as i32 - 10).max(0)),
                (g.player_y - 3).clamp(0, (g.dungeon_map.len() as i32 - 7).max(0)),
            )
        } else {
            (0, 0)
        };
        for y in 0..7 {
            for x in 0..10 {
                let (world_x, world_y) = (x + vx, y + vy);
                let tile = if g.scene == Scene::Dungeon {
                    g.dungeon_map
                        .get(world_y as usize)
                        .and_then(|row| row.get(world_x as usize))
                        .copied()
                        .unwrap_or(b'#')
                } else {
                    g.map_tile(world_x, world_y)
                };
                let (px, py) = (x * 16, 12 + y * 16);
                let grass = if (world_x + world_y) % 2 == 0 {
                    Color(152, 184, 96)
                } else {
                    Color(144, 176, 88)
                };
                let earth = if g.scene == Scene::Dungeon {
                    Color(144, 120, 80)
                } else {
                    grass
                };
                self.fill(px, py, 16, 16, earth);
                match tile {
                    b'#' => {
                        self.fill(px, py, 16, 16, Color(80, 88, 96));
                        self.fill(px + 1, py + 2, 14, 1, Color(104, 112, 120));
                        self.fill(px + 3, py + 7, 11, 1, Color(64, 72, 80));
                        self.fill(px + 1, py + 12, 14, 1, Color(104, 112, 120));
                    }
                    b'T' => {
                        self.fill(px + 6, py + 9, 4, 7, Color(112, 80, 48));
                        self.fill(px + 2, py + 2, 12, 11, Color(48, 104, 48));
                        self.fill(px + 4, py + 1, 8, 12, Color(64, 136, 56));
                        self.fill(px + 5, py + 3, 3, 3, Color(88, 160, 64));
                    }
                    b'D' => {
                        self.fill(px + 2, py + 4, 12, 12, Color(112, 80, 48));
                        self.fill(px + 4, py + 5, 8, 11, Color(200, 152, 80));
                        self.fill(px + 6, py + 8, 4, 8, Color(72, 56, 48));
                        self.fill(px + 3, py + 3, 10, 2, Color(224, 192, 112));
                    }
                    b'h' => {
                        self.fill(px + 1, py + 7, 14, 9, Color(160, 88, 56));
                        self.fill(px + 3, py + 8, 10, 8, Color(216, 160, 104));
                        self.fill(px + 1, py + 4, 14, 4, Color(136, 64, 56));
                        self.fill(px + 4, py + 1, 8, 4, Color(136, 64, 56));
                        self.fill(px + 6, py + 10, 4, 6, Color(88, 56, 40));
                    }
                    b'G' => {
                        self.fill(px + 2, py + 2, 12, 14, Color(56, 64, 112));
                        self.fill(px + 4, py + 4, 8, 12, Color(88, 112, 176));
                        self.fill(px + 7, py + 7, 2, 9, Color(224, 208, 144));
                    }
                    b'S' => {
                        self.fill(px + 2, py + 2, 12, 14, Color(112, 80, 48));
                        self.fill(px + 4, py + 4, 8, 2, Color(232, 208, 144));
                        self.fill(px + 5, py + 7, 6, 2, Color(232, 208, 144));
                        self.fill(px + 6, py + 10, 4, 2, Color(232, 208, 144));
                    }
                    b'K' => {
                        self.fill(px + 4, py + 7, 8, 8, Color(176, 48, 48));
                        self.fill(px + 5, py + 3, 6, 6, Color(240, 192, 144));
                        self.fill(px + 4, py + 1, 8, 3, Color(224, 192, 48));
                        self.fill(px + 6, py + 2, 4, 2, Color(240, 224, 120));
                    }
                    _ => {}
                }
                if g.scene == Scene::Dungeon
                    && g.floor_items.iter().any(|i| i.x == x + vx && i.y == y + vy)
                {
                    self.fill(px + 5, py + 5, 6, 6, Color(240, 208, 64));
                    self.fill(px + 7, py + 3, 2, 10, Color(255, 240, 144));
                }
            }
        }
        let (px, py) = ((g.player_x - vx) * 16, 12 + (g.player_y - vy) * 16);
        let frame = match g.player_facing {
            (0, -1) => 4,
            (-1, 0) | (1, 0) => 2,
            _ => 0,
        } + usize::from(g.walk_frame);
        self.rom_sprite(px, py, 0x5e, frame, false, g.player_facing == (-1, 0));
        self.fill(0, 132, 160, 12, Color(240, 236, 208));
        self.text(3, 141, truncate(&g.status, 30));
    }
    /// The battle screen. The cartridge composes it in a 32x18 shadow map at
    /// `C500` (bank `$50`: `$774E` clears it to `$E0`, `$758E` turns a map
    /// offset into its address, `$75F0` writes a window stream there: an
    /// offset, then tiles with `$D8` ending a row and `$D9` the window) and
    /// copies it to the screen at the scroll base `D9F8` (`$768E`, bank
    /// entry 5, a row at a time through `$76B2`; `$7597`, `$757A` and
    /// `$756B` wrap the VRAM address, `$75AE` writes a stream there
    /// directly). The port draws each frame from [`Game`] instead.
    ///
    /// - `$79AE` draws the text window `$2E07`; `$79B4` → `$79BB` the status
    ///   window: `$79CB` picks its stream by party size (table `$7A7F`),
    ///   `$7B8F` puts `$E1`/`$E2` (H/M) and the icon tile `$DA` + slot in
    ///   each member's columns (offsets from `$7BEE` through `$7C06`, the
    ///   rule's corner tiles from `$7C00` through `$7C1C`) and loads each
    ///   icon (`$7C4D`, `DA0A` caching it, `$7CED`), and `$79EB` prints HP
    ///   and MP (`DBA3` on, `$2071`) in rows 3 and 4. `$7627`/`$7656` copy
    ///   just those rows to the screen after an action.
    /// - `$794C` numbers the opponents' 6x6 portrait cells (`$7996`) at
    ///   offsets `$C7`, `$C4`/`$CA` or `$C1`/`$C7`/`$CD` (one to three).
    /// - Names: `$7700` prints the name in `C180` four tiles wide at once
    ///   through `$41:$4102` (`$50:$76C7` prints any text there); `$50:$7D2E` →
    ///   `$50:$7D32` copies a member's name from its roster record (`CAC2`,
    ///   `$2229`), `$7D7F` an opponent's species name (see
    ///   [`Game::opponent_name`]). Link play's copies (`$7D48`, `$7D9D`)
    ///   are not ported.
    /// - Cursors: `$50:$776E` moves a paged list's cursor (left/right turn the
    ///   page, the last page shortened by `$1DFB`), `$77F7` within a list
    ///   and `$782E` over the grid; `$784D` draws `$E8` blinking on
    ///   `D9FB` bit 4 (`$7848` restarts it) or `$E9` once pressed;
    ///   `$78E9`/`$790B` place it and the page arrows.
    fn battle_background(&mut self, g: &Game) {
        // `$51:$40BC` assigns BG palette 7 to the whole map (`$17:$4192`), and
        // `$17:$4102` copies its colours 1/3 into every BG palette. Blank battle
        // tiles, window interiors and portrait backgrounds all use colour 1.
        self.fill(0, 0, 160, 144, self.ui_color(1));
        // `$5F:$4C02` shakes by writing the shadow SCY (`$FFBB`).
        let dy = -g.battle_anim.scroll_y();
        // The status window is six columns a member wide: the name in row
        // 1, the `$EC`/`$EB`/`$ED` rule in row 2, then `$E1` (H) and `$E2`
        // (M) with three right-aligned digits in rows 3 and 4.
        let members = g.party.len().clamp(1, 3) as i32;
        let cols = 2 + members * 6;
        self.window(0, dy, cols, 6);
        self.ui_tile(0, 16 + dy, ROM_WINDOW_TILES, 0x1c);
        for col in 1..cols - 1 {
            self.ui_tile(col * 8, 16 + dy, ROM_WINDOW_TILES, 0x1b);
        }
        self.ui_tile((cols - 1) * 8, 16 + dy, ROM_WINDOW_TILES, 0x1d);
        // While a round's text shows, the values its lines have reached.
        let screen = g.screen_state();
        for (i, m) in g.party.iter().take(3).enumerate() {
            let x = 8 + i as i32 * 48;
            self.ui_text(x, 8 + dy, truncate(m.display_name(), 4));
            let (hp, mp) = screen
                .and_then(|s| s.party.get(i).copied())
                .unwrap_or((m.hp, m.mp));
            // `$50:$7B8F` puts tile `$DA` + slot after the name; `$7C4D`
            // loads its icon (`$7C2A`).
            let icon = crate::battle_menu::status_icon(hp == 0, m.ailments);
            if icon != 0 {
                self.ui_tile(x + 32, 8 + dy, ROM_BATTLE_STATUS_ICONS, icon);
            }
            for (row, (letter, value)) in [(0x11, hp), (0x12, mp)].into_iter().enumerate() {
                let y = 24 + row as i32 * 8 + dy;
                self.ui_tile(x, y, ROM_WINDOW_TILES, letter);
                self.window_digits(x + 8, y, &format!("{:>3}", value.clamp(0, 999)));
            }
        }
        // `$51:$6959` places 6x6-tile portraits at map offsets $C7 (one foe),
        // $C4/$CA (two), or $C1/$C7/$CD (three): row 6, columns below.
        let columns: &[i32] = match g.opponent_count() {
            1 => &[7],
            2 => &[4, 10],
            _ => &[1, 7, 13],
        };
        for (i, &column) in columns.iter().enumerate().take(g.opponent_count()) {
            let foe = g.opponent(i);
            let hp = screen
                .and_then(|s| s.foes.get(i).copied())
                .unwrap_or(foe.hp);
            // `$5F:$4B6A` blinks the struck portrait by erasing its tiles.
            if hp > 0 && g.battle_anim.hidden_slot() != Some(i) {
                self.monster_portrait(column * 8, 48 + dy, ENEMIES[foe.id].species_id);
            }
        }
        self.spell_effect(g);
    }
    /// The recorded spell effect's 8x8 sprites (LCDC `$83`), as the CGB
    /// draws them: OBJ palette 0 through OBP0, flips from bits 5-6, earlier
    /// entries in front. Sprites ignore the shake's SCY.
    fn spell_effect(&mut self, g: &Game) {
        let Some(effect) = g.battle_anim.effect else {
            return;
        };
        let (tiles, palette) = (effect.tiles(), effect.palette());
        for entry in effect.sprites().chunks(4).rev() {
            let (top, left) = (i32::from(entry[0]) - 16, i32::from(entry[1]) - 8);
            let (tile, attributes) = (usize::from(entry[2]), entry[3]);
            let Some(pattern) = tiles.get(tile * 16..tile * 16 + 16) else {
                continue;
            };
            for row in 0..8_usize {
                for column in 0..8_usize {
                    let r = if attributes & 64 != 0 { 7 - row } else { row };
                    let c = if attributes & 32 != 0 {
                        7 - column
                    } else {
                        column
                    };
                    let (lo, hi) = (pattern[r * 2], pattern[r * 2 + 1]);
                    let color = (lo >> (7 - c)) & 1 | ((hi >> (7 - c)) & 1) << 1;
                    if color == 0 {
                        continue;
                    }
                    let shade = crate::effects::palette_index(self.4, color);
                    let [red, green, blue] = cgb_color(palette, shade);
                    self.fill(
                        left + column as i32,
                        top + row as i32,
                        1,
                        1,
                        Color(red, green, blue),
                    );
                }
            }
        }
    }
    fn battle(&mut self, g: &Game) {
        self.battle_background(g);
        // `$50:$5772`: the question in window `$2E07` and YES/NO (`$7213`,
        // column 14, row 8; cursor in column 15).
        if let Some(yes) = g.give_up {
            self.window(0, 104, 20, 5);
            self.ui_text(
                8,
                112,
                crate::battle::fill_text(crate::data::BATTLE_TEXT_2[5], "", "", ""),
            );
            self.window(112, 64, 6, 5);
            self.ui_text(128, 72, "YES");
            self.ui_text(128, 88, "NO");
            self.ui_text(120, if yes { 72 } else { 88 }, ">");
            return;
        }
        // `$50:$6ED2`, 13x5 at row 13: FIGHT and ITEM (columns 2 and 8)
        // above PLAN and RUN. PLAN's lists replace it, leaving the
        // portraits around them.
        if g.tactic_menu.is_none() {
            self.window(0, 104, 13, 5);
            let grid = !g.in_skill_menu && !g.in_target_menu && g.story.get(0xf7f0) == 0;
            for (id, label, x, y) in [
                (0, "FIGHT", 16, 112),
                (2, "ITEM", 64, 112),
                (1, "PLAN", 16, 128),
                (3, "RUN", 64, 128),
            ] {
                self.ui_text(x, y, label);
                if g.menu_choice == id {
                    // A pressed (`$C8DA` bit 7) shows `$E9`, without the blink.
                    if grid {
                        self.battle_cursor(g, x - 8, y);
                    } else {
                        self.ui_tile(x - 8, y, ROM_WINDOW_TILES, 0x19);
                    }
                }
            }
        }
        // The target lists replace the skill list.
        if g.in_skill_menu && !g.in_target_menu && g.story.get(0xf7f0) == 0 {
            // `$50:$70C9`'s SKIL: the 11x9 list at row 9, four names a page
            // in column 2 of rows 10-16 (no costs).
            let skills = available_skills(&g.party[g.active_index]);
            let names: Vec<&str> = skills.iter().map(|&id| SKILLS[id].name).collect();
            self.battle_list(g, &names, g.skill_choice);
        }
        if g.in_target_menu {
            // The ally list (`$50:$7383`): 7x9 at row 9, "WHO", a rule,
            // then 4-letter names in column 2 of rows 12, 14 and 16.
            let names: Vec<String> = g
                .party
                .iter()
                .enumerate()
                .map(|(i, m)| {
                    if g.ally_list_shows(i) {
                        truncate(m.display_name(), 4)
                    } else {
                        String::new()
                    }
                })
                .collect();
            self.who_window(g, 72, &names, Some(g.target_choice));
        }
        if let Some(menu) = g
            .tactic_menu
            .filter(|_| !g.in_skill_menu && !g.in_target_menu && g.story.get(0xf7f0) == 0)
        {
            let name = g
                .party
                .get(g.active_index)
                .map_or(String::new(), |m| m.display_name().to_string());
            if menu.orders {
                // `$50:$70C9` below the name window `$6F49` (tile rows 8
                // and 11): ATK, SKIL and DEF.
                self.window(0, 88, 7, 7);
                for (row, label) in ["ATK", "SKIL", "DEF"].iter().enumerate() {
                    let y = 96 + row as i32 * 16;
                    self.ui_text(16, y, *label);
                    if menu.cursor == row {
                        self.battle_cursor(g, 8, y);
                    }
                }
                self.name_window(0, 64, &name);
            } else {
                // `$50:$6F60`: 11x9 at tile row 9, from text `$0B00`, with
                // the monster's name beside it.
                self.window(0, 72, 11, 9);
                // In an arena match `$4550` redraws COMMAND as NO SP SK.
                let last = if g.arena_battle() {
                    "NO SP SK"
                } else {
                    "COMMAND"
                };
                for (row, label) in ["CHARGE", "MIXED", "CAUTIOUS", last].iter().enumerate() {
                    let y = 80 + row as i32 * 16;
                    self.ui_text(16, y, *label);
                    if menu.cursor == row {
                        self.battle_cursor(g, 8, y);
                    }
                }
                // The name window sits above the list, at row 6.
                self.name_window(0, 48, &name);
            }
        }
        if g.story.get(0xf7f0) != 0 {
            let slots = g.living_opponents();
            let at = slots.iter().position(|&s| s == g.target_choice);
            self.foe_window(g, &slots, at);
        }
    }
    /// The opponent list: 13x7 at row 11, names in column 2 of rows 12,
    /// 14 and 16, the cursor in column 1.
    fn foe_window(&mut self, g: &Game, slots: &[usize], cursor: Option<usize>) {
        self.window(0, 88, 13, 7);
        for (row, &slot) in slots.iter().take(3).enumerate() {
            let y = 96 + row as i32 * 16;
            // `$50:$53DC`/`$556A` draw the names through `$7D2E`.
            self.ui_text(16, y, truncate(&g.opponent_name(slot), 10));
            if cursor == Some(row) {
                self.battle_cursor(g, 8, y);
            }
        }
    }
    /// A "WHO" window from row `y / 8`: the title, a rule, then a line
    /// every other row from column 2.
    fn who_window(&mut self, g: &Game, y: i32, lines: &[String], cursor: Option<usize>) {
        let rows = lines.len().min(3) as i32;
        self.window(0, y, 7, 3 + rows * 2);
        self.ui_text(16, y + 8, "WHO");
        for col in 0..7 {
            let tile = match col {
                0 => 0x1c,
                6 => 0x1d,
                _ => 0x1b,
            };
            self.ui_tile(col * 8, y + 16, ROM_WINDOW_TILES, tile);
        }
        for (row, line) in lines.iter().take(3).enumerate() {
            let ly = y + 24 + row as i32 * 16;
            self.ui_text(16, ly, line);
            if cursor == Some(row) {
                self.battle_cursor(g, 8, ly);
            }
        }
    }
    /// The battle SKIL and ITEM list (11x9 at row 9): four names a page in
    /// column 2 of rows 10-16, the cursor in column 1, and on a list of
    /// more than one page its number and `$E7` in columns 9-10 of the
    /// bottom border.
    fn battle_list(&mut self, g: &Game, names: &[&str], choice: usize) {
        self.window(0, 72, 11, 9);
        let page = choice / 4;
        for (row, name) in names.iter().skip(page * 4).take(4).enumerate() {
            let y = 80 + row as i32 * 16;
            self.ui_text(16, y, truncate(name, 9));
            if page * 4 + row == choice {
                self.battle_cursor(g, 8, y);
            }
        }
        if names.len() > 4 {
            // The two tiles replace the border's.
            self.fill(72, 136, 16, 8, self.ui_color(1));
            self.window_digits(72, 136, &(page + 1).min(9).to_string());
            self.ui_tile(80, 136, ROM_WINDOW_TILES, 0xe7 - 0xd0);
        }
    }
    fn message(&mut self, g: &Game) {
        // The battle screen stays up through the closing pages (victory,
        // experience, joining) until the battle fades out (`$50:$6418`).
        if g.return_scene == Scene::Battle || g.story.get(crate::story::BATTLE_SCREEN) != 0 {
            self.battle_background(g);
        } else if matches!(g.return_scene, Scene::Farm | Scene::Dungeon) {
            let mut backdrop = g.clone();
            backdrop.scene = g.return_scene;
            self.map(&backdrop);
        } else {
            self.fill(0, 0, 160, 144, PAPER);
        }
        // Window `$2E07`: 20x5 at row 13, lines on rows 14 and 16, typed
        // a letter every other frame.
        self.window(0, 104, 20, 5);
        let mut remaining = g.message_typed();
        for (row, line) in g.message_page_lines().iter().enumerate() {
            let visible = truncate(line, remaining);
            remaining -= visible.chars().count();
            self.ui_text(8, 112 + row as i32 * 16, visible);
        }
        if !g.message_page_typed() {
            return;
        }
        let last = g.message_last_page();
        if let Some(join) = g.pending_join.as_ref().filter(|_| last)
            && matches!(join.stage, JoinStage::Release | JoinStage::Swap)
        {
            let choices = g.join_choices();
            let shown = 5usize;
            let top = join.cursor.saturating_sub(shown - 1);
            self.window(96, 0, 8, shown as i32 * 2 + 2);
            for (row, name) in choices.iter().enumerate().skip(top).take(shown) {
                let y = 8 + (row - top) as i32 * 16;
                self.ui_text(112, y, truncate(name, 5));
                if row == join.cursor {
                    self.ui_text(104, y, ">");
                }
            }
        }
        // ROM0 `$064C`: a page waiting for a button blinks `$EA` against the
        // border's `$EE` in column 10 of the bottom row (`C8A4` bit 4).
        if !g.message_runs_on() && g.message_frames & 16 == 0 {
            self.ui_tile(80, 136, ROM_WINDOW_TILES, 0xea - 0xd0);
        }
    }
    /// The naming screen (`$09:$6120`, src/naming.rs).
    fn naming(&mut self, g: &Game, n: &crate::naming::NameEntry) {
        self.fill(0, 0, 160, 144, self.ui_color(1));
        // `$6120` sets object `$0403` at ($21, $19) to the monster (`C8F4`),
        // stepping its frame on `C8A4` bit 4.
        let frame = usize::from(g.story.frame & 16 != 0);
        match n.species {
            Some(species) => self.rom_sprite(16, 8, species, frame, true, false),
            None => self.rom_sprite(16, 8, 0x5e, frame, false, false),
        }
        // `$627B`: the gender sign at column 4, row 3.
        if n.species.is_some() {
            self.ui_text(32, 24, if n.female { "♀" } else { "♂" });
        }
        // `$7CA5` and the name's tiles 0-3 (`$625D`); `$6AC8` underlines
        // the next letter's place.
        self.rom_window(9, 0x7ca5, LetterSheet::Naming);
        self.ui_text(64, 16, n.text());
        if n.name.len() < crate::naming::NAME_LENGTH {
            self.ui_tile(64 + n.name.len() as i32 * 8, 24, ROM_NAME_FONT, 0xa0);
        }
        self.rom_window(9, 0x7dc9, LetterSheet::Naming);
        // `$69F6`: the cell's underline, blinking while the grid has input.
        if n.state != 3 || n.blink & 0x10 == 0 {
            let column = i32::from(n.column);
            let x = if column < 13 { 1 + column } else { 2 + column } * 8;
            let y = 56 + i32::from(n.row) * 16;
            let width = match n.code() {
                crate::naming::BACK => 4,
                crate::naming::END => 3,
                _ => 1,
            };
            for i in 0..width {
                self.ui_tile(x + i * 8, y, ROM_NAME_FONT, 0xa0);
            }
        }
        // The question in window `$2E07` (row 13) and the YES/NO box `$6EB0`
        // with its cursor in column 15 (`$67D7`).
        if let Some((pages, page, _)) = &n.text {
            self.window(0, 104, 20, 5);
            for (row, line) in pages[*page].lines().take(2).enumerate() {
                self.ui_text(8, 112 + row as i32 * 16, line);
            }
        }
        if n.asking {
            self.rom_window(9, 0x6eb0, LetterSheet::Naming);
            self.ui_tile(120, 72 + i32::from(n.yes) * 16, ROM_WINDOW_TILES, 0x18);
        }
    }
    /// Pulio's farm windows (`$12:$442D`, src/farm.rs) in drawing order;
    /// true when the INFO screen covers everything.
    fn farm_menu(&mut self, g: &Game, f: &crate::farm::FarmMenu) -> bool {
        use crate::farm::{Cursor, FarmWindow};
        if let Some((list, index)) = &f.info {
            // `$07:$6468` page 1 (`$64C9`: `$70F7` and `$71AF`).
            self.fill(0, 0, 160, 144, PAPER);
            if let Some(m) = list.get(*index).and_then(|&s| g.farm_monster(s)) {
                if m.egg {
                    self.window(56, 0, 13, 5);
                    self.ui_text(64, 8, "EGG");
                } else {
                    self.info_page(m);
                }
            }
            return true;
        }
        // `$4328`/`$43E2`: the moving cursor blinks `$E8` for 16 frames and
        // hides for 16; a chosen row (bit 7) shows `$E9`.
        let cursor = |c: Cursor, v: u8| -> Option<u8> {
            if v & 0x80 != 0 {
                Some(0xe9)
            } else if f.active == Some(c) && f.blink & 0x10 != 0 {
                None
            } else {
                Some(0xe8)
            }
        };
        let mark = |s: &mut Self, col: i32, row: i32, tile: Option<u8>| {
            if let Some(t) = tile {
                s.ui_tile(col * 8, row * 8, ROM_WINDOW_TILES, usize::from(t - 0xd0));
            }
        };
        let name = |s: u8| {
            g.farm_monster(s)
                .map(|m| String::from(m.display_name()))
                .unwrap_or_default()
        };
        for w in &f.windows {
            match *w {
                FarmWindow::Main => {
                    // `$44CB`: the menu and the text window `$2E07` (ROM0,
                    // column 0, row 13, 20×5).
                    self.window(0, 104, 20, 5);
                    self.rom_window(0x12, 0x710c, LetterSheet::Farm);
                    let t = cursor(Cursor::Main, f.main);
                    mark(self, 1, 1 + 2 * i32::from(f.main & 0x7f), t);
                }
                FarmWindow::Who(c) => {
                    // `$4643`: four name tiles in columns 15-18 of rows 3-7.
                    self.rom_window(0x12, 0x71aa, LetterSheet::Farm);
                    for (i, m) in g.party.iter().take(3).enumerate() {
                        self.ui_text(
                            120,
                            24 + i as i32 * 16,
                            truncate(&String::from(m.display_name()), 4),
                        );
                    }
                    let v = f.cursor(c);
                    mark(self, 14, 3 + 2 * i32::from(v & 0x7f), cursor(c, v));
                }
                FarmWindow::NameBox(c) => {
                    let slot = g.farm_name_slot(c).unwrap_or(crate::farm::NO_SLOT);
                    // `$4682`/`$46FD`: L (`$DE`) in column 10 and the level
                    // after it, the name in columns 13-16 (tiles `$65`-`$68`)
                    // with its gender in 17, and `P` (`$E3`) in column 18
                    // for a party member.
                    self.rom_window(0x12, 0x759a, LetterSheet::Farm);
                    if let Some(m) = g.farm_monster(slot) {
                        self.menu_text(80, 88, LetterSheet::Farm, format!("L{:<2}", m.level));
                        self.ui_text(104, 88, truncate(&String::from(m.display_name()), 4));
                        self.ui_text(136, 88, if m.female { "♀" } else { "♂" });
                        if g.party.iter().any(|p| p.slot == slot) {
                            self.menu_text(144, 88, LetterSheet::Farm, "P");
                        }
                    }
                }
                FarmWindow::Grid | FarmWindow::EggGrid => {
                    let egg = *w == FarmWindow::EggGrid;
                    let (col, top) = if egg { (8, 5) } else { (15, 3) };
                    self.rom_window(0x12, if egg { 0x77cd } else { 0x71f4 }, LetterSheet::Farm);
                    let first = usize::from(f.page) * 4;
                    for (i, &s) in f.list.iter().skip(first).take(4).enumerate() {
                        let y = (top + 2 * i as i32) * 8;
                        if egg {
                            // Native: the ROM draws the egg's `$41` mode-5
                            // string (record +9) as nine tiles.
                            if let Some(m) = g.farm_monster(s) {
                                self.ui_text(col * 8 + 8, y, truncate(species(m.species).name, 8));
                                self.ui_text(144, y, if m.female { "♀" } else { "♂" });
                            }
                        } else {
                            self.ui_text(col * 8, y, truncate(&name(s), 4));
                        }
                    }
                    // `$43C0`: past four entries, the page number and `$E7`
                    // replace the bottom border at the table's first spot.
                    if f.list.len() > 4 {
                        let (mc, mr) = if egg { (18, 12) } else { (18, 10) };
                        self.ui_tile(mc * 8, mr * 8, ROM_WINDOW_TILES, 0xe7 - 0xd0);
                        self.ui_tile(
                            mc * 8 - 8,
                            mr * 8,
                            ROM_WINDOW_TILES,
                            0xf1 - 0xd0 + usize::from(f.page),
                        );
                    }
                    let t = cursor(Cursor::Grid, f.grid);
                    let (cc, cr) = if egg { (8, 5) } else { (14, 3) };
                    mark(self, cc, cr + 2 * i32::from(f.grid & 0x7f), t);
                }
                FarmWindow::Counts => {
                    // `$5504`: counts from column 6 of rows 5, 7 (farm) and
                    // 9, 11 (asleep, once the box exists; tile `$63` marks
                    // them).
                    self.rom_window(0x12, 0x7768, LetterSheet::Farm);
                    let counts = g.farm_counts();
                    for (i, n) in counts.iter().enumerate() {
                        let y = 40 + i as i32 * 16;
                        if i >= 2 {
                            self.ui_text(8, y, "z");
                        }
                        self.menu_text(48, y, LetterSheet::Farm, format!("{n:>2}"));
                    }
                    if matches!(f.main & 0x7f, 2 | 3) {
                        let v = f.party;
                        mark(
                            self,
                            1,
                            5 + 2 * i32::from(v & 0x7f),
                            cursor(Cursor::Party, v),
                        );
                    }
                }
                FarmWindow::InfoOk(c, egg) => {
                    self.rom_window(0x12, if egg { 0x7b6c } else { 0x7b42 }, LetterSheet::Farm);
                    let v = f.cursor(c);
                    mark(self, 1, 9 + 2 * i32::from(v & 0x7f), cursor(c, v));
                }
                FarmWindow::YesNo => {
                    self.rom_window(0x12, 0x6f54, LetterSheet::Farm);
                    let v = f.yes;
                    if f.active == Some(Cursor::Yes) || v & 0x80 != 0 {
                        mark(self, 1, 9 + 2 * i32::from(v & 0x7f), cursor(Cursor::Yes, v));
                    }
                }
                FarmWindow::SleepYesNo => {
                    self.rom_window(0x12, 0x78ab, LetterSheet::Farm);
                    let v = f.yes;
                    mark(
                        self,
                        15,
                        9 + 2 * i32::from(v & 0x7f),
                        cursor(Cursor::Yes, v),
                    );
                }
            }
        }
        false
    }
    /// `$07:$70F7` and `$71AF`: one monster's INFO page.
    fn info_page(&mut self, m: &crate::game::PartyMonster) {
        self.rom_window(7, 0x70f7, LetterSheet::Field);
        self.ui_text(64, 8, truncate(&String::from(m.display_name()), 4));
        if m.plus > 0 {
            self.menu_text(104, 8, LetterSheet::Field, format!("+{}", m.plus.min(9)));
        }
        self.menu_text(136, 8, LetterSheet::Field, format!("{:>2}", m.level));
        let values = [
            m.stats.attack,
            m.stats.defense,
            m.stats.agility,
            m.stats.intelligence,
            i32::from(m.wild),
        ];
        for (row, value) in values.iter().enumerate() {
            self.menu_text(
                120,
                24 + row as i32 * 16,
                LetterSheet::Field,
                format!("{value:>4}"),
            );
        }
        self.rom_window(7, 0x71af, LetterSheet::Field);
        for (row, (now, max)) in [(m.hp, m.stats.hp), (m.mp, m.stats.mp)].iter().enumerate() {
            let y = 112 + row as i32 * 16;
            self.menu_text(96, y, LetterSheet::Field, format!("{now:>3}"));
            self.menu_text(128, y, LetterSheet::Field, format!("{max:>3}"));
        }
    }
    fn party(&mut self, g: &Game) {
        let mut backdrop = g.clone();
        backdrop.scene = g.return_scene;
        self.map(&backdrop);
        // `$07:$70AD`: INFO and up to three 4-tile names in column 2 of
        // rows 3, 5 and 7, the cursor in column 1.
        self.rom_window(7, 0x70ad, LetterSheet::Field);
        for (i, m) in g.party.iter().take(3).enumerate() {
            let y = 24 + i as i32 * 16;
            self.ui_text(16, y, truncate(&String::from(m.display_name()), 4));
            if i == g.party_choice {
                self.menu_text(8, y, LetterSheet::Field, ">");
            }
        }
        let Some(m) = g.party.get(g.party_choice) else {
            return;
        };
        // `$70F7` (column 7): the name, then the level after the `$12`
        // "Lv" tile and ATK/DEF/AGL/INT/WLD after the colons of column 14.
        // Native: the plus value fills the two runtime tiles of column 13.
        // `$71AF` (column 7, row 13): HP and MP as current/maximum.
        self.info_page(m);
    }
    fn arena_registration(&mut self, g: &Game) {
        let mut backdrop = g.clone();
        backdrop.scene = Scene::Farm;
        self.map(&backdrop);
        // `$09:$5C53`: gold (`$6F1F`), the class page (`$74A0`, 17×9 at
        // row 4) and the text window (`$2E07`). `$5C97` writes each row's
        // class letter (`$5D1B`) into column 3 and a star (`$C0D8` = `$AC`)
        // into column 1 for a cleared class; `$5CE0` right-aligns the fees
        // (`$5D23`) to column 15. The page turns once four are cleared.
        self.rom_window(9, 0x6f1f, LetterSheet::Shop);
        self.menu_text(112, 8, LetterSheet::Shop, format!("{:>5}", g.gold()));
        // `$74A0` is a plain frame around "CLASS" on each row.
        self.window(0, 32, 17, 9);
        let cleared = usize::from(g.story.get(0xcab4)).min(8);
        let page = if cleared < 4 { 0 } else { 4 };
        let selected = usize::from(g.story.get(0xf780)).min(7);
        for row in 0..4 {
            let (id, y) = (page + row, 40 + row as i32 * 16);
            if id < cleared {
                self.ui_text(8, y, "★");
            }
            if id == selected {
                self.menu_text(16, y, LetterSheet::Shop, ">");
            }
            self.ui_text(24, y, crate::arena::CLASS_NAMES[id]);
            self.ui_text(40, y, "CLASS");
            self.menu_text(
                88,
                y,
                LetterSheet::Shop,
                format!("{:>5}", ROM_ARENA_FEES[id]),
            );
        }
        self.window(0, 104, 20, 5);
        let prompt = if g.story.get(0xf781) != 0 {
            format!(
                "ENTER {} CLASS?\nFEE {}G",
                crate::arena::CLASS_NAMES[selected],
                ROM_ARENA_FEES[selected]
            )
        } else if g.status.is_empty() {
            "WHICH CLASS?".into()
        } else {
            g.status.clone()
        };
        for (row, line) in prompt.lines().take(2).enumerate() {
            self.ui_text(8, 112 + row as i32 * 16, line);
        }
    }
    fn storage(&mut self, g: &Game) {
        self.menu_background(&format!("FARM {}/20", g.party.len() + g.reserve.len()));
        let first = g.storage_choice.saturating_sub(5);
        for (row, (i, m)) in g
            .party
            .iter()
            .chain(&g.reserve)
            .enumerate()
            .skip(first)
            .take(6)
            .enumerate()
        {
            let y = 32 + row as i32 * 16;
            self.ui_text(
                16,
                y,
                format!(
                    "{} {} L{}",
                    if i < g.party.len() { "P" } else { "F" },
                    truncate(m.display_name(), 9),
                    m.level
                ),
            );
            if i == g.storage_choice {
                self.ui_text(8, y, ">");
            }
        }
        self.ui_text(8, 128, "ENTER MOVE X BACK");
    }
    fn targets(&mut self, g: &Game, _mp: bool) {
        // `$31` battle items list the living opponents after the party.
        let item = g.bag.get(g.item_choice).copied();
        if g.scene == Scene::Inventory
            && g.return_scene == Scene::Battle
            && item.is_some_and(|id| crate::join_score::either_side(id) || id == 37)
        {
            for (row, target) in g.battle_item_targets(item.unwrap()).into_iter().enumerate() {
                let y = 36 + row as i32 * 14;
                let line = if target < 4 {
                    let m = &g.party[target];
                    format!("{} H{}", truncate(m.display_name(), 9), m.hp)
                } else {
                    let o = g.opponent(target - 4);
                    format!("{} H{}", truncate(&g.opponent_name(target - 4), 9), o.hp)
                };
                self.ui_text(16, y, line);
                if row == g.target_choice {
                    self.ui_text(8, y, ">");
                }
            }
            return;
        }
        for (i, m) in g.party.iter().enumerate() {
            let y = 40 + i as i32 * 24;
            self.ui_text(16, y, truncate(m.display_name(), 12));
            self.ui_text(
                16,
                y + 8,
                format!("H{:>3}/{:<3} M{:>3}", m.hp, m.stats.hp, m.mp),
            );
            if i == g.target_choice {
                self.ui_text(8, y, ">");
            }
        }
    }
    fn inventory(&mut self, g: &Game) {
        if g.return_scene == Scene::Battle {
            self.battle_items(g);
            return;
        }
        self.menu_background(&format!("ITEM {}/20", g.bag.len()));
        if g.in_target_menu {
            self.ui_text(8, 24, "WHO?");
            self.targets(g, true);
        } else if g.bag.is_empty() {
            self.ui_text(8, 40, "No items.");
        } else {
            let first = g.item_choice.saturating_sub(6);
            for (row, &id) in g.bag.iter().skip(first).take(7).enumerate() {
                let y = 32 + row as i32 * 12;
                self.ui_text(16, y, truncate(ITEMS[id].name, 16));
                if first + row == g.item_choice {
                    self.ui_text(8, y, ">");
                }
            }
        }
        self.ui_text(8, 128, "Z USE D DROP X BACK");
    }
    /// Battle ITEM (`$50:$4FBB`) over the battle screen: the 11x9 list,
    /// then for items either side can take WHO (`US`/`FOE`, 7x7 at row
    /// 11) before the member or opponent list.
    fn battle_items(&mut self, g: &Game) {
        self.battle_background(g);
        // The target windows replace the list.
        if g.item_side.is_none() && !g.in_target_menu {
            let names: Vec<&str> = g.bag.iter().map(|&id| ITEMS[id].name).collect();
            self.battle_list(g, &names, g.item_choice);
        }
        if let Some(side) = g.item_side {
            let lines = ["US".to_string(), "FOE".to_string()];
            self.who_window(g, 88, &lines, Some(side));
            return;
        }
        if !g.in_target_menu {
            return;
        }
        let Some(&id) = g.bag.get(g.item_choice) else {
            return;
        };
        let party = g.party.len();
        if g.target_choice >= party {
            let targets = g.battle_item_targets(id);
            let slots: Vec<usize> = targets.iter().filter(|&&t| t >= 4).map(|t| t - 4).collect();
            self.foe_window(g, &slots, Some(g.target_choice - party));
        } else {
            let names: Vec<String> = g
                .party
                .iter()
                .enumerate()
                .map(|(i, m)| {
                    if g.ally_list_shows(i) {
                        truncate(m.display_name(), 4)
                    } else {
                        String::new()
                    }
                })
                .collect();
            self.who_window(g, 72, &names, Some(g.target_choice));
        }
    }
    fn overview(&mut self, g: &Game) {
        self.menu_background(&format!("FLOOR {} OVERVIEW", g.dungeon_depth));
        let width = g.dungeon_map[0].len() as i32;
        let left = (160 - width * 3) / 2;
        for (y, row) in g.dungeon_map.iter().enumerate() {
            for (x, &tile) in row.iter().enumerate() {
                self.fill(
                    left + x as i32 * 3,
                    25 + y as i32 * 3,
                    3,
                    3,
                    if tile == b'#' {
                        INK
                    } else if tile == b'S' {
                        Color(208, 96, 48)
                    } else {
                        Color(184, 192, 144)
                    },
                );
            }
        }
        self.outline(
            left + g.player_x / 10 * 30,
            25 + g.player_y / 8 * 24,
            30,
            24,
            Color(80, 144, 208),
        );
        self.fill(
            left + g.player_x * 3,
            25 + g.player_y * 3,
            3,
            3,
            Color(255, 255, 255),
        );
        // The legend in the ROM font: a swatch, then its label.
        self.fill(8, 126, 6, 6, Color(255, 255, 255));
        self.ui_text(16, 125, "YOU");
        self.fill(64, 126, 6, 6, Color(208, 96, 48));
        self.ui_text(72, 125, "STAIRS");
    }
    fn field_skills(&mut self, g: &Game) {
        self.menu_background("SKIL");
        // `$07:$53E1`: the party list asks who casts.
        if g.field_caster.is_none() && !g.party.is_empty() {
            self.ui_text(8, 24, "WHO?");
            self.targets(g, true);
            self.ui_text(8, 128, "ENTER PICK X BACK");
            return;
        }
        let Some(monster) = g.party.get(g.field_caster_index()) else {
            self.ui_text(8, 24, "No monsters yet.");
            return;
        };
        self.ui_text(
            8,
            24,
            format!("{} M{}", truncate(monster.display_name(), 10), monster.mp),
        );
        if g.in_target_menu {
            self.targets(g, false);
        } else {
            let skills = g.field_skill_list();
            let first = g.skill_choice.saturating_sub(5);
            for (row, &id) in skills.iter().skip(first).take(6).enumerate() {
                let y = 40 + row as i32 * 12;
                self.ui_text(16, y, truncate(SKILLS[id].name, 12));
                self.ui_text(128, y, format!("{:>3}", SKILLS[id].mp_cost));
                if first + row == g.skill_choice {
                    self.ui_text(8, y, ">");
                }
            }
            if skills.is_empty() {
                self.ui_text(8, 48, "No skills.");
            }
        }
        self.ui_text(8, 128, "ENTER USE X BACK");
    }
    fn breeding(&mut self, g: &Game) {
        use crate::breeding::{MENU_ITEMS, phase};
        if matches!(
            g.breed_phase,
            phase::MENU | phase::PICK_FIRST | phase::PICK_SECOND | phase::PICK_EGG
        ) {
            self.shrine(g);
            return;
        }
        self.menu_background(match g.breed_phase {
            phase::PICK_EGG | phase::HATCH_OFFER | phase::TAKE_ALONG => "EGG",
            phase::MENU => "SHRINE",
            _ => "BREED",
        });
        let reading = g.breed_page + 1 < g.breed_pages.len();
        if !reading {
            let choices = g.breed_choices();
            let first = g.breed_cursor.saturating_sub(3);
            for (row, &i) in choices.iter().enumerate().skip(first).take(4) {
                let y = 24 + (row - first) as i32 * 16;
                if g.breed_phase == phase::MENU {
                    self.ui_text(16, y, MENU_ITEMS[i]);
                } else if let Some(m) = g.roster_get(i) {
                    let place = if i < g.party.len() { "" } else { "F " };
                    self.ui_text(16, y, format!("{place}{}", truncate(m.display_name(), 11)));
                    self.ui_text(
                        16,
                        y + 8,
                        if m.egg {
                            format!("+{}", m.plus)
                        } else {
                            format!(
                                "L{} +{} {}",
                                m.level,
                                m.plus,
                                if m.female { "♀" } else { "♂" }
                            )
                        },
                    );
                }
                if row == g.breed_cursor {
                    self.ui_text(8, y, ">");
                }
            }
            if g.breed_phase == phase::NAME {
                let name = g
                    .breed_egg
                    .and_then(|i| g.reserve.get(i))
                    .map_or("", |m| m.nickname.as_str());
                self.ui_text(8, 40, "Name? (4 letters)");
                self.ui_text(16, 56, if name.is_empty() { "_" } else { name });
                self.ui_text(8, 80, "ENTER OK  BKSP DEL");
            }
            if g.breed_question() {
                for (row, label) in ["YES", "NO"].iter().enumerate() {
                    let y = 56 + row as i32 * 16;
                    self.ui_text(120, y, label);
                    if row == g.breed_cursor {
                        self.ui_text(112, y, ">");
                    }
                }
            }
            if g.breed_phase == phase::RECORD
                && let (Some(a), Some(b), Some(result)) = (
                    g.breed_parent_a.and_then(|i| g.roster_get(i)),
                    g.breed_parent_b.and_then(|i| g.roster_get(i)),
                    g.breed_result,
                )
            {
                self.ui_text(8, 24, truncate(a.display_name(), 12));
                self.ui_text(8, 40, format!("+ {}", truncate(b.display_name(), 10)));
                if g.caught_species.get(result).copied().unwrap_or(false) {
                    self.ui_text(8, 64, format!("> {}", truncate(species(result).name, 10)));
                }
                self.ui_text(8, 80, format!("+{}", g.breed_plus));
            }
        }
        self.window(0, 96, 20, 6);
        if let Some(page) = g.breed_pages.get(g.breed_page) {
            for (row, line) in page.lines().take(3).enumerate() {
                self.ui_text(8, 104 + row as i32 * 12, truncate(line, 18));
            }
        }
    }
    /// The breeding shrine (menu 6, `$0A:$4BC3`) as the cartridge draws it:
    /// the menu (`$75AB`, 9×7, labels in column 2 of rows 1, 3 and 5) and
    /// gold (`$6F86`, laid out as `$09:$6F1F`). Choosing BREED or HATCH
    /// dims the menu cursor (`$E9`) and opens the list (`$75F3`, 7×11 at
    /// row 2: "WHO", a rule, four names from column 2 of rows 5-11) with
    /// the highlighted monster's level, name and gender (`$76A7`, 11×5 at
    /// column 9, row 8). Checked against the screens `$4BC3` draws on
    /// `tools/sm83.py`; the info window's second row stayed blank there.
    fn shrine(&mut self, g: &Game) {
        use crate::breeding::{MENU_ITEMS, phase};
        let mut backdrop = g.clone();
        backdrop.scene = Scene::Farm;
        self.map(&backdrop);
        self.window(0, 0, 9, 7);
        for (row, label) in MENU_ITEMS.iter().enumerate() {
            self.ui_text(16, 8 + row as i32 * 16, *label);
        }
        self.rom_window(9, 0x6f1f, LetterSheet::Shop);
        self.menu_text(112, 8, LetterSheet::Shop, format!("{:>5}", g.gold()));
        if g.breed_phase == phase::MENU {
            if g.breed_page + 1 >= g.breed_pages.len() {
                self.ui_tile(8, 8 + g.breed_cursor as i32 * 16, ROM_WINDOW_TILES, 0x18);
            }
        } else {
            let item = usize::from(g.breed_phase == phase::PICK_EGG);
            self.ui_tile(8, 8 + item as i32 * 16, ROM_WINDOW_TILES, 0x19);
            self.window(0, 16, 7, 11);
            self.ui_text(16, 24, "WHO");
            // Row 4: `$EC`, `$EB` and `$ED` join the rule to the frame.
            for col in 0..7 {
                let tile = match col {
                    0 => 0x1c,
                    6 => 0x1d,
                    _ => 0x1b,
                };
                self.ui_tile(col * 8, 32, ROM_WINDOW_TILES, tile);
            }
            let choices = g.breed_choices();
            let first = g.breed_cursor / 4 * 4;
            for (row, &i) in choices.iter().enumerate().skip(first).take(4) {
                let y = 40 + (row - first) as i32 * 16;
                if let Some(m) = g.roster_get(i) {
                    self.ui_text(16, y, truncate(m.display_name(), 4));
                }
                if row == g.breed_cursor {
                    self.ui_tile(8, y, ROM_WINDOW_TILES, 0x18);
                }
            }
            self.window(72, 64, 11, 5);
            if let Some(m) = choices.get(g.breed_cursor).and_then(|&i| g.roster_get(i)) {
                if !m.egg {
                    // `$DE`: the "L" tile, then the level from column 11.
                    self.ui_tile(80, 72, ROM_WINDOW_TILES, 0x0e);
                    self.ui_text(88, 72, m.level.to_string());
                }
                let sign = match (m.egg, m.female) {
                    (true, _) => "",
                    (false, true) => "♀",
                    (false, false) => "♂",
                };
                self.ui_text(104, 72, format!("{}{sign}", truncate(m.display_name(), 4)));
            }
        }
        self.window(0, 104, 20, 5);
        if let Some(page) = g.breed_pages.get(g.breed_page) {
            for (row, line) in page.lines().take(2).enumerate() {
                self.ui_text(8, 112 + row as i32 * 16, truncate(line, 18));
            }
        }
    }
}
fn truncate(text: &str, n: usize) -> String {
    text.chars().take(n).collect()
}
fn family_color(family: &str) -> Color {
    match family {
        "Dragon" => Color(176, 72, 56),
        "Slime" => Color(56, 120, 208),
        "Beast" => Color(176, 128, 56),
        "Flying" => Color(136, 88, 176),
        "Plant" => Color(64, 152, 80),
        "Bug" => Color(112, 144, 48),
        "Devil" => Color(168, 64, 96),
        "Zombie" => Color(96, 120, 88),
        "Material" => Color(112, 112, 128),
        _ => Color(176, 72, 72),
    }
}
/// A CGB 15-bit colour as the extractors convert it.
fn cgb_color(palettes: &[u8], index: usize) -> [u8; 3] {
    let raw = u16::from_le_bytes([palettes[2 * index], palettes[2 * index + 1]]);
    [0, 5, 10].map(|shift| (((raw >> shift) & 31) * 255 / 31) as u8)
}
/// The screen of a recorded cinema after `frames` frames ran: both VRAM
/// banks with the frames' writes, then the last frame's scroll, LCDC (BG
/// map bit 3, tile data bit 4, OBJ bits 1-2) and OAM, drawn as the CGB does
/// (BG attributes: palette 0-2, bank 3, flips 5-6, priority 7; OBJ
/// attributes: palette 0-2, bank 3, flips 5-6, behind BG colours 1-3 at 7).
pub fn recorded_cinema_screen(recording: crate::cinema::Recording, frames: usize) -> Vec<u8> {
    let mut vram = recording.vram(0).to_vec();
    let banks = recording.vram(1);
    let (mut scx, mut scy, mut lcdc) = recording.start();
    let mut oam: &[u8] = &[];
    for frame in recording.frames().take(frames) {
        for write in frame.writes.chunks(3) {
            vram[usize::from(u16::from_le_bytes([write[0], write[1]]))] = write[2];
        }
        (scx, scy, lcdc, oam) = (frame.scx, frame.scy, frame.lcdc, frame.oam);
    }
    let bank = |attributes: u8| {
        if attributes & 8 != 0 {
            banks
        } else {
            &vram[..]
        }
    };
    let pixel = |data: &[u8], tile: usize, x: usize, y: usize| {
        let (lo, hi) = (data[tile * 16 + y * 2], data[tile * 16 + y * 2 + 1]);
        usize::from((lo >> (7 - x)) & 1 | ((hi >> (7 - x)) & 1) << 1)
    };
    let (bg, obj) = (recording.bg_palettes(), recording.obj_palettes());
    let map = if lcdc & 8 != 0 { 0x1c00 } else { 0x1800 };
    let mut out = vec![0; 160 * 144 * 3];
    let mut shade = vec![(0usize, false); 160 * 144];
    for y in 0..144 {
        for x in 0..160 {
            let (px, py) = ((x + usize::from(scx)) & 255, (y + usize::from(scy)) & 255);
            let cell = map + py / 8 * 32 + px / 8;
            let (tile, attributes) = (usize::from(vram[cell]), banks[cell]);
            let tile = if lcdc & 16 != 0 {
                tile
            } else {
                (0x100 + tile as i8 as isize) as usize
            };
            let xx = if attributes & 32 != 0 {
                7 - px % 8
            } else {
                px % 8
            };
            let yy = if attributes & 64 != 0 {
                7 - py % 8
            } else {
                py % 8
            };
            let color = pixel(bank(attributes), tile, xx, yy);
            shade[y * 160 + x] = (color, attributes & 128 != 0);
            out[(y * 160 + x) * 3..][..3]
                .copy_from_slice(&cgb_color(bg, usize::from(attributes & 7) * 4 + color));
        }
    }
    if lcdc & 2 != 0 {
        let tall = lcdc & 4 != 0;
        let height = if tall { 16 } else { 8 };
        // Earlier OAM entries win, so draw from the last.
        for entry in oam.chunks(4).rev() {
            let (top, left) = (i32::from(entry[0]) - 16, i32::from(entry[1]) - 8);
            let (tile, attributes) = (usize::from(entry[2]), entry[3]);
            for row in 0..height {
                for column in 0..8 {
                    let (sx, sy) = (left + column, top + row);
                    if !(0..160).contains(&sx) || !(0..144).contains(&sy) {
                        continue;
                    }
                    let r = if attributes & 64 != 0 {
                        height - 1 - row
                    } else {
                        row
                    } as usize;
                    let c = if attributes & 32 != 0 {
                        7 - column
                    } else {
                        column
                    } as usize;
                    let t = if tall { tile & 0xfe } else { tile } + r / 8;
                    let color = pixel(bank(attributes), t, c, r % 8);
                    let at = sy as usize * 160 + sx as usize;
                    let (under, bg_first) = shade[at];
                    if color == 0 || (attributes & 128 != 0 || bg_first) && under != 0 {
                        continue;
                    }
                    out[at * 3..][..3]
                        .copy_from_slice(&cgb_color(obj, usize::from(attributes & 7) * 4 + color));
                }
            }
        }
    }
    out
}
pub fn draw(g: &mut Game, platform: &mut Platform) {
    platform.clear();
    if g.scene == Scene::Message {
        g.sync_message_page();
    }
    let mut c = Canvas(
        platform,
        if g.story.enabled || g.scene == Scene::Title {
            g.story.get(0xc856)
        } else {
            0
        },
        g.story.get(0xf300) != 0,
        // `$5F` types 4-6 write the palette registers during a battle.
        g.battle_anim.palette().map_or_else(
            || g.story.memory.get(&0xc89b).copied().unwrap_or(0xd2),
            |p| p[0],
        ),
        g.battle_anim.palette().map_or_else(
            || g.story.memory.get(&0xc89c).copied().unwrap_or(0xd2),
            |p| p[1],
        ),
    );
    match g.scene {
        Scene::Title => c.title(g),
        Scene::FieldMenu => c.field_menu(g),
        Scene::Farm | Scene::Dungeon => {
            c.map(g);
            // `$13:$7366`: the battle wipe lays tile `$E6`, which state 0
            // fills with colour 3 (`$73C6`), over the field, so each tile
            // takes its cell's darkest palette colour.
            if let Some(w) = &g.encounter_wipe {
                for (x, y) in w.covered() {
                    let shade = c.field_shade(g, x * 8, y * 8);
                    c.fill(x * 8, y * 8, 8, 8, shade);
                }
            }
        }
        Scene::Battle => c.battle(g),
        Scene::Party => c.party(g),
        Scene::Storage => c.storage(g),
        Scene::Shop => c.shop(g),
        Scene::Arena => c.arena_registration(g),
        Scene::StoryCinema => {
            let tick = u16::from_le_bytes([g.story.get(0xf7b1), g.story.get(0xf7b2)]);
            if g.story.get(0xf7b0) == 3 {
                c.fill(0, 0, 160, 144, Color(0, 0, 0));
                c.3 = 0;
                // `$5F:$4140` advances `$C0D9` (native `$F7B4`) between fades.
                let page = usize::from(g.story.get(0xf7b4)).min(26);
                for (column, text) in ROM_STAFF_CREDITS[page].iter().enumerate() {
                    for (row, line) in text.lines().enumerate() {
                        c.ui_text(
                            (160 - line.trim().chars().count() as i32 * 8) / 2,
                            8 + column as i32 * 32 + row as i32 * 8,
                            line.trim(),
                        );
                    }
                }
                let monster = usize::from(ROM_STAFF_MONSTERS[page]);
                if monster < 215 {
                    c.monster_portrait(56, 88, monster);
                }
            } else if let Some(recording) = g.cinema_recording() {
                c.bitmap(
                    0,
                    0,
                    (160, 144),
                    &recorded_cinema_screen(recording, usize::from(tick)),
                    false,
                    false,
                );
            }
        }
        Scene::Inventory => c.inventory(g),
        Scene::MapOverview => c.overview(g),
        Scene::FieldSkills => c.field_skills(g),
        Scene::Breeding => c.breeding(g),
        Scene::Message => c.message(g),
        Scene::GameOver => {
            c.fill(0, 0, 160, 144, Color(24, 32, 48));
            c.center(60, "YOUR PARTY NEEDS REST", PAPER);
            c.center(82, "PRESS ENTER TO RETURN", PAPER);
        }
    }
    if g.story.enabled && g.scene != Scene::Title {
        c.story_overlay(g);
    }
    if let Some(n) = &g.naming {
        c.naming(g, n);
    }
    c.0.present();
}
