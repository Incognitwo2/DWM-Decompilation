//! Battle skills outside the generic damage/status/heal paths: self states,
//! reflection, redirection, revival, MP theft, summons, Chance and the boss
//! specials it can pick. Both sides share one implementation through `Who`.
//! ROM evidence and the remaining approximations are listed in
//! `docs/ROM_RESEARCH.md` ("Special skills").
#![forbid(unsafe_code)]
use crate::battle::{announcement, critical_line, damage_line, knockout_line, rom_line, rom_text};
use crate::{combat_rules as rules, data::*, game::*};

/// A battler: a party index or an opposing formation slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Party(usize),
    Enemy(usize),
}
use Who::{Enemy, Party};

/// Skills resolved by [`Game::special_skill`] instead of the generic paths.
pub fn is_special(id: usize) -> bool {
    matches!(
        id,
        0x14 | 0x1a
            | 0x1b
            | 0x27
            | 0x28
            | 0x29
            | 0x32
            | 0x39
            | 0x3c
            | 0x3e
            | 0x41
            | 0x42
            | 0x43
            | 0x52
            | 0x53
            | 0x54
            | 0x57
            | 0x66
            | 0x70
            | 0x74..=0x77
            | 0x7a
            | 0x7f..=0x8c
            | 0x8f
            | 0x91
            | 0x92
            | 0x95
            | 0x96
            | 0xa2..=0xaf
            | 0xd5
            | 0xdb
    )
}
/// Breaths (`$DCFD` bit 4) that TailWind and SuckAll answer (`$53:$5458`).
pub fn is_breath(id: usize) -> bool {
    SKILLS[id].flags7 & 0x10 != 0 && id != 0x43 && id != 0x8f
}
/// DanceShut (`$DB03` bit 6) and MouthShut (bit 7) block dances and breaths
/// (`$53:$48AF-$48DE`, messages `$21`/`$20`).
/// The message a shut dance (`$21`) or a bound mouth (`$20`) shows instead
/// of the skill.
pub fn shut_message(w: Wards, id: usize) -> Option<u8> {
    let s = SKILLS[id];
    if w.has(ST_DANCE_SHUT) && s.flags7 & 0x20 != 0 {
        Some(0x21)
    } else if w.has(ST_MOUTH_SHUT) && s.flags7 & 0x10 != 0 {
        Some(0x20)
    } else {
        None
    }
}
const CALLS: [&str; 4] = ["Tatsu", "Diago", "Samsi", "Bazoo"];
const DRAGON_FOLLOW_UPS: [usize; 4] = [0x3a, 0x5e, 0x62, 0x80];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Reaction {
    None,
    Reflected,
    Absorbed,
}

