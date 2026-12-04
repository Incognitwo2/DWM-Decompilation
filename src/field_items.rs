//! Bag items used outside battle: the bank `$07` menu (`$4F3B`–`$5077`),
//! the checks `$03:$69AB` and effects `$03:$6E30`, the consumption roll
//! `$03:$7134` and the messages of bank `$41` page `$0D`.
//!
//! Item record bytes (`$03:$71DA`, copied to `$DA62`): +4 field use (2 and 3
//! are "used as a tool" and do nothing, `$07:$4F46`), +7 the opening line,
//! +8 the result line, +9 the power (`$DA6B`). A check that fails prints
//! "But nothing happens." (`$0D02`) and keeps the item; otherwise the effect
//! runs and the item is used up when `rng16 % 100 < chance`; an item with a
//! chance below 100 then prints "The X falls apart!" (`$0D00`).
use crate::{
    battle::fill_text,
    data::*,
    game::{Ailments, Game, STAT_CAPS, Scene},
};

const BEEF_JERKY: usize = 19;
const BAD_MEAT: usize = 22;
const SIRLOIN: usize = 23;
const WARP_WING: usize = 29;
const BEAST_TAIL: usize = 38;
const WARP_STAFF: usize = 39;
const REPELLENT: usize = 40;
const SHINY_HARP: usize = 41;
const MAP_HERB: usize = 42;
const BOOK_MARK: usize = 43;

/// Bank `$41` page `$0D` line `id`: `{0}` the hero, `{1}` the monster,
/// `{2}` the item and `{a30}` a number or name.
fn line(g: &Game, id: usize, target: &str, item: &str, value: &str) -> String {
    let template = FIELD_TEXT.get(id).copied().unwrap_or("");
    let hero = g.hero_text("{HERO}");
    fill_text(&template.replace("{a30}", value), &hero, target, item).replace("{HERO}", &hero)
}

