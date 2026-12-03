//! Breeding: the bank `$16` offspring builder (`$4015`), recipe resolver
//! (`$456E`) and hatch (`$474A`), the `$06:$4F9A` skill learner, and the
//! native shrine and egg-hatching dialogue (`$0D:$5D28` scripts, texts
//! `$6F0`–`$70E`).
#![forbid(unsafe_code)]
use crate::{data::*, game::*};

/// `$0A:$505F`/`$5396`: a parent below level 10 is "not old enough".
pub const BREED_MIN_LEVEL: i32 = 10;
/// Roster capacity (`$16:$4015` scans 20 records).
pub const ROSTER_LIMIT: usize = 20;
const PARTY_LIMIT: usize = 3;
/// Roster `+$31` holds 25 candidates.
pub const CANDIDATES: usize = 25;
const NONE: u8 = 255;

/// Breeding dialogue phases (`Game::breed_phase`).
pub mod phase {
    pub const PICK_FIRST: usize = 0;
    pub const PICK_SECOND: usize = 1;
    pub const RECORD: usize = 2;
    pub const EGG_OFFER: usize = 3;
    pub const TAKE_ALONG: usize = 4;
    pub const SEND_WHICH: usize = 5;
    pub const PICK_EGG: usize = 6;
    pub const HATCH_OFFER: usize = 7;
    pub const MENU: usize = 8;
    pub const NOTICE: usize = 9;
    pub const NAME: usize = 10;
    /// Menu 5 (`$0A:$442D`), texts at the script's base + index.
    pub const NPC_OFFER: usize = 11;
    pub const NPC_PICK: usize = 12;
    pub const NPC_SURE: usize = 13;
    pub const NPC_START: usize = 14;
    pub const NPC_RECORD: usize = 15;
    pub const NPC_DONE: usize = 16;
    /// "OK! Wait overnight." (`$6FC`) before the laying scene at map 8.
    pub const LAID: usize = 17;
    /// "OK! Wait overnight." (`$705`) before the birth scene at map 8.
    pub const BORN: usize = 18;
}
/// Native: the farm slot + 1 of the egg the shrine scenes lay or hatch
/// (the cartridge's `CA40`/`CAC0`).
pub const BREED_EGG_SLOT: u16 = 0xf341;
/// `$0A:$75AB`: the shrine menu's labels.
pub const MENU_ITEMS: [&str; 3] = ["BREED", "HATCH", "EXIT"];

/// `$04:$6FFB` (event `$60`): hatching costs (plus + 1) × 10 gold.
pub fn hatch_fee(plus: i32) -> u32 {
    (plus.clamp(0, 99) as u32 + 1) * 10
}

/// `$16:$4682–$46B7`: the level-sum bonus added to the offspring's plus.
pub fn level_bonus(sum: i32) -> i32 {
    match sum & 255 {
        100.. => 4,
        76.. => 3,
        60.. => 2,
        40.. => 1,
        _ => 0,
    }
}

/// `$16:$4653`: max(plus) + 1 + the level bonus, capped at 99 (`$46BA`).
pub fn offspring_plus(a_plus: i32, b_plus: i32, a_level: i32, b_level: i32) -> i32 {
    (a_plus.max(b_plus) + 1 + level_bonus(a_level + b_level)).min(99)
}

/// The `$F0 + family` matcher that `$45FF`/`$46C6` derive from `$DA33`.
pub fn family_matcher(id: usize) -> usize {
    const FAMILIES: [&str; 10] = [
        "Slime", "Dragon", "Beast", "Flying", "Plant", "Bug", "Devil", "Zombie", "Material", "Boss",
    ];
    0xf0 + FAMILIES
        .iter()
        .position(|f| *f == species(id).family)
        .unwrap_or(9)
}

/// `$16:$456E`: the ordered special recipes (`$46F2`, first match by
/// species or family with enough plus, adding the recipe's plus modifier),
/// then the family table (`$45D5`: father against the mother's exact
/// species, then her family; an exact father wins, otherwise the last family
/// match), then the father's species.
pub fn resolve(p1: usize, p2: usize, plus: i32) -> (usize, i32) {
    let (f1, f2) = (family_matcher(p1), family_matcher(p2));
    for r in SPECIAL_RECIPES {
        if (r.parent1 == p1 || r.parent1 == f1)
            && (r.parent2 == p2 || r.parent2 == f2)
            && r.minimum_plus as i32 <= plus
        {
            return (r.result, (plus + r.plus_modifier as i32).min(99));
        }
    }
    for matcher in [p2, f2] {
        let mut last = None;
        for (i, r) in FAMILY_RECIPES
            .iter()
            .enumerate()
            .take(FAMILY_RECIPES.len() - 1)
        {
            // `$4628`: a family matcher also accepts the `$FA` wildcard.
            let second = r.parent2 == matcher as i32 || matcher >= 0xf0 && r.parent2 == 0xfa;
            if r.parent1 < 0 || !second {
                continue;
            }
            if r.parent1 == p1 as i32 {
                return (i, plus);
            }
            if r.parent1 == f1 as i32 {
                last = Some(i);
            }
        }
        if let Some(i) = last {
            return (i, plus);
        }
    }
    (p1, plus)
}