impl Game {
    pub fn special_battle(&self) -> bool {
        self.boss_encounter || self.arena_battle()
    }
    // ----- battler accessors ------------------------------------------------
    pub fn who_hp(&self, w: Who) -> i32 {
        match w {
            Party(i) => self.party[i].hp,
            Enemy(s) => self.opponent(s).hp,
        }
    }
    pub fn set_who_hp(&mut self, w: Who, hp: i32) {
        let hp = hp.clamp(0, self.who_max_hp(w).max(self.who_hp(w)));
        match w {
            Party(i) => self.party[i].hp = hp,
            Enemy(s) => {
                self.select_opponent(s);
                self.enemy_hp = hp;
            }
        }
    }
    /// INT, copied into `$DC13` at battle start (`$51:$45C8`).
    pub fn who_intelligence(&self, w: Who) -> i32 {
        match w {
            Party(i) => self.party[i].stats.intelligence,
            Enemy(s) => ENEMIES[self.opponent(s).id].stats.intelligence,
        }
    }
    fn who_max_hp(&self, w: Who) -> i32 {
        match w {
            Party(i) => self.party[i].stats.hp,
            Enemy(s) => ENEMIES[self.opponent(s).id].stats.hp.max(1),
        }
    }
    pub(crate) fn who_mp(&self, w: Who) -> i32 {
        match w {
            Party(i) => self.party[i].mp,
            Enemy(s) => self.opponent(s).mp,
        }
    }
    fn who_max_mp(&self, w: Who) -> i32 {
        match w {
            Party(i) => self.party[i].stats.mp,
            Enemy(s) => ENEMIES[self.opponent(s).id].stats.mp,
        }
    }
    pub(crate) fn set_who_mp(&mut self, w: Who, mp: i32) {
        let mp = mp.clamp(0, self.who_max_mp(w).max(0));
        match w {
            Party(i) => self.party[i].mp = mp,
            Enemy(s) => {
                self.select_opponent(s);
                self.enemy_mp = mp;
            }
        }
    }
    fn who_level(&self, w: Who) -> i32 {
        match w {
            Party(i) => self.party[i].level,
            Enemy(s) => ENEMIES[self.opponent(s).id].level,
        }
    }
    pub fn who_species(&self, w: Who) -> usize {
        match w {
            Party(i) => self.party[i].species,
            Enemy(s) => ENEMIES[self.opponent(s).id].species_id,
        }
    }
    pub fn who_name(&self, w: Who) -> String {
        match w {
            Party(i) => String::from(self.party[i].display_name()),
            Enemy(_) => String::from(species(self.who_species(w)).name),
        }
    }
    pub fn who_wards(&self, w: Who) -> Wards {
        match w {
            Party(i) => self.party[i].wards,
            Enemy(s) => self.opponent(s).wards,
        }
    }
    pub fn set_who_wards(&mut self, w: Who, wards: Wards) {
        match w {
            Party(i) => self.party[i].wards = wards,
            Enemy(s) => {
                self.select_opponent(s);
                self.enemy_wards = wards;
            }
        }
    }
    fn update_wards(&mut self, w: Who, f: impl FnOnce(&mut Wards)) {
        let mut wards = self.who_wards(w);
        f(&mut wards);
        self.set_who_wards(w, wards);
    }
    pub fn who_ailments(&self, w: Who) -> Ailments {
        match w {
            Party(i) => self.party[i].ailments,
            Enemy(s) => self.opponent(s).ailments,
        }
    }
    pub(crate) fn set_who_ailments(&mut self, w: Who, ailments: Ailments) {
        match w {
            Party(i) => self.party[i].ailments = ailments,
            Enemy(s) => {
                self.select_opponent(s);
                self.enemy_ailments = ailments;
            }
        }
    }
    pub(crate) fn update_ailments(&mut self, w: Who, f: impl FnOnce(&mut Ailments)) {
        let mut a = self.who_ailments(w);
        f(&mut a);
        self.set_who_ailments(w, a);
    }
    pub(crate) fn who_base(&self, w: Who) -> Stats {
        match w {
            Party(i) => self.party[i].stats,
            Enemy(s) => ENEMIES[self.opponent(s).id].stats,
        }
    }
    pub(crate) fn who_defense_agility(&self, w: Who) -> (i32, i32) {
        match w {
            Party(i) => (self.party[i].defense(), self.party[i].agility()),
            Enemy(s) => {
                let o = self.opponent(s);
                let base = ENEMIES[o.id].stats;
                (
                    if o.battle_defense < 0 {
                        base.defense
                    } else {
                        o.battle_defense
                    },
                    if o.battle_agility < 0 {
                        base.agility
                    } else {
                        o.battle_agility
                    },
                )
            }
        }
    }
    fn set_who_defense_agility(&mut self, w: Who, defense: i32, agility: i32) {
        match w {
            Party(i) => {
                self.party[i].battle_defense = defense;
                self.party[i].battle_agility = agility;
            }
            Enemy(s) => {
                self.select_opponent(s);
                self.enemy_battle_defense = defense;
                self.enemy_battle_agility = agility;
            }
        }
    }
    /// `$DB05` bits 6 (MagicWall) and 7 (EerieLite) for the resistance ladders.
    pub fn who_db05(&self, w: Who) -> u8 {
        let wards = self.who_wards(w);
        u8::from(wards.magic_wall) << 6 | u8::from(wards.has(ST_EERIE)) << 7
    }
    fn rank(&self, w: Who, status_id: u8) -> u8 {
        if (1..=27).contains(&status_id) {
            let ranks = match w {
                Party(i) => self.party[i].resistance_ranks(),
                Enemy(_) => species(self.who_species(w)).resistances,
            };
            ranks[status_id as usize - 1].min(3)
        } else {
            0
        }
    }
    /// Handler damage of `id` against `w` after its resistance ladder.
    pub fn skill_damage_vs(&self, id: usize, damage: i32, w: Who) -> i32 {
        rules::skill_resist(
            id,
            damage.max(0),
            self.rank(w, SKILLS[id].status_id),
            self.who_db05(w),
        )
    }
    /// The party Call's monster ([`Game::called_guest`]): the last entry.
    pub fn guest_index(&self) -> Option<usize> {
        (self.called_guest && !self.party.is_empty()).then(|| self.party.len() - 1)
    }
    /// The party without the called monster.
    pub fn members(&self) -> usize {
        self.party.len() - usize::from(self.guest_index().is_some())
    }
    /// `$52:$6648` → `$51` entries 5-8 build the called monster in the
    /// caller's slot 3 from fixed values: enemy rows 344-347's stats and
    /// skills, every tendency `$FA` (`$DC44`) and `$DD03` = `$FF`, so it
    /// takes no orders. BazooCall writes 700 HP but 444 max HP (`$51:$512D`).
    fn call_guest(&mut self, row: usize) {
        self.dismiss_guest();
        let mut guest = PartyMonster::from_enemy(row);
        guest.tendencies = [0xfa; 4];
        guest.wild = 0;
        if species(guest.species).name == "Bazoo" {
            guest.stats.hp = 444;
        }
        guest.reset_battle();
        guest.battle_defense = -1;
        guest.battle_agility = -1;
        self.party.push(guest);
        self.called_guest = true;
        // It joins after the round's orders and keys (`$DD13` stays 0), so
        // it first acts in the next round.
        self.round_acted |= 1 << (self.party.len() - 1);
    }
    /// Sends the called monster away: a dispel (`$53:$650C`) or the end of
    /// the battle.
    pub fn dismiss_guest(&mut self) {
        if self.guest_index().is_some() {
            self.party.pop();
        }
        self.called_guest = false;
        let last = self.party.len().saturating_sub(1);
        self.active_index = self.active_index.min(last);
        self.party_choice = self.party_choice.min(last);
    }
    /// Living battlers on `w`'s side, including `w`.
    pub fn allies_of(&self, w: Who) -> Vec<Who> {
        match w {
            Party(_) => (0..self.party.len())
                .filter(|&i| self.party[i].hp > 0)
                .map(Party)
                .collect(),
            Enemy(_) => self.living_opponents().into_iter().map(Enemy).collect(),
        }
    }
    fn all_of(&self, w: Who) -> Vec<Who> {
        match w {
            Party(_) => (0..self.party.len()).map(Party).collect(),
            Enemy(_) => (0..self.opponent_count()).map(Enemy).collect(),
        }
    }
    pub fn foes_of(&self, w: Who) -> Vec<Who> {
        self.allies_of(match w {
            Party(_) => Enemy(0),
            Enemy(_) => Party(0),
        })
    }
    fn opposed(a: Who, b: Who) -> bool {
        matches!((a, b), (Party(_), Enemy(_)) | (Enemy(_), Party(_)))
    }
    fn power(&mut self, actor: Who, id: usize) -> i32 {
        let s = SKILLS[id];
        match actor {
            Party(_) => rules::skill_power(s.party_min, s.party_range, self.rng.byte()),
            Enemy(_) => rules::skill_power(s.enemy_min, s.enemy_range, self.rng.byte()),
        }
    }
    fn damage(&mut self, target: Who, amount: i32, result: &mut String) {
        let hp = self.who_hp(target);
        self.set_who_hp(target, hp - amount.max(0));
        let name = self.who_name(target);
        let party = matches!(target, Party(_));
        result.push_str(&damage_line(&name, amount.max(0), party));
        if self.who_hp(target) == 0 {
            result.push_str(&knockout_line(&name, party));
        }
    }
    /// `$53:$5F29`: a damaging hit may wake (`$DB`) or unconfuse (`$DC`).
    pub fn struck(&mut self, target: Who, id: usize, result: &mut String) {
        let before = self.who_ailments(target);
        if self.who_hp(target) == 0 || !before.has(Ailments::ASLEEP | Ailments::CONFUSED) {
            return;
        }
        let byte = self.rng.byte();
        if rules::hit_snaps_status(
            SKILLS[id].flags9,
            matches!(target, Enemy(_)) && !self.arena_link(),
            byte,
        ) {
            // `& $63`: sleep, its counter and confusion all clear.
            self.update_ailments(target, |a| {
                a.wake();
                a.clear(Ailments::CONFUSED);
            });
            let name = self.who_name(target);
            result.push_str(&crate::battle::rom_line(
                if before.asleep() { 0xdb } else { 0xdc },
                &name,
            ));
        }
    }
    /// Link battles (`$C86C`) are not modelled natively.
    fn arena_link(&self) -> bool {
        false
    }
    fn iron_stops(&self, actor: Who, target: Who, id: usize, result: &mut String) -> bool {
        if Self::opposed(actor, target)
            && rules::iron_blocks(self.who_wards(target).iron, id, SKILLS[id].flags8, true)
        {
            result.push_str(&rom_line(0xba, &self.who_name(target)));
            return true;
        }
        false
    }

