//! Native execution of the original field event words (not SM83 instructions).
#![forbid(unsafe_code)]
use crate::{data::*, game::*};
use std::collections::BTreeMap;
#[derive(Clone, Debug, Default)]
pub struct Actor {
    pub x: i32,
    pub y: i32,
    pub sprite: usize,
    pub facing: usize,
    pub hidden: bool,
    pub script: u8,
    pub typ: u8,
}
#[derive(Clone, Debug, Default)]
pub struct Story {
    pub enabled: bool,
    pub memory: BTreeMap<u16, u8>,
    pub active: bool,
    pub bank: usize,
    pub pc: u16,
    pub map: usize,
    pub script: usize,
    pub screen: usize,
    pub actors: Vec<Actor>,
    pub hero: Actor,
    pub moves: Vec<(usize, i32, i32)>,
    pub moving: bool,
    pub wait: u32,
    pub frame: u64,
    pub pages: Vec<String>,
    pub page: usize,
    pub choice: bool,
    pub answer: usize,
    pub naming: bool,
    pub name: String,
    pub name_edit: String,
    pub error: Option<String>,
    pub last_text: usize,
    pub services: bool,
    /// The page the text window shows while it closes (not saved).
    pub window_page: String,
    /// Per page, how many newlines (`$EF $EE`) the cartridge runs before a
    /// character index; at the page's length, those after its last one.
    /// Not saved: a loaded page types without them.
    pub breaks: Vec<Vec<(usize, u8)>>,
}
impl Story {
    pub fn bedroom_event_at(&self, pc: u16) -> bool {
        self.active && self.map == 47 && self.bank == 0x0e && self.pc == pc
    }

    pub fn dialogue_visible(&self) -> usize {
        // Zero also represents older saves, whose current page was fully visible.
        usize::from(self.get(0xf502).checked_sub(1).unwrap_or(u8::MAX))
    }

    pub fn dialogue_ready(&self) -> bool {
        self.next_text_item() == crate::text_window::TextItem::Done
            && self.get(crate::text_window::TEXT_WAIT) == 0
            && !self.text_clearing()
    }

    /// Where the text window opens: `Some(true)` at the top, `Some(false)`
    /// at the bottom, `None` by Terry's height (`$06:$6858`).
    pub fn forced_window_top(&self) -> Option<bool> {
        match self.get(WINDOW_PLACEMENT) {
            1 => Some(false),
            2 => Some(true),
            _ => None,
        }
    }

    pub(crate) fn start_dialogue(&mut self, text: &str, choice: bool) {
        // `$06:$685E`: opening the window consumes `D8D8` bits 0/1; the
        // placement lasts until the window closes (op `$06`, script end).
        let forced = self.get(0xd8d8);
        if forced & 3 != 0 {
            self.set(WINDOW_PLACEMENT, if forced & 1 != 0 { 1 } else { 2 });
            self.set(0xd8d8, forced & !3);
        }
        (self.pages, self.breaks) = dialogue_layout(text);
        self.page = 0;
        self.restart_text();
        self.choice = choice;
        self.answer = 0;
        self.set(0xf502, 1);
        // ROM0 `$05EE`: opening a text clears `$C826`, so the voice is off.
        self.set(0xc826, self.get(0xc826) & !1);
    }