impl Game {
    fn maze_floor(&self) -> bool {
        self.story.get(0xc969) != 0
    }
    /// `$03:$6CCF`: the stairs' direction from the player, compared in
    /// 16-pixel steps (`& $F0`), dropping the axis that is only one or two
    /// tiles off when the other is far (`$6D21`–`$6D87`).
    fn beast_tail_direction(&self) -> &'static str {
        let word = |at: u16| i32::from(self.story.get(at)) | i32::from(self.story.get(at + 1)) << 8;
        let (sx, sy) = (word(0xc964), word(0xc966));
        let (px, py) = (self.player_x * 16 + 8, self.player_y * 16 + 8);
        let dy = ((py & !0xf) - (sy & !0xf)).abs();
        let dx = ((px & !0xf) - (sx & !0xf)).abs();
        let vertical = if dy == 0x20 && dx >= 0x50 || dy == 0x10 && dx >= 0x30 {
            0
        } else {
            match py.cmp(&sy) {
                std::cmp::Ordering::Less => 6,
                std::cmp::Ordering::Greater => 3,
                std::cmp::Ordering::Equal => 0,
            }
        };
        let horizontal = if dx == 0x20 && dy >= 0x50 || dx == 0x10 && dy >= 0x30 {
            0
        } else {
            match px.cmp(&sx) {
                std::cmp::Ordering::Less => 2,
                std::cmp::Ordering::Greater => 1,
                std::cmp::Ordering::Equal => 0,
            }
        };
        // Page 2 `$3A + n` holds arrow glyphs; native text names them.
        [
            "here",
            "west",
            "east",
            "north",
            "northwest",
            "northeast",
            "south",
            "southwest",
            "southeast",
        ][vertical + horizontal]
    }
    /// `$03:$69AB`: whether the item would do anything, and the value its
    /// result line prints.
    fn field_item_check(&self, id: usize, target: usize) -> Option<String> {
        let m = &self.party[target];
        let alive = m.hp > 0;
        let item = ITEMS[id];
        let names = |g: &Game| {
            g.party
                .iter()
                .filter(|m| m.hp > 0 && m.hp != m.stats.hp)
                .map(|m| String::from(m.display_name()))
                .collect::<Vec<_>>()
        };
        let ok = |b: bool| b.then(String::new);
        match id {
            1 | 2 => ok(alive && m.hp != m.stats.hp),
            3 | 4 => {
                let hurt = names(self);
                (!hurt.is_empty()).then(|| hurt.join("\n"))
            }
            5 | 6 => ok(alive && m.mp != m.stats.mp),
            7 => ok(alive && m.ailments.poisoned()),
            8 => ok(alive && m.ailments.has(Ailments::PARALYZED)),
            9 => ok(alive && m.ailments.has(Ailments::CONFUSED)),
            10 => ok(alive && m.ailments.has(Ailments::CURSED)),
            11 => ok(alive && m.ailments.has(Ailments::ASLEEP | Ailments::SLEEP_COUNTER)),
            12 => ok(!alive),
            // `$7110`: the gain is the power, short of the stat's cap
            // (999, 999, 999, 999, 511, 255); a stat at its cap fails.
            13..=18 => {
                if !alive {
                    return None;
                }
                let stat = id - 13;
                let value = m.stats.values()[stat];
                let room = STAT_CAPS[stat] - value;
                (room > 0).then(|| item.power.min(room).to_string())
            }
            BEEF_JERKY..=SIRLOIN => ok(alive),
            // `$6C4D`–`$6CCD`: a book fails on a tendency already at its end.
            31..=36 => {
                use crate::combat_rules::{TENDENCY_PHYSICAL, TENDENCY_STATUS, TENDENCY_SUPPORT};
                let index = [TENDENCY_PHYSICAL, TENDENCY_SUPPORT, TENDENCY_STATUS][(id - 31) / 2];
                let end = if (id - 31).is_multiple_of(2) { 0xff } else { 0 };
                ok(alive && m.tendencies[index] != end)
            }
            WARP_WING => ok(true),
            BEAST_TAIL => self
                .maze_floor()
                .then(|| self.beast_tail_direction().to_string()),
            WARP_STAFF | SHINY_HARP | MAP_HERB => ok(self.maze_floor()),
            REPELLENT => ok(self.story.get(0xc93e) & 2 == 0 && self.maze_floor()),
            // `$6DEA`: not on a maze floor, and only in rooms `$53` and up
            // other than `$5A`–`$5D` and `$60`.
            BOOK_MARK => {
                let room = self.story.get(0xc968);
                ok(!self.maze_floor() && room >= 0x53 && !matches!(room, 0x5a..=0x5d | 0x60))
            }
            _ => ok(true),
        }
    }
    /// `$03:$6E30`; returns whether the hero leaves for the farm.
    fn field_item_effect(&mut self, id: usize, target: usize) -> bool {
        let item = ITEMS[id];
        // `$6E8A`: power + r % 11 (`$1DFB`), capped by `$22A0`/`$22D2`.
        let roll = |g: &mut Game| item.power + i32::from(g.rng.byte() % 11);
        match id {
            1 | 2 => {
                let n = roll(self);
                let m = &mut self.party[target];
                m.hp = (m.hp + n).min(m.stats.hp);
            }
            3 | 4 => {
                for i in 0..self.party.len() {
                    if self.party[i].hp == 0 {
                        continue;
                    }
                    let n = if id == 4 {
                        self.party[i].stats.hp
                    } else {
                        roll(self)
                    };
                    let m = &mut self.party[i];
                    m.hp = (m.hp + n).min(m.stats.hp);
                }
            }
            5 | 6 => {
                let n = if id == 6 {
                    self.party[target].stats.mp
                } else {
                    roll(self)
                };
                let m = &mut self.party[target];
                m.mp = (m.mp + n).min(m.stats.mp);
            }
            7..=11 => {
                let cure = [
                    Ailments::POISON | Ailments::POISON_AIR,
                    Ailments::PARALYZED,
                    Ailments::CONFUSED,
                    Ailments::CURSED,
                    Ailments::ASLEEP | Ailments::SLEEP_COUNTER,
                ][id - 7];
                self.party[target].ailments.clear(cure);
            }
            12 => {
                let m = &mut self.party[target];
                m.ailments = Ailments::NONE;
                m.hp = m.stats.hp;
            }
            13..=18 => {
                let m = &mut self.party[target];
                let mut values = m.stats.values();
                values[id - 13] = (values[id - 13] + item.power).min(STAT_CAPS[id - 13]);
                m.stats = crate::data::Stats::from_values(values);
            }
            // `$7015`/`$7040`: WLD drops by the power (ROM0 `$2379`, floor 0);
            // BadMeat (`$7025`) also sets `+$4A` bit 2, poison.
            BEEF_JERKY..=SIRLOIN => {
                let m = &mut self.party[target];
                m.wild = m.wild.saturating_sub(item.power.clamp(0, 255) as u8);
                if id == BAD_MEAT {
                    m.ailments.set(Ailments::POISON);
                }
            }
            31..=36 => {
                use crate::combat_rules::{TENDENCY_PHYSICAL, TENDENCY_STATUS, TENDENCY_SUPPORT};
                let index = [TENDENCY_PHYSICAL, TENDENCY_SUPPORT, TENDENCY_STATUS][(id - 31) / 2];
                let power = item.power.clamp(0, 255) as u8;
                let value = &mut self.party[target].tendencies[index];
                *value = if (id - 31).is_multiple_of(2) {
                    value.saturating_add(power)
                } else {
                    value.saturating_sub(power)
                };
            }
            // `$70C3`: `$C93E` bit 1 keeps monsters away on this floor.
            REPELLENT => {
                let flags = self.story.get(0xc93e);
                self.story.set(0xc93e, flags | 2);
            }
            // `$70E6`: every `C950` screen counts as explored.
            MAP_HERB => {
                for i in 0..16 {
                    self.story.set(0xc950 + i, 1);
                }
            }
            WARP_WING | WARP_STAFF => return self.return_scene == Scene::Dungeon,
            _ => {}
        }
        false
    }
    /// Uses bag slot `slot` on party member `target` outside battle.
    pub fn use_item_outside_battle(&mut self, slot: usize, target: usize) {
        let Some(&id) = self.bag.get(slot) else {
            return;
        };
        let target = target.min(self.party.len().saturating_sub(1));
        if id >= ITEMS.len() || self.party.is_empty() {
            return;
        }
        let item = ITEMS[id];
        let name = String::from(item.name);
        let target_name = String::from(self.party[target].display_name());
        let mut lines = Vec::new();
        let mut warp = false;
        if matches!(item.field_use, 2 | 3) {
            lines.push(line(self, 0x01, &target_name, &name, ""));
            lines.push(line(self, 0x02, &target_name, &name, ""));
        } else {
            lines.push(line(self, item.use_line as usize, &target_name, &name, ""));
            match self.field_item_check(id, target) {
                None => lines.push(line(self, 0x02, &target_name, &name, "")),
                Some(value) => {
                    if matches!(id, 3 | 4) {
                        // `$6AD0`: lines `$27`–`$29` name one to three members.
                        for hurt in value.split('\n') {
                            lines.push(line(self, 0x33, hurt, &name, ""));
                        }
                    } else if item.result_line != 0 {
                        lines.push(line(
                            self,
                            item.result_line as usize,
                            &target_name,
                            &name,
                            &value,
                        ));
                    }
                    warp = self.field_item_effect(id, target);
                    if id == SHINY_HARP {
                        // `$70CC` → `$01:$0B`: an encounter starts.
                        self.start_battle(None, false);
                    }
                    if id == BOOK_MARK {
                        lines.push(line(self, 0x2f, &target_name, &name, ""));
                    }
                    let roll = self.rng.range(0, 99);
                    if roll < item.consume_chance {
                        self.bag.remove(slot);
                        if item.consume_chance < 100 {
                            lines.push(line(self, 0x00, &target_name, &name, ""));
                        }
                    }
                }
            }
        }
        self.in_target_menu = false;
        if warp {
            self.return_to_farm();
            self.return_scene = Scene::Farm;
        }
        if self.scene != Scene::Battle {
            self.battle_message = lines.join(" ");
            self.scene = Scene::Message;
        }
        self.save_game();
    }
}