    // ----- shared strikes -----------------------------------------------------
    /// A physical strike of `id` from `actor` on `target`, through the side's
    /// usual hit routine; same-side strikes (Dodge redirects) use plain damage.
    pub fn who_strike(&mut self, actor: Who, target: Who, id: usize, result: &mut String) {
        let hit = match (actor, target) {
            (Party(a), Enemy(s)) => {
                self.select_opponent(s);
                let hit = self.party_physical_hit(a, id);
                result.push_str(&self.party_counter_text(a, hit));
                hit
            }
            (Enemy(s), Party(t)) => {
                self.select_opponent(s);
                let hit = self.enemy_physical_hit(t, id);
                result.push_str(&self.enemy_counter_text(t, hit));
                hit
            }
            _ => self.same_side_hit(actor, target, id),
        };
        if hit.critical {
            result.push_str(&critical_line());
        }
        if hit.iron {
            result.push_str(&rom_line(0xba, &self.who_name(target)));
        } else if hit.dodged {
        } else if hit.damage == 0 {
            let party = matches!(target, Party(_));
            result.push_str(&damage_line(&self.who_name(target), 0, party));
        } else {
            self.damage(target, hit.damage, result);
            self.struck(target, id, result);
        }
    }
    /// Spell/breath damage of `id` cast by `actor` (reflections, BeDragon).
    fn cast_damage(&mut self, actor: Who, target: Who, id: usize, result: &mut String) {
        if self.iron_stops(actor, target, id, result) {
            return;
        }
        let s = SKILLS[id];
        let raw = self.power(actor, id);
        let mut amount = self.skill_damage_vs(id, raw, target);
        let wards = self.who_wards(target);
        amount = rules::barrier_damage(amount.max(0), wards.barrier, id);
        amount = rules::guarded_damage(amount, wards.guard, s.flags7, false);
        self.damage(target, amount, result);
    }
    /// Status or stat skill of `id` landing on `target`.
    fn who_affect(&mut self, target: Who, id: usize, result: &mut String) {
        match target {
            Party(i) => {
                self.affect_party(i, id, result);
                let m = &mut self.party[i];
                if m.ailments.has(Ailments::DOOMED) {
                    m.ailments.clear(Ailments::DOOMED);
                    m.hp = 0;
                }
            }
            Enemy(s) => {
                self.select_opponent(s);
                self.affect_enemy(id, result);
                if self.enemy_ailments.has(Ailments::DOOMED) {
                    self.enemy_ailments.clear(Ailments::DOOMED);
                    self.enemy_hp = 0;
                }
            }
        }
    }
    /// Apply an offensive skill to one target with its usual effect.
    fn who_use_on(&mut self, actor: Who, target: Who, id: usize, result: &mut String) {
        let s = SKILLS[id];
        if is_special(id) {
            self.special_skill(id, actor, target, result);
        } else if s.category >> 4 == 1
            && s.party_min == 0
            && s.enemy_min == 0
            && s.damage_class != 3
        {
            self.who_strike(actor, target, id, result);
        } else if s.party_min > 0 || s.enemy_min > 0 {
            self.cast_damage(actor, target, id, result);
        } else {
            self.who_affect(target, id, result);
        }
    }