/// `$16:$41B8`: a word stat is (father + mother) / 4, plus 2% of that per
/// ancestor raised by another master (`$4313`, at most six), never 0.
pub fn inherited_stat(a: i32, b: i32, foreign: u8) -> i32 {
    let quarter = ((a + b) as u32 & 0xffff) >> 2;
    let bonus = ((quarter * u32::from(foreign)) & 0xffff) / 50;
    match (quarter + bonus) & 0xffff {
        0 => 1,
        value => value as i32,
    }
}

/// `$16:$41FF`: tendency bytes are the parents' sum halved. The high byte
/// is formed with `add a,b` rather than `adc`, so the carry is lost and a
/// sum above 255 wraps first (200 and 100 give 22).
pub fn inherited_tendency(a: u8, b: u8) -> u8 {
    a.wrapping_add(b) >> 1
}

/// `$16:$4360`: starting from the offspring species row, each rank below 3
/// may rise with the parents' summed ranks. `chance(n)` (`$4444`) succeeds
/// when a 16-bit RNG word modulo `n` is below the offspring's plus. Rank 2
/// only reaches 3 from sums 5 (1/200 per plus) or 6 (1/40); lower ranks rise
/// to at most 2 from sums 3 (1/100), 4 (1/30), 5 (1/10 then 1/30) and 6
/// (always, then 1/20).
pub fn inherit_resistances(
    child: [u8; 27],
    a: [u8; 27],
    b: [u8; 27],
    plus: i32,
    mut word: impl FnMut() -> u16,
) -> [u8; 27] {
    let mut out = child;
    let plus = plus.clamp(0, 255) as u16;
    let mut chance = |n: u16| word() % n < plus;
    for (i, rank) in out.iter_mut().enumerate() {
        let sum = a[i].wrapping_add(b[i]) & 7;
        let raise = |rank: &mut u8, cap: u8| {
            if *rank != cap {
                *rank += 1;
            }
        };
        match *rank {
            3 => {}
            2 => match sum {
                5 if chance(200) => raise(rank, 3),
                6 if chance(40) => raise(rank, 3),
                _ => {}
            },
            _ => match sum {
                3 if chance(100) => raise(rank, 2),
                4 if chance(30) => raise(rank, 2),
                5 => {
                    if chance(10) {
                        raise(rank, 2);
                    }
                    if chance(30) {
                        raise(rank, 2);
                    }
                }
                6 => {
                    raise(rank, 2);
                    if chance(20) {
                        raise(rank, 2);
                    }
                }
                _ => {}
            },
        }
    }
    out
}

/// `$16:$44A3`: adds a skill's line base to the first free candidate slot
/// unless it is already there or the skill has no line (`$FF`).
pub fn add_candidate(list: &mut [u8; CANDIDATES], id: usize) {
    let Some(&base) = SKILL_LINE_BASE.get(id) else {
        return;
    };
    if base == NONE || list.contains(&base) {
        return;
    }
    if let Some(slot) = list.iter_mut().find(|s| **s == NONE) {
        *slot = base;
    }
}

/// `$16:$4171–$41AD`: the offspring's species skills, then each parent
/// species' skills, then the father's and mother's learned skills.
pub fn offspring_candidates(
    child: usize,
    father: &PartyMonster,
    mother: &PartyMonster,
) -> [u8; CANDIDATES] {
    let mut list = [NONE; CANDIDATES];
    for id in [child, father.species, mother.species]
        .into_iter()
        .flat_map(|s| species(s).skills)
        .chain(father.learned_skills)
        .chain(mother.learned_skills)
    {
        add_candidate(&mut list, id);
    }
    list
}

/// `$14:$42AD`/`$47AD`: a created monster's candidates are its species
/// skills, less the first one matching each learned skill's line.
pub fn default_candidates(m: &PartyMonster) -> [u8; CANDIDATES] {
    let mut list = [NONE; CANDIDATES];
    for (slot, id) in list.iter_mut().zip(species(m.species).skills) {
        *slot = id.min(255) as u8;
    }
    for id in m.learned_skills {
        let Some(&base) = SKILL_LINE_BASE.get(id) else {
            continue;
        };
        if base == NONE {
            continue;
        }
        if let Some(slot) = list.iter_mut().find(|s| **s == base) {
            *slot = NONE;
        }
    }
    list
}

/// How `$06:$4F9A` teaches a skill (`$FFD9`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Learn {
    /// 0: a candidate, taken out of the list.
    Candidate(usize),
    /// 1: the single prerequisite is replaced by its upgrade.
    Upgrade(usize),
    /// 2: every prerequisite is known; the skill needs a free slot.
    Combination,
}

/// `$06:$4F9A`: the first skill id (below `$DA`) the monster does not know
/// and is not excluded (`$C0D8`, filled from the learned list at
/// `$51:$573B`), whose level and HP/MP/ATK/DEF/AGL/INT minima it meets, and
/// which is a candidate or has all of its prerequisites learned.
///
/// The ROM compares level + 1 with the requirement (`$4FB6`) because the
/// level-up states call it before `$51:$5B31` raises the level byte; native
/// level-ups raise the level first, so `level >= requirement` is the same
/// test. Both see the stats from before that level's gains.
pub fn next_skill(
    m: &PartyMonster,
    candidates: &[u8; CANDIDATES],
    exclude: &[usize],
) -> Option<(usize, Learn)> {
    for (id, skill) in SKILLS.iter().enumerate().take(0xda) {
        if m.learned_skills.contains(&id) || exclude.contains(&id) {
            continue;
        }
        if skill.learn_level == 255 || m.level < skill.learn_level {
            continue;
        }
        if !m
            .stats
            .values()
            .iter()
            .zip(skill.minimum_stats)
            .all(|(&have, need)| have >= need)
        {
            continue;
        }
        if let Some(slot) = candidates.iter().position(|&c| usize::from(c) == id) {
            return Some((id, Learn::Candidate(slot)));
        }
        let mut needs = skill
            .prerequisites
            .iter()
            .copied()
            .take_while(|&p| p != 255);
        let Some(first) = needs.next() else {
            continue;
        };
        let rest: Vec<usize> = needs.collect();
        if !std::iter::once(first)
            .chain(rest.iter().copied())
            .all(|p| m.learned_skills.contains(&p))
        {
            continue;
        }
        return Some(if rest.is_empty() {
            (id, Learn::Upgrade(first))
        } else {
            (id, Learn::Combination)
        });
    }
    None
}