    pub fn get(&self, address: u16) -> u8 {
        *self.memory.get(&address).unwrap_or(&0)
    }
    pub fn set(&mut self, address: u16, value: u8) {
        self.memory.insert(address, value);
    }
    pub fn flag(&self, id: u16) -> bool {
        self.get(0xd99b + id / 8) & (0x80 >> (id % 8)) != 0
    }
    pub fn set_flag(&mut self, id: u16, on: bool) {
        let a = 0xd99b + id / 8;
        let b = 0x80 >> (id % 8);
        self.set(
            a,
            if on {
                self.get(a) | b
            } else {
                self.get(a) & !b
            },
        );
    }
    pub fn actor(&self, id: usize) -> Option<&Actor> {
        if id == 0 {
            Some(&self.hero)
        } else {
            self.actors.get(id - 1)
        }
    }
    pub fn actor_mut(&mut self, id: usize) -> Option<&mut Actor> {
        if id == 0 {
            Some(&mut self.hero)
        } else {
            self.actors.get_mut(id - 1)
        }
    }
    /// Whether the word at `pc` ends the frame in the ROM: a text (`$56EC`)
    /// or an event whose handler returns (`ROM_SCRIPT_YIELDS`).
    pub(crate) fn next_word_yields(&self) -> bool {
        let mut probe = Story {
            bank: self.bank,
            pc: self.pc,
            ..Story::default()
        };
        match probe.fetch() {
            Ok(word) if word < 0xff00 => true,
            Ok(0xffff) | Err(_) => false,
            Ok(word) => ROM_SCRIPT_YIELDS
                .get(usize::from(word & 255))
                .copied()
                .unwrap_or(false),
        }
    }
    fn fetch(&mut self) -> Result<u16, String> {
        let data = ROM_SCRIPT_BANKS
            .get(self.bank.wrapping_sub(12))
            .ok_or("Invalid script bank")?;
        let at = self
            .pc
            .checked_sub(0x4000)
            .ok_or("Invalid script address")? as usize;
        let pair = data.get(at..at + 2).ok_or("Script crossed bank boundary")?;
        self.pc = self.pc.checked_add(2).ok_or("Script address overflow")?;
        Ok(u16::from_le_bytes([pair[0], pair[1]]))
    }
}
impl Game {
    pub fn start_opening(&mut self) {
        match self.preserve_unreadable_save() {
            Ok(Some(path)) => eprintln!("Previous unreadable save preserved at {}", path.display()),
            Ok(None) => {}
            Err(error) => {
                eprintln!(
                    "Cannot start a new game using {}: {error}",
                    self.save_path.display()
                );
                return;
            }
        }
        let mut opening = self.new_sandbox_game();
        opening.party.clear();
        opening.reserve.clear();
        opening.caught_species.fill(false);
        opening.story = Story {
            enabled: true,
            name: "Terry".into(),
            ..Story::default()
        };
        // Start the dance on the carpet just north of Terry's bed.
        opening.visit_rom_room(47, 4, 11);
        opening.story.hero.sprite = 0x5e;
        // The room's arrival started script 0 (`$01:$4C44`); field mode's
        // own entry (`$01:$404E`) fades in with `$FC`.
        opening.start_rom_fade(0xfc);
        if !opening.save_enabled || opening.try_save_game() {
            *self = opening;
        }
    }
    pub fn selected_rom_screen(&self, index: usize) -> Option<&'static RomScreen> {
        let room = self.rom_location()?;
        let initial = room
            .screens
            .iter()
            .find(|s| s.index == index && s.state == 0)?;
        let state = if self.story.enabled {
            self.story.get(initial.counter)
        } else {
            0
        };
        room.screens
            .iter()
            .find(|s| s.index == index && s.state == state)
            .or(Some(initial))
    }
    pub fn refresh_story_actors(&mut self) {
        let index = (self.player_y.max(0) / 8 * 4 + self.player_x.max(0) / 10) as usize;
        self.story.screen = index;
        self.story.set(
            0xf7e0,
            self.selected_rom_screen(index)
                .map(|s| s.state)
                .unwrap_or(0),
        );
        self.story
            .memory
            .retain(|&a, _| !(0xe000..0xe400).contains(&a) && !(0xf000..0xf080).contains(&a));
        self.story
            .memory
            .retain(|&a, _| !(ACTOR_FLAGS..ACTOR_FLAGS + 0x20).contains(&a));
        self.story
            .memory
            .retain(|&a, _| !(0xf520..0xf568).contains(&a));
        self.story.set(0xfff0, 0);
        self.story
            .memory
            .retain(|&a, _| !(0xf100..0xf140).contains(&a));
        self.story.actors = self
            .selected_rom_screen(index)
            .map(|s| {
                s.npcs
                    .iter()
                    .map(|n| Actor {
                        x: ((index % 4) as i32 * 10 + n.x) * 16,
                        y: ((index / 4) as i32 * 8 + n.y) * 16,
                        sprite: n.sprite,
                        facing: n.facing,
                        hidden: n.typ & 0x40 != 0,
                        script: n.script,
                        typ: n.typ,
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.story.hero.x = self.player_x * 16;
        self.story.hero.y = self.player_y * 16;
    }
    pub fn start_rom_script(&mut self, id: usize) {
        let Some(map) = self.rom_room else {
            return;
        };
        if let Some(script) = ROM_SCRIPTS.iter().find(|s| s.map == map && s.id == id) {
            self.walking = None;
            self.story.set(0xf406, 0);
            self.story.set(0xf501, 0);
            self.story.set(0xd8d7, self.story.get(0xd8d7) & !0x60);
            self.story.active = true;
            self.story.map = map;
            self.story.script = id;
            self.story.bank = script.bank;
            self.story.pc = script.pc;
            self.story.error = None;
            self.story.wait = 0;
            // `$04:$55EC` clears `D8D5` and dispatches the first word at
            // once (`$5605`); the port runs it at the next field frame.
            self.story.set(SCRIPT_STARTING, 1);
        }
    }
    pub fn story_say(&mut self, id: usize) {
        if let Some(text) = ROM_TEXTS.iter().find(|t| t.id == id) {
            let mut subjects = self.text_subjects();
            let slots = text.subjects;
            let fallback = self
                .party
                .first()
                .map(|m| species(m.species).name)
                .unwrap_or("Slime");
            let (choice, voice, sound, tail) = (text.choice, text.voice, text.sound, text.tail);
            let text = text
                .text
                .replace("{hero}", &self.story.name)
                .split("{subject}")
                .enumerate()
                .map(|(i, part)| {
                    if i == 0 {
                        part.to_string()
                    } else {
                        // The placeholder's own buffer, else (a buffer the
                        // port has not filled) the next one in order.
                        let own = slots
                            .get(i - 1)
                            .and_then(|&n| subjects.get_mut(usize::from(n / 16)))
                            .and_then(Option::take);
                        own.or_else(|| subjects.iter_mut().find_map(Option::take))
                            .unwrap_or_else(|| fallback.to_string())
                            + part
                    }
                })
                .collect::<String>();
            // The newlines after the last character still scroll the window.
            let text = text + &"\n".repeat(usize::from(tail));
            self.story.start_dialogue(&text, choice);
            self.begin_story_text();
            self.story.last_text = id;
            // Bank `$56` codes `$EA`/`$EB` (`$455E`/`$4569`) turn on the voice
            // blip `$5B`/`$5A` in `$C840`; `$E9 n` (`$4554`) plays sound n.
            if voice != 0 {
                self.story.set(0xc840, voice);
                self.story.set(0xc826, self.story.get(0xc826) | 1);
            }
            if sound != 0 {
                self.play_sound(sound);
            }
        } else {
            self.story.error = Some(format!("Missing original text {id:04X}"));
            self.story.active = false;
        }
    }
    /// Menu 15 names the hero, or roster slot `RENAME_SLOT` - 1.
    pub(crate) fn open_story_naming(&mut self) {
        let target = match usize::from(self.story.get(RENAME_SLOT)) {
            0 => crate::naming::NameTarget::Hero,
            slot => crate::naming::NameTarget::Roster(slot - 1),
        };
        self.open_naming(target);
    }
    /// Menu 15's result: `C8F2` takes the name (`$67DD`). The Namer's
    /// monster and the shrine's newborn are roster slots (`RENAME_SLOT`).
    pub(crate) fn finish_story_naming(&mut self, n: &crate::naming::NameEntry) {
        let name = n.text();
        match n.target {
            crate::naming::NameTarget::Roster(i) => {
                if let Some(m) = self.roster_mut(i) {
                    m.nickname = name;
                }
                // "Take X with you now?" (`$708`) reads `C180`.
                let egg = usize::from(self.story.get(crate::breeding::BREED_EGG_SLOT));
                if let Some(name) = egg
                    .checked_sub(1)
                    .and_then(|i| self.reserve.get(i))
                    .map(|m| m.display_name().to_string())
                {
                    self.set_subject_text(0xc180, &name);
                }
            }
            _ => self.story.name = name,
        }
        self.story.set(RENAME_SLOT, 0);
        self.story.naming = false;
        self.story.set(0xc83c, 0);
    }
    pub fn story_waiting_for_direction(&self) -> bool {
        self.story.active && self.story.get(0xf501) == 1
    }

    pub fn story_input(&mut self, key: i32) -> bool {
        if !self.story.enabled {
            return false;
        }
        if self.story.get(0xc850) != 0 || self.story.get(0xf310) != 0 || self.story.get(0xc905) != 0
        {
            return true;
        }
        // The save prompt's state 2 (`$5F:$41F6`) takes A, B, Select or
        // Start as this frame's press (`C846` bits 0-3).
        if self.scene == Scene::StoryCinema
            && self.story.get(0xf7b0) == 5
            && self.story.pages.is_empty()
        {
            if matches!(key, 13 | 32 | 122 | 120 | 27 | 8) {
                self.story.set(0xc846, self.story.get(0xc846) | 1);
            }
            return true;
        }
        if self.naming.is_some() {
            self.naming_input(key);
            return true;
        }
        if self.story.pages.is_empty() && self.library_page().is_some() {
            self.library_page_input(key);
            return true;
        }
        if self.story.pages.is_empty() && self.gate_list_page().is_some() {
            self.gate_list_input(key);
            return true;
        }
        if self.story.pages.is_empty() && self.farm_input(key) {
            return true;
        }
        if self.story.pages.is_empty() && self.story.get(PICKER) != 0 {
            self.picker_input(key);
            return true;
        }
        if !self.story.pages.is_empty() {
            // Keys wait until the window has opened.
            if !self.text_window_ready() {
                return true;
            }
            if !self.story.dialogue_ready() {
                // ROM0 `$07CA`: any button but Start (`and $F7`) sets `$C826`
                // bit 7, and `$0618` then prints the rest of the page.
                if matches!(key, 13 | 32 | 122 | 27 | 120 | 119 | 97 | 115 | 100)
                    || crate::input::movement_direction(key).is_some()
                {
                    self.story.rush_text();
                }
                return true;
            }
            if self.story.choice && self.story.page + 1 == self.story.pages.len() {
                if matches!(key, 1073741906 | 1073741905 | 119 | 115) {
                    self.story.answer ^= 1;
                }
                if key == 110 {
                    self.story.answer = 1;
                }
                if key == 121 {
                    self.story.answer = 0;
                }
                if matches!(key, 27 | 120) {
                    self.story.answer = 1;
                }
                if matches!(key, 13 | 32 | 122 | 121 | 110 | 27 | 120) {
                    self.story.set(0xc83c, self.story.answer as u8);
                    self.story.pages.clear();
                    self.story.choice = false;
                    self.save_game();
                }
            } else if matches!(key, 13 | 32 | 122) && !self.story.text_ending() {
                if self.story.page + 1 >= self.story.pages.len() {
                    self.story.end_text();
                } else {
                    self.story.page += 1;
                    self.story.next_text_page();
                }
                self.save_game();
            }
            return true;
        }
        // ROM0 `$1383`: `C846` holds this frame's new presses; bits 4-7 are
        // right, left, up and down.
        if let Some(direction) = crate::input::movement_direction(key) {
            let bit = match direction {
                (1, _) => 0x10,
                (-1, _) => 0x20,
                (_, -1) => 0x40,
                _ => 0x80,
            };
            self.story.set(0xc846, self.story.get(0xc846) | bit);
        }
        self.story.active && self.scene == Scene::Farm
    }
    /// One VBlank: the game's frame, then the field text window (`$06:$6034`
    /// runs after the script runner in the field loop, `$01:$4E0B`).
    pub fn tick_story(&mut self) {
        self.normalize_roster();
        // Any way out of a battle leaves the called monster behind.
        if self.called_guest && !self.in_battle() {
            self.dismiss_guest();
        }
        // ROM0 `$045C`: the previous frame's handler still runs (a fade step,
        // a staff roll page), so this VBlank only steps the music (`$3473`).
        // Nothing reads the joypad (`$12EE`), so a press waits for the next
        // frame.
        let busy = self.story.get(crate::effects::VBLANK_BUSY);
        if busy != 0 {
            self.story.set(crate::effects::VBLANK_BUSY, busy - 1);
            if self.story.enabled {
                self.step_sound_driver();
            }
            return;
        }
        self.tick_naming();
        let fading = self.story.get(0xc850) != 0;
        self.story.set(crate::effects::FADE_STEPPED, 0);
        let counted = self.tick_story_frame();
        self.tick_text_window();
        // ROM0 `$03C6` steps the fade after the mode routine (`$03B6`), so a
        // fade the frame's own work starts takes its first step at once.
        if self.story.enabled
            && !fading
            && self.story.get(0xc850) != 0
            && self.story.get(crate::effects::FADE_STEPPED) == 0
        {
            self.step_rom_fade();
        }
        // ROM0 `$03C9` advances `C8A4` after the frame's work, so the
        // movers, waits and animations read the count of earlier frames.
        if counted && self.story.enabled {
            self.story.frame = self.story.frame.wrapping_add(1);
        }
        // The presses belong to this frame only.
        self.story.set(0xc846, 0);
    }
    /// Whether the frame counter advances (the field, battle and cinema
    /// frames; the front end and the encounter wipe keep their own).
    fn tick_story_frame(&mut self) -> bool {
        self.tick_music_fade();
        if self.scene == Scene::Title {
            self.tick_front_end();
            return false;
        }
        // Battle mode skips the clock while a fade runs (`$50:$5E3E`).
        if self.story.enabled
            && self.scene != Scene::StoryCinema
            && !(self.scene == Scene::Battle && self.story.get(0xc850) != 0)
        {
            self.tick_play_clock();
        }
        if self.tick_encounter_wipe() {
            return false;
        }
        if self.story.get(BATTLE_SCREEN) == 2 && self.story.get(0xc850) == 0 {
            // `$01:$404E`: field mode fades the room in from white.
            self.close_message();
            self.start_rom_fade(0xfc);
        }
        // A script started on arriving or talking runs its first words
        // before the field frame (the map load's `$01:$4C44` or the field
        // handlers ahead of `$04:$4167`), fade or not.
        if self.story.get(SCRIPT_STARTING) != 0 && self.scene == Scene::Farm {
            self.story.set(SCRIPT_STARTING, 0);
            if self.story.enabled && self.story.active {
                self.run_story_chain(true);
            }
        }
        self.tick_battle_cursor();
        self.tick_battle_animation();
        self.tick_message();
        self.tick_camera();
        self.tick_actor_animations();
        if self.story.enabled {
            self.tick_sound_driver();
        }
        if self.story.enabled && self.scene == Scene::StoryCinema {
            self.tick_recorded_cinema();
        }
        if self.story.enabled && self.tick_rom_fade() {
            return true;
        }
        if self.story.enabled && !self.story.pages.is_empty() && self.text_window_ready() {
            self.step_story_text();
        }
        if self.story.enabled && self.scene == Scene::StoryCinema {
            self.tick_story_cinema();
            return true;
        }
        if self.story.enabled && self.scene == Scene::Shop {
            self.tick_shop();
            return true;
        }
        if !self.story.enabled
            || !matches!(self.scene, Scene::Farm)
            || self.story.naming
            || self.story.get(LIBRARY_PAGE) != 0
            || self.story.get(GATE_LIST_PAGE) != 0
        {
            return true;
        }
        // $01:$4DFC: the field loop calls the per-map palette routine ($60E7)
        // and the frame counter ($4EAA) every frame, also while a script's
        // message or choice window is open, so map 8 keeps lighting up.
        // $01:$4EAA: 16-bit field frame counter.
        let counter = u16::from_le_bytes([self.story.get(0xc8a6), self.story.get(0xc8a7)])
            .wrapping_add(1)
            .to_le_bytes();
        self.story.set(0xc8a6, counter[0]);
        self.story.set(0xc8a7, counter[1]);
        self.tick_field_palette();
        if !self.story.pages.is_empty() || self.story.get(PICKER) != 0 {
            return true;
        }
        self.story.set(0xfff1, 0);
        let mut animating = false;
        for id in 0..=self.story.actors.len() {
            let code = self.story.get(0xf000 + id as u16);
            if code == 0 {
                continue;
            }
            let tick = self.story.get(0xf020 + id as u16) as usize;
            if let Some((_, steps)) = ROM_STORY_ANIMATIONS.iter().find(|(c, _)| *c == code) {
                // $04:$4B6D advances its lift table once every four updates.
                if code == 14 && self.story.get(0xc8a6) & 3 != 0 {
                    animating = true;
                    continue;
                }
                // $04:$487F calls the Y table and then advances the NPC's
                // low X byte twice, including the terminator update.
                if matches!(code, 5 | 12)
                    && id != 0
                    && let Some(actor) = self.story.actor_mut(id)
                {
                    let center = actor.x + 8;
                    let low = if code == 5 {
                        (center as u8).wrapping_add(2)
                    } else {
                        (center as u8).wrapping_sub(2)
                    };
                    actor.x = (center & !255) | i32::from(low);
                    actor.x -= 8;
                }
                // `$55AF`: Terry's `$1A` turns with its counter, as an NPC's 9
                // does, while no palette fade runs.
                if (code == 9 && id != 0 || code == 0x1a && self.story.get(0xc850) == 0)
                    && let Some(actor) = self.story.actor_mut(id)
                {
                    actor.facing = ((tick + 1) >> 2) & 3;
                }
                // `$4937`: Terry's 7 also steps 2 pixels left on every update.
                if code == 7 && id == 0 {
                    self.story.hero.x -= 2;
                }
                // $04:$5546: code $19 also moves the NPC 2 pixels left on
                // every update, the terminating one included.
                if code == 0x19
                    && id != 0
                    && let Some(actor) = self.story.actor_mut(id)
                {
                    actor.x -= 2;
                }
                if let Some(&dy) = steps.get(tick) {
                    if let Some(a) = self.story.actor_mut(id) {
                        a.y += i32::from(dy);
                    }
                    if code == 3 && id == 0 && self.story.get(0xc8a6) & 3 != 0 {
                        self.story.hero.facing = (self.story.hero.facing + 1) & 3;
                    }
                    self.story.set(0xf020 + id as u16, (tick + 1) as u8);
                    animating = true;
                } else {
                    self.story.set(0xf000 + id as u16, 0);
                }
            } else if matches!(code, 8 | 0x0d) && id != 0 {
                // $04:$498C/$4B27: every frame the counter rises to $FF while
                // the NPC blinks ever faster; 8 ends shown and $0D hidden.
                let tick = tick + 1;
                if tick >= 0xff {
                    self.story.set(0xf000 + id as u16, 0);
                    if let Some(a) = self.story.actor_mut(id) {
                        a.hidden = code == 0x0d;
                    }
                } else {
                    self.story.set(0xf020 + id as u16, tick as u8);
                    let mask = match tick {
                        0..0x20 => 15,
                        0x20..0x50 => 7,
                        0x50..0x90 => 3,
                        _ => 1,
                    };
                    let blank = tick & mask != 0;
                    if let Some(a) = self.story.actor_mut(id) {
                        a.hidden = if code == 8 { blank } else { !blank };
                    }
                    animating = true;
                }
            } else if matches!(code, 0x17 | 0x18) && id != 0 {
                // $04:$54C8 ($18) and $50C6 ($17): a hop from the $D8E3
                // height table, 2 pixels right ($18) or left ($17) per step.
                let height = usize::from(self.story.get(0xd8e3));
                let table = ROM_STORY_HOPS[if (1..=9).contains(&height) {
                    height - 1
                } else {
                    9
                }];
                if let Some(&dy) = table.get(tick) {
                    if let Some(a) = self.story.actor_mut(id) {
                        a.y -= i32::from(dy);
                        a.x += if code == 0x18 { 2 } else { -2 };
                    }
                    self.story.set(0xf020 + id as u16, (tick + 1) as u8);
                    animating = true;
                } else {
                    self.story.set(0xf000 + id as u16, 0);
                }
            } else if code == 6 && id == 0 {
                // $04:$48E2: Terry holds while $C973 (index $CA37) records his
                // position each frame, so the party trail gathers on him; the
                // code ends when its counter reaches $40.
                let tick = tick + 1;
                if tick >= 0x40 {
                    self.story.set(0xf000, 0);
                } else {
                    self.story.set(0xf020, tick as u8);
                    if let Some(w) = self.walking.as_mut() {
                        let at = (w.x.div_euclid(256), w.y.div_euclid(256));
                        w.trail.insert(0, at);
                        w.trail.truncate(48);
                    }
                    animating = true;
                }
            } else if code == 0x14 {
                let tick = if self.story.get(0xc8a6) & 1 == 0 {
                    tick + 1
                } else {
                    tick
                };
                self.story.set(0xf020 + id as u16, tick as u8);
                if tick == 255 {
                    if let Some(a) = self.story.actor_mut(id) {
                        a.hidden = false;
                    }
                    self.story.set(0xf000 + id as u16, 0);
                } else {
                    let mask = if tick < 0x20 {
                        15
                    } else if tick < 0x50 {
                        7
                    } else if tick < 0x90 {
                        3
                    } else {
                        1
                    };
                    if let Some(a) = self.story.actor_mut(id) {
                        a.hidden = tick & mask != 0;
                        a.facing = (tick >> 2) & 3;
                    }
                    animating = true;
                }
            } else if matches!(code, 0x15 | 0x16) {
                let arc = usize::from(self.story.get(0xf040 + id as u16)).min(3);
                let delta = ROM_STORY_ARCS[arc].get(tick).copied();
                if let Some(a) = self.story.actor_mut(id) {
                    a.x += if code == 0x15 { -2 } else { 2 };
                    if let Some(dy) = delta {
                        a.y += i32::from(dy);
                    }
                }
                if delta.is_some() {
                    self.story.set(0xf020 + id as u16, (tick + 1) as u8);
                    animating = true;
                } else {
                    self.story.set(0xf000 + id as u16, 0);
                }
            } else {
                self.story.set(0xf000 + id as u16, 0);
            }
        }
        let waited = usize::from(self.story.get(0xf500)).checked_sub(1);
        // `$04:$41A0`-`$41AD`: the queue pass `$43EC` runs while `D8D7`
        // bit 4 is set, twice when `$22` set bit 6. Each pass ORs every
        // slot's mode before updating it, so bit 4 (and 6) clear only on a
        // pass that finds every slot already free.
        if self.story.get(0xd8d7) & 0x10 != 0
            || self.story.moves.iter().any(|m| Some(m.0) != waited)
        {
            let passes = if self.story.get(0xd8d7) & 0x40 != 0 {
                2
            } else {
                1
            };
            for _ in 0..passes {
                let busy = self.story.moves.iter().any(|m| Some(m.0) != waited);
                let queued: Vec<_> = self
                    .story
                    .moves
                    .iter()
                    .map(|m| m.0)
                    .filter(|&id| Some(id) != waited)
                    .collect();
                for id in queued {
                    self.update_story_move(id);
                }
                let flags = self.story.get(0xd8d7);
                self.story
                    .set(0xd8d7, if busy { flags | 0x10 } else { flags & !0x50 });
            }
        }
        // `$41E0`: the waited move (`$0A`/`$0B`/`$10`/`$11`), once a frame.
        // The frame it ends (`D8D7` bit 3) fetches no word.
        if self.story.moving
            && let Some(actor) = waited
        {
            self.update_story_move(actor);
            if !self.story.moves.iter().any(|m| m.0 == actor) {
                self.story.moving = false;
                self.story.set(0xf500, 0);
            }
            return true;
        }
        if self.story.moving {
            // `$5C6D` (`$19`) repeats until the queue pass clears bit 4,
            // then chains on in the same frame.
            if self.story.get(0xd8d7) & 0x10 != 0 || animating {
                return true;
            }
            self.story.moving = false;
        }
        if self.story.wait > 0 {
            // $09 counts eighth-frame ticks; $4D counts every VBlank.
            if self.story.get(0xfff2) != 0 || self.story.frame & 7 == 0 {
                self.story.wait -= 1;
            }
            return true;
        }
        if !self.story.active {
            if self.tick_shrine_birth() {
                return true;
            }
            if !self.walking_in_progress()
                && self
                    .selected_rom_screen(self.story.screen)
                    .is_some_and(|s| s.state != self.story.get(0xf7e0))
            {
                self.refresh_story_actors();
                return true;
            }
            self.tick_field_npcs();
            return true;
        }
        // `$04:$4170`: while the text window opens or closes, the script waits.
        if !self.text_window_idle() {
            return true;
        }
        self.run_story_chain(false);
        true
    }
    /// One frame's words: the word at `pc` and every word its handler
    /// chains to, up to the first handler that yields. Only the start
    /// (`$55EC`) runs while a fade does.
    fn run_story_chain(&mut self, starting: bool) {
        for _ in 0..128 {
            // `$04:$41C4` runs one word a frame; chaining handlers go on to
            // the next word at once (`$55F5`/`$5605`).
            let yields = self.story.next_word_yields();
            if let Err(error) = self.run_story_word() {
                self.story.error = Some(error);
                self.story.active = false;
                break;
            }
            if yields {
                break;
            }
            if !self.story.active
                || self.story.moving
                || self.story_waiting_for_direction()
                || self.story.get(MUSIC_WAIT) != 0
                || self.story.wait > 0
                || !self.story.pages.is_empty()
                || self.story.naming
                || self.scene != Scene::Farm
                || !starting && self.story.get(0xc850) != 0
                || self.story.get(0xc905) != 0
            {
                break;
            }
        }
    }
    /// One update of an actor's move (`$41E0`, `$4453`, `$4584`): skipped
    /// on phase 1 of every four frames (`C8A4`), else one pixel along X,
    /// then Y. The update that finds nothing left ends the move and stops
    /// the actor walking (`$43C9`, `$457A`).
    fn update_story_move(&mut self, id: usize) {
        // A slot running an animation code (`$1C`) does not walk.
        if self.story.frame & 3 == 1 || self.story.get(0xf000 + id as u16) != 0 {
            return;
        }
        let Some(&(_, tx, ty)) = self.story.moves.iter().find(|m| m.0 == id) else {
            return;
        };
        let keep_facing = self.story.get(0xd8d7) & 0x20 != 0;
        if let Some(a) = self.story.actor_mut(id) {
            let (dx, dy) = ((tx - a.x).signum(), (ty - a.y).signum());
            if dx != 0 {
                a.x += dx;
                if !keep_facing {
                    a.facing = if dx < 0 { 1 } else { 3 };
                }
            } else if dy != 0 {
                a.y += dy;
                if !keep_facing {
                    a.facing = if dy < 0 { 2 } else { 0 };
                }
            } else {
                self.story.moves.retain(|m| m.0 != id);
                if id > 0 {
                    let slot = ACTOR_FLAGS + id as u16;
                    self.story.set(slot, self.story.get(slot) & !1);
                }
            }
        } else {
            self.story.moves.retain(|m| m.0 != id);
        }
        self.player_x = self.story.hero.x.div_euclid(16);
        self.player_y = self.story.hero.y.div_euclid(16);
        self.walk_frame = !(self.story.frame / 8).is_multiple_of(2);
    }
    /// `$04:$42E8`: a scripted move sets the actor's walking bit and drops
    /// its special pose.
    fn set_actor_walking(&mut self, actor: usize) {
        if actor > 0 {
            let slot = ACTOR_FLAGS + actor as u16;
            self.story.set(slot, self.story.get(slot) & !0x40 | 1);
        }
    }
    /// `$5A5D`/`$660A`/`$675D`: a warp ends the script (`D8D7` = 0, so
    /// queued and waited moves stop) and drops the text window at once
    /// (`C8EB` bit 0) rather than closing it over frames.
    fn end_script_for_warp(&mut self) {
        use crate::text_window::{WINDOW_FLAGS, WINDOW_STATE};
        self.story.set(0xd8d7, 0);
        self.story.moves.clear();
        self.story.moving = false;
        self.story.set(0xf500, 0);
        if self.text_window_open() {
            self.story
                .set(WINDOW_FLAGS, self.story.get(WINDOW_FLAGS) & !1);
            self.story.set(WINDOW_STATE, 0);
        }
    }
    fn script_write(&mut self, actor: usize, field: u16, value: u16) {
        if actor == 0 {
            self.story.set(field, value as u8);
            if field == 0xff90 {
                self.story.hero.hidden = value & 0x40 != 0;
            }
        } else if field == 5 {
            if self.story.actor(actor).is_some() {
                self.story.set(ACTOR_FLAGS + actor as u16, value as u8);
            }
        } else if matches!(field, 8 | 9) {
            // Patrol leg (+8) and turn pause (+9) of types 2-5 and 8-10
            // (`$06:$40EC`), kept in the patrol slots `F100`.
            if self.story.actor(actor).is_some() {
                let slot = 0xf100 + (actor as u16 - 1) * 4 + (field - 8);
                self.story.set(slot, value as u8);
            }
        } else if let Some(a) = self.story.actor_mut(actor) {
            match field {
                0 => {
                    a.typ = value as u8;
                    a.hidden = value & 0x40 != 0;
                    a.facing = ((value >> 4) & 3) as usize;
                }
                1 => a.sprite = value as usize,
                2 => a.x = value as i32 * 16,
                3 => a.y = value as i32 * 16,
                6 => a.facing = (value & 3) as usize,
                // $04:$5968 writes one actor byte. Coordinates at $18–$1B
                // are little-endian pixel centers in the cartridge.
                0x18..=0x1b => {
                    let position = if field < 0x1a { &mut a.x } else { &mut a.y };
                    let mut bytes = ((*position + 8) as u16).to_le_bytes();
                    bytes[usize::from(field & 1)] = value as u8;
                    *position = i32::from(u16::from_le_bytes(bytes)) - 8;
                }
                _ => {}
            }
        }
    }
    /// Executes one event word (a text id, `$FFFF` or a command).
    pub fn run_story_word(&mut self) -> Result<(), String> {
        let address = self.story.pc;
        let word = self.story.fetch()?;
        if word == 0xffff {
            self.story.active = false;
            self.story.set(WINDOW_PLACEMENT, 0);

            self.save_game();
            return Ok(());
        }
        if word < 0xff00 {
            self.open_text_window();
            self.story_say(word as usize);
            return Ok(());
        }
        let op = (word & 255) as usize;
        let count = *ROM_SCRIPT_ARGS.get(op).ok_or("Unknown event command")?;
        let mut a = [0u16; 4];
        for arg in a.iter_mut().take(count) {
            *arg = self.story.fetch()?;
        }
        let actor = a[0] as usize;
        if std::env::var_os("DWM_TRACE_STORY").is_some() {
            eprintln!(
                "EVENT {}:{} {:04X} op {:02X} args {:?}",
                self.story.map,
                self.story.script,
                address,
                op,
                &a[..count]
            );
        }
        if op == 4 {
            // `$04:$57A1` keeps the menu's text base at `C8F0`; event `$44`
            // reads it after NPC breeding.
            self.story.set(0xc8f0, a[1] as u8);
            self.story.set(0xc8f1, (a[1] >> 8) as u8);
        }
        match op {
            0 | 1 => {
                if self.story.flag(a[0]) == (op == 1) {
                    self.story.pc = a[1];
                }
            }
            2 | 3 => self.story.set_flag(a[0], op == 3),
            4 => match a[0] {
                0 => {
                    self.open_shop(a[1]);
                }
                // `$09:$6120`: the naming screen (src/naming.rs); the field
                // waits while `story.naming` is set, and state 10 writes the
                // name back.
                15 => {
                    self.story.naming = true;
                    self.open_story_naming();
                }
                4 => self.open_arena(),
                // `$12:$442D`: Pulio's farm (src/farm.rs).
                3 => {
                    if !self.farm_step(a[1]) {
                        self.story.pc = address;
                    }
                }
                // `$12:$6AFE`: the Medal Man, one state per text; the
                // command repeats until the menu closes.
                10 => {
                    if !self.medal_man_step(a[1]) {
                        self.story.pc = address;
                    }
                }
                // `$12:$6061`: the Library (map 18).
                8 => {
                    if !self.library_step(a[1]) {
                        self.story.pc = address;
                    }
                }
                // `$09:$5ECA`: the list of Travelers' Gates.
                13 => {
                    if !self.gate_list_step() {
                        self.story.pc = address;
                    }
                }
                // `$0A:$6095`: egg evaluation and blessing (map 12).
                7 => {
                    if !self.egg_service_step(a[1]) {
                        self.story.pc = address;
                    }
                }
                // `$09:$4EF9`: the Vault.
                2 => {
                    if !self.vault_step(a[1]) {
                        self.story.pc = address;
                    }
                }
                // `$12:$6842`: the Monster Namer.
                9 => {
                    if !self.namer_step(a[1]) {
                        self.story.pc = address;
                    }
                }
                6 => self.open_breeding(Scene::Farm),
                11 => self.open_take_along(),
                5 => {
                    let eid = usize::from(self.story.get(0xc8f7))
                        | usize::from(self.story.get(0xc8f8)) << 8;
                    self.open_npc_breeding(eid, usize::from(a[1]));
                }
                _ => {
                    self.story.set(0xc83c, 0);
                }
            },
            // $04:$57EB/$6D56: one enemy (`DA02` = 0, `DA03`); `DA09` is 1,
            // or 3 for the boss fights of op `$5A`.
            5 | 0x5a => {
                let gate_boss = self.story.map == self.gate_config().boss_map_type
                    && a[0] as usize == self.gate_boss().fight_eid;
                self.story.set(GATE_BOSS_FIGHT, u8::from(gate_boss));
                self.story.set(0xda02, 0);
                self.story.set(0xda03, a[0] as u8);
                self.story.set(0xda04, (a[0] >> 8) as u8);
                self.story.set(0xda09, if op == 5 { 1 } else { 3 });
                // Boss rules (no escape, `DB73`) for every `$5A` fight; only
                // the gate's own boss runs the join (`GATE_BOSS_FIGHT`).
                let field = self.scene;
                self.start_battle(Some(a[0] as usize), op == 0x5a || gate_boss);
                self.open_encounter(false);
                self.story.services = true;
                // `$04:$580A` sets `C8EB` bit 6: the battle starts behind the wipe.
                if matches!(field, Scene::Farm | Scene::Dungeon) {
                    self.begin_encounter_wipe(field);
                }
            }
            // $04:$5F36 empties the roster slot of party member `$D8E1`
            // and compacts the party ($01 entries 5 and 3).
            0x25 => {
                let slot = usize::from(self.story.get(0xd8e1));
                if slot < self.party.len() {
                    self.party.remove(slot);
                }
            }
            // $04:$5819 closes the text window.
            6 => {
                self.story.set(WINDOW_PLACEMENT, 0);
                self.close_text_window();
            }
            // `$5824`: open an empty window (`C917` = `$FFFF`).
            7 => self.open_text_window(),
            8 | 0x16 => {}
            0x24 => {
                let bytes = ROM_SCRIPT_BANKS[self.story.bank - 12];
                let mut p = usize::from(a[0].checked_sub(0x4000).ok_or("Invalid tile patch")?);
                let pair = bytes.get(p..p + 2).ok_or("Invalid tile patch")?;
                let start = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
                let mut index = start;
                p += 2;
                for _ in 0..512 {
                    let value = *bytes.get(p).ok_or("Unterminated tile patch")?;
                    p += 1;
                    match value {
                        0xd9 => break,
                        0xd8 => index = (index / 32 + 1) * 32 + start % 32,
                        _ => {
                            if index >= 512 {
                                return Err("Tile patch outside screen".into());
                            }
                            self.story.set(0xe000 + index as u16, value);
                            index += 1;
                        }
                    }
                }
            }
            // `$04:$5BDB`: only in Terry's house (map `$2F`) on screen
            // (`C925`) 4 or 5 does it swap the wardrobe's tiles `$36/$37`
            // with `$38/$39` and `$60/$61` with `$62/$63`; elsewhere it does
            // nothing. `FFF0` selects the swapped room pictures.
            0x17 => {
                if self.rom_room == Some(47) && matches!(self.story.screen, 4 | 5) {
                    self.story.set(0xfff0, self.story.get(0xfff0) ^ 1);
                }
            }
            9 => {
                self.story.wait = u32::from(a[0] & 255);
                self.story.set(0xfff2, 0);
            }
            0x0a | 0x0b | 0x1a | 0x1b => {
                if let Some(n) = self.story.actor(actor) {
                    let (horizontal, delta) = (matches!(op, 0x0a | 0x1a), a[1] as i16 as i32);
                    let (mut x, mut y) = (n.x, n.y);
                    if horizontal {
                        x += delta;
                    } else {
                        y += delta;
                    }
                    // `$04:$5C86`/`$5CCF` (and `$5860`/`$5898`) store the
                    // delta itself as the distance left on that axis, so a
                    // repeated move replaces what remained of the last one.
                    if let Some(m) = self.story.moves.iter_mut().find(|m| m.0 == actor) {
                        if horizontal {
                            m.1 = x;
                        } else {
                            m.2 = y;
                        }
                    } else {
                        self.story.moves.push((actor, x, y));
                    }
                    if matches!(op, 0x0a | 0x0b) {
                        self.story.moving = true;
                        self.story.set(0xf500, actor as u8 + 1);
                    } else {
                        self.story.set(0xd8d7, self.story.get(0xd8d7) | 0x10);
                    }
                    self.set_actor_walking(actor);
                }
                self.player_x = self.story.hero.x.div_euclid(16);
                self.player_y = self.story.hero.y.div_euclid(16);
            }
            0x0c => {
                if let Some(n) = self.story.actor_mut(actor) {
                    n.facing = (a[1] & 3) as usize;
                }
            }
            0x0d => {
                self.script_write(actor, a[1], a[2]);
            }
            0x0e => {
                if self.story.screen == actor {
                    self.story.pc = a[1];
                }
            }
            0x0f | 0x3b => {
                let map = (a[0] & 255) as usize;
                let gate = a[0] >> 8;
                let (x, y) = (i32::from(a[1] / 16), i32::from(a[2] / 16));
                self.end_script_for_warp();
                if op == 0x3b {
                    // `$65AB` sets `C8EB` bit 5: every `$3B` takes the
                    // wave transition (`$06:$6BDC`), not a fade.
                    self.queue_greattree_arrival(map, x, y);
                } else {
                    self.queue_rom_warp(map, x, y, gate as u8);
                }
            }
            0x10 | 0x11 => {
                if let Some(n) = self.story.actor(actor) {
                    let (x, y) = if op == 0x10 {
                        (a[1] as i32 - 8, n.y)
                    } else {
                        (n.x, a[1] as i32 - 8)
                    };
                    if let Some(m) = self.story.moves.iter_mut().find(|m| m.0 == actor) {
                        if op == 0x10 {
                            m.1 = x;
                        } else {
                            m.2 = y;
                        }
                    } else {
                        self.story.moves.push((actor, x, y));
                    }
                    self.story.moving = true;
                    self.story.set(0xf500, actor as u8 + 1);
                    self.set_actor_walking(actor);
                }
            }
            0x12 => {
                self.story.set(a[0], a[1] as u8);
            }
            0x13 => {
                self.story.set(a[0], a[1] as u8);
                self.story.set(a[0].wrapping_add(1), (a[1] >> 8) as u8);
            }
            0x14 => self.story.pc = a[0],
            0x15 => {
                if self.event_ram(a[0]) == a[1] as u8 {
                    self.story.pc = a[2];
                }
            }
            0x18 => {}
            0x19 => {
                self.story.set(0xf500, 0);
                self.story.moving = self.story.get(0xd8d7) & 0x10 != 0
                    || !self.story.moves.is_empty()
                    || (0..=self.story.actors.len())
                        .any(|id| self.story.get(0xf000 + id as u16) != 0);
            }
            0x1c => {
                let id = usize::from(a[0] & 255);
                let code = (a[0] >> 8) as u8;
                // `$5D1A` queues the code as the slot's mode. Terry's queue
                // (`$4453`) runs 1, 3, 4, 6, 7 and `$1A`; an NPC's
                // (`$45C3`) runs 1, 2, 4, 5 and 8-`$19`. Any other code is a
                // move with nothing left to walk, which ends at once.
                let known = if id == 0 {
                    matches!(code, 1 | 3 | 4 | 6 | 7 | 0x1a)
                } else {
                    matches!(code, 1 | 2 | 4 | 5 | 8..=0x19)
                };
                if !known {
                    // `$4631`/`$472D`: the NPC's move sets and clears the
                    // walking bit and drops the special pose.
                    if id != 0 && self.story.actor(id).is_some() {
                        let slot = ACTOR_FLAGS + id as u16;
                        self.story.set(slot, self.story.get(slot) & !0x41);
                    }
                } else if !matches!(code, 0x14..=0x16) {
                    self.story.set(0xf000 + id as u16, code);
                    self.story.set(0xf020 + id as u16, 0);
                } else {
                    self.story.set(0xf000 + id as u16, code);
                    let tick = if code != 0x14 {
                        10u8.wrapping_sub(self.story.get(0xd8e3))
                            .wrapping_mul(8)
                            .wrapping_add(1)
                    } else {
                        0
                    };
                    self.story.set(0xf020 + id as u16, tick);
                    let height = self.story.get(0xd8e4);
                    self.story.set(
                        0xf040 + id as u16,
                        if (1..=3).contains(&height) {
                            height - 1
                        } else {
                            3
                        },
                    );
                }
            }
            // $04:$5D4B/$5D53 toggle automatic facing during script moves.
            0x1d => self.story.set(0xd8d7, self.story.get(0xd8d7) | 0x20),
            0x1e => self.story.set(0xd8d7, self.story.get(0xd8d7) & !0x20),
            0x1f => self.setup_arena_actors(),
            0x20 => {
                let field = self.scene;
                if self.rom_room == Some(93) {
                    self.start_arena_match();
                } else {
                    self.story.set(GATE_BOSS_FIGHT, 0);
                    self.story.set(0xda09, 1);
                    self.start_scripted_formation();
                }
                // `$04:$5E5E` sets `C8EB` bit 6 like op 5: the wipe first.
                if matches!(field, Scene::Farm | Scene::Dungeon)
                    && !matches!(self.scene, Scene::Farm | Scene::Dungeon)
                {
                    self.begin_encounter_wipe(field);
                }
            }
            0x21 => self.play_sound(a[0] as u8),
            0x22 => self.story.set(0xd8d7, self.story.get(0xd8d7) | 0x40),
            // $04:$5E8F: party slot knows a fire skill.
            0x23 => {
                if self.party_slot_knows(a[0], &[0, 1, 2, 3, 4, 5, 0x44, 0x5c, 0x5d, 0x5e, 0x5f]) {
                    self.story.pc = a[1];
                }
            }
            0x26 => {
                // $04:$5F52: fade out and reinitialize the current field.
                self.story.set(0xf310, 2);
                self.start_rom_fade(3);
            }
            0x27 | 0x35 => {
                // $04:$5F5C/$63BB -> $01:$4BC1 restores all 20 roster
                // slots, including monsters currently at the farm.
                for m in self.party.iter_mut().chain(self.reserve.iter_mut()) {
                    m.hp = m.stats.hp;
                    m.mp = m.stats.mp;
                    m.ailments = Ailments::NONE;
                    m.reset_battle();
                }
            }
            0x28 => {
                if self.party.len() + self.reserve.len() >= 20 {
                    self.story.pc = a[0];
                }
            }
            0x29 => {
                self.give_story_monster(actor);
            }
            0x2a => {
                if self.bag.len() < 20 && (1..ITEMS.len()).contains(&actor) {
                    self.bag.push(actor);
                }
            }
            0x2b => {}
            0x2c => {
                if self.bag.len() >= 20 {
                    self.story.pc = a[0];
                }
            }
            0x2f => self.story.set(a[0], self.story.get(a[0]).wrapping_add(1)),
            0x33 => self.set_gold(self.gold().saturating_add(u32::from(a[0]))),
            // $04:$61E0: the minigame's fixed result (0 tie, 1 loss, 2 win)
            // for game `arg`, round `$D9DF`, from the table at `$620D`.
            0x2e => {
                let at = (a[0] as u8)
                    .wrapping_mul(5)
                    .wrapping_add(self.story.get(0xd9df))
                    .wrapping_sub(1);
                self.story.set(0xd9e0, event_byte(0x620d + u16::from(at)));
            }
            // $04:$62AB: at least 100 of the first $F0 species ever owned.
            0x31 => {
                if self.owned_species_count() >= 100 {
                    self.story.pc = a[0];
                }
            }
            // $04:$634F: party slot knows Bolt, Zap, Thordain, BoltSlash or
            // Lightning.
            0x34 => {
                if self.party_slot_knows(a[0], &[0x0f, 0x10, 0x45, 0x11, 0x5a]) {
                    self.story.pc = a[1];
                }
            }
            // $04:$6093: a party monster's chatter. The family (`$03`
            // entry 1, `DA33`) picks a table at `$60F4`; the personality
            // (`$01:$4C58`) indexes it.
            0x2d => {
                if let Some(m) = self.party.get(actor) {
                    let family = ROM_SPECIES_FAMILIES.get(m.species).copied().unwrap_or(0);
                    let at = 0x60f4 + u16::from(family) * 2;
                    let table = u16::from_le_bytes([event_byte(at), event_byte(at + 1)]);
                    let at = table + u16::from(personality(&m.tendencies)) * 2;
                    let text = u16::from_le_bytes([event_byte(at), event_byte(at + 1)]);
                    self.story_say(usize::from(text));
                }
            }
            0x30 | 0x32 => {}
            // $04:$6415: chest D9CF[arg] into the first free bag slot; its
            // name ($08xx) goes to the C180 buffer that text code $F9 prints.
            0x37 => {
                let item = usize::from(self.story.get(0xd9cf + a[0]));
                if (1..ITEMS.len()).contains(&item) {
                    if self.bag.len() < 20 {
                        self.bag.push(item);
                    }
                    self.story.set(0xc180, 0x08);
                    self.story.set(0xc181, item as u8);
                }
            }
            // $04:$63C6: a Mimic chest fights `$63EF[CAB4]`, one enemy.
            0x36 => {
                let tier = u16::from(self.story.get(0xcab4));
                let at = 0x63ef + tier * 2;
                let eid = u16::from_le_bytes([event_byte(at), event_byte(at + 1)]);
                self.story.set(0xda02, 0);
                self.story.set(0xda03, eid as u8);
                self.story.set(0xda04, (eid >> 8) as u8);
                self.story.set(0xda09, 1);
                self.story.set(GATE_BOSS_FIGHT, 0);
                self.start_battle(Some(usize::from(eid)), false);
                self.open_encounter(false);
                self.story.services = true;
            }
            // $04:$643F: party slot knows a Call skill ($84-$87).
            0x38 => {
                if self.party_slot_knows(a[0], &[0x84, 0x85, 0x86, 0x87]) {
                    self.story.pc = a[1];
                }
            }
            // $04:$64A7 opens text `arg` through ROM0 `$0AD9`.
            0x39 => {
                self.open_text_window();
                self.story_say(actor);
            }
            // $04:$6632: `$C180` names party slot 0's species.
            0x3f => {
                let kind = self.party.first().map_or(0, |m| m.species as u8);
                self.story.set(0xc180, 0x05);
                self.story.set(0xc181, kind);
            }
            // $04:$6618/$6620: the next text window opens at the bottom
            // (`D8D8` bit 0) or the top (bit 1) whatever Terry's position.
            0x3c => self.story.set(0xd8d8, self.story.get(0xd8d8) | 1),
            0x3d => self.story.set(0xd8d8, self.story.get(0xd8d8) | 2),
            // `$04:$64C2`: hatch farm egg `CA40` and warp to the birth scene
            // at map 8 (`D951` = 2).
            0x3a => {
                let egg = usize::from(self.story.get(crate::breeding::BREED_EGG_SLOT));
                if let Some(egg) = egg.checked_sub(1) {
                    self.begin_birth(egg);
                }
                self.story.set(0xd951, 2);
                self.queue_rom_warp(8, 0x48 / 16, 0x48 / 16, 0);
            }
            // `$04:$6FFB`: pay (plus + 1) × 10 gold for egg `CA40`, or jump.
            0x60 => {
                let egg = usize::from(self.story.get(crate::breeding::BREED_EGG_SLOT));
                let fee = egg
                    .checked_sub(1)
                    .and_then(|i| self.reserve.get(i))
                    .map_or(0, |m| crate::breeding::hatch_fee(m.plus));
                if self.gold() < fee {
                    self.story.pc = a[0];
                } else {
                    self.set_gold(self.gold() - fee);
                }
            }
            // `$04:$6957`: Terry takes back the facing `$4E`/`$42` saved in
            // `C901` (`FF8E`), and actor 2, the shrine's breeder (`D7F8`),
            // turns round to face him.
            0x50 => {
                let saved = usize::from(self.story.get(0xc901) & 3);
                self.story.hero.facing = saved;
                let facing = (saved + 2) & 3;
                if let Some(n) = self.story.actor_mut(2) {
                    n.facing = facing;
                }
                self.set_egg_subjects();
            }
            0x3e => {
                self.story.set(
                    0xf310,
                    if self.story.get(0xc88a) == 3 && self.story.get(0xc88b) != 2
                        || self.story.get(0xc88a) == 4 && self.story.get(0xc88b) < 2
                    {
                        3
                    } else {
                        2
                    },
                );
                self.start_rom_fade(4);
            }
            0x41 => {
                // `$66B0`: `$1AE1` only requests the music; VBlank starts it.
                self.story.set(0xc8b6, self.story.get(0xc8b5));
                self.play_music(a[0] as u8);
            }
            // `$04:$67FD` repeats, a word a frame, until the driver's slots
            // 2-5 (`DDB4`, `DDCE`, `DDE8`, `DE02`) are free; `$71D2` (`$65`)
            // waits on slots 0-1 (`DD80`/`DD9A`), where music `$3F`, `$47`
            // and the others `$1AE5` starts through `$33CF` play. A request
            // made this frame has not started yet, so the first check sees
            // the music before it.
            0x46 | 0x65 => {
                if self.music_slots_busy(op == 0x65) {
                    self.story.pc = address;
                    self.story.set(MUSIC_WAIT, 1);
                } else {
                    self.story.set(MUSIC_WAIT, 0);
                }
            }
            0x4e => self.save_return_point(),
            // `$6723`/`$690B` are one routine: `$0F` to the point `$4E`/`$42`
            // saved.
            0x4f | 0x43 => {
                self.end_script_for_warp();
                let x = u16::from_le_bytes([self.story.get(0xc8fd), self.story.get(0xc8fe)]);
                let y = u16::from_le_bytes([self.story.get(0xc8ff), self.story.get(0xc900)]);
                self.queue_rom_warp(
                    usize::from(self.story.get(0xc8fb)),
                    i32::from(x / 16),
                    i32::from(y / 16),
                    self.story.get(0xc8fc),
                );
            }
            // `$04:$6F89`: the shrine's stage 7 (the spirit birth) starts
            // from a cleared `C0D8`-`C0FF`: its state `C0FC`/`C0FD` and the
            // six sparkle records.
            0x5e => {
                self.story.set(0xd951, 7);
                for at in 0xc0d8..0xc100 {
                    self.story.set(at, 0);
                }
            }
            // `$04:$66BD` keeps the first argument at `$C8F7`: the enemy id
            // of an NPC's monster offered for breeding (menu 5). Like `$4E`
            // it saves Terry's map, position and facing for `$43`, and the
            // second argument, the speaking actor, goes to `C902`.
            0x42 => {
                self.story.set(0xc8f7, a[0] as u8);
                self.story.set(0xc8f8, (a[0] >> 8) as u8);
                self.save_return_point();
                self.story.set(0xc902, a[1] as u8);
            }
            // $04:$6646: a roster monster (state 2+) of species `arg`.
            0x40 => {
                if self
                    .party
                    .iter()
                    .chain(&self.reserve)
                    .any(|m| !m.egg && m.species == actor)
                {
                    self.story.pc = a[1];
                }
            }
            // `$04:$676F`, in the map scripts run when NPC breeding hands
            // back (`D951` = `$F2`): Terry takes back his saved facing
            // `C901` (`FF8E`), actor `C902` faces him, and text `C8F0` + 9
            // follows the script.
            0x44 => {
                self.story.hero.facing = usize::from(self.story.get(0xc901) & 3);
                let facing = usize::from(self.story.get(0xc901).wrapping_add(2) & 3);
                if let Some(n) = self.story.actor_mut(usize::from(self.story.get(0xc902))) {
                    n.facing = facing;
                }
                let base = u16::from_le_bytes([self.story.get(0xc8f0), self.story.get(0xc8f1)]);
                self.story_say(usize::from(base) + 9);
            }
            0x47..=0x4a => {
                if let Some(n) = self.story.actor_mut(actor) {
                    n.facing = match op {
                        0x47 => 2,
                        0x48 => 0,
                        0x49 => 1,
                        _ => 3,
                    };
                }
            }
            0x4b => self.play_music(self.story.get(0xc8b6)),
            0x4c => {
                // $04:$68A1 keeps the script on this word (and yields) until
                // a frame with a new direction press (`C846 & $F0`).
                if self.story.get(0xc846) & 0xf0 != 0 {
                    self.story.set(0xf501, 0);
                } else {
                    self.story.set(0xf501, 1);
                    self.story.pc = address;
                }
            }
            0x4d => {
                self.story.wait = u32::from(a[0] & 255);
                self.story.set(0xfff2, 1);
            }
            // Gate NPC events ($04:$69A9-$6BDF), in src/npc.rs.
            0x52..=0x59 => self.gate_event(op, actor),
            // $04:$7038 -> script bank entry 2 ($0C:$4110): BG attribute
            // nibbles into $C200 (and VRAM bank 1), with op $24's layout.
            0x61 => {
                let bytes = ROM_SCRIPT_BANKS[self.story.bank - 12];
                let mut p = usize::from(a[0].checked_sub(0x4000).ok_or("Invalid attribute patch")?);
                let pair = bytes.get(p..p + 2).ok_or("Invalid attribute patch")?;
                let mut row = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
                let mut index = row;
                p += 2;
                for _ in 0..512 {
                    let value = *bytes.get(p).ok_or("Unterminated attribute patch")?;
                    p += 1;
                    match value {
                        0xd9 => break,
                        0xd8 => {
                            row += 32;
                            index = row;
                        }
                        _ => {
                            if index >= 512 {
                                return Err("Attribute patch outside screen".into());
                            }
                            self.story.set(0xe200 + index as u16, value & 15);
                            index += 1;
                        }
                    }
                }
            }
            // $04:$696C: `$C180` = species ever owned, `$D8E1` = the first
            // bracket of `$699D` above that count.
            0x51 => {
                let count = self.owned_species_count().min(255) as u8;
                self.story.set(0xc180, 0x01);
                self.story.set(0xc181, count);
                self.story.set(0xc182, 0);
                self.story.set(0xc183, 0);
                let bracket = (0..=255u8)
                    .find(|&i| count < event_byte(0x699d + u16::from(i)))
                    .unwrap_or(255);
                self.story.set(0xd8e1, bracket);
            }
            // $04:$6D84: op $20's formation fight with `DA09 = 3`.
            0x5b => {
                self.story.set(GATE_BOSS_FIGHT, 0);
                self.story.set(0xda09, 3);
                self.start_scripted_formation();
                self.boss_encounter = true;
            }
            // $04:$6D93: another coliseum run. Count it in `D9CF` (unless
            // bit 7), draw three teams for the party's highest level
            // (`$6EB3`), then the next reward from `$6F44`, or `$6F54` from
            // the ninth run on, indexed by one cartridge roll.
            0x5c => {
                let runs = self.story.get(0xd9cf);
                let runs = if runs & 0x80 == 0 { runs + 1 } else { runs };
                self.story.set(0xd9cf, runs);
                let level = self
                    .party
                    .iter()
                    .take(3)
                    .map(|m| m.level)
                    .max()
                    .unwrap_or(0);
                self.store_coliseum_teams(level.clamp(0, 255) as u8);
                let mut rng = self.rom_rng();
                let roll = rng.next_high();
                self.set_rom_rng(rng);
                let table = if runs < 9 { 0x6f44 } else { 0x6f54 };
                let item = event_byte(table + u16::from(roll & 15));
                self.story.set(0xd9d0, item);
                self.story.set(0xd9cd, 0);
                self.story.set(0xc180, 0x08);
                self.story.set(0xc181, item);
            }
            // $04:$6F64: the reward `D9D0` into the first free bag slot; a
            // full bag gets nothing. `C180` names it either way.
            0x5d => {
                let item = self.story.get(0xd9d0);
                self.story.set(0xc180, 0x08);
                self.story.set(0xc181, item);
                if self.bag.len() < 20 && (1..ITEMS.len()).contains(&usize::from(item)) {
                    self.bag.push(usize::from(item));
                }
            }
            // $04:$6F9B: if party slot `arg0` is at its level cap, jump.
            // `C180` names it and `C190` holds the cap either way.
            0x5f => {
                let slot = usize::from(a[0]);
                if let Some(m) = self.party.get(slot) {
                    let cap = m.max_level.clamp(0, 255) as u8;
                    let level = m.level.clamp(0, 255) as u8;
                    self.story.set(0xc190, 0x01);
                    self.story.set(0xc191, cap);
                    self.story.set(0xc192, 0);
                    self.story.set(0xc193, 0);
                    self.story.set(0xd8e1, slot as u8);
                    self.story.set(0xc180, 0x02);
                    self.story.set(0xc181, slot as u8);
                    if cap.wrapping_sub(1) < level {
                        self.story.pc = a[1];
                    }
                }
            }
            // $04:$70D5: jump when every party member is free of ailments
            // with full HP and MP (an empty party too).
            0x64 => {
                if self.party.iter().all(|m| {
                    m.ailments == Ailments::NONE && m.hp == m.stats.hp && m.mp == m.stats.mp
                }) {
                    self.story.pc = a[0];
                }
            }
            // $04:$67B1: bring back the party `$02:$5DC4` set aside.
            0x45 => self.restore_stashed_party(),
            // $04:$705B fills BG tile `$DA` with colour 3 and the whole BG
            // map with it; `$707F` redraws the map from `C300`.
            0x62 => self.story.set(BG_BLANK, 1),
            0x63 => self.story.set(BG_BLANK, 0),
            _ => {
                return Err(format!(
                    "Untranslated event {:02X}:{address:04X} command {op:02X}",
                    self.story.bank
                ));
            }
        }
        self.player_facing = match self.story.hero.facing {
            1 => (-1, 0),
            2 => (0, -1),
            3 => (1, 0),
            _ => (0, 1),
        };
        Ok(())
    }
    /// `$02:$5DC4`: before the throne room epilogue the party list is
    /// copied to `CAB9` (count, then slots) and emptied. The monsters stay
    /// on the roster, so they wait at the front of the farm here.
    /// `$04:$66D8` (event `$42`) and `$68D7` (`$4E`): the map, Terry's pixel centre and
    /// facing at `C8FB`–`C901`, where `$43`/`$4F` warp back to.
    fn save_return_point(&mut self) {
        // `C968`/`C969`: the map, or in a gate its terrain and 1.
        if self.story.get(0xc969) != 0 {
            self.story.set(0xc8fb, self.story.get(0xc968));
            self.story.set(0xc8fc, self.story.get(0xc969));
        } else {
            let map = self.rom_room.unwrap_or(self.story.map);
            self.story.set(0xc8fb, map as u8);
            self.story.set(0xc8fc, 0);
        }
        for (at, value) in [
            (0xc8fd, self.story.hero.x + 8),
            (0xc8ff, self.story.hero.y + 8),
        ] {
            let bytes = (value as u16).to_le_bytes();
            self.story.set(at, bytes[0]);
            self.story.set(at + 1, bytes[1]);
        }
        self.story.set(0xc901, self.story.hero.facing as u8);
    }
    pub fn stash_party(&mut self) {
        let count = self.party.len();
        self.story.set(0xcab9, count as u8);
        for i in 0..6 {
            self.story.set(
                0xcaba + i,
                if (i as usize) < count { i as u8 } else { 0xff },
            );
        }
        let party = std::mem::take(&mut self.party);
        self.reserve.splice(0..0, party);
    }
    /// `$04:$67B1` (event `$45`): the `CAB9` count becomes the party again.
    fn restore_stashed_party(&mut self) {
        let count = usize::from(self.story.get(0xcab9))
            .min(3)
            .min(self.reserve.len());
        if self.party.is_empty() && count > 0 {
            self.party = self.reserve.drain(..count).collect();
        }
    }
    /// A byte that event `$15` compares. Most live in story memory; these
    /// are game state the port keeps elsewhere: the party count `CA8D` (the
    /// bonfire, thunder and growth-limit NPCs refuse or skip by it) and
    /// Terry's pixel position `FF92`/`FF95` (`hero` + 8, the tile centre).
    pub fn event_ram(&self, address: u16) -> u8 {
        let hero = |v: i32, high: bool| ((v + 8) >> if high { 8 } else { 0 }) as u8;
        match address {
            0xca8d => self.party.len() as u8,
            0xff92 | 0xff93 => hero(self.story.hero.x, address == 0xff93),
            0xff95 | 0xff96 => hero(self.story.hero.y, address == 0xff96),
            _ => self.story.get(address),
        }
    }
    fn open_picker(&mut self, kind: u8, prompt: u16) {
        self.story.set(PICKER, kind);
        self.story.set(PICKER_CURSOR, 0);
        self.story.set(PICKER_RESULT, 0xff);
        self.story.set(PICKER_PROMPT, prompt as u8);
        self.story.set(PICKER_PROMPT + 1, (prompt >> 8) as u8);
    }
    /// The open picker's lines.
    pub fn picker_options(&self) -> Vec<String> {
        match self.story.get(PICKER) {
            picker::PARTY => self
                .party
                .iter()
                .map(|m| m.display_name().to_string())
                .collect(),
            picker::CHOICES => picker::LISTS
                .get(usize::from(self.story.get(PICKER_ARG)))
                .map_or_else(Vec::new, |l| l.iter().map(|s| s.to_string()).collect()),
            picker::BAG_ITEMS | picker::VAULT_ITEMS => {
                let items = if self.story.get(PICKER) == picker::BAG_ITEMS {
                    self.bag.clone()
                } else {
                    self.vault_items()
                };
                grouped(&items)
                    .into_iter()
                    .map(|(id, n)| {
                        let name = ITEMS.get(id).map_or("?", |i| i.name);
                        format!("{name:<8}{n:>2}")
                    })
                    .collect()
            }
            picker::NUMBER => vec![self.picker_number().0.to_string()],
            picker::FAMILIES => (0..10).map(family_name).map(str::to_string).collect(),
            picker::FAMILY_SPECIES => self
                .library_species(self.story.get(PICKER_ARG))
                .into_iter()
                .map(|id| species(id).name.to_string())
                .collect(),
            picker::EGGS => self
                .egg_slots()
                .into_iter()
                .filter_map(|i| self.party.iter().chain(&self.reserve).nth(i))
                .map(|m| m.display_name().to_string())
                .collect(),
            _ => Vec::new(),
        }
    }
    /// The question shown above the open picker.
    pub fn picker_prompt(&self) -> Option<String> {
        if self.story.get(PICKER) == 0 {
            return None;
        }
        let id = u16::from_le_bytes([
            self.story.get(PICKER_PROMPT),
            self.story.get(PICKER_PROMPT + 1),
        ]);
        // The text box keeps the question's last page on screen.
        ROM_TEXTS.iter().find(|t| t.id == usize::from(id)).map(|t| {
            let page = t.text.rsplit('\u{c}').find(|p| !p.trim().is_empty());
            page.unwrap_or(t.text)
                .trim_start_matches('\n')
                .replace("{hero}", &self.story.name)
        })
    }
    /// `$43C0`/`$4241`-style list cursor: up/down move, A picks, B cancels.
    fn word24(&self, at: u16) -> u32 {
        (0..3)
            .map(|i| u32::from(self.story.get(at + i)) << (8 * i))
            .sum()
    }
    fn set_word24(&mut self, at: u16, value: u32) {
        for i in 0..3 {
            self.story.set(at + i, (value >> (8 * i)) as u8);
        }
    }
    /// The entered number, its digit count and the selected digit.
    pub fn picker_number(&self) -> (u32, u8, u8) {
        let digits = self.word24(PICKER_MAX).max(1).to_string().len() as u8;
        (
            self.word24(PICKER_VALUE),
            digits,
            self.story.get(PICKER_DIGIT),
        )
    }
    fn open_number(&mut self, prompt: u16, min: u32, max: u32) {
        self.open_picker(picker::NUMBER, prompt);
        self.set_word24(PICKER_MIN, min);
        self.set_word24(PICKER_MAX, max);
        self.set_word24(PICKER_VALUE, min);
        self.story.set(PICKER_DIGIT, 0);
    }
    fn number_input(&mut self, key: i32) {
        let (value, digits, digit) = self.picker_number();
        let (min, max) = (self.word24(PICKER_MIN), self.word24(PICKER_MAX));
        let step = 10u32.pow(u32::from(digit));
        let value = match key {
            1073741906 | 119 => (value + step).min(max),
            1073741905 | 115 => value.saturating_sub(step).max(min),
            1073741904 | 97 => {
                self.story.set(PICKER_DIGIT, (digit + 1).min(digits - 1));
                value
            }
            1073741903 | 100 => {
                self.story.set(PICKER_DIGIT, digit.saturating_sub(1));
                value
            }
            13 | 32 | 122 => {
                self.play_sound(0x59);
                self.story.set(PICKER_RESULT, 0);
                self.story.set(PICKER, 0);
                value
            }
            27 | 120 => {
                self.story.set(PICKER_RESULT, 0xff);
                self.story.set(PICKER, 0);
                value
            }
            _ => value,
        };
        self.set_word24(PICKER_VALUE, value);
    }
    fn picker_input(&mut self, key: i32) {
        if self.story.get(PICKER) == picker::NUMBER {
            return self.number_input(key);
        }
        let count = self.picker_options().len() as u8;
        let cursor = self.story.get(PICKER_CURSOR);
        match key {
            1073741906 | 119 if count > 0 => {
                self.story.set(PICKER_CURSOR, (cursor + count - 1) % count)
            }
            1073741905 | 115 if count > 0 => self.story.set(PICKER_CURSOR, (cursor + 1) % count),
            13 | 32 | 122 if count > 0 => {
                // `$59`: the confirm sound.
                self.play_sound(0x59);
                self.story.set(PICKER_RESULT, cursor.min(count - 1));
                self.story.set(PICKER, 0);
            }
            27 | 120 | 13 | 32 | 122 => {
                self.story.set(PICKER_RESULT, 0xff);
                self.story.set(PICKER, 0);
            }
            _ => {}
        }
    }
    /// Species of `family` ever owned (`CA94`), in id order.
    pub fn library_species(&self, family: u8) -> Vec<usize> {
        (0..ROM_SPECIES_FAMILIES.len())
            .filter(|&id| ROM_SPECIES_FAMILIES[id] == family && self.caught_species[id])
            .collect()
    }
    /// The species whose Library page is open.
    pub fn library_page(&self) -> Option<usize> {
        usize::from(self.story.get(LIBRARY_PAGE)).checked_sub(1)
    }
    /// `$12:$6061` (`$04` menu 8, text base `base`): pick a family, then an
    /// owned species of it (`+4` when there is none), and read its page:
    /// the portrait (`$17` entries 6/8), name and the species record's three
    /// skills (`DA39`). The page layout is the port's.
    fn library_step(&mut self, base: u16) -> bool {
        const FAMILY: u8 = 1;
        const FAMILY_PICK: u8 = 2;
        const SPECIES_PICK: u8 = 3;
        const PAGE: u8 = 4;
        const CLOSE: u8 = 5;
        const EMPTY: u8 = 6;
        let say = |g: &mut Self, n: u16| g.story_say(usize::from(base + n));
        let result = self.story.get(PICKER_RESULT);
        let state = match self.story.get(MENU_STATE) {
            0 | FAMILY => {
                self.open_picker(picker::FAMILIES, self.story.last_text as u16);
                FAMILY_PICK
            }
            FAMILY_PICK if result == 0xff => CLOSE,
            FAMILY_PICK => {
                if self.library_species(result).is_empty() {
                    say(self, 4);
                    EMPTY
                } else {
                    say(self, 3);
                    self.open_picker(picker::FAMILY_SPECIES, base + 3);
                    self.story.set(PICKER_ARG, result);
                    SPECIES_PICK
                }
            }
            SPECIES_PICK => {
                let family = self.story.get(PICKER_ARG);
                match self.library_species(family).get(usize::from(result)) {
                    Some(&id) => {
                        self.story.set(LIBRARY_PAGE, id as u8 + 1);
                        PAGE
                    }
                    None => {
                        say(self, 1);
                        FAMILY
                    }
                }
            }
            // `$6569`: "Anything else to look up?" after the empty family.
            EMPTY => {
                say(self, 1);
                FAMILY
            }
            // `$6554`: back on the species grid, at the page last shown.
            PAGE => {
                self.open_picker(picker::FAMILY_SPECIES, base + 3);
                self.story.set(PICKER_CURSOR, result);
                SPECIES_PICK
            }
            _ => {
                self.story.set(MENU_STATE, 0);
                return true;
            }
        };
        self.story.set(MENU_STATE, state);
        false
    }
    /// `$12:$64C9`: Left/Right turn to the previous/next owned species of the
    /// family, wrapping; A or B closes the page (sound `$59`) and leaves its
    /// position in [`PICKER_RESULT`] for the species picker's cursor.
    fn library_page_input(&mut self, key: i32) {
        let owned = self.library_species(self.story.get(PICKER_ARG));
        let Some(at) = self
            .library_page()
            .and_then(|id| owned.iter().position(|&s| s == id))
        else {
            self.story.set(LIBRARY_PAGE, 0);
            return;
        };
        let turn = |to: usize| owned[to] as u8 + 1;
        match key {
            1073741904 | 97 => self
                .story
                .set(LIBRARY_PAGE, turn((at + owned.len() - 1) % owned.len())),
            1073741903 | 100 => self.story.set(LIBRARY_PAGE, turn((at + 1) % owned.len())),
            13 | 32 | 122 | 27 | 120 => {
                self.play_sound(0x59);
                self.story.set(PICKER_RESULT, at as u8);
                self.story.set(LIBRARY_PAGE, 0);
            }
            _ => {}
        }
    }
    /// `$09:$604D`: the Travelers' Gates whose list flag is set, in ROM
    /// order, each with its boss once its own flag is set (`$6004`).
    pub fn gate_list(&self) -> Vec<(&'static str, Option<usize>)> {
        ROM_GATE_LIST
            .iter()
            .zip(GATE_LIST_NAMES)
            .filter(|(g, _)| self.story.flag(u16::from(g[0])))
            .map(|(g, name)| {
                (
                    name,
                    self.story
                        .flag(u16::from(g[1]))
                        .then_some(usize::from(g[2])),
                )
            })
            .collect()
    }
    /// The open page of the Travelers' Gates list (eight gates each).
    pub fn gate_list_page(&self) -> Option<usize> {
        usize::from(self.story.get(GATE_LIST_PAGE)).checked_sub(1)
    }
    /// `$09:$5ECA` (`$04` menu 13): show the list, then close it.
    fn gate_list_step(&mut self) -> bool {
        if self.story.get(MENU_STATE) == 0 {
            self.story.set(GATE_LIST_PAGE, 1);
            self.story.set(MENU_STATE, 1);
            return false;
        }
        self.story.set(MENU_STATE, 0);
        true
    }
    /// `$09:$60AE`: Left/Right turn between the two pages when more than
    /// eight gates are listed; A (sound `$59`) or B closes the list.
    fn gate_list_input(&mut self, key: i32) {
        let pages = self.gate_list().len().div_ceil(8).max(1) as u8;
        let page = self.story.get(GATE_LIST_PAGE);
        match key {
            1073741904 | 97 if page > 1 => self.story.set(GATE_LIST_PAGE, page - 1),
            1073741903 | 100 if page < pages => self.story.set(GATE_LIST_PAGE, page + 1),
            13 | 32 | 122 => {
                self.play_sound(0x59);
                self.story.set(GATE_LIST_PAGE, 0);
            }
            27 | 120 => self.story.set(GATE_LIST_PAGE, 0),
            _ => {}
        }
    }
    /// Roster indices (party, then farm) of the unhatched eggs (`$0A:$621C`).
    pub fn egg_slots(&self) -> Vec<usize> {
        self.party
            .iter()
            .chain(&self.reserve)
            .enumerate()
            .filter(|(_, m)| m.egg)
            .map(|(i, _)| i)
            .collect()
    }
    pub(crate) fn roster_mut(&mut self, index: usize) -> Option<&mut PartyMonster> {
        let party = self.party.len();
        if index < party {
            self.party.get_mut(index)
        } else {
            self.reserve.get_mut(index - party)
        }
    }
    /// `$0A:$6095` (`$04` menu 7, text base `base`): the egg service.
    /// EVALUATE costs 20 G and reports, in order, the stat total (`+7`–`+9`
    /// from 120/420/1020), the skill-line candidates (`+$A`–`+$C` from
    /// 10/15/20), the level cap (`+$D` below 30, `+$E` below 40, none below
    /// 50, `+$F` below 80, else `+$10`), the resistance sum against the
    /// species row (`+$11` lower, `+$12` higher, 8-bit sums), and the gender.
    /// BLESS costs plus × 50 + 100 G (at most 99999) and flips the gender
    /// (`CACC` bit 0). The ROM marks an evaluated egg (`+$63 = 2`); the
    /// port keeps one egg flag.
    fn egg_service_step(&mut self, base: u16) -> bool {
        const MAIN: u8 = 1;
        const E_PICK: u8 = 3;
        const E_CONFIRM: u8 = 4;
        const E_STATS: u8 = 5;
        const E_SKILLS: u8 = 6;
        const E_GROWTH: u8 = 7;
        const E_RESIST: u8 = 8;
        const E_GENDER: u8 = 9;
        const E_DONE: u8 = 10;
        const B_PICK: u8 = 11;
        const B_CONFIRM: u8 = 12;
        const B_DONE: u8 = 13;
        const ELSE: u8 = 14;
        const CLOSE: u8 = 15;
        let say = |g: &mut Self, n: u16| g.story_say(usize::from(base + n));
        let ask = |g: &mut Self, n: u16| {
            g.story_say(usize::from(base + n));
            g.story.choice = true;
            g.story.answer = 0;
        };
        let result = self.story.get(PICKER_RESULT);
        let egg = usize::from(self.story.get(VAULT_ITEM));
        let monster = self.party.iter().chain(&self.reserve).nth(egg).cloned();
        let price = monster
            .as_ref()
            .map_or(100, |m| (m.plus.max(0) as u32 * 50 + 100).min(99_999));
        let state = match self.story.get(MENU_STATE) {
            0 | MAIN => {
                self.open_picker(picker::CHOICES, self.story.last_text as u16);
                self.story.set(PICKER_ARG, 2);
                2
            }
            2 => {
                let eggs = !self.egg_slots().is_empty();
                match result {
                    0 | 1 if !eggs => {
                        say(self, if result == 0 { 4 } else { 0x17 });
                        MAIN
                    }
                    0 | 1 => {
                        let prompt = if result == 0 { 3 } else { 0x16 };
                        say(self, prompt);
                        self.open_picker(picker::EGGS, base + prompt);
                        if result == 0 { E_PICK } else { B_PICK }
                    }
                    _ => CLOSE,
                }
            }
            E_PICK | B_PICK => match self.egg_slots().get(usize::from(result)) {
                None => {
                    say(self, 1);
                    MAIN
                }
                Some(&slot) => {
                    self.story.set(VAULT_ITEM, slot as u8);
                    if self.story.get(MENU_STATE) == E_PICK {
                        ask(self, 5);
                        E_CONFIRM
                    } else {
                        let price = self
                            .party
                            .iter()
                            .chain(&self.reserve)
                            .nth(slot)
                            .map_or(100, |m| (m.plus.max(0) as u32 * 50 + 100).min(99_999));
                        self.set_word24(0xc181, price);
                        self.story.set(0xc180, 0x01);
                        ask(self, 0x18);
                        B_CONFIRM
                    }
                }
            },
            E_CONFIRM | B_CONFIRM => {
                let evaluate = self.story.get(MENU_STATE) == E_CONFIRM;
                let cost = if evaluate { 20 } else { price };
                if self.story.get(0xc83c) != 0 {
                    let prompt = if evaluate { 3 } else { 0x16 };
                    say(self, prompt);
                    self.open_picker(picker::EGGS, base + prompt);
                    if evaluate { E_PICK } else { B_PICK }
                } else if self.gold() < cost {
                    say(self, 0x1c);
                    ELSE
                } else {
                    self.set_gold(self.gold() - cost);
                    if evaluate {
                        say(self, 6);
                        E_STATS
                    } else {
                        if let Some(m) = self.roster_mut(egg) {
                            m.female = !m.female;
                        }
                        say(self, 0x1a);
                        B_DONE
                    }
                }
            }
            E_STATS => {
                if let Some(m) = &monster {
                    let total: i32 = m.stats.values().iter().sum();
                    match total {
                        1020.. => say(self, 9),
                        420.. => say(self, 8),
                        120.. => say(self, 7),
                        _ => {}
                    }
                }
                E_SKILLS
            }
            E_SKILLS => {
                if let Some(m) = &monster {
                    let list = m
                        .skill_candidates
                        .unwrap_or_else(|| crate::breeding::default_candidates(m));
                    match list.iter().filter(|&&c| c != 0xff).count() {
                        20.. => say(self, 0x0c),
                        15.. => say(self, 0x0b),
                        10.. => say(self, 0x0a),
                        _ => {}
                    }
                }
                E_GROWTH
            }
            E_GROWTH => {
                if let Some(m) = &monster {
                    match m.max_level {
                        ..30 => say(self, 0x0d),
                        30..40 => say(self, 0x0e),
                        40..50 => {}
                        50..80 => say(self, 0x0f),
                        _ => say(self, 0x10),
                    }
                }
                E_RESIST
            }
            E_RESIST => {
                if let Some(m) = &monster {
                    let row = species(m.species).resistances;
                    let sum = |r: &[u8; 27]| r.iter().fold(0u8, |a, &b| a.wrapping_add(b));
                    let (own, base_sum) = (sum(&m.resistances.unwrap_or(row)), sum(&row));
                    if own != base_sum {
                        say(self, if own < base_sum { 0x11 } else { 0x12 });
                    }
                }
                E_GENDER
            }
            E_GENDER => {
                let female = monster.as_ref().is_some_and(|m| m.female);
                say(self, if female { 0x14 } else { 0x13 });
                E_DONE
            }
            E_DONE => {
                say(self, 0x15);
                ELSE
            }
            B_DONE => {
                say(self, 0x1b);
                ELSE
            }
            ELSE => {
                say(self, 1);
                MAIN
            }
            _ => {
                self.story.set(MENU_STATE, 0);
                return true;
            }
        };
        self.story.set(MENU_STATE, state);
        false
    }
    /// The Vault's items (`CA65`, 40 slots).
    pub fn vault_items(&self) -> Vec<usize> {
        (0..40)
            .map(|i| self.story.get(VAULT_ITEMS + i))
            .filter(|&b| b != 0 && b != 0xff)
            .map(usize::from)
            .collect()
    }
    fn set_vault_items(&mut self, items: &[usize]) {
        for i in 0..40u16 {
            let b = items.get(usize::from(i)).map_or(0xff, |&id| id as u8);
            self.story.set(VAULT_ITEMS + i, b);
        }
    }
    pub fn vault_gold(&self) -> u32 {
        self.word24(VAULT_GOLD)
    }
    /// `$09:$4EF9` (`$04` menu 2, text base `base`): the Vault. STORE or
    /// TAKE OUT, then ITEMS (a grouped list and a count) or GOLD (an amount).
    /// Caps: 40 Vault slots, 20 bag slots, 999999 G stored, 99999 G carried.
    fn vault_step(&mut self, base: u16) -> bool {
        const MAIN: u8 = 1;
        const KIND: u8 = 3;
        const ITEMS_CHECK: u8 = 5;
        const ITEM_PICK: u8 = 6;
        const COUNT: u8 = 7;
        const AGAIN: u8 = 8;
        const GOLD: u8 = 9;
        const ELSE: u8 = 10;
        const CLOSE: u8 = 11;
        const GOLD_AMOUNT: u8 = 12;
        let say = |g: &mut Self, n: u16| g.story_say(usize::from(base + n));
        let result = self.story.get(PICKER_RESULT);
        let take = self.story.get(VAULT_MODE) == 1;
        let state = match self.story.get(MENU_STATE) {
            0 | MAIN => {
                // The question is the line just shown ("May I help you?",
                // then "Something else?").
                self.open_picker(picker::CHOICES, self.story.last_text as u16);
                self.story.set(PICKER_ARG, 0);
                2
            }
            2 => match result {
                0 | 1 => {
                    self.story.set(VAULT_MODE, result);
                    say(self, if result == 0 { 3 } else { 0x0e });
                    KIND
                }
                _ => CLOSE,
            },
            KIND => {
                self.open_picker(picker::CHOICES, base + if take { 0x0e } else { 3 });
                self.story.set(PICKER_ARG, 1);
                4
            }
            4 => match result {
                0 => ITEMS_CHECK,
                1 => GOLD,
                _ => {
                    say(self, 1);
                    MAIN
                }
            },
            ITEMS_CHECK => {
                let (vault, bag) = (self.vault_items().len(), self.bag.len());
                let refusal = if take {
                    (vault == 0).then_some(0x11).or((bag >= 20).then_some(0x12))
                } else {
                    (bag == 0).then_some(5).or((vault >= 40).then_some(6))
                };
                match refusal {
                    Some(n) => {
                        say(self, n);
                        ELSE
                    }
                    None => {
                        let prompt = if take { 0x10 } else { 4 };
                        say(self, prompt);
                        let kind = if take {
                            picker::VAULT_ITEMS
                        } else {
                            picker::BAG_ITEMS
                        };
                        self.open_picker(kind, base + prompt);
                        ITEM_PICK
                    }
                }
            }
            ITEM_PICK => {
                let source = if take {
                    self.vault_items()
                } else {
                    self.bag.clone()
                };
                match grouped(&source).get(usize::from(result)) {
                    Some(&(id, held)) => {
                        self.story.set(VAULT_ITEM, id as u8);
                        let prompt = if take { 0x13 } else { 7 };
                        say(self, prompt);
                        self.open_number(base + prompt, 1, held as u32);
                        COUNT
                    }
                    None => {
                        say(self, if take { 0x0e } else { 3 });
                        KIND
                    }
                }
            }
            COUNT => {
                if result == 0xff {
                    ITEMS_CHECK
                } else {
                    let n = self.picker_number().0 as usize;
                    let id = usize::from(self.story.get(VAULT_ITEM));
                    let mut vault = self.vault_items();
                    if take && self.bag.len() + n > 20 {
                        say(self, 0x14);
                    } else if !take && vault.len() + n > 40 {
                        say(self, 8);
                    } else {
                        // `$03` entries 7/6 take from / add to the bag one at a time.
                        for _ in 0..n {
                            let (from, to) = if take {
                                (&mut vault, &mut self.bag)
                            } else {
                                (&mut self.bag, &mut vault)
                            };
                            if let Some(i) = from.iter().position(|&x| x == id) {
                                from.remove(i);
                                to.push(id);
                            }
                        }
                        self.set_vault_items(&vault);
                        say(self, if take { 0x15 } else { 9 });
                    }
                    AGAIN
                }
            }
            AGAIN => ITEMS_CHECK,
            GOLD => {
                let (carried, stored) = (self.gold(), self.vault_gold());
                if take && stored == 0 {
                    say(self, 0x0f);
                    ELSE
                } else {
                    let prompt = if take { 0x16 } else { 0x0a };
                    say(self, prompt);
                    self.open_number(base + prompt, 0, if take { stored } else { carried.max(1) });
                    GOLD_AMOUNT
                }
            }
            GOLD_AMOUNT => {
                if result == 0xff {
                    say(self, if take { 0x0e } else { 3 });
                    KIND
                } else {
                    let amount = self.picker_number().0;
                    let (carried, stored) = (self.gold(), self.vault_gold());
                    let n = if take {
                        if amount > stored {
                            0x17
                        } else if carried + amount >= 100_000 {
                            0x18
                        } else {
                            self.set_word24(VAULT_GOLD, stored - amount);
                            self.set_gold(carried + amount);
                            0x19
                        }
                    } else if amount > carried {
                        0x0b
                    } else if stored + amount >= 1_000_000 {
                        0x0c
                    } else {
                        self.set_gold(carried - amount);
                        self.set_word24(VAULT_GOLD, stored + amount);
                        0x0d
                    };
                    say(self, n);
                    ELSE
                }
            }
            ELSE => {
                say(self, 1);
                MAIN
            }
            _ => {
                self.story.set(MENU_STATE, 0);
                return true;
            }
        };
        self.story.set(MENU_STATE, state);
        false
    }
    /// `$12:$6842` (`$04` menu 9, text base `base`): pick a party monster
    /// (`$68DC` sub-states), confirm, then the script's naming screen
    /// (`$04` menu `$F`) renames it while `C8F4` is not `$FF`. The ROM refuses
    /// (text `+4`) a monster whose master name (`+$0C`) is not Terry's
    /// (`CA42`); every monster here was raised by Terry, as the port has no
    /// link trades.
    fn namer_step(&mut self, base: u16) -> bool {
        let state = match self.story.get(MENU_STATE) {
            0 => {
                self.story.set(0xc8f4, 0xff);
                self.story_say(usize::from(base + 3));
                1
            }
            1 => {
                self.open_picker(picker::PARTY, base + 3);
                2
            }
            2 => match self.story.get(PICKER_RESULT) {
                0xff => 9,
                slot => {
                    self.story.set(RENAME_SLOT, slot + 1);
                    // `$69F7`: "Are you sure?" with the YES/NO window `$6A62`.
                    self.story_say(usize::from(base + 5));
                    self.story.choice = true;
                    self.story.answer = 0;
                    3
                }
            },
            3 => {
                let slot = usize::from(self.story.get(RENAME_SLOT)).saturating_sub(1);
                if self.story.get(0xc83c) != 0 || slot >= self.party.len() {
                    self.story.set(RENAME_SLOT, 0);
                    self.story_say(usize::from(base + 1));
                    1
                } else {
                    // `$6AA4`: `C8F4` = species + `$10` opens the naming.
                    let m = &self.party[slot];
                    self.story.set(0xc8f4, (m.species as u8).wrapping_add(0x10));
                    9
                }
            }
            _ => {
                self.story.set(MENU_STATE, 0);
                return true;
            }
        };
        self.story.set(MENU_STATE, state);
        false
    }
    /// One state of `$12:$6AFE` (`$04` menu `$A`, text base `base`): takes
    /// every TinyMedal from the bag into the total `C903` (capped at 999),
    /// then gives the next egg (`D9E1`, flag `$50 + n`) once the total
    /// reaches its price. Returns true when the menu closes.
    fn medal_man_step(&mut self, base: u16) -> bool {
        const TINY_MEDAL: usize = 0x1e;
        // `$6D29`: price and prize (ZapBird, Trumpeter, Spikerous, Metabble).
        const PRIZES: [(u16, usize); 4] = [(13, 0x150), (18, 0x151), (25, 0x153), (30, 0x154)];
        let total = u16::from_le_bytes([self.story.get(0xc903), self.story.get(0xc904)]);
        let prize = usize::from(self.story.get(0xd9e1));
        let next = PRIZES.get(prize).copied();
        let say = |g: &mut Self, n: u16| g.story_say(usize::from(base + n));
        let number = |g: &mut Self, at: u16, n: u16| {
            g.story.set(at, 0x01);
            g.story.set(at + 1, n as u8);
            g.story.set(at + 2, (n >> 8) as u8);
            g.story.set(at + 3, 0);
        };
        let state = match self.story.get(MENU_STATE) {
            0 => {
                let handed = self.bag.iter().filter(|&&i| i == TINY_MEDAL).count() as u16;
                self.bag.retain(|&i| i != TINY_MEDAL);
                self.story.set(MEDALS_HANDED, handed as u8);
                if handed > 0 {
                    let total = (total + handed).min(999);
                    self.story.set(0xc903, total as u8);
                    self.story.set(0xc904, (total >> 8) as u8);
                    say(self, if next.is_some() { 1 } else { 15 });
                }
                1
            }
            1 => {
                number(self, 0xc180, total);
                match next {
                    None => {
                        let handed = u16::from(self.story.get(MEDALS_HANDED));
                        if handed > 0 {
                            number(self, 0xc180, handed);
                            say(self, 0x10);
                        }
                        4
                    }
                    Some((price, _)) => {
                        number(self, 0xc190, price);
                        if total >= price {
                            say(self, 2);
                            2
                        } else {
                            4
                        }
                    }
                }
            }
            2 => {
                let (_, eid) = next.unwrap_or(PRIZES[0]);
                if self.party.len() + self.reserve.len() >= 20 || !self.give_story_monster(eid) {
                    say(self, 0x0b);
                    5
                } else {
                    // `$6C33`: roster `+$63` = 1, an egg waiting at the farm.
                    if let Some(m) = self.reserve.last_mut() {
                        m.egg = true;
                    }
                    self.story.set_flag(0x50 + prize as u16, true);
                    self.story.set(0xd9e1, prize as u8 + 1);
                    3
                }
            }
            3 => {
                say(self, 2 + prize as u16);
                5
            }
            4 => {
                number(self, 0xc180, total);
                match next {
                    None => say(self, 0x11),
                    Some((price, eid)) => {
                        number(self, 0xc190, price);
                        self.story.set(0xc1a0, 0x05);
                        self.story.set(0xc1a1, ENEMIES[eid].species_id as u8);
                        say(self, 0x0c);
                    }
                }
                5
            }
            _ => {
                self.story.set(MENU_STATE, 0);
                return true;
            }
        };
        self.story.set(MENU_STATE, state);
        false
    }
    /// `DA09 = 3`: the current fight was started by op `$5A` or `$5B`
    /// (bosses). Every ROM battle start rewrites `DA09` (wild ones to 0), so
    /// it only counts while the scripted fight (`services`) is running.
    pub fn scripted_boss_fight(&self) -> bool {
        self.story.services && self.story.get(0xda09) == 3
    }
    /// `$CA94`: species ever owned. `$04:$62AB` and `$696C` count its first
    /// `$F0` bits, which cover every species.
    pub fn owned_species_count(&self) -> usize {
        self.caught_species.iter().filter(|&&c| c).count()
    }
    /// `$04:$5E8F`/`$634F`/`$643F`: whether party slot `slot` knows one of
    /// `skills`. On a match `$D8E1` keeps the slot and `$C180` its name.
    fn party_slot_knows(&mut self, slot: u16, skills: &[usize]) -> bool {
        let slot = usize::from(slot);
        let known = self
            .party
            .get(slot)
            .is_some_and(|m| m.learned_skills.iter().any(|s| skills.contains(s)));
        if known {
            self.story.set(0xd8e1, slot as u8);
            self.story.set(0xc180, 0x02);
            self.story.set(0xc181, slot as u8);
        }
        known
    }
    /// `$04:$5E5E`/`$6D84`: fight the `DA02 + 1` enemies listed at `$DA03`.
    fn start_scripted_formation(&mut self) {
        let count = usize::from(self.story.get(0xda02)).min(2) + 1;
        let team: Vec<_> = (0..count)
            .map(|i| {
                let at = 0xda03 + i as u16 * 2;
                usize::from(u16::from_le_bytes([
                    self.story.get(at),
                    self.story.get(at + 1),
                ]))
            })
            .collect();
        self.start_formation(&team);
        self.open_encounter(false);
        self.story.services = true;
    }
    /// $04:$5F9A gives an enemy-table monster to the first free farm slot.
    /// `$14:$4469` gives some ids a fixed nickname and `$4586` makes id
    /// `$15E` an egg ([`Game::apply_created_identity`]).
    /// It does not put the gift into the active travelling party.
    pub fn give_story_monster(&mut self, eid: usize) -> bool {
        if eid >= ENEMIES.len() || self.party.len() + self.reserve.len() >= 20 {
            return false;
        }
        // Event `$29` → `$14:$40B4`, which shares the `$4158` creation roll
        // (stats, tendencies, cap, WLD, gender) with joining monsters.
        let mut m = match self.create_recruit(eid) {
            Some(m) => m,
            None => {
                let mut m = PartyMonster::from_enemy(eid);
                m.learn_eligible_skills();
                m.female = self.created_female(eid, m.species);
                m
            }
        };
        Game::apply_created_identity(eid, &mut m);
        self.caught_species[m.species] = true;
        self.reserve.push(m);
        true
    }
}

/// Native flag: the scripted fight is the gate's own boss (map
/// `boss_map_type`, enemy `fight_eid`), whose win runs the boss join.
pub const GATE_BOSS_FIGHT: u16 = 0xf321;

/// Native: the open text window's placement, latched from `D8D8`
/// (0 automatic, 1 bottom, 2 top).
pub const WINDOW_PLACEMENT: u16 = 0xf322;
/// Port slots for each actor's record byte +5 (`$D7D2 + 32n + 5`): bit 0
/// walking, bit 6 the special pose, bit 7 a frozen animation (`$06:$4AA1`).
pub const ACTOR_FLAGS: u16 = 0xf0c0;

/// Native: a service menu's state (`C905` in the ROM, which the port's
/// screen effects use) and the Medal Man's medals this visit (`C907`).
pub const MENU_STATE: u16 = 0xf323;
pub const MEDALS_HANDED: u16 = 0xf324;

/// Native list picker of the service menus: its kind (0 closed, see
/// [`picker`]), cursor, result (index, `$FF` cancelled), prompt text (word)
/// and a kind argument.
pub const PICKER: u16 = 0xf325;
pub const PICKER_CURSOR: u16 = 0xf326;
pub const PICKER_RESULT: u16 = 0xf327;
pub const PICKER_PROMPT: u16 = 0xf329;
pub const PICKER_ARG: u16 = 0xf32b;
/// Native: the party slot + 1 the next naming screen renames (Monster
/// Namer); 0 names the hero.
pub const RENAME_SLOT: u16 = 0xf32c;

pub mod picker {
    /// The party (`C0D8` copy of `CA8E`–`CA90`).
    pub const PARTY: u8 = 1;
    /// Fixed choices; [`super::PICKER_ARG`] picks the list ([`CHOICES`]).
    pub const CHOICES: u8 = 2;
    /// Distinct bag items by id with counts (`$09:$5199`, `D665`).
    pub const BAG_ITEMS: u8 = 3;
    /// Distinct Vault items by id with counts (`$09:$55AF`).
    pub const VAULT_ITEMS: u8 = 4;
    /// A number from 1 (or 0) to [`super::PICKER_MAX`], digit by digit
    /// (`$434A`): up/down change the digit, left/right move between digits.
    pub const NUMBER: u8 = 5;
    /// The Vault's windows `$501B` and `$50B0`. Their labels are the port's;
    /// the ROM draws them from window tiles.
    pub const LISTS: [&[&str]; 3] = [
        &["STORE", "TAKE OUT", "QUIT"],
        &["ITEMS", "GOLD"],
        // `$0A:$6186`: the egg service's window.
        &["EVALUATE", "BLESS", "QUIT"],
    ];
    /// Unhatched eggs among the party and farm (roster `+$63` ≠ 0).
    pub const EGGS: u8 = 6;
    /// The ten families (species record byte 0).
    pub const FAMILIES: u8 = 7;
    /// Owned species (`CA94`) of family [`super::PICKER_ARG`], by id.
    pub const FAMILY_SPECIES: u8 = 8;
}

/// Native: the number being entered, its maximum and minimum (24-bit) and
/// the selected digit (0 = ones).
pub const PICKER_VALUE: u16 = 0xf330;
pub const PICKER_MAX: u16 = 0xf333;
pub const PICKER_MIN: u16 = 0xf339;
pub const PICKER_DIGIT: u16 = 0xf336;
/// Native: the species + 1 whose Library page is shown (0 none).
pub const LIBRARY_PAGE: u16 = 0xf33c;
/// Native: the Travelers' Gates list page + 1 (0 closed).
pub const GATE_LIST_PAGE: u16 = 0xf33d;
/// Native: frames left of the last `$41` jingle (16-bit), for `$46`.
/// Set while `$46`/`$65` repeat on a busy driver slot.
pub const MUSIC_WAIT: u16 = 0xf33e;
/// Native: 1 from a battle's start until its last message closes, 2 while
/// that close waits for the `$50:$6418` fade to white.
pub const BATTLE_SCREEN: u16 = 0xf340;
/// Native: a started script's first words (`$04:$55EC`) wait for the next
/// field frame, so a room entered behind a battle message runs them after
/// the field (and its music) is back.
pub const SCRIPT_STARTING: u16 = 0xf346;
/// The gate names of the `$04` menu 13 list, drawn from tiles `$56:$0F`
/// onwards (`$09:$5FE4`).
pub const GATE_LIST_NAMES: [&str; 16] = [
    "BEGINNING",
    "VILLAGER",
    "TALISMAN",
    "MEMORIES",
    "BEWILDER",
    "PEACE",
    "BRAVERY",
    "STRENGTH",
    "ANGER",
    "JOY",
    "WISDOM",
    "HAPPINESS",
    "TEMPTATION",
    "LABYRINTH",
    "JUDGMENT",
    "REFLECTION",
];
/// Native: Vault direction (0 store, 1 take out) and the item picked.
pub const VAULT_MODE: u16 = 0xf337;
pub const VAULT_ITEM: u16 = 0xf338;
/// `CA65`: the Vault's 40 item slots (`0`/`$FF` empty); `CA4E`: its gold.
pub const VAULT_ITEMS: u16 = 0xca65;
pub const VAULT_GOLD: u16 = 0xca4e;

/// Native flag: event `$62` blanked the BG until `$63` redraws it.
pub const BG_BLANK: u16 = 0xf320;

/// A family's name, from the first species of that family.
pub fn family_name(family: u8) -> &'static str {
    ROM_SPECIES_FAMILIES
        .iter()
        .position(|&f| f == family)
        .map_or("?", |id| species(id).family)
}

/// Distinct item ids in id order with their counts (`$09:$5199`).
pub fn grouped(items: &[usize]) -> Vec<(usize, usize)> {
    let mut counts = std::collections::BTreeMap::new();
    for &id in items {
        *counts.entry(id).or_insert(0) += 1;
    }
    counts.into_iter().collect()
}

/// `$01:$4C58`: a monster's personality 0-26 from its physical, support and
/// status tendencies (`CB25`, `CB26`, `CB28`), each `$C0`+ → 0, `$40`+ → 1,
/// else 2.
pub fn personality(tendencies: &[u8; 4]) -> u8 {
    let class = |t: u8| match t {
        0xc0.. => 0,
        0x40.. => 1,
        _ => 2,
    };
    class(tendencies[0]) * 9 + class(tendencies[2]) * 3 + class(tendencies[1])
}

/// A byte of bank `$04`, which holds the event handlers and their tables.
fn event_byte(address: u16) -> u8 {
    ROM_EVENT_BANK
        .get(usize::from(address.wrapping_sub(0x4000)))
        .copied()
        .unwrap_or(0)
}

impl Story {
    /// Compact, bounded snapshot of native event state, stored as hex in save 14.
    pub fn encode(&self) -> String {
        let mut data = Vec::new();
        fn number(data: &mut Vec<u8>, v: u64) {
            data.extend_from_slice(&v.to_le_bytes());
        }
        fn string(data: &mut Vec<u8>, s: &str) {
            number(data, s.len() as u64);
            data.extend_from_slice(s.as_bytes());
        }
        fn actor(data: &mut Vec<u8>, a: &Actor) {
            for n in [
                a.x as i64 as u64,
                a.y as i64 as u64,
                a.sprite as u64,
                a.facing as u64,
                a.hidden as u64,
                a.script as u64,
                a.typ as u64,
            ] {
                number(data, n);
            }
        }
        for n in [
            self.active as u64,
            self.bank as u64,
            self.pc as u64,
            self.map as u64,
            self.script as u64,
            self.screen as u64,
            self.wait as u64,
            self.frame,
            self.page as u64,
            self.choice as u64,
            self.answer as u64,
            self.naming as u64,
            self.last_text as u64,
            self.services as u64,
            self.moving as u64,
        ] {
            number(&mut data, n);
        }
        string(&mut data, &self.name);
        string(&mut data, &self.name_edit);
        string(&mut data, self.error.as_deref().unwrap_or(""));
        number(&mut data, self.memory.len() as u64);
        for (&a, &v) in &self.memory {
            number(&mut data, a as u64);
            number(&mut data, v as u64);
        }
        actor(&mut data, &self.hero);
        number(&mut data, self.actors.len() as u64);
        for a in &self.actors {
            actor(&mut data, a);
        }
        number(&mut data, self.moves.len() as u64);
        for &(id, x, y) in &self.moves {
            for n in [id as u64, x as i64 as u64, y as i64 as u64] {
                number(&mut data, n);
            }
        }
        number(&mut data, self.pages.len() as u64);
        for p in &self.pages {
            string(&mut data, p);
        }
        data.iter().map(|b| format!("{b:02x}")).collect()
    }
    pub fn decode(text: &str) -> Result<Self, String> {
        if text.len() > 1_000_000 || !text.len().is_multiple_of(2) {
            return Err("Invalid story snapshot".into());
        }
        let data: Vec<u8> = text
            .as_bytes()
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| {
                std::str::from_utf8(p)
                    .ok()
                    .and_then(|s| u8::from_str_radix(s, 16).ok())
                    .ok_or("Invalid story hex")
            })
            .collect::<Result<_, _>>()?;
        struct Read<'a>(&'a [u8], usize);
        impl Read<'_> {
            fn number(&mut self, max: u64) -> Result<u64, String> {
                let b = self.0.get(self.1..self.1 + 8).ok_or("Truncated story")?;
                self.1 += 8;
                let n = u64::from_le_bytes(b.try_into().unwrap());
                if n > max {
                    Err("Invalid story value".into())
                } else {
                    Ok(n)
                }
            }
            fn string(&mut self, max: u64) -> Result<String, String> {
                let n = self.number(max)? as usize;
                let b = self
                    .0
                    .get(self.1..self.1 + n)
                    .ok_or("Truncated story string")?;
                self.1 += n;
                String::from_utf8(b.to_vec()).map_err(|_| "Invalid story text".into())
            }
            fn actor(&mut self) -> Result<Actor, String> {
                let x = self.number(u64::MAX)? as i64;
                let y = self.number(u64::MAX)? as i64;
                if !(-1024..=2048).contains(&x) || !(-1024..=2048).contains(&y) {
                    return Err("Invalid actor position".into());
                }
                Ok(Actor {
                    x: x as i32,
                    y: y as i32,
                    sprite: self.number(255)? as usize,
                    facing: self.number(3)? as usize,
                    hidden: self.number(1)? != 0,
                    script: self.number(255)? as u8,
                    typ: self.number(255)? as u8,
                })
            }
        }
        let mut r = Read(&data, 0);
        let mut s = Story {
            enabled: true,
            ..Story::default()
        };
        s.active = r.number(1)? != 0;
        s.bank = r.number(15)? as usize;
        s.pc = r.number(65535)? as u16;
        // Up to map $70, the gate NPC scripts (src/npc.rs).
        s.map = r.number(0x70)? as usize;
        s.script = r.number(255)? as usize;
        s.screen = r.number(15)? as usize;
        s.wait = r.number(65535)? as u32;
        s.frame = r.number(u64::MAX)?;
        s.page = r.number(2048)? as usize;
        s.choice = r.number(1)? != 0;
        s.answer = r.number(1)? as usize;
        s.naming = r.number(1)? != 0;
        s.last_text = r.number(2559)? as usize;
        s.services = r.number(1)? != 0;
        s.moving = r.number(1)? != 0;
        s.name = r.string(32)?;
        s.name_edit = r.string(32)?;
        let error = r.string(1024)?;
        s.error = if error.is_empty() { None } else { Some(error) };
        for _ in 0..r.number(4096)? {
            let a = r.number(65535)? as u16;
            let v = r.number(255)? as u8;
            s.memory.insert(a, v);
        }
        s.hero = r.actor()?;
        for _ in 0..r.number(8)? {
            s.actors.push(r.actor()?);
        }
        for _ in 0..r.number(9)? {
            let id = r.number(8)? as usize;
            let x = r.number(u64::MAX)? as i64;
            let y = r.number(u64::MAX)? as i64;
            if !(-1024..=2048).contains(&x) || !(-1024..=2048).contains(&y) {
                return Err("Invalid movement".into());
            }
            s.moves.push((id, x as i32, y as i32));
        }
        for _ in 0..r.number(2048)? {
            s.pages.push(r.string(16384)?);
        }
        if r.1 != data.len()
            || (!s.pages.is_empty() && s.page >= s.pages.len())
            || (s.active && (!(12..16).contains(&s.bank) || s.pc < 0x4000))
        {
            return Err("Invalid story continuation".into());
        }
        Ok(s)
    }
}