    // ----- reactions ------------------------------------------------------------
    /// Cover/Guardian (`$DB08` bit 4, message `$80`) and Dodge (`$53:$5091`)
    /// for a physical strike. Returns the battler that actually takes it.
    pub fn redirect_strike(
        &mut self,
        attacker: Who,
        target: Who,
        id: usize,
        result: &mut String,
    ) -> Who {
        if SKILLS[id].flags7 & 0x80 == 0 || !Self::opposed(attacker, target) {
            return target;
        }
        let mut target = target;
        let cover = self.who_wards(target).cover;
        if cover != 0 {
            let coverer = match target {
                Party(_) => Party(usize::from(cover - 1)),
                Enemy(_) => Enemy(usize::from(cover - 1)),
            };
            if coverer != target && self.allies_of(target).contains(&coverer) {
                // `$53:$5531`: `$80` with the coverer in `C180`, the target in `C190`.
                let (coverer_name, target_name) = (self.who_name(coverer), self.who_name(target));
                result.push(' ');
                result.push_str(&rom_text(0x80, &coverer_name, &target_name, ""));
                target = coverer;
            }
        }
        let counter = match target {
            Party(i) => {
                self.party_round_flags.get(i).copied().unwrap_or(0) & rules::ROUND_DODGE_COUNTER
                    != 0
            }
            Enemy(_) => false,
        };
        // `$5098`: only a free dodger (`$2F76`) dodges.
        if !self.who_wards(target).has(ST_DODGE) && !counter || !self.rom_free(target) {
            return target;
        }
        let global = |w: Who| match w {
            Party(i) => i as u8,
            Enemy(s) => 4 + s as u8,
        };
        let living: Vec<u8> = self
            .allies_of(Party(0))
            .into_iter()
            .chain(self.allies_of(Enemy(0)))
            // `$53:$5192`: an airborne monster cannot take the redirect.
            .filter(|&w| !self.who_wards(w).airborne())
            .map(global)
            .collect();
        // The check runs after the strike's step word (`$5421`) and before
        // its accuracy roll, on one `$4E33` word (`$C899`, `$C89A`). Landing
        // back on the dodger reruns it on a fresh word (`$514C` -> `$5091`).
        self.rng.word();
        self.step_drawn = true;
        let name = self.who_name(target);
        let me = global(target);
        loop {
            let word = self.rng.word();
            let (byte, rand) = (word as u8, (word >> 8) as u8);
            match rules::dodge_redirect(me, byte, rand, counter, |s| living.contains(&s)) {
                None => {
                    result.push_str(&format!(" {}", rom_text(0x7f, "", "", &name)));
                    return target;
                }
                Some(slot) if slot == me => continue,
                Some(slot) => {
                    result.push_str(&format!(" {}", rom_text(0x7e, "", "", &name)));
                    return if slot < 4 {
                        Party(usize::from(slot))
                    } else {
                        Enemy(usize::from(slot - 4))
                    };
                }
            }
        }
    }
    /// SuckAll, TailWind, MagicBack/Bounce and TakeMagic for a skill aimed at
    /// `target` (`$53:$547D`, `$53:$55CA`, `$53:$5458`).
    pub fn skill_reaction(
        &mut self,
        caster: Who,
        target: Who,
        id: usize,
        result: &mut String,
    ) -> Reaction {
        if self.reacting || !Self::opposed(caster, target) {
            return Reaction::None;
        }
        let s = SKILLS[id];
        if is_breath(id)
            && let Some(sucker) = self
                .allies_of(target)
                .into_iter()
                .find(|&w| self.who_wards(w).has(ST_SUCK_ALL))
        {
            result.push_str(&rom_line(0x81, &self.who_name(sucker)));
            return Reaction::Absorbed;
        }
        let wards = self.who_wards(target);
        if is_breath(id) && wards.has(ST_TAIL_WIND) {
            self.update_wards(target, |w| w.states &= !ST_TAIL_WIND);
            result.push_str(&rom_line(0x7d, &self.who_name(target)));
            self.reflect_onto(caster, id, result);
            return Reaction::Reflected;
        }
        if s.flags8 & 1 != 0 && wards.states & (ST_MAGIC_BACK | ST_BOUNCE) != 0 {
            self.update_wards(target, |w| w.states &= !ST_MAGIC_BACK);
            result.push_str(&rom_line(0x7c, ""));
            self.reflect_onto(caster, id, result);
            return Reaction::Reflected;
        }
        if s.flags9 & 1 != 0 && wards.has(ST_TAKE_MAGIC) {
            let before = self.who_mp(target);
            self.set_who_mp(target, before + s.record_mp_cost);
            let gained = self.who_mp(target) - before;
            result.push_str(&format!(
                " {}",
                rom_text(0x8d, &self.who_name(target), &gained.to_string(), "")
            ));
        }
        Reaction::None
    }
    fn reflect_onto(&mut self, caster: Who, id: usize, result: &mut String) {
        self.reacting = true;
        let s = SKILLS[id];
        if s.party_min > 0 || s.enemy_min > 0 {
            // The reflected spell keeps its caster's power row.
            let raw = self.power(caster, id);
            let amount = self.skill_damage_vs(id, raw, caster);
            self.damage(caster, amount.max(0), result);
        } else {
            self.who_affect(caster, id, result);
        }
        self.reacting = false;
    }
    /// Imitate (`$52:$7DD7`, message `$D3`): answer an imitable skill in kind.
    pub fn imitate_back(&mut self, imitator: Who, attacker: Who, id: usize, result: &mut String) {
        if self.reacting
            || !Self::opposed(imitator, attacker)
            || SKILLS[id].flags9 & 0x10 == 0
            || self.who_hp(imitator) == 0
            || self.who_hp(attacker) == 0
            || !self.who_wards(imitator).has(ST_IMITATE)
        {
            return;
        }
        self.reacting = true;
        result.push_str(&rom_line(0xd3, &self.who_name(imitator)));
        self.who_use_on(imitator, attacker, id, result);
        self.reacting = false;
    }
    /// LifeSong's second turn (`$DB07` bit 5, group 4 `$7A80`): 50% to
    /// revive one fallen ally at half HP, else message `$CB`.
    /// LifeSong's second turn (`$52:$4DAA`), after the turn start: the
    /// target step, then one roll that revives below `$80` nothing.
    pub fn finish_song(&mut self, actor: Who, result: &mut String) -> bool {
        if !self.who_wards(actor).has(ST_SONG_TURN) {
            return false;
        }
        self.update_wards(actor, |w| w.states &= !(ST_SINGING | ST_SONG_TURN));
        self.target_step();
        result.push_str(&rom_text(0x4f, &self.who_name(actor), "", ""));
        let fallen: Vec<_> = self
            .all_of(actor)
            .into_iter()
            .filter(|&w| self.who_hp(w) == 0)
            .collect();
        if self.rng.byte() >= 0x80 && !fallen.is_empty() {
            let w = fallen[self.rng.index(fallen.len())];
            self.revive(w, false, result);
        } else {
            result.push_str(&rom_line(0xcb, ""));
        }
        true
    }
    fn revive(&mut self, w: Who, full: bool, result: &mut String) {
        let max = self.who_max_hp(w);
        if let Party(i) = w {
            self.party[i].hp = if full { max } else { (max / 2).max(1) };
        } else {
            self.set_who_hp(w, if full { max } else { (max / 2).max(1) });
        }
        self.set_who_ailments(w, Ailments::NONE);
        result.push_str(&rom_line(0x9e, &self.who_name(w)));
    }
    /// `$53:$60B3` (DeMagic, ThickFog, FILTHZONE): from `first` to slot 2 of
    /// its side, then that side's slot 3. ThickFog and FILTHZONE go on with
    /// the caster's side from slot 0 (`$620B`), its own called monster
    /// included. Slots before `first` keep their states.
    fn dispel_sweep(&mut self, actor: Who, first: Who, both_sides: bool, result: &mut String) {
        let mut sides = vec![first];
        if both_sides && Self::opposed(actor, first) {
            sides.push(match actor {
                Party(_) => Party(0),
                Enemy(_) => Enemy(0),
            });
        }
        for (pass, side) in sides.into_iter().enumerate() {
            let from = if pass == 0 {
                match side {
                    Party(i) | Enemy(i) => i,
                }
            } else {
                0
            };
            let slots: Vec<Who> = match side {
                Party(_) => (from..self.members().min(3)).map(Party).collect(),
                Enemy(_) => (from..self.opponent_count().min(3))
                    .filter(|&k| !self.opponent(k).wards.has(ST_SUMMONED))
                    .map(Enemy)
                    .collect(),
            };
            // `$60C9`: an empty or fainted slot (`$2FA5`) is passed over.
            for w in slots {
                if self.who_hp(w) > 0 {
                    self.dispel(w, result);
                }
            }
            // `$61E3`: the side's called monster leaves (`$650C`, `$D8`).
            let called = match side {
                Party(_) => self.guest_index().map(Party),
                Enemy(_) => (0..self.opponent_count())
                    .find(|&k| {
                        let o = self.opponent(k);
                        o.hp > 0 && o.wards.has(ST_SUMMONED)
                    })
                    .map(Enemy),
            };
            if let Some(w) = called {
                result.push_str(&rom_line(0xd8, &self.who_name(w)));
                match w {
                    Party(_) => self.dismiss_guest(),
                    Enemy(_) => {
                        self.update_wards(w, |x| x.states |= ST_FLED);
                        self.set_who_hp(w, 0);
                    }
                }
            }
        }
    }
    /// One battler of [`Self::dispel_sweep`] (`$60DD`-`$617E`): the masks
    /// `DB03 & $30`, `DB04 & $C8`, `DB05 & $3F`, `DB07 & $33`, `DB08 & $3D`
    /// and `DB09` bit 2, then `$AC`; TailWind (`DB04` bits 7, 6, 3) ends with
    /// `$D9`; a transformed monster returns with `$AD`. DEF and AGL go back
    /// to base either way (`$626B`, `$647C`).
    fn dispel(&mut self, w: Who, result: &mut String) {
        let wards = self.who_wards(w);
        self.update_wards(w, |x| {
            x.barrier = false;
            x.magic_wall = false;
            x.twin = false;
            x.iron = 0;
            x.guard &= !4;
            x.states &= !(ST_TAKE_MAGIC
                | ST_BOUNCE
                | ST_MAGIC_BACK
                | ST_EERIE
                | ST_DANCE_SHUT
                | ST_MOUTH_SHUT
                | ST_SIDE_STEP
                | ST_SUCK_ALL
                | ST_TRANSFORMED
                | ST_ULTRA_DOWN
                | ST_POWER);
        });
        // `$53:$60EB`: `DB03 & $30` lifts StopSpell.
        self.update_ailments(w, |a| a.clear(Ailments::STOP_SPELL));
        result.push_str(&rom_line(0xac, &self.who_name(w)));
        if wards.has(ST_TAIL_WIND) {
            self.update_wards(w, |x| x.states &= !ST_TAIL_WIND);
            result.push_str(&rom_line(0xd9, ""));
        }
        let base = self.who_base(w);
        self.set_who_defense_agility(w, base.defense, base.agility);
        if wards.has(ST_TRANSFORMED) {
            result.push_str(&rom_line(0xad, &self.who_name(w)));
        }
    }
    /// Sets a state bit; `message` is the result line, `None` when the
    /// skill's announcement (`$58:$5806`) already describes it.
    fn set_state(&mut self, w: Who, state: u32, message: Option<u8>, result: &mut String) {
        self.update_wards(w, |x| x.states |= state);
        if let Some(message) = message {
            result.push_str(&rom_line(message, &self.who_name(w)));
        }
    }
    /// The 6749/6710 status ladders used by the debuff specials.
    fn debuff_lands(&mut self, target: Who, id: usize) -> bool {
        let rank = self.rank(target, SKILLS[id].status_id);
        let focus = self.acting_flags & rules::ROUND_FOCUS != 0;
        let db05 = self.who_db05(target);
        rules::lazy_roll(
            || self.rng.byte(),
            |byte| rules::special_debuff_lands(id, rank, byte, db05, focus),
        )
    }