/// Repeats [`next_skill`] while a skill fits. Without a free slot the ROM
/// asks which skill to forget; the native port leaves the skill unlearned
/// (and, for a candidate, in the list).
pub fn learn_skills(m: &mut PartyMonster) {
    let mut candidates = m.skill_candidates.unwrap_or_else(|| default_candidates(m));
    let mut skipped = Vec::new();
    let mut changed = false;
    while let Some((id, how)) = next_skill(m, &candidates, &skipped) {
        let free = m.learned_skills.iter().position(|&s| s == 255);
        match (how, free) {
            (Learn::Upgrade(old), _) => {
                if let Some(slot) = m.learned_skills.iter_mut().find(|s| **s == old) {
                    *slot = id;
                }
            }
            (Learn::Candidate(slot), Some(free)) => {
                m.learned_skills[free] = id;
                candidates[slot] = NONE;
            }
            (Learn::Combination, Some(free)) => m.learned_skills[free] = id,
            (_, None) => {
                skipped.push(id);
                continue;
            }
        }
        changed = true;
    }
    if changed {
        m.skill_candidates = Some(candidates);
    }
}

impl PartyMonster {
    /// Roster `+$68` rank `i`, falling back to the species row.
    pub fn resistance(&self, i: usize) -> u8 {
        self.resistances
            .map_or_else(|| species(self.species).resistances[i], |r| r[i])
    }
    pub fn resistance_ranks(&self) -> [u8; 27] {
        self.resistances
            .unwrap_or(species(self.species).resistances)
    }
}

/// One line of breeding dialogue from the ROM text table, with `{subject}`
/// fields filled in order.
pub fn rom_line(id: usize, subjects: &[&str]) -> Vec<String> {
    let Some(text) = ROM_TEXTS.iter().find(|t| t.id == id) else {
        return vec![format!("Missing text {id:03X}")];
    };
    let mut out = text.text.to_string();
    for subject in subjects {
        out = out.replacen("{subject}", subject, 1);
    }
    out.split('\u{c}')
        .map(|page| page.replace("*:", "").trim().to_string())
        .filter(|page| !page.is_empty())
        .collect()
}