/// Original text uses two 18-character lines per page. Long name substitutions
/// can exceed that width; wrap them without dropping any dialogue.
pub fn dialogue_pages(text: &str) -> Vec<String> {
    dialogue_layout(text).0
}

/// The pages, and where the cartridge runs each newline (see
/// `Story::breaks`): a text's `\n` is `$EF $EE`, and a wrapped long line
/// counts as one.
pub fn dialogue_layout(text: &str) -> (Vec<String>, Vec<Vec<(usize, u8)>>) {
    let newlines = |s: &str| s.matches('\n').count() as u8;
    let (mut pages, mut breaks) = (Vec::new(), Vec::new());
    let mut carry = 0u8;
    for page in text.split('\u{c}') {
        let body = page.trim();
        let start = page.len() - page.trim_start().len();
        carry = carry.saturating_add(newlines(&page[..start]));
        let trail = newlines(&page[start + body.len()..]);
        let mut lines = Vec::new();
        for line in body.lines() {
            let mut rest = line.trim().to_string();
            while rest.chars().count() > 18 {
                let end = rest.char_indices().nth(18).map(|(i, _)| i).unwrap();
                let split = rest[..end].rfind(' ').filter(|&i| i > 0).unwrap_or(end);
                lines.push(rest[..split].to_string());
                rest = rest[split..].trim_start().to_string();
            }
            lines.push(rest);
        }
        let chunks = lines.len().div_ceil(2);
        for (i, pair) in lines.chunks(2).enumerate() {
            if i > 0 {
                carry = carry.saturating_add(1);
            }
            let first = pair[0].chars().count();
            let len = first + pair.get(1).map_or(0, |l| l.chars().count());
            let inner = u8::from(pair.len() == 2);
            let end = if i + 1 == chunks { trail } else { 0 };
            if pair.iter().all(|l| l.is_empty()) {
                carry = carry.saturating_add(inner + end);
                continue;
            }
            let mut at: Vec<(usize, u8)> = Vec::new();
            for (k, n) in [(0, carry), (first, inner), (len, end)] {
                match at.last_mut() {
                    Some((last, m)) if *last == k => *m += n,
                    _ if n > 0 => at.push((k, n)),
                    _ => {}
                }
            }
            carry = 0;
            pages.push(pair.join("\n"));
            breaks.push(at);
        }
        if lines.is_empty() {
            carry = carry.saturating_add(trail);
        }
    }
    (pages, breaks)
}