    // ----- the skills ---------------------------------------------------------------
    /// Resolve a special skill. `target` is the chosen ally for ally-mode
    /// skills, otherwise the chosen foe. The original current opponent is
    /// restored afterwards.
    pub fn special_skill(&mut self, id: usize, actor: Who, target: Who, result: &mut String) {
        let current = self.current_opponent();
        self.special_inner(id, actor, target, result);
        let back = match actor {
            Enemy(s) => s,
            Party(_) => current,
        };
        self.select_opponent(back);
        if self.enemy_hp == 0
            && let Some(&next) = self.living_opponents().first()
            && matches!(actor, Party(_))
        {
            self.select_opponent(next);
        }
    }
    fn special_inner(&mut self, id: usize, actor: Who, target: Who, result: &mut String) {
        let s = SKILLS[id];
        let a = self.who_name(actor);
        let foes = self.foes_of(actor);
        let single_foe = |g: &mut Game| -> Option<Who> {
            if g.who_hp(target) > 0 && Self::opposed(actor, target) {
                Some(target)
            } else {
                let f = g.foes_of(actor);
                (!f.is_empty()).then(|| f[g.rng.index(f.len())])
            }
        };
        match id {
            0x41 => self.set_state(actor, ST_CHARGE, None, result),
            0x43 => self.set_state(actor, ST_SUCK_AIR, None, result),
            0x54 => self.set_state(actor, ST_FOCUS, None, result),
            0x77 => {
                // `$52:$4AA3` draws a word to pick bit 2 or 3 of `$DB07`; both
                // dodge alike.
                self.rng.word();
                self.set_state(actor, ST_SIDE_STEP, None, result);
            }
            0x7f => self.set_state(actor, ST_IMITATE, None, result),
            0x8c => self.set_state(actor, ST_DODGE, None, result),
            0x8f => self.set_state(actor, ST_SUCK_ALL, None, result),
            0x1b => self.set_state(actor, ST_TAKE_MAGIC, Some(0x8c), result),
            // `$52:$4434`: MagicBack (`$DB04` bit 5) `$99`, Bounce (bit 1)
            // `$9A`, or `$BB` when that wall is already up.
            0x27 | 0x28 => {
                let (state, message) = if id == 0x27 {
                    (ST_MAGIC_BACK, 0x99)
                } else {
                    (ST_BOUNCE, 0x9a)
                };
                if self.who_wards(actor).has(state) {
                    result.push_str(&rom_line(0xbb, ""));
                } else {
                    // `and $DD`: the two walls replace each other.
                    result.push_str(&rom_line(message, &a));
                    self.update_wards(actor, |w| {
                        w.states = w.states & !(ST_MAGIC_BACK | ST_BOUNCE) | state;
                    });
                }
            }
            0x8a | 0x8b => {
                let who = if id == 0x8a {
                    vec![actor]
                } else {
                    self.allies_of(actor)
                };
                for w in who {
                    self.set_state(w, ST_TAIL_WIND, None, result);
                }
            }
            0x95 => self.set_state(actor, ST_SINGING, None, result),
            0xa6 => {
                for w in self.allies_of(actor) {
                    self.set_state(w, ST_POWER, None, result);
                }
            }
            0x88 | 0x89 => {
                let slot = match actor {
                    Party(i) | Enemy(i) => i as u8 + 1,
                };
                let covered = if id == 0x88 {
                    if Self::opposed(actor, target) || target == actor || self.who_hp(target) == 0 {
                        vec![]
                    } else {
                        vec![target]
                    }
                } else {
                    self.allies_of(actor)
                        .into_iter()
                        .filter(|&w| w != actor)
                        .collect()
                };
                if covered.is_empty() {
                    result.push_str(&rom_line(0xbb, ""));
                }
                // `$52:$4C31` queues nothing: Cover's announcement (`$51`)
                // names its ward, Guardian's (`$52`) only the caster; `$80`
                // appears when a strike is redirected (`$53:$5531`/`$6796`).
                for w in covered {
                    self.update_wards(w, |x| x.cover = slot);
                }
            }
            // HighJump (`$52:$46CF`). Unless airborne, the actor sets `$DB06`
            // bits 2-3 and ends its turn (`$548D`, no message beyond `$32`).
            // Its forced next action (`$57:$75A2`) lands: the bits clear and
            // the target takes the ordinary strike (`$519A`) times 1.5.
            0x42 => {
                if !self.who_wards(actor).airborne() {
                    self.update_wards(actor, |w| w.states |= ST_AIRBORNE);
                    return;
                }
                self.update_wards(actor, |w| w.states &= !(ST_AIRBORNE | ST_LANDING));
                let Some(t) = single_foe(self) else { return };
                let t = self.redirect_strike(actor, t, id, result);
                self.who_strike(actor, t, id, result);
            }
            0x3c | 0x3e => {
                let Some(t) = single_foe(self) else { return };
                if self.easily_dodges(t, id) {
                    result.push_str(&rom_line(0x6e, &self.who_name(t)));
                    return;
                }
                if self.iron_stops(actor, t, id, result) {
                    return;
                }
                let rank = self.rank(t, s.status_id);
                let db05 = self.who_db05(t);
                if id == 0x3c {
                    let amount =
                        rules::resist_scale(rules::ramming_damage(self.who_hp(t)), rank, db05);
                    self.damage(t, amount, result);
                    let recoil = rules::ramming_damage(self.who_hp(actor));
                    let hp = self.who_hp(actor);
                    self.set_who_hp(actor, hp - recoil);
                    let party = matches!(actor, Party(_));
                    result.push_str(&damage_line(&a, recoil, party));
                } else {
                    if rules::lazy_roll(
                        || self.rng.byte(),
                        |byte| rules::kamikaze_lands(rank, byte, db05),
                    ) {
                        let amount = rules::kamikaze_damage(
                            self.who_hp(t),
                            self.who_hp(actor),
                            self.special_battle(),
                        );
                        result.push_str(&rom_line(0x85, &self.who_name(t)));
                        self.damage(t, amount, result);
                        // Only a landed Kamikaze costs the actor its HP.
                        let hp = self.who_hp(actor);
                        self.set_who_hp(actor, if hp <= 1 { 0 } else { 1 });
                    } else {
                        result.push_str(&rom_line(0xb8, &self.who_name(t)));
                    }
                }
                if self.who_hp(actor) == 0 {
                    result.push_str(&knockout_line(&a, matches!(actor, Party(_))));
                }
            }
            0x57 => {
                for (index, t) in foes.into_iter().enumerate() {
                    if self.who_hp(actor) == 0 {
                        break;
                    }
                    self.sweep_index = index as u8;
                    self.who_strike(actor, t, id, result);
                }
                self.sweep_index = 0;
            }
            0x52 | 0x53 => {
                if self.rng.byte() & 1 == 0 {
                    result.push_str(&rom_line(0xc2, ""));
                    return;
                }
                result.push_str(&rom_line(0xa1, ""));
                let enemy = matches!(actor, Enemy(_));
                let mut index: u8 = 0x0f + if enemy { (id - 0x51) as u8 } else { 0 };
                // `$52:$6F9C`/`$6FA8`: CallHelp stops at `$13` or a 2-bit match,
                // YellHelp at `$17` or a 3-bit match, checked before each strike.
                let (stop, mask) = if id == 0x52 { (0x13, 3) } else { (0x17, 7) };
                loop {
                    let pool = self.foes_of(actor);
                    if pool.is_empty() || index >= stop || index & mask == self.rng.byte() & mask {
                        break;
                    }
                    let t = pool[self.rng.index(pool.len())];
                    if !self.iron_stops(actor, t, id, result) {
                        // `$52:$63DC`: level * 2 (party) or * 1.5, then the Aid ladder.
                        let amount = rules::help_strike_damage(self.who_level(actor), enemy);
                        let amount = rules::resist_scale(
                            amount,
                            self.rank(t, s.status_id),
                            self.who_db05(t),
                        );
                        self.damage(t, amount, result);
                    }
                    index += 1;
                }
                result.push_str(&rom_line(0xda, ""));
            }
            0xd5 | 0xaa => {
                result.push_str(&rom_line(0x91, &a));
                if id == 0xaa {
                    return;
                }
                let follow = DRAGON_FOLLOW_UPS[self.rng.index(4)];
                let foe = single_foe(self)
                    .map(|t| self.who_name(t))
                    .unwrap_or_default();
                result.push_str(&announcement(
                    follow,
                    &a,
                    &String::from(SKILLS[follow].name),
                    &foe,
                ));
                if follow == 0x3a || follow == 0x80 {
                    if let Some(t) = single_foe(self) {
                        self.who_use_on(actor, t, follow, result);
                    }
                } else {
                    for t in foes {
                        if self.skill_reaction(actor, t, follow, result) == Reaction::Absorbed {
                            break;
                        }
                        self.cast_damage(actor, t, follow, result);
                    }
                }
            }
            0x29 => {
                let Some(t) = single_foe(self) else { return };
                let (defense, agility) = self.who_defense_agility(t);
                self.set_who_defense_agility(actor, defense, agility);
                self.update_wards(actor, |w| w.states |= ST_TRANSFORMED);
                result.push_str(&format!(" {}", rom_text(0xa0, &self.who_name(t), "", &a)));
            }
            0x70 | 0x7a => {
                let Some(t) = single_foe(self) else { return };
                if self.iron_stops(actor, t, id, result) {
                    return;
                }
                // `$DB05` bits 5/3: the next own turn is lost (`$53:$45B2-$45C6`).
                // Ahhh (`$52:$4A03`) and SickLick (`$4AEA`) first refuse a
                // monster already carrying their bit (`$548D`), before any roll.
                // The refusal is silent; a failed roll shows `$B8` (Ahhh) or `$CA`
                // (SickLick) through `$5C07`; success is `$A7`/`$A9`.
                let bit = Ailments::stun(if id == 0x70 { 5 } else { 3 });
                if self.who_ailments(t).has(bit) {
                    return;
                }
                let n = self.who_name(t);
                if !self.debuff_lands(t, id) {
                    let failure = if id == 0x70 { 0xb8 } else { 0xca };
                    let party = matches!(t, Party(_));
                    result.push_str(&crate::battle::rom_line(
                        rules::failure_message(failure, id as u8, party),
                        &n,
                    ));
                    return;
                }
                self.update_ailments(t, |a| a.set(bit));
                if id == 0x7a {
                    let (_, agility) = self.who_defense_agility(t);
                    self.set_who_defense_agility(t, 1, agility);
                }
                result.push_str(&crate::battle::rom_line(
                    if id == 0x70 { 0xa7 } else { 0xa9 },
                    &n,
                ));
            }
            0x74 => {
                for t in foes {
                    if self.iron_stops(actor, t, id, result) {
                        continue;
                    }
                    if self.debuff_lands(t, id) {
                        self.set_state(t, ST_EERIE, Some(0xa4), result);
                    } else {
                        result.push_str(&rom_line(0xb8, &self.who_name(t)));
                    }
                }
            }
            0x1a | 0x75 | 0x76 => {
                let Some(t) = single_foe(self) else { return };
                if self.iron_stops(actor, t, id, result) {
                    return;
                }
                let mp = self.who_mp(t);
                // A target without MP gets `$BB` before any roll.
                if mp == 0 {
                    result.push_str(&rom_line(0xbb, &self.who_name(t)));
                    return;
                }
                if !self.debuff_lands(t, id) {
                    let party = matches!(t, Party(_));
                    result.push_str(&rom_line(
                        rules::failure_message(0xb8, id as u8, party),
                        &self.who_name(t),
                    ));
                    return;
                }
                let loss = rules::mp_theft(self.who_level(actor), mp);
                self.set_who_mp(t, mp - loss);
                let n = self.who_name(t);
                // `$A5` (OddDance), `$8A`/`$8B` (RobMagic, RobDance).
                if id == 0x75 {
                    result.push_str(&format!(" {}", rom_text(0xa5, &n, &loss.to_string(), "")));
                } else {
                    let before = self.who_mp(actor);
                    self.set_who_mp(actor, before + loss);
                    let message = if matches!(t, Party(_)) { 0x8b } else { 0x8a };
                    result.push_str(&format!(" {}", rom_text(message, &n, &a, "")));
                }
            }
            0x91 | 0x92 => {
                let targets = if id == 0x91 {
                    foes
                } else {
                    single_foe(self).into_iter().collect()
                };
                for t in targets {
                    if self.iron_stops(actor, t, id, result) {
                        continue;
                    }
                    if self.debuff_lands(t, id) {
                        let (state, message) = if id == 0x91 {
                            (ST_DANCE_SHUT, 0xb0)
                        } else {
                            (ST_MOUTH_SHUT, 0xb2)
                        };
                        let message = if matches!(t, Party(_)) {
                            rules::party_result_message(message)
                        } else {
                            message
                        };
                        self.set_state(t, state, Some(message), result);
                    } else {
                        let party = matches!(t, Party(_));
                        let failure = if id == 0x92 { 0xc9 } else { 0xb8 };
                        result.push_str(&rom_line(
                            rules::failure_message(failure, id as u8, party),
                            &self.who_name(t),
                        ));
                    }
                }
            }
            0x82 => {
                let Some(t) = single_foe(self) else { return };
                if self.iron_stops(actor, t, id, result) {
                    return;
                }
                let (defense, agility) = self.who_defense_agility(t);
                if defense <= 1 || self.who_wards(t).has(ST_ULTRA_DOWN) || !self.debuff_lands(t, id)
                {
                    result.push_str(&rom_line(0xb8, &self.who_name(t)));
                    return;
                }
                // `$53:$65C8`, `$661B`, `$667C`: DEF and then AGL lose half
                // their base values (each step silent when nothing is cut),
                // then Surround's mark (`$DB03` bit 1) engulfs the target.
                let party = matches!(t, Party(_));
                let base = self.who_base(t);
                let name = self.who_name(t);
                let cut = rules::ultra_down_cut(base.defense, defense);
                let slow = rules::ultra_down_cut(base.agility, agility);
                self.set_who_defense_agility(t, defense - cut, agility - slow);
                self.update_wards(t, |w| w.states |= ST_ULTRA_DOWN);
                for (amount, message) in [(cut, 0x86), (slow, 0x95)] {
                    if amount != 0 {
                        let message = if party {
                            rules::party_result_message(message)
                        } else {
                            message
                        };
                        result.push_str(&format!(
                            " {}",
                            rom_text(message, &name, &amount.to_string(), "")
                        ));
                    }
                }
                let marks = match t {
                    Party(i) => &mut self.party[i].accuracy_marks,
                    Enemy(slot) => {
                        self.select_opponent(slot);
                        &mut self.enemy_accuracy_marks
                    }
                };
                if *marks & 1 == 0 {
                    *marks |= 1;
                    result.push_str(&rom_line(0x98, &name));
                }
            }
            0x80 => {
                if let Some(t) = single_foe(self) {
                    self.dispel_sweep(actor, t, false, result);
                }
            }
            // The sweep starts at the foe side's first slot.
            0x83 | 0xa5 => {
                let first = match actor {
                    Party(_) => Enemy(0),
                    Enemy(_) => Party(0),
                };
                self.dispel_sweep(actor, first, true, result);
            }
            0x81 => {
                for w in self.allies_of(actor) {
                    let base = self.who_base(w);
                    let (defense, agility) = self.who_defense_agility(w);
                    self.set_who_defense_agility(
                        w,
                        defense.max(base.defense),
                        agility.max(base.agility),
                    );
                    self.set_who_ailments(w, Ailments::NONE);
                    if let Party(i) = w {
                        self.party[i].accuracy_marks = 0;
                    } else if let Enemy(s) = w {
                        self.select_opponent(s);
                        self.enemy_accuracy_marks = 0;
                    }
                    result.push_str(&rom_line(0xae, &self.who_name(w)));
                }
            }
            0x14 => {
                // `$53:$6752`: a covered target is replaced by its protector.
                let mut targets = vec![];
                for t in foes {
                    let cover = self.who_wards(t).cover;
                    let coverer = match t {
                        Party(_) => Party(usize::from(cover.max(1) - 1)),
                        Enemy(_) => Enemy(usize::from(cover.max(1) - 1)),
                    };
                    if cover != 0
                        && coverer != t
                        && self.who_hp(coverer) > 0
                        && !targets.contains(&coverer)
                    {
                        result.push_str(&format!(
                            " {}",
                            rom_text(0x80, &self.who_name(coverer), &self.who_name(t), "")
                        ));
                        targets.push(coverer);
                    } else if !targets.contains(&t) {
                        targets.push(t);
                    }
                }
                for t in targets {
                    if self.iron_stops(actor, t, id, result) {
                        continue;
                    }
                    // `$53:$67AD`: the boss gate (`$51AA`) stops Sacrifice before
                    // its roll with `$B8`; the caster still falls.
                    if matches!(t, Enemy(_)) && self.special_gate() {
                        result.push_str(&crate::battle::rom_line(0xb8, &self.who_name(t)));
                        continue;
                    }
                    let rank = self.rank(t, s.status_id);
                    let (byte, rand) = (self.rng.byte(), self.rng.byte());
                    let hp = self.who_hp(t);
                    match rules::sacrifice_outcome(rank, byte, rand, hp) {
                        None => result.push_str(&rom_line(0xb8, &self.who_name(t))),
                        Some(n) if n >= hp => {
                            result.push_str(&rom_line(0xe9, &self.who_name(t)));
                            self.set_who_hp(t, 0);
                        }
                        Some(n) => self.damage(t, n, result),
                    }
                }
                self.set_who_hp(actor, 0);
                // The caster falls like any knockout (`$E3`/`$E7`).
                result.push_str(&knockout_line(&a, matches!(actor, Party(_))));
            }
            0x32 | 0x96 => {
                if id == 0x96 && self.rng.byte() >= 0x7f {
                    result.push_str(&rom_line(0xbb, ""));
                    return;
                }
                for w in self.all_of(actor) {
                    if self.who_hp(w) == 0 {
                        self.revive(w, true, result);
                    } else if w != actor || id == 0x32 {
                        let max = self.who_max_hp(w);
                        self.set_who_hp(w, max);
                        result.push_str(&rom_line(0x84, &self.who_name(w)));
                    }
                }
            }
            0x84..=0x87 => {
                if self
                    .all_of(actor)
                    .into_iter()
                    .any(|w| self.who_wards(w).has(ST_CALLED))
                {
                    // `$52:$4BE3`: the side already called (`$DB00` bit 2).
                    result.push_str(&rom_line(0xbb, ""));
                    return;
                }
                // `$4BEA`: the prayer fails from `$C0` up, and only success
                // marks the side.
                if self.rng.byte() >= 0xc0 {
                    result.push_str(&rom_line(0xcb, ""));
                    return;
                }
                self.update_wards(actor, |w| w.states |= ST_CALLED);
                let name = CALLS[id - 0x84];
                let row = ENEMIES
                    .iter()
                    .position(|r| r.stats.hp > 0 && species(r.species_id).name == name);
                let Some(row) = row else {
                    result.push_str(&rom_line(0xcb, ""));
                    return;
                };
                result.push_str(&rom_line(0xaf, &String::from(name)));
                match actor {
                    Enemy(_) => {
                        if self.add_opponent(row) {
                            let slot = self.opponent_count() - 1;
                            self.update_wards(Enemy(slot), |w| w.states |= ST_SUMMONED);
                        }
                    }
                    Party(_) => self.call_guest(row),
                }
            }
            0x66 => {
                for t in foes {
                    if self.skill_reaction(actor, t, id, result) != Reaction::None {
                        continue;
                    }
                    if self.iron_stops(actor, t, id, result) {
                        continue;
                    }
                    let word = self.rng.word();
                    // `$53:$4A10` first takes the record cost (1 MP, `$54:$5249`);
                    // `$653E` reads what is left; `$52:$7B1A` empties MP at the end.
                    let left = (self.spent_mp - SKILLS[id].record_mp_cost).max(0);
                    let raw = rules::mega_magic_damage(left, self.who_level(actor), word);
                    let amount = self.skill_damage_vs(id, raw, t);
                    self.damage(t, amount, result);
                }
            }
            0x39 => {
                let special = self.special_battle();
                let enemy = matches!(actor, Enemy(_));
                let pick = (0..64)
                    .find_map(|_| {
                        rules::chance_outcome(self.rng.byte(), special, enemy, |i| SKILLS[i].flags9)
                    })
                    .unwrap_or(0xa9);
                let t = if matches!(SKILLS[pick].target_mode, 0x21 | 0x22 | 0x41) {
                    actor
                } else {
                    single_foe(self).unwrap_or(actor)
                };
                // The picked effect opens with its own announcement.
                let other = if t == actor {
                    String::new()
                } else {
                    self.who_name(t)
                };
                result.push_str(&announcement(
                    pick,
                    &a,
                    &String::from(SKILLS[pick].name),
                    &other,
                ));
                self.special_inner(pick, actor, t, result);
            }
            // ECHO's announcement (`$73`) is its whole effect.
            0xa9 => {}
            0xa2 => {
                if let Some(t) = single_foe(self) {
                    result.push_str(&rom_line(0xe9, &self.who_name(t)));
                    self.set_who_hp(t, 0);
                }
            }
            0xa4 => {
                for t in foes {
                    result.push_str(&rom_line(0xe9, &self.who_name(t)));
                    self.set_who_hp(t, 0);
                }
            }
            0xa3 => {
                for w in self.allies_of(actor) {
                    let max = self.who_max_hp(w);
                    self.set_who_hp(w, max);
                    result.push_str(&rom_line(0x84, &self.who_name(w)));
                }
            }
            0xa7 => {
                for t in foes {
                    if self.who_ailments(t).asleep() {
                        result.push_str(&rom_line(0xbd, &self.who_name(t)));
                    } else {
                        // `$52:$4F69`: `DB02 & $73 | $8C`.
                        self.update_ailments(t, Ailments::fall_asleep);
                        result.push_str(&rom_line(0xcd, &self.who_name(t)));
                    }
                }
            }
            0xa8 => {
                let before = result.len();
                for t in foes {
                    if self.who_mp(t) > 0 {
                        self.set_who_mp(t, 0);
                        result.push_str(&rom_line(0x72, &self.who_name(t)));
                    }
                }
                if result.len() == before {
                    result.push_str(&rom_line(0xbb, ""));
                }
            }
            0xab => {
                for t in foes {
                    self.who_strike(actor, t, id, result);
                }
            }
            0xac => {
                for t in foes {
                    // `$52:$4FCC`: `$DB05` bit 0, no roll; refused when set.
                    if self.who_ailments(t).has(Ailments::stun(0)) {
                        continue;
                    }
                    self.update_ailments(t, |a| a.set(Ailments::stun(0)));
                    let message = if matches!(t, Party(_)) { 0xd2 } else { 0xb5 };
                    result.push_str(&rom_line(message, &self.who_name(t)));
                }
            }
            0xad => {
                let fallen: Vec<_> = self
                    .all_of(actor)
                    .into_iter()
                    .filter(|&w| self.who_hp(w) == 0)
                    .collect();
                if fallen.is_empty() {
                    result.push_str(&rom_line(0xbb, ""));
                }
                for w in fallen {
                    self.revive(w, true, result);
                }
            }
            0xae => {
                for w in self.allies_of(actor) {
                    let max = self.who_max_mp(w);
                    self.set_who_mp(w, max);
                    result.push_str(&rom_line(0x76, &self.who_name(w)));
                }
            }
            0xaf => {
                for t in foes {
                    let hp = self.who_hp(t);
                    if hp > 1 {
                        self.damage(t, hp - 1, result);
                    }
                }
            }
            0xdb => self.enemy_runs(actor, result),
            _ => {}
        }
    }
    /// Enemy RUN (`$DB`): a lone opponent ends the battle without rewards;
    /// in a formation it leaves and gives no experience.
    pub(crate) fn enemy_runs(&mut self, actor: Who, result: &mut String) {
        let Enemy(slot) = actor else {
            return;
        };
        // `$EF`: the opponent has fled.
        result.push_str(&rom_line(0xef, &self.who_name(actor)));
        let others = self.living_opponents().into_iter().any(|s| s != slot);
        self.update_wards(actor, |w| w.states |= ST_FLED);
        self.set_who_hp(actor, 0);
        if !others && !self.special_battle() {
            self.dismiss_guest();
            self.scene = Scene::Message;
            self.return_scene = self.gate_field_scene();
        }
    }
}