impl Game {
    /// `$14:$42BB`: the enemy id's fixed gender (`$4A1D`, 1 = female), or
    /// the species roll when the byte is `$FF`.
    pub fn created_female(&mut self, eid: usize, species: usize) -> bool {
        match CREATED_GENDER.get(eid) {
            Some(&fixed) if fixed != 0xff => fixed == 1,
            _ => self.roll_female(species),
        }
    }
    /// `$14:$4308–$4592`: per-enemy-id fixed nicknames (`$4469`) and ids
    /// created as eggs (`$4586`), applied to story gifts and the starter.
    pub fn apply_created_identity(eid: usize, m: &mut PartyMonster) {
        if let Some((_, name)) = CREATED_NAMES.iter().find(|(id, _)| *id == eid) {
            m.nickname = (*name).to_string();
        }
        if CREATED_EGGS.contains(&eid) {
            m.egg = true;
        }
    }
    /// Party then farm, as `$CAC0` roster indices are used by the menus.
    pub fn roster_len(&self) -> usize {
        self.party.len() + self.reserve.len()
    }
    pub fn roster_get(&self, i: usize) -> Option<&PartyMonster> {
        if i < self.party.len() {
            self.party.get(i)
        } else {
            self.reserve.get(i - self.party.len())
        }
    }
    /// The roster entries the current breeding list offers.
    pub fn breed_choices(&self) -> Vec<usize> {
        use phase::*;
        match self.breed_phase {
            PICK_FIRST | PICK_SECOND => (0..self.roster_len())
                .filter(|&i| {
                    self.roster_get(i).is_some_and(|m| !m.egg)
                        && (self.breed_phase == PICK_FIRST || Some(i) != self.breed_parent_a)
                })
                .collect(),
            PICK_EGG => (0..self.roster_len())
                .filter(|&i| self.roster_get(i).is_some_and(|m| m.egg))
                .collect(),
            SEND_WHICH => (0..self.party.len()).collect(),
            NPC_PICK => (0..self.roster_len())
                .filter(|&i| self.roster_get(i).is_some_and(|m| !m.egg))
                .collect(),
            MENU => (0..MENU_ITEMS.len()).collect(),
            _ => Vec::new(),
        }
    }
    /// Whether the current phase ends with a YES/NO choice.
    pub fn breed_question(&self) -> bool {
        use phase::*;
        matches!(
            self.breed_phase,
            RECORD
                | EGG_OFFER
                | TAKE_ALONG
                | HATCH_OFFER
                | NPC_OFFER
                | NPC_SURE
                | NPC_START
                | NPC_RECORD
        )
    }
    /// Opens the shrine menu ("What can I do for you?", `$6F0`).
    pub fn open_breeding(&mut self, return_scene: Scene) {
        self.scene = Scene::Breeding;
        self.return_scene = return_scene;
        self.breed_parent_a = None;
        self.breed_parent_b = None;
        self.breed_result = None;
        self.breed_egg = None;
        // The script says `$6F0` or, back from a scene, "Anything else?".
        let prompt = if self.story.last_text == 0x6f1 {
            0x6f1
        } else {
            0x6f0
        };
        self.breed_say(phase::MENU, prompt, &[]);
    }
    /// Opened from a story script (menu 6/11), so the cartridge's map 8
    /// scenes and map 9 scripts run between the menus.
    fn shrine_scenes(&self) -> bool {
        self.story.enabled && self.rom_room.is_some()
    }
    /// `$0A:$573E`/`$5D19`, `$04:$654B`: to the altar at map 8 (`$48`,
    /// `$48`); its script 0 picks the scene from `D951`.
    fn warp_to_altar(&mut self, scene: u8) {
        self.scene = Scene::Farm;
        self.breed_phase = phase::MENU;
        self.story.set(0xd951, scene);
        self.queue_rom_warp(8, 0x48 / 16, 0x48 / 16, 0);
    }
    /// `D7CA` + 2k: the altar's monster sprites, species + `$10`.
    fn set_altar_monster(&mut self, k: u16, species: usize) {
        self.story
            .set(0xd7ca + 2 * k, (species as u8).wrapping_add(0x10));
        self.story.set(0xd7cb + 2 * k, 1);
    }
    /// `$04:$64C2` (event `$3A`) and the HATCH EGG path (`$0A:$5CE0`):
    /// hatch farm egg `egg` (`$16:$474A`), its name, plus and gender to `C190` for "X was
    /// born." (`$706`), its sprite to the altar, and the naming that map 9's
    /// script opens afterwards (menu 15) aimed at it.
    pub fn begin_birth(&mut self, egg: usize) {
        let Some(m) = self.reserve.get_mut(egg) else {
            return;
        };
        hatch(m);
        let kind = m.species;
        let label = newborn_label(m);
        self.set_subject_bytes(0xc190, &label);
        self.set_altar_monster(0, kind);
        self.story.set(BREED_EGG_SLOT, egg as u8 + 1);
        self.story.set(
            crate::story::RENAME_SLOT,
            (self.party.len() + egg + 1) as u8,
        );
        self.story.name_edit.clear();
        self.save_game();
    }
    /// "Inside it is a baby X! Costs YG" (`$6FF`) reads the egg's species
    /// from `C1A0` and the fee from `C1B0`. The cartridge keeps them from
    /// the laying; the port's text buffers are used up by each line, so
    /// event `$50` puts them back while egg `CA40` is unhatched.
    pub fn set_egg_subjects(&mut self) {
        let egg = usize::from(self.story.get(BREED_EGG_SLOT)).wrapping_sub(1);
        let Some((kind, plus)) = self
            .reserve
            .get(egg)
            .filter(|m| m.egg)
            .map(|m| (m.species, m.plus))
        else {
            return;
        };
        self.story.set(0xc1a0, 5);
        self.story.set(0xc1a1, kind as u8);
        self.story.set(0xc1b0, 1);
        for (i, &b) in hatch_fee(plus).to_le_bytes()[..3].iter().enumerate() {
            self.story.set(0xc1b1 + i as u16, b);
        }
    }
    /// Menu 11 (`$0A` after "Take X with you now?", `$708`): YES adds the
    /// newborn to the party or asks which member goes to the farm; the
    /// script reads `C83C` = 1 as "sent to the farm" (`$707`).
    pub fn open_take_along(&mut self) {
        let egg = usize::from(self.story.get(BREED_EGG_SLOT)).wrapping_sub(1);
        let Some(name) = self.reserve.get(egg).map(|m| m.display_name().to_string()) else {
            self.story.set(0xc83c, 1);
            return;
        };
        self.scene = Scene::Breeding;
        self.return_scene = Scene::Farm;
        self.breed_egg = Some(egg);
        self.breed_say(phase::TAKE_ALONG, 0x708, &[&name]);
    }
    fn finish_take_along(&mut self, sent: bool) {
        self.story.set(0xc83c, u8::from(sent));
        self.story.set(BREED_EGG_SLOT, 0);
        self.breed_egg = None;
        self.breed_phase = phase::MENU;
        self.scene = Scene::Farm;
    }
    fn breed_say(&mut self, phase: usize, text: usize, subjects: &[&str]) {
        self.breed_phase = phase;
        self.breed_cursor = 0;
        self.breed_page = 0;
        self.breed_pages = rom_line(text, subjects);
    }
    /// A message that returns to `next` once read.
    fn breed_notice(&mut self, next: usize, text: usize, subjects: &[&str]) {
        self.breed_say(phase::NOTICE, text, subjects);
        self.breed_next = next;
    }
    fn breed_menu_again(&mut self) {
        self.breed_parent_a = None;
        self.breed_parent_b = None;
        self.breed_egg = None;
        self.breed_say(phase::MENU, 0x6f1, &[]);
    }
    fn breed_pick(&mut self, phase: usize) {
        let text = if phase == phase::PICK_FIRST {
            0x6f3
        } else {
            0x6f4
        };
        self.breed_say(phase, text, &[]);
    }
    fn close_breeding(&mut self) {
        if self.shrine_scenes() {
            // Menu 6 returns and the script says "Create the ultimate
            // monsters!" (`$6F2`) itself.
            self.scene = Scene::Farm;
            self.breed_phase = phase::MENU;
            return;
        }
        self.battle_message = rom_line(0x6f2, &[]).join(" ");
        self.scene = Scene::Message;
        self.breed_phase = phase::MENU;
    }
    /// Keyboard input for [`Scene::Breeding`].
    pub fn breeding_key(&mut self, confirm: bool, cancel: bool, step: i32) {
        use phase::*;
        if self.breed_page + 1 < self.breed_pages.len() {
            if confirm || cancel {
                self.breed_page += 1;
            }
            return;
        }
        let choices = self.breed_choices();
        let count = if self.breed_question() {
            2
        } else {
            choices.len()
        };
        if step != 0 && count > 0 {
            self.breed_cursor = (self.breed_cursor as i32 + step).rem_euclid(count as i32) as usize;
            return;
        }
        let yes = confirm && self.breed_question() && self.breed_cursor == 0;
        let no = self.breed_question() && (cancel || confirm && self.breed_cursor == 1);
        match self.breed_phase {
            NPC_OFFER | NPC_PICK | NPC_SURE | NPC_START | NPC_RECORD | NPC_DONE => {
                self.npc_breeding_key(confirm, cancel, yes, no, &choices)
            }
            NOTICE if (confirm || cancel) && self.breed_next == NPC_PICK => {
                self.npc_say(NPC_PICK, 2)
            }
            LAID if confirm || cancel => self.warp_to_altar(0),
            BORN if confirm || cancel => self.warp_to_altar(2),
            NOTICE if (confirm || cancel) && self.breed_next == TAKE_ALONG => {
                self.finish_take_along(false)
            }
            NAME if confirm => {
                let name = self.newborn_name();
                // "Take X with you now?"
                self.breed_say(TAKE_ALONG, 0x708, &[&name]);
            }
            NOTICE if confirm || cancel => {
                let next = self.breed_next;
                match next {
                    PICK_FIRST | PICK_SECOND => self.breed_pick(next),
                    _ => self.breed_menu_again(),
                }
            }
            MENU if cancel || confirm && self.breed_cursor == 2 => self.close_breeding(),
            MENU if confirm && self.breed_cursor == 0 => self.breed_pick(PICK_FIRST),
            MENU if confirm => {
                if self.reserve.iter().any(|m| m.egg) {
                    self.breed_say(PICK_EGG, 0x702, &[]);
                } else {
                    // "There's no egg!"
                    self.breed_notice(MENU, 0x703, &[]);
                }
            }
            PICK_FIRST | PICK_SECOND | PICK_EGG | SEND_WHICH if cancel => match self.breed_phase {
                PICK_SECOND => {
                    self.breed_parent_a = None;
                    self.breed_pick(PICK_FIRST);
                }
                SEND_WHICH if self.shrine_scenes() => self.finish_take_along(true),
                SEND_WHICH => self.send_newborn_to_farm(),
                _ => self.breed_menu_again(),
            },
            PICK_FIRST | PICK_SECOND if confirm => {
                if let Some(&i) = choices.get(self.breed_cursor) {
                    self.choose_parent(i);
                }
            }
            PICK_EGG if confirm => {
                if let Some(&i) = choices.get(self.breed_cursor) {
                    self.breed_egg = Some(i - self.party.len());
                    let plus = self.roster_get(i).map_or(0, |m| m.plus);
                    let fee = hatch_fee(plus).to_string();
                    self.breed_say(HATCH_OFFER, 0x704, &[&fee]);
                }
            }
            SEND_WHICH if confirm => {
                if let (Some(egg), Some(&slot)) = (self.breed_egg, choices.get(self.breed_cursor)) {
                    std::mem::swap(&mut self.party[slot], &mut self.reserve[egg]);
                    let name = self.reserve[egg].display_name().to_string();
                    self.after_party_change();
                    let next = if self.shrine_scenes() {
                        TAKE_ALONG
                    } else {
                        MENU
                    };
                    self.breed_notice(next, 0x70b, &[&name]);
                }
            }
            RECORD if yes => self.lay_egg(),
            RECORD if no => self.breed_menu_again(),
            EGG_OFFER | HATCH_OFFER if yes => self.pay_and_hatch(),
            // "Then I'll send the egg to the farm!"
            EGG_OFFER if no => self.breed_notice(MENU, 0x701, &[]),
            HATCH_OFFER if no => self.breed_menu_again(),
            TAKE_ALONG if yes => {
                let Some(egg) = self.breed_egg else {
                    return self.breed_menu_again();
                };
                if self.party.len() < PARTY_LIMIT {
                    let m = self.reserve.remove(egg);
                    self.party.push(m);
                    self.after_party_change();
                    if self.shrine_scenes() {
                        return self.finish_take_along(false);
                    }
                    self.breed_menu_again();
                } else {
                    // "Send which one to the farm?"
                    self.breed_say(SEND_WHICH, 0x709, &[]);
                }
            }
            TAKE_ALONG if no && self.shrine_scenes() => self.finish_take_along(true),
            TAKE_ALONG if no => self.send_newborn_to_farm(),
            _ => {}
        }
    }
    /// Types into the newborn's name, four letters like `$09:$6540`;
    /// `None` deletes the last one. An empty name keeps the species name.
    pub fn type_breed_name(&mut self, letter: Option<char>) {
        if self.breed_phase != phase::NAME {
            return;
        }
        let Some(m) = self.breed_egg.and_then(|i| self.reserve.get_mut(i)) else {
            return;
        };
        match letter {
            Some(c) if m.nickname.len() < 4 && c.is_ascii_alphabetic() => {
                m.nickname.push(c.to_ascii_uppercase());
            }
            Some(_) => {}
            None => {
                m.nickname.pop();
            }
        }
    }
    fn newborn_name(&self) -> String {
        self.breed_egg
            .and_then(|i| self.reserve.get(i))
            .map(|m| m.display_name().to_string())
            .unwrap_or_default()
    }
    fn send_newborn_to_farm(&mut self) {
        let name = self
            .breed_egg
            .and_then(|i| self.reserve.get(i))
            .map(|m| m.display_name().to_string())
            .unwrap_or_default();
        // "I'll send X to the farm."
        self.breed_notice(phase::MENU, 0x707, &[&name]);
    }
    fn after_party_change(&mut self) {
        self.active_index = self.active_index.min(self.party.len().saturating_sub(1));
        self.party_choice = self.active_index;
        self.save_game();
    }
    /// `$0A` parent checks: level 10 (`$505F`), the party may not be left
    /// empty (`$5070`/`$53A7`, text `$6F6`), and the second parent must be
    /// the other gender (`$6F8`).
    fn choose_parent(&mut self, i: usize) {
        use phase::*;
        let Some(m) = self.roster_get(i).map(|m| (m.level, m.female, m.species)) else {
            return;
        };
        let (level, female, mother) = m;
        let phase = self.breed_phase;
        if level < BREED_MIN_LEVEL {
            return self.breed_notice(phase, 0x6f7, &[]);
        }
        let in_party = |j: Option<usize>| j.is_some_and(|j| j < self.party.len());
        let leaving = usize::from(i < self.party.len())
            + usize::from(phase == PICK_SECOND && in_party(self.breed_parent_a));
        if leaving >= self.party.len() && i < self.party.len() {
            return self.breed_notice(phase, 0x6f6, &[]);
        }
        if phase == PICK_FIRST {
            self.breed_parent_a = Some(i);
            return self.breed_pick(PICK_SECOND);
        }
        let Some((father, a_female)) = self
            .breed_parent_a
            .and_then(|a| self.roster_get(a))
            .map(|a| (a.species, a.female))
        else {
            return self.breed_pick(PICK_FIRST);
        };
        if a_female == female {
            return self.breed_notice(PICK_SECOND, 0x6f8, &[]);
        }
        self.breed_parent_b = Some(i);
        let (id, plus) = self.resolve_breeding(father, mother);
        self.breed_result = Some(id);
        self.breed_plus = plus;
        // "I bet X will be born! ... You've had that monster before?!" or
        // "Hmm. Seems like a new monster?!", then "Can I record this joyful
        // event?" (`$6FB`).
        let mut pages = if self.caught_species.get(id).copied().unwrap_or(false) {
            rom_line(0x6f9, &[species(id).name])
        } else {
            rom_line(0x6fa, &[])
        };
        pages.extend(rom_line(0x6fb, &[]));
        self.breed_phase = RECORD;
        self.breed_cursor = 0;
        self.breed_page = 0;
        self.breed_pages = pages;
    }
    /// `$16:$4653` then `$456E` for the chosen parents.
    pub fn resolve_breeding(&self, p1: usize, p2: usize) -> (usize, i32) {
        let get = |i: Option<usize>| i.and_then(|i| self.roster_get(i));
        let (Some(a), Some(b)) = (get(self.breed_parent_a), get(self.breed_parent_b)) else {
            return resolve(p1, p2, 1);
        };
        resolve(p1, p2, offspring_plus(a.plus, b.plus, a.level, b.level))
    }
    /// `$16:$4015`: builds the egg in a free farm slot and removes both
    /// parents ("OK! Wait overnight." `$6FC`, "X & Y disappeared." `$6FD`),
    /// then offers to hatch it (`$6FF`).
    fn lay_egg(&mut self) {
        let (Some(a), Some(b), Some(result)) =
            (self.breed_parent_a, self.breed_parent_b, self.breed_result)
        else {
            return self.breed_menu_again();
        };
        let (Some(pa), Some(pb)) = (self.roster_get(a).cloned(), self.roster_get(b).cloned())
        else {
            return self.breed_menu_again();
        };
        let child = self.build_offspring(&pa, &pb, result, self.breed_plus, 0);
        let mut roster = std::mem::take(&mut self.party);
        let party_len = roster.len();
        roster.append(&mut self.reserve);
        let mut kept = Vec::new();
        for (i, m) in roster.into_iter().enumerate() {
            if i != a && i != b {
                kept.push((i < party_len, m));
            }
        }
        for (in_party, m) in kept {
            if in_party {
                self.party.push(m);
            } else {
                self.reserve.push(m);
            }
        }
        self.reserve.push(child);
        self.breed_egg = Some(self.reserve.len() - 1);
        self.breed_parent_a = None;
        self.breed_parent_b = None;
        self.after_party_change();
        let fee = hatch_fee(self.breed_plus).to_string();
        if self.shrine_scenes() {
            // `$0A:$565F`: "OK! Wait overnight.", the parents' names to
            // `C180`/`C190` (`$6FD`) and their sprites to the altar.
            self.set_subject_text(0xc180, pa.display_name());
            self.set_subject_text(0xc190, pb.display_name());
            self.set_altar_monster(0, pa.species);
            self.set_altar_monster(1, pb.species);
            let egg = self.reserve.len() - 1;
            self.story.set(BREED_EGG_SLOT, egg as u8 + 1);
            return self.breed_say(phase::LAID, 0x6fc, &[]);
        }
        let mut pages = rom_line(0x6fc, &[]);
        pages.extend(rom_line(0x6fd, &[pa.display_name(), pb.display_name()]));
        pages.extend(rom_line(0x6ff, &[species(result).name, &fee]));
        self.breed_phase = phase::EGG_OFFER;
        self.breed_cursor = 0;
        self.breed_page = 0;
        self.breed_pages = pages;
    }
    /// `$16:$4015`: the offspring record.
    pub fn build_offspring(
        &mut self,
        a: &PartyMonster,
        b: &PartyMonster,
        result: usize,
        plus: i32,
        foreign: u8,
    ) -> PartyMonster {
        // `$4238` stores the male parent first.
        let (father, mother) = if a.female { (b, a) } else { (a, b) };
        let plus = plus.clamp(0, 99);
        let values: Vec<i32> = (0..6)
            .map(|i| inherited_stat(a.stats.values()[i], b.stats.values()[i], foreign))
            .collect();
        let stats = Stats::from_values(values.try_into().unwrap_or([1; 6]));
        let mut tendencies = [0x80; 4];
        for (i, t) in tendencies.iter_mut().enumerate() {
            *t = inherited_tendency(a.tendencies[i], b.tendencies[i]);
        }
        let rng = &mut self.rng;
        let resistances = inherit_resistances(
            species(result).resistances,
            a.resistance_ranks(),
            b.resistance_ranks(),
            plus,
            || rng.word(),
        );
        let female = self.roll_female(result);
        // `$4092` records the species as owned when the egg is made.
        if let Some(seen) = self.caught_species.get_mut(result) {
            *seen = true;
        }
        PartyMonster {
            species: result,
            level: 1,
            stats,
            hp: stats.hp,
            mp: stats.mp,
            plus,
            // `$40B4`: species cap + 2 × plus, within 2..99.
            max_level: (species(result).level_cap + 2 * plus).clamp(2, 99),
            female,
            tendencies,
            wild: 0,
            skill_candidates: Some(offspring_candidates(result, father, mother)),
            resistances: Some(resistances),
            egg: true,
            parents: [father.species.min(254) as u8, mother.species.min(254) as u8],
            ..PartyMonster::default()
        }
    }
    /// Menu 5 (`$0A:$442D`): an NPC offers their monster, the enemy id op
    /// `$42` left at `$C8F7`, created in the temporary slot `$15` by
    /// `$14:$40B4`. Texts are `base + n`: 1 offer, 2 pick, 3 too low a
    /// level, 4 no party left, 5 sure?, 6 start?, 7 journal, 8 begin,
    /// 9 egg to the farm.
    pub fn open_npc_breeding(&mut self, eid: usize, base: usize) {
        let Some(mut partner) = self.create_recruit(eid) else {
            return;
        };
        Self::apply_created_identity(eid, &mut partner);
        self.scene = Scene::Breeding;
        self.return_scene = Scene::Farm;
        self.breed_partner = Some(partner);
        self.breed_base = base;
        self.breed_parent_a = None;
        self.breed_egg = None;
        self.npc_say(phase::NPC_OFFER, 1);
    }
    fn npc_say(&mut self, phase: usize, index: usize) {
        let name = self
            .breed_partner
            .as_ref()
            .map_or("", |m| species(m.species).name);
        self.breed_say(phase, self.breed_base + index, &[name]);
    }
    /// Back to the field; the script continues after the menu op.
    fn npc_close(&mut self) {
        self.breed_partner = None;
        self.breed_parent_a = None;
        self.breed_phase = phase::MENU;
        self.scene = Scene::Farm;
    }
    /// `$0A:$4AD3`: after the egg the talk script is dropped (`D8D7` = 0)
    /// and Terry warps to map 8 at (`$48`, `$48`) with `D951` = 4. Map 8's
    /// script 0 plays the egg scene (`$0D:$587A`, then `$58E0` with
    /// `D951` = 5), sets `D951` to `$F2` and warps back with `$43`, where
    /// map script 0 of maps 6, 30 and 31 runs event `$44`.
    fn npc_bred_close(&mut self) {
        self.npc_close();
        self.story.set(0xd951, 4);
        self.queue_rom_warp(8, 0x48 / 16, 0x48 / 16, 0);
    }
    fn npc_breeding_key(
        &mut self,
        confirm: bool,
        cancel: bool,
        yes: bool,
        no: bool,
        choices: &[usize],
    ) {
        use phase::*;
        match self.breed_phase {
            NPC_OFFER if yes => self.npc_say(NPC_PICK, 2),
            NPC_OFFER | NPC_START if no => self.npc_close(),
            NPC_PICK if cancel => self.npc_close(),
            NPC_PICK if confirm => {
                let Some(&i) = choices.get(self.breed_cursor) else {
                    return;
                };
                // `$48CF`: level 10+; `$48EA`: not the last party member.
                if self.roster_get(i).map_or(0, |m| m.level) < BREED_MIN_LEVEL {
                    return self.breed_notice(NPC_PICK, self.breed_base + 3, &[]);
                }
                if i < self.party.len() && self.party.len() == 1 {
                    return self.breed_notice(NPC_PICK, self.breed_base + 4, &[]);
                }
                self.breed_parent_a = Some(i);
                self.npc_say(NPC_SURE, 5);
            }
            NPC_SURE if yes => self.npc_say(NPC_START, 6),
            NPC_SURE if no => self.npc_say(NPC_PICK, 2),
            NPC_START if yes => self.npc_say(NPC_RECORD, 7),
            // The journal answer only decides whether the result is
            // recorded; the ceremony goes ahead either way.
            NPC_RECORD if yes || no => {
                self.lay_npc_egg();
                let pages = rom_line(self.breed_base + 8, &[]);
                self.breed_phase = NPC_DONE;
                self.breed_cursor = 0;
                self.breed_page = 0;
                self.breed_pages = pages;
            }
            NPC_DONE if confirm || cancel => self.npc_bred_close(),
            _ => {}
        }
    }
    /// `$0A:$4A3A–$4A8D`: the player's monster leaves the roster, the NPC's
    /// takes the other gender (`$4A6A`), and `$16:$4015` lays the egg at the
    /// farm. The NPC's master name makes it one foreign ancestor (`$4313`).
    fn lay_npc_egg(&mut self) {
        let (Some(i), Some(mut partner)) = (self.breed_parent_a, self.breed_partner.clone()) else {
            return;
        };
        let Some(own) = self.roster_get(i).cloned() else {
            return;
        };
        partner.female = !own.female;
        let plus = offspring_plus(own.plus, partner.plus, own.level, partner.level);
        let (result, plus) = resolve(own.species, partner.species, plus);
        let egg = self.build_offspring(&own, &partner, result, plus, 1);
        // `$0A:$4A2F`/`$4A7D`: both parents on the altar.
        self.set_altar_monster(0, own.species);
        self.set_altar_monster(1, partner.species);
        if i < self.party.len() {
            self.party.remove(i);
        } else {
            self.reserve.remove(i - self.party.len());
        }
        self.reserve.push(egg);
        self.after_party_change();
    }
    /// Event `$60` charges the fee, then event `$3A` (`$04:$64C2` →
    /// `$16:$474A`) hatches: WLD 0, the egg flag cleared ("OK! Wait
    /// overnight." `$705`, "X was born." `$706`), and "Take X with you now?"
    /// (`$708`).
    fn pay_and_hatch(&mut self) {
        let Some(egg) = self.breed_egg.filter(|&i| i < self.reserve.len()) else {
            return self.breed_menu_again();
        };
        let fee = hatch_fee(self.reserve[egg].plus);
        if self.gold() < fee {
            // "Oh, you don't have enough money." (`$70E`); the egg stays.
            return self.breed_notice(phase::MENU, 0x70e, &[]);
        }
        self.set_gold(self.gold() - fee);
        if self.shrine_scenes() {
            // `$0A:$5C64`: "OK! Wait overnight." (`$705`), then the birth.
            self.begin_birth(egg);
            return self.breed_say(phase::BORN, 0x705, &[]);
        }
        hatch(&mut self.reserve[egg]);
        let label: String = newborn_label(&self.reserve[egg])
            .into_iter()
            .map(|b| match b {
                0xa7 => '♂',
                0xa8 => '♀',
                b => char::from(b),
            })
            .collect();
        let mut pages = rom_line(0x705, &[]);
        // "X was born. Give it a name." then the four-letter entry.
        pages.extend(rom_line(0x706, &[&label]));
        self.save_game();
        self.breed_phase = phase::NAME;
        self.breed_cursor = 0;
        self.breed_page = 0;
        self.breed_pages = pages;
    }
    /// Instant breeding for scripted callers and tests: lays the egg for the
    /// selected parents and hatches it without a fee, returning the newborn's
    /// farm index.
    pub fn complete_breeding(&mut self) -> Option<usize> {
        self.breed_result?;
        self.lay_egg();
        let egg = self.breed_egg?;
        hatch(&mut self.reserve[egg]);
        self.breed_menu_again();
        Some(egg)
    }
}

/// The newborn as "X was born." names it in `C190` (`$04:$64D7`-`$6506`,
/// `$0A:$5CA2`-`$5CD4`): the species, then `+` and the plus when it is not
/// 0 (`$6583`, digits from `$09A4` without leading zeros), then the gender
/// glyph `$A7` + bit 0 of `+$CC` (`$6598`: `$A7` ♂, `$A8` ♀).
pub fn newborn_label(m: &PartyMonster) -> Vec<u8> {
    let mut label = species(m.species).name.as_bytes().to_vec();
    if m.plus != 0 {
        label.push(b'+');
        label.extend(m.plus.clamp(0, 255).to_string().bytes());
    }
    label.push(0xa7 + u8::from(m.female));
    label
}

/// `$16:$474A`: clears the egg flag and WLD; the candidate rebuild there
/// re-adds the same lines, so only the native learner runs afterwards.
pub fn hatch(m: &mut PartyMonster) {
    m.egg = false;
    m.wild = 0;
    m.hp = m.stats.hp;
    m.mp = m.stats.mp;
    m.learn_eligible_skills();
}
