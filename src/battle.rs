//! Command collection, ordered rounds, and the supported ROM-derived battle effects.
#![forbid(unsafe_code)]
use crate::{combat_rules as rules, data::*, game::*, rng::Rng, skill_effects::Who};
/// DEF/AGL movers. Guard `$8D` shares the name "Defence" with spell `$1D`.
pub fn is_stat_skill(id: usize) -> bool {
    id < SKILLS.len()
        && rules::guard_type(id).is_none()
        && matches!(
            SKILLS[id].name,
            "Upper" | "Increase" | "Speed" | "SpeedUp" | "Sap" | "Defence" | "Slow" | "SlowAll"
        )
}
/// Battle message `id` from bank `$4C` page 0 (`$4C:$42D1`), with its `$F9`
/// arguments: `{0}` the subject, `{1}` a value and `{2}` the other monster.
pub fn rom_text(id: u8, subject: &str, value: &str, other: &str) -> String {
    let text = fill_text(BATTLE_TEXT[usize::from(id)], subject, value, other);
    crate::battle_anim::note_line(id, &text);
    text
}
/// Fills a ROM template's `{0}`/`{1}`/`{2}` arguments, upper-cased.
pub fn fill_text(template: &str, subject: &str, value: &str, other: &str) -> String {
    String::from(
        &template
            .replace("{0}", subject)
            .replace("{1}", value)
            .replace("{2}", other),
    )
}
/// Bank `$4C` page 1 (`$4C:$4215`): feeding, veils, MP shortage, commands.
pub fn page1_text(id: usize, subject: &str) -> String {
    fill_text(BATTLE_TEXT_1[id], subject, "", "")
}
/// Post-battle results, bank `$41` page `$0B` (`$41:$49CD`).
/// The BeastTail (`$54:$5405` in battle).
pub const BEAST_TAIL: usize = 38;
pub fn result_text(id: usize, subject: &str, value: &str, other: &str) -> String {
    fill_text(RESULT_TEXT[id], subject, value, other)
}
/// A loose bank `$41` line (`$41:$4007`), such as `$97` (wiped out).
pub fn loose_result(id: u16) -> &'static str {
    RESULT_LOOSE
        .iter()
        .find(|(i, _)| *i == id)
        .map_or("", |(_, t)| t)
}
/// [`rom_text`] as a sentence appended to a running message.
pub fn rom_line(id: u8, subject: &str) -> String {
    format!(" {}", rom_text(id, subject, "", ""))
}
/// `$53:$57E6`: the line a turn opens with for action `id` (`$58:$5806`),
/// naming the actor, the skill (`{1}`) and the target (`{2}`). Bank `$53`
/// prints it through `$50:$59EB` (bank entry 7): the actor's name from
/// `$7E1E`/`$7D2E` in `C180`, the target's from `$5A53` in `C1A0` (see
/// [`Game::opponents_group_name`] for `$4F`/`$AC`, `$5A5E` for `$A6`), the
/// skill's from text page 6 in `C190` (no action, `$FF`, reads as Attack,
/// `$5A50`; ids from `$DA` through `$5AD2`'s table `$5AE1`), and the line
/// `DB4C` unless it is `$FF`.
pub fn announcement(id: usize, actor: &str, skill: &str, target: &str) -> String {
    // `$FF` opens with no line (the handler prints its own).
    match ANNOUNCEMENTS.get(id).copied().unwrap_or(0x22) {
        0xff => String::new(),
        message => format!(" {}", rom_text(message, actor, skill, target)),
    }
}
/// `$53:$54EA` (mode `$A8`, `hl = $B682`): `$82` when damage lands, else the
/// miss `$B6`; a party target gets `$83`/`$B7` (`$5BC6`/`$5C07`).
/// Staffs usable in battle (`$52:$55C1` handlers `$5A03`-`$5A9A`):
/// Bolt, Wind, Mist, Lava and Snow staffs, and FireStaff.
pub fn is_battle_staff(item: usize) -> bool {
    matches!(item, 24..=28 | 37)
}
pub fn damage_line(target: &str, damage: i32, party: bool) -> String {
    let message = match (damage > 0, party) {
        (true, false) => 0x82,
        (true, true) => 0x83,
        (false, false) => 0xb6,
        (false, true) => 0xb7,
    };
    format!(
        " {}",
        rom_text(message, target, &damage.max(0).to_string(), "")
    )
}
/// `$53:$4A99`: a party monster collapses (`$E3`); an opponent is out of HP
/// and faints (`$E7`).
pub fn knockout_line(name: &str, party: bool) -> String {
    rom_line(if party { 0xe3 } else { 0xe7 }, name)
}
/// `$79`: a critical hit.
pub fn critical_line() -> String {
    rom_line(0x79, "")
}
/// A strike that runs its own step, accuracy and critical draws
/// (`physical_hit`): the physical skills without a power range that are not
/// pure ailments, the riders, and the special handlers that strike (HighJump,
/// RainSlash, CALLEVIL).
pub fn is_strike(id: usize) -> bool {
    let s = SKILLS[id];
    if crate::skill_effects::is_special(id) {
        return matches!(id, 0x42 | 0x57 | 0xab);
    }
    s.category >> 4 == 1 && s.party_min == 0 && s.damage_class != 3 || is_physical_rider(id)
}
pub fn is_physical_rider(id: usize) -> bool {
    (0x67..=0x69).contains(&id)
}
fn spell_blocked(ailments: Ailments, s: Skill) -> bool {
    ailments.has(Ailments::STOP_SPELL) && (s.damage_class == 4 || matches!(s.category >> 4, 2 | 3))
}
pub fn battle_skill_supported(id: usize) -> bool {
    if id >= 218 {
        return false;
    }
    let s = SKILLS[id];
    if crate::skill_effects::is_special(id) || matches!(id, 0x3d | 0x3f | 0xd6..=0xd8) {
        return true;
    }
    if s.mp_cost >= 999 {
        return false;
    }
    if ward_skill(id).is_some() {
        return true;
    }
    if matches!(s.category, 0x13 | 0x12)
        && (s.party_min > 0
            || matches!(
                s.name,
                "SquallHit"
                    | "PsycheUp"
                    | "TwinSlash"
                    | "TwinHits"
                    | "BiAttack"
                    | "QuadHits"
                    | "FireSlash"
                    | "BoltSlash"
                    | "VacuSlash"
                    | "IceSlash"
                    | "MetalCut"
                    | "DrakSlash"
                    | "BeastCut"
                    | "BirdBlow"
                    | "DevilCut"
                    | "ZombieCut"
                    | "CleanCut"
                    | "EvilSlash"
                    | "HighJump"
                    | "MultiCut"
                    | "Lightning"
                    | "WindBeast"
                    | "Vacuum"
                    | "StepGuard"
                    | "MapMagic"
                    | "Whistle"
            ))
    {
        return true;
    }
    if s.category == 0x33
        && (s.party_min > 0
            || matches!(
                s.name,
                "Heal"
                    | "HealMore"
                    | "HealAll"
                    | "HealUs"
                    | "HealUsAll"
                    | "Hustle"
                    | "Meditate"
                    | "Antidote"
                    | "NumbOff"
                    | "DeChaos"
                    | "CurseOff"
                    | "Vivify"
                    | "Revive"
                    | "Defence"
                    | "StrongD"
                    | "BladeD"
                    | "Speed"
                    | "SpeedUp"
            ))
    {
        return true;
    }
    if matches!(s.category, 0x23 | 0x22)
        && matches!(
            s.name,
            "Sleep"
                | "SleepAll"
                | "NapAttack"
                | "SleepAir"
                | "Paralyze"
                | "PalsyAir"
                | "PoisonHit"
                | "PoisonGas"
                | "PoisonAir"
                | "PaniDance"
                | "PanicAll"
                | "Surround"
                | "SandStorm"
                | "Radiant"
                | "StopSpell"
                | "Sap"
                | "Slow"
                | "SlowAll"
                | "Upper"
                | "Increase"
                | "Curse"
                | "Speed"
                | "SpeedUp"
                | "Defence"
                | "Beat"
                | "Defeat"
                | "K.O.Dance"
                | "LureDance"
                | "LushLicks"
                | "LegSweep"
                | "BigTrip"
                | "WarCry"
        )
    {
        return true;
    }
    s.category == 0x13
        && matches!(
            s.name,
            "PoisonHit"
                | "NapAttack"
                | "Paralyze"
                | "Beat"
                | "Defeat"
                | "K.O.Dance"
                | "LureDance"
                | "LushLicks"
                | "LegSweep"
                | "BigTrip"
                | "WarCry"
        )
}
/// MP an enemy pays for `id`; `mp 999` skills take everything left.
fn enemy_skill_cost(id: usize, mp: i32) -> Option<i32> {
    let cost = SKILLS[id].mp_cost;
    if cost >= 999 {
        (mp > 0).then_some(mp)
    } else {
        (cost <= mp).then_some(cost)
    }
}
/// The battle SKIL list (`$50:$4975`/`$49D8`): the monster's skills in slot
/// order up to the first empty slot (`D9F6`), four a page.
pub fn available_skills(m: &PartyMonster) -> Vec<usize> {
    let mut result = vec![];
    for id in m.learned_skills {
        if !battle_skill_supported(id) {
            break;
        }
        if !result.contains(&id) {
            result.push(id);
        }
    }
    result
}
#[allow(clippy::too_many_arguments)]
fn apply_stat_skill(
    id: usize,
    ranks: [u8; 27],
    base: Stats,
    defense: &mut i32,
    agility: &mut i32,
    enemy: bool,
    focus: bool,
    wall: bool,
    who: &str,
    rng: &mut Rng,
    result: &mut String,
) -> bool {
    let name = SKILLS[id].name;
    let party = !enemy;
    let defense_change = matches!(name, "Upper" | "Increase" | "Sap" | "Defence");
    let down = matches!(name, "Sap" | "Defence" | "Slow" | "SlowAll");
    if down {
        let rank = ranks[if defense_change { 12 } else { 13 }].min(3);
        let flags = if wall { 0x40 } else { 0 };
        if !rules::lazy_roll(
            || rng.byte(),
            |byte| rules::stat_debuff_lands(rank, byte, flags, focus),
        ) {
            result.push_str(&rom_line(
                rules::failure_message(0xb8, id as u8, party),
                who,
            ));
            return false;
        }
    }
    if *defense < 0 {
        *defense = base.defense;
    }
    if *agility < 0 {
        *agility = base.agility;
    }
    let before = if defense_change { *defense } else { *agility };
    let after = if defense_change {
        if down {
            rules::defense_down(base.defense, before)
        } else {
            rules::defense_up(base.defense, before, enemy)
        }
    } else if down {
        rules::agility_down(base.agility, before)
    } else {
        rules::agility_up(base.agility, before, enemy)
    };
    if defense_change {
        *defense = after;
    } else {
        *agility = after;
    }
    if before == after {
        result.push_str(&rom_line(0xbb, who));
    } else {
        // `$86`/`$87` DEF loss, `$92` DEF gain, `$95`/`$96` AGL loss and `$97`
        // AGL gain, with the change as `{1}`.
        let message = match (defense_change, down) {
            (true, true) => 0x86,
            (true, false) => 0x92,
            (false, true) => 0x95,
            (false, false) => 0x97,
        };
        let message = if party {
            rules::party_result_message(message)
        } else {
            message
        };
        let change = (after - before).abs().to_string();
        result.push_str(&format!(" {}", rom_text(message, who, &change, "")));
    }
    before != after
}
/// The `$DB02`/`$DB03`/`$DB05` bit an ailment skill sets.
fn ailment_bit(name: &str) -> Option<u16> {
    Some(match name {
        "Sleep" | "SleepAll" | "NapAttack" | "SleepAir" => Ailments::ASLEEP,
        "Paralyze" | "PalsyAir" => Ailments::PARALYZED,
        "PoisonHit" | "PoisonGas" => Ailments::POISON,
        "PoisonAir" => Ailments::POISON_AIR,
        "PaniDance" | "PanicAll" => Ailments::CONFUSED,
        "StopSpell" => Ailments::STOP_SPELL,
        "Curse" => Ailments::CURSED,
        "Beat" | "Defeat" | "K.O.Dance" => Ailments::DOOMED,
        // `$52:$4AC5-$4B7F`: LureDance bit 1, LegSweep/BigTrip bit 2,
        // LushLicks bit 3, WarCry bit 4 of `$DB05`.
        "LureDance" => Ailments::stun(1),
        "LegSweep" | "BigTrip" => Ailments::stun(2),
        "LushLicks" => Ailments::stun(3),
        "WarCry" => Ailments::stun(4),
        _ => return None,
    })
}
/// The bank `$52` ailment handlers (`$41F7`-`$4B68`, riders `$7B31`-`$7BC6`)
/// on one target: refusal, landing check, the bit and the ROM message.
/// `name` is the target's name and `party` whether it is a party member
/// (`$5C8D`), which picks the `$5BC6`/`$5C07` message variants.
#[allow(clippy::too_many_arguments)]
fn apply_ailment(
    ailments: &mut Ailments,
    marks: &mut u8,
    id: usize,
    target: usize,
    ranks: [u8; 27],
    focus: bool,
    db05: u8,
    name: &str,
    party: bool,
    rng: &mut Rng,
    result: &mut String,
) -> bool {
    let s = SKILLS[id];
    if s.status_id == 0 || s.status_id > 26 {
        return false;
    }
    // Surround, SandStorm and Radiant mark accuracy instead of a `$DB02` bit.
    let bit = ailment_bit(s.name).unwrap_or(0);
    if bit == 0 && !matches!(id, 0x18 | 0x72 | 0x73) {
        return false;
    }
    let rank = ranks[s.status_id as usize - 1].min(3);
    let variant = |message: u8| {
        if party {
            rules::party_result_message(message)
        } else {
            message
        }
    };
    let failed = |message: u8| rules::failure_message(message, id as u8, party);
    // Refusals before the roll. `$548D` (mode `$40`) shows nothing.
    let refusal = match id {
        // `$52:$7B4E/$7B8A/$7BC9`: each rider skips its own ailment
        // (PoisonHit either poison).
        0x67 => ailments.poisoned().then_some(None),
        0x68 => ailments.asleep().then_some(None),
        0x69 => ailments.has(Ailments::PARALYZED).then_some(None),
        // `$4235`: a sleeper (`$DB02` bit 7) gets `$BD`.
        0x15 | 0x16 | 0x6a => ailments.asleep().then_some(Some(0xbd)),
        // `$42D8`: an already confused monster gets `$BE`.
        0x19 | 0x6e => ailments.has(Ailments::CONFUSED).then_some(Some(0xbe)),
        // `$497B`: PoisonGas refuses any poison, PoisonAir only its own.
        0x6c => ailments.poisoned().then_some(None),
        0x6d => ailments.has(Ailments::POISON_AIR).then_some(None),
        // Surround (`$DB03` bit 1) and SandStorm/Radiant (`$DB07` bits 0-1).
        0x18 => (*marks & 1 != 0).then_some(None),
        0x72 | 0x73 => (*marks & 2 != 0).then_some(None),
        // StopSpell, PalsyAir, Curse and the stuns refuse their own bit.
        _ => (bit != Ailments::DOOMED && ailments.has(bit)).then_some(None),
    };
    if let Some(message) = refusal {
        if let Some(m) = message {
            result.push_str(&rom_line(m, name));
        }
        return false;
    }
    // `$52:$65FF`: LegSweep/BigTrip never reach a flier (species record byte
    // 4, `$DB8B` bit 4): `$C1` instead of the usual `$C9` (`$4B5C`).
    let flier = matches!(id, 0x7b | 0x7c) && species(target).can_fly;
    // Each handler's own check (`rules::ailment_check`); `$DB05` bit 6 is
    // MagicWall, bit 7 EerieLite.
    if flier
        || !rules::lazy_roll(
            || rng.byte(),
            |byte| rules::ailment_check(id, rank, byte, db05, focus),
        )
    {
        let message = match id {
            // The riders' follow-ups fail silently (`$52:$7B70`).
            0x67..=0x69 => None,
            0x15 | 0x16 | 0x6a => Some(0xbc),
            0x6b..=0x6d => Some(failed(0xc3)),
            0x6f | 0x72 | 0x73 => Some(failed(0xb8)),
            0x78 => Some(0xc8),
            0x79 | 0x7d => Some(failed(0xca)),
            0x7b | 0x7c => Some(if flier { 0xc1 } else { 0xc9 }),
            _ => Some(0xb8),
        };
        if let Some(m) = message {
            result.push_str(&rom_line(m, name));
        }
        return false;
    }
    // The bits stack: the ROM keeps every ailment in its own bit, and none of
    // them ages at the round end (`$50:$6ABC`).
    let message = match id {
        0x18 => {
            *marks |= 1;
            0x98
        }
        0x72 | 0x73 => {
            *marks |= 2;
            id as u8 + 0x30
        }
        // Sleep starts at counter 3 (`DB02 |= $8C`).
        0x15 | 0x16 | 0x6a | 0x68 => {
            ailments.fall_asleep();
            variant(0xcc)
        }
        // PoisonGas `set 0, res 1` (`$49BB`); PoisonHit only `set 0` (`$7B60`).
        0x6c | 0x67 => {
            if id == 0x6c {
                ailments.clear(Ailments::POISON_AIR);
            }
            ailments.set(Ailments::POISON);
            0xce
        }
        0x6d => {
            ailments.clear(Ailments::POISON);
            ailments.set(Ailments::POISON_AIR);
            0xd0
        }
        _ => {
            ailments.set(bit);
            match id {
                0x12 | 0x13 | 0x71 => variant(0xe8),
                0x17 => variant(0x88),
                0x19 | 0x6e => variant(0x8e),
                0x69 | 0x6b => 0xcf,
                0x6f => 0xd1,
                0x78 => 0xa6,
                0x79 => 0xa8,
                0x7b | 0x7c => 0xab,
                _ => 0xaa,
            }
        }
    };
    result.push_str(&rom_line(message, name));
    true
}
/// Messages `$6D/$69/$6B` (`$53:$5246`) and `$67` (`$53:$532B`) for the
/// supported tendency flags.
fn tendency_announcement(flags: u8, skill: Option<usize>, name: &str) -> String {
    let mut text = String::new();
    if flags & rules::ROUND_BATTLE_CRY != 0 {
        text = rom_text(0x6d, name, "", "");
    } else if flags & rules::ROUND_FOCUS != 0 {
        text = rom_text(0x69, name, "", "");
    } else if flags & rules::ROUND_CELESTIAL != 0 {
        text = rom_text(0x6b, name, "", "");
    }
    let critical = skill.is_some_and(|id| id < SKILLS.len() && SKILLS[id].flags8 & 0x10 != 0);
    let second = if flags & rules::ROUND_FEAR_GUARD != 0 {
        rom_text(0x68, name, "", "")
    } else if flags & rules::ROUND_FULL_FORCE != 0 && critical {
        rom_text(0x67, name, "", "")
    } else {
        String::new()
    };
    if !second.is_empty() {
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(&second);
    }
    text
}
/// Ward skills: Barrier `$43C0`, TwinHits `$43FB`, MagicWall `$4415` and
/// Ironize `$447F` (bank `$52` handlers).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WardSkill {
    Barrier,
    TwinHits,
    MagicWall,
    Ironize,
}
pub fn ward_skill(id: usize) -> Option<WardSkill> {
    match id {
        0x24 => Some(WardSkill::Barrier),
        0x25 => Some(WardSkill::TwinHits),
        0x26 => Some(WardSkill::MagicWall),
        0x2a => Some(WardSkill::Ironize),
        _ => None,
    }
}
/// Defender state consulted by one physical strike.
#[derive(Clone, Copy, Default)]
struct Guarding {
    guard: u8,
    fear: bool,
    fierce: bool,
    first: bool,
    /// Attacker's TwinHits state.
    twin: bool,
    /// Target's Ironize count.
    iron: u8,
    /// Target used SideStep (`$DB07` bits 2-3): 50% dodge in `attack_lands`.
    side_step: bool,
    /// Target used Beserker (`$DB08` bit 2): unguarded physical hits double.
    berserk: bool,
    /// Target's `$DB42` bit 7 (SideStep's low-evasion roll).
    easy_dodge: bool,
    /// Target's MagicWall (`$DB05` bit 6).
    magic_wall: bool,
    /// Target is airborne after HighJump (`$DB06` bit 2).
    airborne: bool,
    /// A party target's own roster `+$68` ranks (bred monsters inherit them);
    /// `None` uses the species row.
    ranks: Option<[u8; 27]>,
}
/// Messages `$93`, `$94` and `$90` (Barrier and MagicWall use [`veil_text`]
/// or nothing).
fn ward_text(ward: WardSkill, name: &str, gang: bool) -> String {
    rom_line(
        match ward {
            WardSkill::Barrier => 0x99,
            WardSkill::MagicWall => 0x9b,
            WardSkill::Ironize if gang => 0x93,
            WardSkill::Ironize => 0x94,
            WardSkill::TwinHits => 0x90,
        },
        name,
    )
}
/// Page 1 `$09`-`$0B` (`$52:$43EA`): the Barrier veil over one monster, a
/// gang or the monsters.
fn veil_text(class: usize, name: &str) -> String {
    format!(" {}", page1_text(0x09 + class.min(2), name))
}
/// Message `$DD`.
fn iron_worn_text(name: &str) -> String {
    rom_text(0xdd, name, "", "")
}
/// Message `$BA`.
fn iron_text(name: &str) -> String {
    rom_line(0xba, name)
}
impl Game {
    pub fn field_skills(&self) -> Vec<usize> {
        let Some(m) = self.party.get(self.active_index) else {
            return vec![];
        };
        if m.hp == 0 {
            return vec![];
        }
        m.learned_skills
            .iter()
            .copied()
            .filter(|&id| {
                id < SKILLS.len()
                    && matches!(
                        SKILLS[id].name,
                        "Heal"
                            | "HealMore"
                            | "HealAll"
                            | "HealUs"
                            | "HealUsAll"
                            | "Vivify"
                            | "Revive"
                            | "Antidote"
                            | "NumbOff"
                            | "DeChaos"
                            | "CurseOff"
                    )
            })
            .collect()
    }
    pub fn affect_enemy(&mut self, id: usize, result: &mut String) -> bool {
        // `$53:$51AA`: in a fixed non-arena battle (`$DB73` = 1), Beat, Defeat,
        // K.O.Dance, PalsyAir and Paralyze's follow-up never land on an
        // opponent (Paralyze's silently).
        let name = self.enemy_name();
        if self.special_gate() && matches!(id, 0x12 | 0x13 | 0x69 | 0x6b | 0x71) {
            // `$5C51` fails with `$B8`; PalsyAir's `$C3` becomes `$B8` against
            // an opponent (`$5C07`).
            if id != 0x69 {
                result.push_str(&rom_line(0xb8, &name));
            }
            return false;
        }
        let focus = self.acting_flags & rules::ROUND_FOCUS != 0;
        let wall = self.enemy_wards.magic_wall;
        if is_stat_skill(id) {
            apply_stat_skill(
                id,
                species(self.enemy().species_id).resistances,
                self.enemy().stats,
                &mut self.enemy_battle_defense,
                &mut self.enemy_battle_agility,
                true,
                focus,
                wall,
                &name,
                &mut self.rng,
                result,
            )
        } else {
            apply_ailment(
                &mut self.enemy_ailments,
                &mut self.enemy_accuracy_marks,
                id,
                ENEMIES[self.enemy_id].species_id,
                species(ENEMIES[self.enemy_id].species_id).resistances,
                focus,
                u8::from(wall) << 6 | u8::from(self.enemy_wards.has(ST_EERIE)) << 7,
                &name,
                false,
                &mut self.rng,
                result,
            )
        }
    }
    pub fn affect_party(&mut self, target: usize, id: usize, result: &mut String) -> bool {
        let name = String::from(self.party[target].display_name());
        let focus = self.acting_flags & rules::ROUND_FOCUS != 0;
        let wall = self.party[target].wards.magic_wall;
        let ranks = self.party[target].resistance_ranks();
        let m = &mut self.party[target];
        if is_stat_skill(id) {
            apply_stat_skill(
                id,
                ranks,
                m.stats,
                &mut m.battle_defense,
                &mut m.battle_agility,
                false,
                focus,
                wall,
                &name,
                &mut self.rng,
                result,
            )
        } else {
            apply_ailment(
                &mut m.ailments,
                &mut m.accuracy_marks,
                id,
                m.species,
                ranks,
                focus,
                u8::from(wall) << 6 | u8::from(m.wards.has(ST_EERIE)) << 7,
                &name,
                true,
                &mut self.rng,
                result,
            )
        }
    }
    /// One strike in the original order (`$53:$51E8`, per target): the
    /// step word (`$5421`), airborne and iron checks, easy dodge (`$5622`),
    /// accuracy (`$5747`), the critical gate (`$586A`), then the handler's
    /// damage (`$52:$60D7`, skipped by a critical, which reuses the gate's
    /// word), the BladeD counter (`$52:$6ECF`, `$7C16`), battle cry
    /// (`$53:$59C3`) and the target guard (`$53:$59EC`).
    #[allow(clippy::too_many_arguments)]
    fn physical_hit(
        &mut self,
        attacker: usize,
        attack: i32,
        marks: u8,
        target: usize,
        defense: i32,
        agility: i32,
        status: Ailments,
        enemy: bool,
        rear: bool,
        id: usize,
        flags: u8,
        guarding: Guarding,
    ) -> PhysicalHit {
        let s = SKILLS[id];
        // `$53:$5421`: every target step draws a word that nothing reads
        // (unless a dodge check already drew it).
        if !std::mem::take(&mut self.step_drawn) {
            self.rng.word();
        }
        // `$53:$5427`: record byte 9 bit 5 cannot reach an airborne target
        // (`$C1`); `$5747` turns other byte-7-bit-7 strikes away the same way.
        if guarding.airborne && (s.flags9 & 0x20 != 0 || s.flags7 & 0x80 != 0) {
            return PhysicalHit {
                dodged: true,
                unreached: true,
                ..PhysicalHit::default()
            };
        }
        if rules::iron_blocks(guarding.iron, id, s.flags8, true) {
            return PhysicalHit {
                iron: true,
                ..PhysicalHit::default()
            };
        }
        let helpless = status.helpless();
        // `$53:$5640`: a target that can act and holds `$DB42` bit 7 easily
        // dodges any byte-8-bit-7 action before the accuracy roll.
        if guarding.easy_dodge && s.flags8 & 0x80 != 0 && !helpless {
            return PhysicalHit {
                dodged: true,
                ..PhysicalHit::default()
            };
        }
        let mut word = self.rng.word();
        if !rules::attack_lands(
            s.flags7,
            s.flags8,
            marks,
            agility,
            !helpless,
            guarding.side_step,
            false,
            word,
        ) {
            return PhysicalHit::default();
        }
        // The critical paths (`$53:$586A`). Full force (`$DB42` bit 0) and
        // TwinHits (`$DB03` bit 3) skip the gate's draw, so full force reads
        // the accuracy word.
        // EvilSlash and Massacre (byte 8 bit 4 clear) skip the gate; their
        // handlers draw nothing and read the accuracy word.
        let mut critical = None;
        if id == 0x40 {
            if !rules::evil_slash_lands(helpless, word as u8) {
                return PhysicalHit::default();
            }
            critical = Some(rules::critical_damage(attack, word, false));
        } else if id == 0x3f {
            // Massacre sets the critical flag (`$DB04` bit 7) outright.
            critical = Some(rules::critical_damage(attack, word, false));
        } else if !rules::twin_hits_applies(guarding.twin, s.flags8) && s.flags8 & 0x10 != 0 {
            if flags & rules::ROUND_FULL_FORCE == 0 {
                word = self.rng.word();
            }
            let info = species(attacker);
            // `$53:$589B`: full force takes the critical path without the species roll.
            if flags & rules::ROUND_FULL_FORCE != 0
                || rules::critical_hit(
                    if enemy {
                        info.critical_enemy_raw
                    } else {
                        info.critical_party_raw
                    },
                    word as u8,
                )
            {
                critical = Some(rules::critical_damage(attack, word, id == 0x51));
            }
        }
        let mut damage = match critical {
            Some(damage) => damage,
            None => {
                let word = self.rng.word();
                let info = species(target);
                let rank = if s.damage_class == 6 && (1..=26).contains(&s.status_id) {
                    guarding.ranks.unwrap_or(info.resistances)[s.status_id as usize - 1]
                } else {
                    0
                };
                let families = ["Dragon", "Beast", "Flying", "Devil", "Zombie", "Material"];
                let matched = (0x49..=0x4e).contains(&id) && info.family == families[id - 0x49];
                let mut ordinary = rules::physical_skill_damage(
                    rules::physical_damage(
                        rules::physical_skill_attack(attack, id),
                        defense,
                        word,
                        rear,
                    ),
                    id,
                    rank,
                    matched,
                    info.metal_body,
                    guarding.magic_wall,
                );
                // `$52:$6304/$6349/$633B` + `$6AC0`: family bonus via `$6979`.
                if (0xd6..=0xd8).contains(&id)
                    && info.family == ["Slime", "Bug", "Plant"][id - 0xd6]
                {
                    ordinary = rules::family_bonus(ordinary);
                }
                match id {
                    // Beserker (`$52:$6220`) doubles its own normal damage.
                    0x3d => ordinary = (ordinary.clamp(0, 0xffff) * 2) & 0xffff,
                    0x57 => ordinary = rules::rain_slash_damage(ordinary, self.sweep_index),
                    // HighJump's landing (`$52:$46EE`) scales its strike by 1.5.
                    0x42 => ordinary = rules::family_bonus(ordinary),
                    _ => {}
                }
                if rules::twin_hits_applies(guarding.twin, s.flags8) {
                    ordinary = rules::twin_hits_damage(ordinary);
                }
                ordinary
            }
        };
        let critical = critical.is_some();
        // `$52:$6ECF` → `$7BEC`: the counter draws only against a target
        // that can act (`$2F76`).
        let mut counter = None;
        if rules::blade_counter_applies(guarding.guard, s.flags7, guarding.first) && !helpless {
            let byte = self.rng.byte();
            counter = Some(
                if rules::blade_counter_succeeds(damage, byte, guarding.fierce) {
                    // `$52:$7CBD` stores the halved damage before the attack resumes.
                    damage /= 2;
                    damage
                } else {
                    0
                },
            );
        }
        // `$53:$5971/$5998` both continue to the battle-cry multiplier at `$59C3`.
        if flags & rules::ROUND_BATTLE_CRY != 0 {
            damage = rules::battle_cry_damage(damage);
        }
        // A Beserker target takes double unguarded physical damage, except
        // from Ramming and Kamikaze (`$53:$59EC` guard type 0).
        if guarding.berserk
            && guarding.guard == 0
            && s.flags7 & 0x80 != 0
            && !matches!(id, 0x3c | 0x3e)
        {
            damage = (damage.clamp(0, 0xffff) * 2) & 0xffff;
        }
        PhysicalHit {
            damage: rules::guarded_damage(damage, guarding.guard, s.flags7, guarding.fear),
            critical,
            counter,
            ..PhysicalHit::default()
        }
    }
    /// `$58:$5955`: the size class of a target's group for messages (`$DD72`):
    /// 0 a lone monster, 1 a gang (any party, or opponents of one species),
    /// 2 a mixed group. Outside link play a party gang is named after the
    /// target itself (`$58:$59DC`).
    fn group_class(&self, party: bool) -> (usize, String) {
        if party {
            let living: Vec<_> = self.party.iter().filter(|m| m.hp > 0).collect();
            let name = living
                .first()
                .map(|m| String::from(m.display_name()))
                .unwrap_or_default();
            (usize::from(living.len() > 1), name)
        } else {
            let living = self.living_opponents();
            let species_of = |slot: usize| ENEMIES[self.opponent(slot).id].species_id;
            let name = living
                .first()
                .map(|&slot| String::from(species(species_of(slot)).name))
                .unwrap_or_default();
            let class = match living.len() {
                0 | 1 => 0,
                _ if living
                    .iter()
                    .all(|&s| species_of(s) == species_of(living[0])) =>
                {
                    1
                }
                _ => 2,
            };
            (class, name)
        }
    }
    /// Party ward casts (bank `$52`): Barrier (`$43C0`), MagicWall (`$4415`)
    /// and Ironize (`$447F`) cover every standing member; TwinHits (`$43FB`)
    /// marks the target.
    fn party_cast_ward(&mut self, ward: WardSkill, target: usize, result: &mut String) {
        let living: Vec<_> = (0..self.party.len())
            .filter(|&i| self.party[i].hp > 0)
            .collect();
        match ward {
            WardSkill::TwinHits => {
                // `$90`, or nothing (`$548D`) when already doubled.
                let slot = target.min(self.party.len() - 1);
                let m = &mut self.party[slot];
                if !m.wards.twin {
                    m.wards.twin = true;
                    result.push_str(&ward_text(ward, &String::from(m.display_name()), false));
                }
            }
            WardSkill::Barrier => {
                let mut changed = false;
                for &i in &living {
                    changed |= !self.party[i].wards.barrier;
                    self.party[i].wards.barrier = true;
                }
                if changed {
                    let (class, name) = self.group_class(true);
                    result.push_str(&veil_text(class, &name));
                }
            }
            // MagicWall queues no message (`$4430`).
            WardSkill::MagicWall => {
                for &i in &living {
                    self.party[i].wards.magic_wall = true;
                }
            }
            WardSkill::Ironize => {
                for &i in &living {
                    self.party[i].wards.iron = 3;
                }
                // `$52:$5506`: `$93` for several standing members, else `$94`.
                if let Some(&first) = living.first() {
                    let name = String::from(self.party[first].display_name());
                    result.push_str(&ward_text(ward, &name, living.len() > 1));
                }
            }
        }
    }
    /// Enemy ward casts: Barrier and MagicWall cover every opponent; Ironize
    /// (`$447F` outside link play) and TwinHits affect the caster only.
    fn enemy_cast_ward(&mut self, ward: WardSkill, result: &mut String) {
        let caster = self.current_opponent();
        let name = self.enemy_name();
        let slots = if matches!(ward, WardSkill::Barrier | WardSkill::MagicWall) {
            self.living_opponents()
        } else {
            vec![caster]
        };
        let mut changed = false;
        for slot in slots {
            self.select_opponent(slot);
            let w = &mut self.enemy_wards;
            match ward {
                WardSkill::Barrier => {
                    changed |= !w.barrier;
                    w.barrier = true;
                }
                WardSkill::MagicWall => w.magic_wall = true,
                WardSkill::TwinHits => {
                    changed |= !w.twin;
                    w.twin = true;
                }
                WardSkill::Ironize => {
                    changed = true;
                    w.iron = 3;
                }
            }
        }
        self.select_opponent(caster);
        match ward {
            WardSkill::Barrier if changed => {
                let (class, gang) = self.group_class(false);
                result.push_str(&veil_text(class, &gang));
            }
            WardSkill::TwinHits | WardSkill::Ironize if changed => {
                result.push_str(&ward_text(ward, &name, false));
            }
            _ => {}
        }
    }
    pub fn party_physical_hit(&mut self, actor: usize, id: usize) -> PhysicalHit {
        let a = &self.party[actor];
        let guarding = Guarding {
            guard: self.enemy_wards.guard,
            first: self.strike_pass == 0,
            twin: a.wards.twin,
            iron: self.enemy_wards.iron,
            side_step: self.enemy_wards.has(ST_SIDE_STEP),
            magic_wall: self.enemy_wards.magic_wall,
            airborne: self.enemy_wards.airborne(),
            berserk: self.enemy_wards.has(ST_BESERK),
            ..Guarding::default()
        };

        let hit = self.physical_hit(
            a.species,
            a.stats.attack,
            a.accuracy_marks,
            self.enemy().species_id,
            self.enemy_defense(),
            self.enemy_agility(),
            self.enemy_ailments,
            false,
            false,
            id,
            self.acting_flags,
            guarding,
        );
        if id == 0x3d {
            self.party[actor].wards.states |= ST_BESERK;
        }
        // `$52:$7CA9`: the counter comes off first; even a knocked-out
        // attacker's strike still lands (`$7D22` → `$7D6D`, group 5).
        if let Some(back) = hit.counter.filter(|&n| n > 0) {
            let m = &mut self.party[actor];
            m.hp = (m.hp - back).max(0);
        }
        hit
    }
    /// A strike a dodge turned onto the attacker's own side: the same full
    /// strike (accuracy, gate, damage) against an ally.
    pub fn same_side_hit(&mut self, actor: Who, target: Who, id: usize) -> PhysicalHit {
        let marks = match actor {
            Who::Party(i) => self.party[i].accuracy_marks,
            Who::Enemy(slot) => {
                self.select_opponent(slot);
                self.enemy_accuracy_marks
            }
        };
        let wards = self.who_wards(target);
        let guarding = Guarding {
            guard: wards.guard,
            first: self.strike_pass == 0,
            twin: self.who_wards(actor).twin,
            iron: wards.iron,
            side_step: wards.has(ST_SIDE_STEP),
            berserk: wards.has(ST_BESERK),
            magic_wall: wards.magic_wall,
            airborne: wards.airborne(),
            ranks: match target {
                Who::Party(i) => Some(self.party[i].resistance_ranks()),
                Who::Enemy(_) => None,
            },
            ..Guarding::default()
        };
        let (defense, agility) = self.who_defense_agility(target);
        self.physical_hit(
            self.who_species(actor),
            self.who_base(actor).attack,
            marks,
            self.who_species(target),
            defense,
            agility,
            self.who_ailments(target),
            matches!(actor, Who::Enemy(_)),
            target == Who::Party(2),
            id,
            0,
            guarding,
        )
    }
    pub fn enemy_physical_hit(&mut self, target: usize, id: usize) -> PhysicalHit {
        let d = &self.party[target];
        let flags = self.party_round_flags.get(target).copied().unwrap_or(0);
        let guarding = Guarding {
            guard: d.wards.guard,
            fear: flags & rules::ROUND_FEAR_GUARD != 0,
            fierce: flags & rules::ROUND_BLADE_GUARD != 0,
            first: self.strike_pass == 0,
            twin: self.enemy_wards.twin,
            iron: d.wards.iron,
            side_step: d.wards.has(ST_SIDE_STEP),
            berserk: d.wards.has(ST_BESERK),
            easy_dodge: flags & rules::ROUND_EASY_DODGE != 0,
            magic_wall: d.wards.magic_wall,
            airborne: d.wards.airborne(),
            ranks: Some(d.resistance_ranks()),
        };
        if id == 0x3d {
            self.enemy_wards.states |= ST_BESERK;
        }
        let hit = self.physical_hit(
            self.enemy().species_id,
            self.enemy().stats.attack,
            self.enemy_accuracy_marks,
            d.species,
            d.defense(),
            d.agility(),
            d.ailments,
            true,
            target == 2,
            id,
            0,
            guarding,
        );
        if let Some(back) = hit.counter.filter(|&n| n > 0) {
            self.enemy_hp = (self.enemy_hp - back).max(0);
        }
        hit
    }
    /// Messages `$D5/$D6/$6A` and the counter damage line.
    fn counter_text(
        hit: PhysicalHit,
        defender: &str,
        attacker: &str,
        attacker_party: bool,
        fierce: bool,
        attacker_down: bool,
    ) -> String {
        if hit.iron {
            return iron_text(defender);
        }
        if hit.unreached {
            return rom_line(0xc1, defender);
        }
        if hit.dodged {
            return rom_line(0x6e, defender);
        }
        // The attacker takes the counter as `$82` (`$83` for a party member);
        // `$52:$7D22` then shows `$E3` + its side when it fell.
        let mut text = match hit.counter {
            None => return String::new(),
            Some(0) => return rom_line(0xd6, defender),
            Some(n) if fierce => {
                rom_line(0x6a, defender) + &damage_line(attacker, n, attacker_party)
            }
            Some(n) => rom_line(0xd5, defender) + &damage_line(attacker, n, attacker_party),
        };
        if attacker_down {
            text.push_str(&rom_line(
                if attacker_party { 0xe3 } else { 0xe4 },
                attacker,
            ));
        }
        text
    }
    pub fn party_counter_text(&self, actor: usize, hit: PhysicalHit) -> String {
        Self::counter_text(
            hit,
            &self.enemy_name(),
            &String::from(self.party[actor].display_name()),
            true,
            false,
            hit.counter.is_some_and(|n| n > 0) && self.party[actor].hp == 0,
        )
    }
    pub fn enemy_counter_text(&self, target: usize, hit: PhysicalHit) -> String {
        let fierce = self.party_round_flags.get(target).copied().unwrap_or(0)
            & rules::ROUND_BLADE_GUARD
            != 0;
        Self::counter_text(
            hit,
            &String::from(self.party[target].display_name()),
            &self.enemy_name(),
            false,
            fierce,
            hit.counter.is_some_and(|n| n > 0) && self.enemy_hp == 0,
        )
    }
    pub fn use_skill(&mut self, id: usize, target: usize, in_field: bool) {
        if id >= SKILLS.len()
            || (in_field && target >= self.party.len())
            || (matches!(SKILLS[id].target_mode, 0x21 | 0x22 | 0x41) && target >= self.party.len())
        {
            return;
        }
        if !in_field && !self.resolving_round {
            self.submit_battle_action(PlannedAction {
                kind: ActionKind::Skill,
                id,
                target,
            });
            return;
        }
        let actor = self.active_index;
        let s = SKILLS[id];
        let landing = !in_field && self.lands_high_jump(Who::Party(actor), id);
        // Farewell and MegaMagic (`mp 999`) spend all remaining MP.
        let cost = if landing {
            0
        } else if s.mp_cost >= 999 {
            self.party[actor].mp.max(1)
        } else {
            s.mp_cost
        };
        let shut = if in_field {
            None
        } else {
            crate::skill_effects::shut_message(self.party[actor].wards, id)
        };
        if self.party[actor].mp < cost
            || spell_blocked(self.party[actor].ailments, s)
            || (in_field && self.party[actor].ailments.has(Ailments::STOP_SPELL))
            || shut.is_some()
        {
            // `$1D` MP shortage, `$20`/`$21` shut, `$1E` a blocked spell.
            let message = if self.party[actor].mp < cost {
                0x1d
            } else {
                shut.unwrap_or(0x1e)
            };
            self.battle_message = rom_text(
                message,
                &String::from(self.party[actor].display_name()),
                &String::from(s.name),
                "",
            );
            self.in_skill_menu = false;
            self.in_target_menu = false;
            self.scene = Scene::Message;
            if !in_field {
                self.return_scene = Scene::Battle;
            }
            self.save_game();
            return;
        }
        // `$53:$4A10`: a celestial-light cast skips the MP deduction.
        self.spent_mp = cost;
        if self.acting_flags & rules::ROUND_CELESTIAL == 0 {
            self.party[actor].mp -= cost;
        }
        // In battle each target's step draws (`target_step`) and the power
        // reads its `$C899`; strikes draw inside `physical_hit`.
        let strike = !in_field && is_strike(id);
        let mut amount = if in_field {
            rules::skill_power(s.party_min, s.party_range, self.rng.byte())
        } else {
            0
        };
        let target_name = if matches!(s.target_mode, 0x21 | 0x22 | 0x41) {
            String::from(self.party[target.min(self.party.len() - 1)].display_name())
        } else if matches!(id, 0x4f | 0xac) {
            self.opponents_group_name()
        } else {
            self.enemy_name()
        };
        let mut result = if landing {
            rom_text(
                0x33,
                &String::from(self.party[actor].display_name()),
                "",
                "",
            )
        } else {
            announcement(
                id,
                &String::from(self.party[actor].display_name()),
                &String::from(s.name),
                &target_name,
            )
            .trim_start()
            .to_string()
        };
        if let Some(ward) = ward_skill(id) {
            if !in_field {
                self.target_step();
            }
            self.party_cast_ward(ward, target, &mut result);
        } else if !in_field && crate::skill_effects::is_special(id) {
            if !strike {
                self.target_step();
            }
            let t = if matches!(s.target_mode, 0x21 | 0x22 | 0x41) {
                Who::Party(target)
            } else {
                Who::Enemy(self.current_opponent())
            };
            self.special_skill(id, Who::Party(actor), t, &mut result);
        } else if matches!(s.target_mode, 0x21 | 0x22 | 0x41) {
            let first = if s.target_mode == 0x22 {
                0
            } else if s.target_mode == 0x41 {
                actor
            } else {
                target
            };
            let last = if s.target_mode == 0x22 {
                self.party.len()
            } else {
                first + 1
            };
            let mut applied = false;
            for i in first..last.min(self.party.len()) {
                if self.party[i].hp == 0 && !matches!(s.name, "Vivify" | "Revive") {
                    continue;
                }
                if !in_field {
                    let byte = self.target_step();
                    amount = rules::skill_power(s.party_min, s.party_range, byte);
                }
                if i != actor && rules::iron_blocks(self.party[i].wards.iron, id, s.flags8, true) {
                    result.push_str(&iron_text(&String::from(self.party[i].display_name())));
                    applied = true;
                    continue;
                }
                if let Some(guard) = rules::guard_type(id) {
                    // The guard announcement (`$50`-`$55`) is the whole message.
                    self.party[i].wards.guard = guard;
                    applied = true;
                } else if matches!(
                    s.name,
                    "Heal"
                        | "HealMore"
                        | "HealAll"
                        | "HealUs"
                        | "HealUsAll"
                        | "Hustle"
                        | "Meditate"
                ) {
                    let m = &mut self.party[i];
                    let heal = if s.party_min >= 999 {
                        m.stats.hp
                    } else {
                        amount
                    };
                    m.hp = (m.hp + heal).min(m.stats.hp);
                    // `$84`; the ROM names no amount.
                    result.push_str(&rom_line(0x84, &String::from(m.display_name())));
                    applied = true;
                } else if matches!(s.name, "Vivify" | "Revive") {
                    let m = &mut self.party[i];
                    let name = String::from(m.display_name());
                    if m.hp == 0 {
                        m.hp = if s.name == "Revive" {
                            m.stats.hp
                        } else {
                            (m.stats.hp / 2).max(1)
                        };
                        m.ailments = Ailments::NONE;
                        result.push_str(&rom_line(0x9e, &name));
                    } else {
                        result.push_str(&rom_line(0xbb, &name));
                    }
                    applied = true;
                } else if matches!(s.name, "Antidote" | "NumbOff" | "DeChaos" | "CurseOff") {
                    // Antidote `& $FC` (`$52:$458F`, `$9C`), NumbOff `& $33`
                    // (`$45A7`: `$9D` when paralyzed, else `$DB`), DeChaos `& $EF`
                    // (`$45D8`, `$DC`) and CurseOff `& $DF` (`$45FE`, `$9F`). A
                    // monster without the ailment gets `$BB`.
                    let m = &mut self.party[i];
                    let name = String::from(m.display_name());
                    let (mask, message) = match s.name {
                        "Antidote" => (Ailments::POISON | Ailments::POISON_AIR, 0x9c),
                        "NumbOff" => (
                            Ailments::ASLEEP | Ailments::SLEEP_COUNTER | Ailments::PARALYZED,
                            if m.ailments.has(Ailments::PARALYZED) {
                                0x9d
                            } else {
                                0xdb
                            },
                        ),
                        "DeChaos" => (Ailments::CONFUSED, 0xdc),
                        _ => (Ailments::CURSED, 0x9f),
                    };
                    if m.ailments.has(mask) {
                        m.ailments.clear(mask);
                        result.push_str(&rom_line(message, &name));
                    } else {
                        result.push_str(&rom_line(0xbb, &name));
                    }
                    applied = true;
                } else if is_stat_skill(id) {
                    self.affect_party(i, id, &mut result);
                    applied = true;
                }
            }
            if !applied {
                result.push_str(&rom_line(0xbb, ""));
            }
        } else {
            let mut targets = if s.target_mode == 0x12 {
                self.living_opponents()
            } else {
                vec![self.current_opponent()]
            };
            // SuckAll draws every breath aimed at its side (`$53:$547D`).
            if crate::skill_effects::is_breath(id)
                && let Some(&sucker) = targets
                    .iter()
                    .find(|&&slot| self.opponent(slot).wards.has(ST_SUCK_ALL))
            {
                targets = vec![sucker];
            }
            for (index, slot) in targets.into_iter().enumerate() {
                self.select_opponent(slot);
                let amount = if strike {
                    0
                } else if in_field {
                    if index == 0 {
                        amount
                    } else {
                        rules::skill_power(s.party_min, s.party_range, self.rng.byte())
                    }
                } else {
                    let byte = self.target_step();
                    rules::skill_power(s.party_min, s.party_range, byte)
                };
                self.apply_offensive_skill(id, actor, amount, &mut result);
            }
        }
        self.in_skill_menu = false;
        self.in_target_menu = false;
        if !in_field && self.enemy_hp == 0 {
            self.complete_win(&mut result);
            self.battle_message = result;
            return;
        }
        self.battle_message = result;
        self.scene = Scene::Message;
        if !in_field {
            self.return_scene = Scene::Battle;
        }
        self.save_game();
    }
    fn apply_offensive_skill(&mut self, id: usize, actor: usize, amount: i32, result: &mut String) {
        use crate::skill_effects::Reaction;
        let s = SKILLS[id];
        if rules::iron_blocks(self.enemy_wards.iron, id, s.flags8, true) {
            result.push_str(&iron_text(&self.enemy_name()));
            return;
        }
        let slot = self.current_opponent();
        if s.flags7 & 0x80 != 0 && s.category >> 4 == 1 && s.party_min == 0 {
            match self.redirect_strike(Who::Party(actor), Who::Enemy(slot), id, result) {
                Who::Enemy(other) => self.select_opponent(other),
                ally => {
                    self.who_strike(Who::Party(actor), ally, id, result);
                    self.select_opponent(slot);
                    return;
                }
            }
        } else if self.skill_reaction(Who::Party(actor), Who::Enemy(slot), id, result)
            != Reaction::None
        {
            self.select_opponent(slot);
            return;
        }
        let victim = self.current_opponent();
        self.apply_offensive_effect(id, actor, amount, result);
        self.imitate_back(Who::Enemy(victim), Who::Party(actor), id, result);
        self.select_opponent(victim);
    }
    fn apply_offensive_effect(
        &mut self,
        id: usize,
        actor: usize,
        amount: i32,
        result: &mut String,
    ) {
        let s = SKILLS[id];
        if s.damage_class == 3 && s.party_min == 0 && !is_physical_rider(id) {
            self.affect_enemy(id, result);
            if self.enemy_ailments.has(Ailments::DOOMED) {
                self.enemy_ailments.clear(Ailments::DOOMED);
                self.enemy_hp = 0;
            }
        } else if s.category >> 4 == 1 {
            if s.party_min > 0 {
                let mut damage = rules::barrier_damage(
                    self.skill_damage_vs(
                        id,
                        amount,
                        crate::skill_effects::Who::Enemy(self.current_opponent()),
                    ),
                    self.enemy_wards.barrier,
                    id,
                );
                if self.acting_flags & rules::ROUND_BATTLE_CRY != 0 {
                    damage = rules::battle_cry_damage(damage);
                }
                damage = rules::guarded_damage(damage, self.enemy_wards.guard, s.flags7, false);
                self.enemy_hp = (self.enemy_hp - damage).max(0);
                let name = self.enemy_name();
                result.push_str(&damage_line(&name, damage, false));
                if self.enemy_hp == 0 {
                    result.push_str(&knockout_line(&name, false));
                }
            } else {
                let passes = match id {
                    0x50 => 2,
                    0x51 => 4,
                    _ => 1,
                };
                for pass in 0..passes {
                    // A counter that knocked the attacker out ends the passes.
                    if self.party[actor].hp == 0 {
                        break;
                    }
                    // `$52:$6F71/$6F83`: QuadHits takes a random living
                    // opponent before every later pass; BiAttack keeps its
                    // target and re-picks only after a knockout. `$58:$63FD`
                    // takes living battler `$C899 % count`.
                    if id == 0x51 && pass > 0 || self.enemy_hp == 0 {
                        let living = self.living_opponents();
                        if living.is_empty() {
                            break;
                        }
                        let slot = living[usize::from(self.rng.byte()) % living.len()];
                        self.select_opponent(slot);
                        if self.enemy_hp == 0 {
                            break;
                        }
                    }
                    self.strike_pass = pass;
                    let hit = self.party_physical_hit(actor, id);
                    self.strike_pass = 0;
                    result.push_str(&self.party_counter_text(actor, hit));
                    self.enemy_hp = (self.enemy_hp - hit.damage).max(0);
                    let name = self.enemy_name();
                    if hit.critical {
                        result.push_str(&critical_line());
                    }
                    if !hit.dodged {
                        result.push_str(&damage_line(&name, hit.damage, false));
                    }
                    if self.enemy_hp == 0 {
                        result.push_str(&knockout_line(&name, false));
                    } else if hit.damage > 0 {
                        let slot = self.current_opponent();
                        self.struck(crate::skill_effects::Who::Enemy(slot), id, result);
                    }
                    if is_physical_rider(id) && hit.damage > 0 && self.enemy_hp > 0 {
                        self.affect_enemy(id, result);
                    }
                }
            }
        } else {
            self.affect_enemy(id, result);
        }
    }
    pub fn use_field_item(&mut self, slot: usize, target: usize) {
        if slot >= self.bag.len() {
            return;
        }
        if self.return_scene != Scene::Battle {
            return self.use_item_outside_battle(slot, target);
        }
        let id = self.bag[slot];
        let item = ITEMS[id];
        let battle = self.return_scene == Scene::Battle;
        // A staff's target is an opponent slot (the one chosen when the
        // command was given), not a party member.
        let staff_target = battle && is_battle_staff(id);
        // FireStaff's list names an opponent as `4 + slot`.
        let target = if staff_target && (4..7).contains(&target) {
            target - 4
        } else {
            target
        };
        let target = if staff_target && target >= self.opponent_count() {
            self.current_opponent()
        } else {
            target
        };
        // `$31` items aim at one monster on either side; an opponent is
        // `4 + slot` (`DB89` bit 2).
        let at_opponent = battle && target >= 4 && crate::join_score::either_side(id);
        if at_opponent {
            if target - 4 >= self.opponent_count() || self.opponent(target - 4).hp == 0 {
                return;
            }
            self.select_opponent(target - 4);
        }
        if !staff_target && !at_opponent && target >= self.party.len() {
            return;
        }
        let feeding = at_opponent && (19..=23).contains(&id);
        // `$52:$5984`/`$59E0`: meat fed to one of your own monsters.
        let own_feeding = battle && !at_opponent && (19..=23).contains(&id);
        // `$52:$5589` only refuses a fainted target; the meat handlers
        // (`$5940`/`$59B8`) feed sleeping, paralyzed or stunned opponents and
        // bosses alike.
        let valid_food = feeding && self.enemy_hp > 0;
        let staff = staff_target;
        if battle
            && !self.resolving_round
            && (id <= 12
                || id == BEAST_TAIL
                || valid_food
                || staff
                || own_feeding && self.party[target].hp > 0)
        {
            self.submit_hero_item(id, target);
            return;
        }
        if staff && self.opponent(target).hp > 0 {
            self.select_opponent(target);
        }
        let mut applied = false;
        let mut warp = false;
        let mut staff_text = String::new();
        if staff {
            staff_text = self.staff_effect(id);
            applied = true;
        }
        if valid_food {
            self.recruitment_score = rules::fed_join_score(
                self.recruitment_score,
                SKILLS[175 + id].enemy_min as u16,
                id == 22,
            );
            applied = true;
        }
        let mut foe_line = String::new();
        if at_opponent && id <= 12 {
            let power = self.item_magnitude(id, true);
            (applied, foe_line) = self.item_on_opponent(id, power);
        } else if own_feeding {
            // The battle WLD (`DC23`) drops by the record's party power
            // (`DB4E` = `$0B`), or by 5 for BadMeat, floored at 0.
            let m = &mut self.party[target];
            if m.hp > 0 {
                let power = SKILLS[175 + id].party_min.clamp(0, 255) as u8;
                m.wild = m.wild.saturating_sub(if id == 22 { 5 } else { power });
                applied = true;
            }
        } else if battle && id <= 12 || !battle && item.field_use <= 1 {
            // Calculate a power roll only in branches that used it in the C++ port.
            match id {
                1 | 2 => {
                    if self.party[target].hp > 0
                        && self.party[target].hp < self.party[target].stats.hp
                    {
                        let n = self.item_magnitude(id, battle);
                        let m = &mut self.party[target];
                        m.hp = (m.hp + n).min(m.stats.hp);
                        applied = true;
                    }
                }
                3 if battle => {
                    let n = self.item_magnitude(id, true);
                    for m in &mut self.party {
                        if m.hp > 0 && m.hp < m.stats.hp {
                            m.hp = (m.hp + n).min(m.stats.hp);
                            applied = true;
                        }
                    }
                }
                4 => {
                    for m in &mut self.party {
                        if m.hp > 0 && m.hp < m.stats.hp {
                            m.hp = m.stats.hp;
                            applied = true;
                        }
                    }
                }
                5 | 6 => {
                    if self.party[target].hp > 0
                        && self.party[target].mp < self.party[target].stats.mp
                    {
                        let n = if id == 6 {
                            self.party[target].stats.mp
                        } else {
                            self.item_magnitude(id, battle)
                        };
                        let m = &mut self.party[target];
                        m.mp = if id == 6 {
                            n
                        } else {
                            (m.mp + n).min(m.stats.mp)
                        };
                        applied = true;
                    }
                }
                7..=11 => {
                    let m = &mut self.party[target];
                    let cures = [
                        Ailments::POISON | Ailments::POISON_AIR,
                        Ailments::PARALYZED,
                        Ailments::CONFUSED,
                        Ailments::CURSED,
                        Ailments::ASLEEP | Ailments::SLEEP_COUNTER,
                    ][id - 7];
                    if m.hp > 0 && m.ailments.has(cures) {
                        m.ailments.clear(cures);
                        applied = true;
                    }
                }
                12 => {
                    let m = &mut self.party[target];
                    if m.hp == 0 {
                        m.hp = m.stats.hp;
                        m.ailments = Ailments::NONE;
                        applied = true;
                    }
                }
                13..=18 => {
                    let m = &mut self.party[target];
                    if m.hp > 0 {
                        let mut values = m.stats.values();
                        let before = values[id - 13];
                        values[id - 13] = (before + item.power).min(STAT_CAPS[id - 13]);
                        applied = values[id - 13] != before;
                        m.stats = Stats::from_values(values);
                    }
                }
                // `$03:$705A`-`$70B9`: each book moves one tendency by its
                // power (record +9, 128) through ROM0 `$2386`-`$23DA`,
                // saturating at 0 and `$FF`: QuestBk/HorrorBK the physical
                // byte (`+$64`), BeNiceBK/CheaterBK support (`+$65`),
                // SmartBK/ComedyBK status (`+$67`).
                // `$03:$7015`/`$7025`/`$7040`: meat fed outside battle lowers
                // WLD by its power through ROM0 `$2379` (floor 0). BadMeat's
                // extra roster flag (`$CB0B` bit 2) is not ported.
                19..=23 if !battle => {
                    let power = item.power.clamp(0, 255) as u8;
                    let wild = &mut self.party[target].wild;
                    *wild = wild.saturating_sub(power);
                    applied = true;
                }
                31..=36 if !battle => {
                    use crate::combat_rules::{
                        TENDENCY_PHYSICAL, TENDENCY_STATUS, TENDENCY_SUPPORT,
                    };
                    let index =
                        [TENDENCY_PHYSICAL, TENDENCY_SUPPORT, TENDENCY_STATUS][(id - 31) / 2];
                    let power = item.power.clamp(0, 255) as u8;
                    let value = &mut self.party[target].tendencies[index];
                    *value = if (id - 31).is_multiple_of(2) {
                        value.saturating_add(power)
                    } else {
                        value.saturating_sub(power)
                    };
                    applied = true;
                }
                29 | 39 if self.return_scene == Scene::Dungeon => {
                    applied = true;
                    warp = true;
                }
                43 if self.return_scene == Scene::Dungeon => {
                    applied = true;
                }
                _ => {}
            }
        }
        if battle && id == BEAST_TAIL {
            applied = true;
        }
        self.battle_message = if battle && id == BEAST_TAIL {
            self.beast_tail_text()
        } else if staff {
            let hero = self.hero_text("{HERO}");
            let opening = announcement(0xaf + id, &hero, &String::from(item.name), "");
            format!("{opening}{staff_text}").trim().to_string()
        } else if at_opponent && id <= 12 {
            let hero = self.hero_text("{HERO}");
            let foe = self.enemy_name();
            let opening = announcement(0xaf + id, &hero, &String::from(item.name), &foe);
            let effect = if applied {
                foe_line
            } else {
                rom_line(0xbb, "")
            };
            format!("{opening}{effect}").trim().to_string()
        } else if own_feeding {
            let hero = self.hero_text("{HERO}");
            let who = String::from(self.party[target].display_name());
            announcement(0xaf + id, &hero, &String::from(item.name), &who)
                .trim()
                .to_string()
        } else if battle {
            self.battle_item_text(id, target, applied, feeding)
        } else if applied {
            format!("Used {}.", item.name)
        } else {
            "That item has no effect here.".into()
        };
        if applied && self.rng.range(0, 99) < item.consume_chance {
            self.bag.remove(slot);
        }
        if warp {
            self.return_to_farm();
            self.return_scene = Scene::Farm;
            self.battle_message.push_str(" returned to the farm.");
        }
        self.in_target_menu = false;
        self.item_side = None;
        self.scene = Scene::Message;
        if battle && applied {
            self.return_scene = Scene::Battle;
        }
        self.save_game();
    }
    /// A staff's strike (`$52:$5A03`-`$5AB1`), skipping fainted targets:
    /// the item record's party power (`$5AB2`, `$679C`) through the spell
    /// ladder (`$6756`) on the record's resistance slot (Bolt, Infernos,
    /// Firebal, the ice breaths, Blaze), then `$82`. FireStaff strikes the
    /// chosen opponent, the others every opponent. MistStaff (`$5A33`)
    /// instead seals spells through `$5CBC` (`$6710`): `$88`, or `$B8`; an
    /// already sealed target is skipped silently.
    fn staff_effect(&mut self, id: usize) -> String {
        let s = SKILLS[0xaf + id];
        let chosen = self.current_opponent();
        let targets = if s.target_mode == 0x12 {
            self.living_opponents()
        } else {
            vec![chosen]
        };
        let mut text = String::new();
        for slot in targets {
            self.select_opponent(slot);
            if self.enemy_hp == 0 {
                continue;
            }
            let name = self.enemy_name();
            let rank = match s.status_id {
                1..=27 => {
                    species(self.enemy().species_id).resistances[s.status_id as usize - 1].min(3)
                }
                _ => 0,
            };
            let db05 = self.who_db05(Who::Enemy(slot));
            if id == 26 {
                if self.enemy_ailments.has(Ailments::STOP_SPELL) {
                    continue;
                }
                if rules::lazy_roll(
                    || self.rng.byte(),
                    |byte| rules::ailment_lands(true, rank, byte, db05),
                ) {
                    self.enemy_ailments.set(Ailments::STOP_SPELL);
                    text.push_str(&rom_line(0x88, &name));
                } else {
                    text.push_str(&rom_line(0xb8, &name));
                }
                continue;
            }
            let power = rules::skill_power(s.party_min, s.party_range, self.rng.byte());
            let damage = rules::resist_scale(power, rank, db05);
            // `$52:$5AD4`: every staff hit moves the join score.
            self.recruitment_score = crate::join_score::staff_hit(
                self.recruitment_score,
                self.enemy_hp.clamp(0, 0xffff) as u16,
                damage.clamp(0, 0xffff) as u16,
                0,
            )
            .0;
            self.enemy_hp = (self.enemy_hp - damage).max(0);
            text.push_str(&damage_line(&name, damage, false));
            if self.enemy_hp == 0 {
                text.push_str(&knockout_line(&name, false));
            }
        }
        let back = if self.opponent(chosen).hp > 0 {
            Some(chosen)
        } else {
            self.living_opponents().first().copied()
        };
        self.select_opponent(back.unwrap_or(chosen));
        text
    }
    /// Battle item text: the hero's announcement (`$58:$5806` at `$AF` +
    /// item: `$5D` uses, `$5F` SageStone, `$60` WorldDew, `$5E` thrown meat),
    /// then the effect line shared with the matching spell: `$84` wounds
    /// heal, `$76` MP, the cures `$9C`/`$9D`/`$DC`/`$9F`/`$DB`, `$9E`
    /// revives, else `$BB`. Feeding shows page 1 `$03` (`$04` for BadMeat).
    fn battle_item_text(&self, id: usize, target: usize, applied: bool, feeding: bool) -> String {
        let hero = self.hero_text("{HERO}");
        let item = String::from(ITEMS[id].name);
        let foe = self.enemy_name();
        let who = self
            .party
            .get(target)
            .map_or_else(|| foe.clone(), |m| String::from(m.display_name()));
        // `$58:$57A4`: meat (`$C2`-`$C6`) thrown at the opponents opens with
        // page 1 `$00` + their class (`$58E8`, `$5955`), and the result
        // (`$591E`) is `$03`/`$05`/`$07`, or `$04`/`$06`/`$08` for BadMeat.
        let (class, group) = self.group_class(false);
        let opening = if feeding {
            fill_text(BATTLE_TEXT_1[class], &hero, &item, &group)
        } else {
            announcement(0xaf + id, &hero, &item, &foe)
        };
        if !applied {
            return format!("{opening}{}", rom_line(0xbb, ""))
                .trim()
                .to_string();
        }
        let effect = if feeding {
            let line = BATTLE_TEXT_1[3 + 2 * class + usize::from(id == 22)];
            format!(" {}", fill_text(line, &group, "", &hero))
        } else {
            let lines = |message: u8, names: &[String]| -> String {
                names.iter().map(|n| rom_line(message, n)).collect()
            };
            let everyone: Vec<String> = self
                .party
                .iter()
                .filter(|m| m.hp > 0)
                .map(|m| String::from(m.display_name()))
                .collect();
            match id {
                3 | 4 => lines(0x84, &everyone),
                1 | 2 => rom_line(0x84, &who),
                5 | 6 => rom_line(0x76, &who),
                7 => rom_line(0x9c, &who),
                8 => rom_line(0x9d, &who),
                9 => rom_line(0xdc, &who),
                10 => rom_line(0x9f, &who),
                11 => rom_line(0xdb, &who),
                12 => rom_line(0x9e, &who),
                _ => String::new(),
            }
        };
        format!("{opening}{effect}").trim().to_string()
    }
    fn item_magnitude(&mut self, id: usize, battle: bool) -> i32 {
        if battle {
            let e = SKILLS[175 + id];
            e.party_min + self.rng.range(0, e.party_range)
        } else {
            ITEMS[id].power + self.rng.range(0, 10)
        }
    }
    /// An opponent's cure or revive on its own side, with the same
    /// handlers and messages as the party's (`$52:$458F`-`$4615`); any other
    /// support skill without a native effect shows `$BB`.
    fn enemy_support(&mut self, id: usize, result: &mut String) {
        let caster = self.current_opponent();
        let mut side = vec![caster];
        side.extend(self.living_opponents().into_iter().filter(|&s| s != caster));
        let cure = match id {
            0x33 => Some((Ailments::POISON | Ailments::POISON_AIR, 0x9c)),
            0x34 => Some((
                Ailments::ASLEEP | Ailments::SLEEP_COUNTER | Ailments::PARALYZED,
                0x9d,
            )),
            0x35 => Some((Ailments::CONFUSED, 0xdc)),
            0x36 => Some((Ailments::CURSED, 0x9f)),
            _ => None,
        };
        let mut line = rom_line(0xbb, "");
        if let Some((mask, message)) = cure {
            for slot in side {
                self.select_opponent(slot);
                if self.enemy_ailments.has(mask) {
                    self.enemy_ailments.clear(mask);
                    line = rom_line(message, &self.enemy_name());
                    break;
                }
            }
        } else if matches!(id, 0x30 | 0x31) {
            let fallen = (0..self.opponent_count())
                .find(|&s| self.opponent(s).hp == 0 && !self.opponent(s).wards.has(ST_FLED));
            if let Some(slot) = fallen {
                self.select_opponent(slot);
                let max = self.enemy().stats.hp;
                self.enemy_hp = if id == 0x31 { max } else { (max / 2).max(1) };
                self.enemy_ailments = Ailments::NONE;
                line = rom_line(0x9e, &self.enemy_name());
            }
        }
        self.select_opponent(caster);
        result.push_str(&line);
    }
    /// `$53:$5640`: the generic per-target step dodges any byte-8-bit-7
    /// action when the target holds `$DB42` bit 7 and passes `$2F76` (can
    /// act, not an iron lump). Only party members hold the bit natively.
    pub(crate) fn easily_dodges(&self, target: Who, id: usize) -> bool {
        let Who::Party(i) = target else { return false };
        let m = &self.party[i];
        SKILLS[id].flags8 & 0x80 != 0
            && self.party_round_flags.get(i).copied().unwrap_or(0) & rules::ROUND_EASY_DODGE != 0
            && !m.ailments.helpless()
            && m.wards.iron == 0
    }
    /// A battler's `$DB02..$DB09` bytes, as far as native state records them.
    /// HighJump's second half: `$53:$493D` skips the MP check, `$4B92`
    /// the deduction, and `$58:$57C5` announces `$33` instead.
    fn lands_high_jump(&self, w: Who, id: usize) -> bool {
        id == 0x42 && self.who_wards(w).airborne()
    }
    /// `$50:$6ABC`: every slot's round-scoped states age at the round's end,
    /// before the next command phase. Battle state 9 (`$60CB` waits five
    /// frames in `DA33`, then `$6AAC` runs the `D9ED` steps): `$6B11` takes
    /// slot `DB88` and `$6B25` ages its `DB07` states; `$6D0C` moves to the
    /// next standing slot. After slot 7, `$6D22` resets `DD13` (a standing
    /// party member 0, awaiting the menu; a standing opponent 1, its AI;
    /// fainted `$FF`), returns to state 3 and counts the round in `DB76`
    /// unless it is `$FF` (the port's `battle_round`).
    fn age_battle_round(&mut self) {
        for m in &mut self.party {
            m.wards.age_round();
        }
        let current = self.current_opponent();
        for slot in 0..self.opponent_count() {
            self.select_opponent(slot);
            self.enemy_wards.age_round();
        }
        self.select_opponent(current);
    }
    /// `$53:$46A8`: at its turn (after the turn start), an AI-driven actor
    /// of class 2 (`$DD0B`, INT 179 and up) that is not the round's first
    /// actor (`$DB82` ≠ 0) re-runs the action AI (`$D9ED` = `$18`), unless it
    /// holds tendency flags (`$DB42`), plans `$55` or an action with record
    /// byte 7 bit 3 (`$DCFD`), is confused, airborne (`$DB06` bit 2) or in
    /// LifeSong's second turn (`$DB07` bit 4). Ordered party members under
    /// COMMAND never re-enter (`$4E01`).
    fn ai_reenters(&self, w: Who, action: usize, flags: u8) -> bool {
        let clamp = |v: i32| v.clamp(0, 0xffff) as u16;
        let class = rules::ai_class(clamp(self.who_intelligence(w)), matches!(w, Who::Enemy(_)));
        let wards = self.who_wards(w);
        class == 2
            && self.round_turn > 0
            && flags == 0
            && action != 0x55
            && SKILLS.get(action).is_none_or(|s| s.flags7 & 0x08 == 0)
            && !self.who_ailments(w).has(Ailments::CONFUSED)
            && !wards.airborne()
            && !wards.has(ST_SONG_TURN)
    }
    /// `$53:$4733`: without a re-entry, an actor of class 1 or 2 that is not
    /// confused nor under COMMAND re-picks its living target (`$D9ED` =
    /// `$19` → `$58:$5C48` → `$5498`). Farewell, `$95`, `$96` and `$AD`
    /// keep theirs; Sacrifice re-picks whatever the class unless `$DB03`
    /// bit 0 is set.
    fn turn_retargets(&self, w: Who, action: usize) -> bool {
        if matches!(action, 0x32 | 0x95 | 0x96 | 0xad) {
            return false;
        }
        if action == 0x14 {
            return self.rom_state_bytes(w)[1] & 1 == 0;
        }
        let clamp = |v: i32| v.clamp(0, 0xffff) as u16;
        let class = rules::ai_class(clamp(self.who_intelligence(w)), matches!(w, Who::Enemy(_)));
        class != 0 && !self.who_ailments(w).has(Ailments::CONFUSED)
    }
    /// `$53:$5411`-`$5763`: each target's step draws a word nothing reads
    /// (`$5421`) and the accuracy word (`$5763`). Spell, heal and breath
    /// handlers roll their power from that word's `$C899`, returned here.
    pub fn target_step(&mut self) -> u8 {
        self.rng.word();
        self.rng.byte()
    }
    /// `$00:$2F76`: alive and free of `$DB02 & $D0`, `$DB05 & $3F` and
    /// `$DB07 & $C0` (sleep, paralysis, stuns, iron and the like).
    pub(crate) fn rom_free(&self, w: Who) -> bool {
        let s = self.rom_state_bytes(w);
        self.who_hp(w) > 0 && s[0] & 0xd0 == 0 && s[3] & 0x3f == 0 && s[5] & 0xc0 == 0
    }
    fn rom_state_bytes(&self, w: Who) -> [u8; 8] {
        let a = self.who_ailments(w);
        let wards = self.who_wards(w);
        let bit = |state: u32, value: u8| if wards.has(state) { value } else { 0 };
        let stuns = ((a.0 & Ailments::STUNS) >> 9) as u8;
        [
            a.0 as u8,
            u8::from(a.has(Ailments::STOP_SPELL))
                | if wards.twin { 0x04 } else { 0 }
                | bit(ST_POWER, 0x08)
                | bit(ST_DANCE_SHUT, 0x40)
                | bit(ST_MOUTH_SHUT, 0x80),
            bit(ST_TAKE_MAGIC, 0x01)
                | bit(ST_BOUNCE, 0x02)
                | if wards.barrier { 0x04 } else { 0 }
                | bit(ST_MAGIC_BACK, 0x20)
                | bit(ST_TAIL_WIND, 0x40),
            stuns | if wards.magic_wall { 0x40 } else { 0 } | bit(ST_EERIE, 0x80),
            bit(ST_CHARGE, 0x01)
                | bit(ST_AIRBORNE, 0x0c)
                | bit(ST_LANDING, 0x04)
                | bit(ST_SUCK_AIR, 0x10)
                | bit(ST_FOCUS, 0x80),
            bit(ST_SIDE_STEP, 0x04)
                | bit(ST_SONG_TURN, 0x10)
                | bit(ST_SINGING, 0x20)
                | (wards.iron.min(3) << 6),
            bit(ST_SUCK_ALL, 0x02)
                | bit(ST_BESERK, 0x04)
                | bit(ST_IMITATE, 0x08)
                | bit(ST_DODGE, 0x20)
                | bit(ST_ULTRA_DOWN, 0x80),
            wards.guard & 7,
        ]
    }
    /// The bank `$57` action AI input for the current opponent (`$DB88` 4+).
    pub fn opponent_ai_input(&self) -> rules::AiInput {
        self.ai_input(Who::Enemy(self.current_opponent()))
    }
    /// The bank `$57` action AI input for any battler (`$DB88`).
    pub fn ai_input(&self, actor: Who) -> rules::AiInput {
        let mut slots = [rules::AiSlot::default(); 8];
        let clamp = |v: i32| v.clamp(0, 0xffff) as u16;
        let mut side_flags = [0u8; 2];
        let mut fill = |at: usize, w: Who| {
            let (defense, agility) = self.who_defense_agility(w);
            let base = self.who_base(w);
            let (known, ranks, kind) = match w {
                Who::Party(i) => (
                    self.party[i].learned_skills,
                    self.party[i].resistance_ranks(),
                    self.party[i].species,
                ),
                Who::Enemy(s) => {
                    let id = self.opponent(s).id;
                    let mut known = [0xff; 8];
                    known[..4].copy_from_slice(&ENEMIES[id].skills);
                    let kind = ENEMIES[id].species_id;
                    (known, species(kind).resistances, kind)
                }
            };
            let wards = self.who_wards(w);
            // Side bits 6 (SuckAll) and 2 (a Call was used).
            side_flags[at / 4] |= if wards.has(ST_SUCK_ALL) { 0x40 } else { 0 }
                | if wards.has(ST_CALLED) { 0x04 } else { 0 };
            slots[at] = rules::AiSlot {
                alive: self.who_hp(w) > 0,
                present: true,
                flier: species(kind).can_fly,
                metal: species(kind).metal_body,
                family: (crate::breeding::family_matcher(kind) - 0xf0) as u8,
                base_defense: clamp(base.defense),
                base_agility: clamp(base.agility),
                hp: clamp(self.who_hp(w)),
                max_hp: clamp(base.hp),
                mp: clamp(self.who_mp(w)),
                attack: clamp(base.attack),
                defense: clamp(defense),
                agility: clamp(agility),
                max_mp: clamp(base.mp),
                state: self.rom_state_bytes(w),
                skills: known.map(|id| id.min(0xff) as u8),
                ranks: ranks.map(|r| r.min(3)),
            };
        };
        for i in 0..self.party.len().min(3) {
            fill(i, Who::Party(i));
        }
        for s in 0..self.opponent_count() {
            fill(4 + s, Who::Enemy(s));
        }
        let (slot, tactic, class, tendencies, skills) = match actor {
            Who::Enemy(me) => {
                let row = &ENEMIES[self.opponent(me).id];
                let mut skills = [0xff; 8];
                for (k, &id) in row.skills.iter().enumerate() {
                    skills[k] = id.min(0xff) as u8;
                }
                (
                    4 + me,
                    rules::TACTIC_NONE,
                    rules::ai_class(clamp(row.stats.intelligence), true),
                    crate::game::enemy_tendencies(row.id),
                    skills,
                )
            }
            Who::Party(i) => {
                let m = &self.party[i];
                (
                    i,
                    m.tactic,
                    rules::ai_class(clamp(self.who_intelligence(Who::Party(i))), false),
                    m.tendencies,
                    m.learned_skills.map(|id| id.min(0xff) as u8),
                )
            }
        };
        rules::AiInput {
            slot,
            tactic,
            class,
            tendencies,
            skills,
            // `$DB76` is still 0 during a surprise opening round.
            round: self.battle_round,
            side_flags,
            counts: [self.party.len().min(3) as u8, self.opponent_count() as u8],
            stale: 0,
            battle_kind: if self.arena_battle() {
                2
            } else {
                u8::from(self.boss_encounter)
            },
            reentry: false,
            // Every native round comes from the menu.
            menu: true,
            group_bonus: self.tactic_bonus(actor),
            slots,
        }
    }
    /// `$57:$6FBC`: an obedient party slot under CHARGE, MIXED or CAUTIOUS
    /// that is free and not confused (`$6E7F`) carries `$2D` (the menu's
    /// `$DD72` = `$81`) on its tactic's group into the scores.
    fn tactic_bonus(&self, actor: Who) -> [u8; 3] {
        let mut bonus = [0; 3];
        if let Who::Party(i) = actor {
            let tactic = usize::from(self.party[i].tactic);
            if i < 3
                && tactic < 3
                && self.rom_free(actor)
                && !self.party[i].ailments.has(Ailments::CONFUSED)
            {
                bonus[tactic] = 0x2d;
            }
        }
        bonus
    }
    /// `$57:$7129`: the current opponent's action. `None` is Attack.
    pub fn choose_enemy_skill(&mut self) -> Option<usize> {
        self.pick_enemy_skill(false)
    }
    /// [`Self::choose_enemy_skill`], run again at the turn when `reentry`
    /// (`$53:$46A8`).
    fn pick_enemy_skill(&mut self, reentry: bool) -> Option<usize> {
        let input = rules::AiInput {
            reentry,
            ..self.opponent_ai_input()
        };
        let (mp, wards, ailments) = (self.enemy_mp, self.enemy_wards, self.enemy_ailments);
        // The ROM's other group scripts are not ported; skills the native
        // engine cannot run drop out with the usability script `$45F2`.
        let usable = |id: u8| {
            let id = usize::from(id);
            rules::ai_skill_usable(&input, id as u8)
                && battle_skill_supported(id)
                && enemy_skill_cost(id, mp).is_some()
                && crate::skill_effects::shut_message(wards, id).is_none()
                && !spell_blocked(ailments, SKILLS[id])
        };
        let rng = &mut self.rng;
        let action = rules::ai_action(&input, &usable, &mut || rng.word())?;
        match usize::from(action) {
            0x3a => None,
            id if battle_skill_supported(id) => Some(id),
            _ => None,
        }
    }
    /// `$57:$6F8C` → `$7129`: what a party monster under CHARGE, MIXED or
    /// CAUTIOUS does this round. Targets follow `$58:$5498`'s living-battler
    /// roll for opponents; a single-ally skill goes to the weakest ally.
    pub fn choose_party_tactic_action(&mut self, i: usize) -> PlannedAction {
        self.party_tactic_action(i, false)
    }
    /// [`Self::choose_party_tactic_action`], run again at the turn when
    /// `reentry` (`$53:$46A8`).
    fn party_tactic_action(&mut self, i: usize, reentry: bool) -> PlannedAction {
        let input = rules::AiInput {
            reentry,
            ..self.ai_input(Who::Party(i))
        };
        let m = &self.party[i];
        let (mp, wards, ailments) = (m.mp, m.wards, m.ailments);
        let usable = |id: u8| {
            let id = usize::from(id);
            rules::ai_skill_usable(&input, id as u8)
                && battle_skill_supported(id)
                && enemy_skill_cost(id, mp).is_some()
                && crate::skill_effects::shut_message(wards, id).is_none()
                && !spell_blocked(ailments, SKILLS[id])
        };
        let rng = &mut self.rng;
        let action = rules::ai_action(&input, &usable, &mut || rng.word());
        let living = self.living_opponents();
        // `$58:$543D`: an incapacitated actor (`$2F76`) attacks without a
        // target roll.
        let foe = if living.is_empty() || !self.rom_free(Who::Party(i)) {
            living.first().copied().unwrap_or(0)
        } else {
            living[usize::from(self.rng.byte()) % living.len()]
        };
        match action.map(usize::from) {
            Some(id) if id != 0x3a && battle_skill_supported(id) => {
                let target = match SKILLS[id].target_mode {
                    0x21 => (0..self.party.len())
                        .filter(|&k| self.party[k].hp > 0)
                        .min_by_key(|&k| {
                            i64::from(self.party[k].hp) * 1000
                                / i64::from(self.party[k].stats.hp.max(1))
                        })
                        .unwrap_or(i),
                    0x11 if self.story.get(0xf7f2) != 0 => foe,
                    _ => i,
                };
                PlannedAction {
                    kind: ActionKind::Skill,
                    id,
                    target,
                }
            }
            _ => PlannedAction {
                kind: ActionKind::Fight,
                id: 255,
                target: if self.story.get(0xf7f2) != 0 { foe } else { i },
            },
        }
    }
    /// `$50:$5B07`: a monster PLAN passes over, one that cannot act
    /// (`$2F76`), is confused, airborne (`$DB06 & $0C`) or held by `$DB07`'s
    /// high bits. It acts on its own when the round starts (`$46C6`).
    pub fn plan_skips(&self, k: usize) -> bool {
        let who = Who::Party(k);
        let s = self.rom_state_bytes(who);
        !self.rom_free(who)
            || self.party[k].ailments.has(Ailments::CONFUSED)
            || s[4] & 0x0c != 0
            || s[5] & 0xf0 != 0
    }
    /// `$D9FE`-`$DA00`: the tactic list's cursor for each slot, kept for
    /// the battle (`$50:$4507`-`$4523`, stored by `$4602`; cleared when the
    /// battle loads, `$51:$42AE`).
    pub fn plan_cursor(&self, k: usize) -> usize {
        usize::from(self.story.get(0xd9fe + k as u16).min(3))
    }
    /// The monsters the menu gives orders to (the guest is the AI's).
    fn orderable(&self) -> Vec<usize> {
        let guest = self.guest_index();
        (0..self.party.len().min(3))
            .filter(|&k| Some(k) != guest && self.party[k].hp > 0)
            .collect()
    }
    /// FIGHT (`$50:$43C8`): every monster acts on its own tactic at once,
    /// COMMAND ones attacking (`$57:$6F9A`). `$C8DA` stays `$80`.
    pub fn fight_round(&mut self) {
        self.story.set(0xc8da, 0x80);
        self.tactic_menu = None;
        for k in self.orderable() {
            if self.round_acted & (1 << k) == 0 {
                self.planned_actions[k] = PlannedAction {
                    kind: ActionKind::Tactic,
                    id: 255,
                    target: 0,
                };
                self.round_acted |= 1 << k;
            }
        }
        self.resolve_battle_round();
    }
    /// PLAN (`$50:$4162`): the tactic list of the first monster that can
    /// take orders, or "No monsters that can give commands!" (page 2 line
    /// 0, `$41B9`) when there is none.
    pub fn open_plan(&mut self) {
        let ready = self.orderable();
        if ready.iter().all(|&k| self.plan_skips(k)) {
            self.battle_message = fill_text(BATTLE_TEXT_2[0], "", "", "");
            self.return_scene = Scene::Battle;
            self.scene = Scene::Message;
            return;
        }
        self.story.set(0xc8da, 0x81);
        self.plan_next();
    }
    /// `$50:$44B0`/`$453C`: on to the next monster without orders; those
    /// PLAN passes over act on their own. The round starts after the last
    /// (`$46C6`).
    fn plan_next(&mut self) {
        self.tactic_menu = None;
        for k in self.orderable() {
            if self.round_acted & (1 << k) != 0 {
                continue;
            }
            if self.plan_skips(k) {
                self.planned_actions[k] = PlannedAction {
                    kind: ActionKind::Tactic,
                    id: 255,
                    target: 0,
                };
                self.round_acted |= 1 << k;
                continue;
            }
            self.active_index = k;
            self.menu_choice = 0;
            self.tactic_menu = Some(TacticMenu {
                orders: false,
                cursor: self.plan_cursor(k),
            });
            self.save_game();
            return;
        }
        self.resolve_battle_round();
    }
    /// B in the tactic list (`$50:$4581`): back to the previous monster
    /// given orders, or from the first one to the command grid (`$45D6`),
    /// dropping every order.
    pub fn plan_back(&mut self) {
        let previous = self.orderable().into_iter().rfind(|&k| {
            k < self.active_index && !self.plan_skips(k) && self.round_acted & (1 << k) != 0
        });
        match previous {
            Some(k) => {
                self.round_acted &= !(1 << k);
                self.planned_actions[k] = PlannedAction::default();
                self.active_index = k;
                self.tactic_menu = Some(TacticMenu {
                    orders: false,
                    cursor: self.plan_cursor(k),
                });
            }
            None => {
                for k in self.orderable() {
                    self.round_acted &= !(1 << k);
                    self.planned_actions[k] = PlannedAction::default();
                }
                self.tactic_menu = None;
                self.story.set(0xc8da, 0);
                self.menu_choice = 1;
            }
        }
    }
    /// Sets the active monster's tactic (`$50:$462F`; `$473D` remembers any
    /// but COMMAND in `$C876`).
    pub fn set_tactic(&mut self, i: usize, tactic: u8) {
        let m = &mut self.party[i];
        m.tactic = tactic.min(3);
        if m.tactic != rules::TACTIC_COMMAND as u8 {
            m.last_plan = m.tactic;
        }
    }
    /// A tactic chosen in PLAN's list (`$50:$45F5`): CHARGE, MIXED and
    /// CAUTIOUS let the monster act on its own and move to the next one;
    /// COMMAND (`$471F`) opens its order menu on ATK.
    pub fn choose_tactic(&mut self, tactic: u8) {
        let k = self.active_index;
        if k >= self.party.len() {
            return;
        }
        self.story.set(0xd9fe + k as u16, tactic.min(3));
        self.set_tactic(k, tactic);
        // In an arena match the row reads NO SP SK (`$4550`) and `$5C2F`
        // stores it like any other tactic: the monster attacks.
        if tactic == rules::TACTIC_COMMAND as u8 && !self.arena_battle() {
            // `$50:$47FF`: the order menu opens on the slot's last order
            // (`C1CD` bits 4-5).
            self.tactic_menu = Some(TacticMenu {
                orders: true,
                cursor: usize::from(self.story.get(0xc1cd + k as u16) >> 4 & 3),
            });
            return;
        }
        self.submit_battle_action(PlannedAction {
            kind: ActionKind::Tactic,
            id: 255,
            target: 0,
        });
    }
    /// The order menu (`$50:$485E`): ATK attacks (choosing the opponent
    /// when there are several), SKIL opens the skill list and DEF guards
    /// with Defence (`$8D`). B returns to the tactic list on COMMAND.
    pub fn choose_order(&mut self, order: usize) {
        // `$50:$48E2`: the order is remembered in `C1CD` bits 4-5 (bit 7,
        // set when the battle loads, is dropped).
        let at = 0xc1cd + self.active_index as u16;
        let kept = self.story.get(at) & 0x0f;
        self.story.set(at, kept | (order as u8 & 3) << 4);
        match order {
            0 | 1 => {
                self.menu_choice = order;
                self.choose_battle();
            }
            _ => self.submit_battle_action(PlannedAction {
                kind: ActionKind::Skill,
                id: 0x8d,
                target: self.active_index,
            }),
        }
    }
    /// ITEM (`$50:$4FBB`): the hero uses `id` in its own turn (slot 3), and
    /// `$5697` marks every monster ordered (`$DD13`). Monsters under CHARGE,
    /// MIXED or CAUTIOUS act on their own; under COMMAND `$57:$6F9E` attacks.
    /// Orders already given this round are kept (a native allowance: the ROM
    /// asks for ITEM before any monster).
    /// The opponent slot a battle item is thrown at, if any: a staff's
    /// target is an opponent slot, a `$31` item's an opponent as `4 + slot`.
    /// `$54:$5405` (the hero's turn with `DB78` = `$D5`, `$52:$727A`):
    /// page 4 text 0 and 1, then for each species among the opponents
    /// standing (a slot repeating a standing slot's species is passed over)
    /// whether it has been owned (`CA94`, text 2) or not (3). The holds
    /// between them (`DA33`) grow with the message speed.
    pub fn beast_tail_text(&self) -> String {
        use crate::message::{HOLD_LONG, HOLD_SHORT};
        let mut text = self.hero_text(BEAST_TAIL_TEXT[0]);
        text.push(HOLD_LONG);
        text.push_str(BEAST_TAIL_TEXT[1]);
        text.push(HOLD_SHORT);
        let mut shown: Vec<usize> = vec![];
        for slot in 0..self.opponent_count() {
            let opponent = self.opponent(slot);
            if opponent.hp == 0 {
                continue;
            }
            let id = ENEMIES[opponent.id].species_id;
            if shown.contains(&id) {
                continue;
            }
            shown.push(id);
            let owned = self.caught_species.get(id).copied().unwrap_or(false);
            let line = BEAST_TAIL_TEXT[if owned { 2 } else { 3 }];
            text.push_str(&fill_text(line, species(id).name, "", ""));
            text.push(HOLD_SHORT);
        }
        text
    }
    fn hero_item_opponent(&self, id: usize, target: usize) -> Option<usize> {
        let slot = if is_battle_staff(id) {
            if target < self.opponent_count() {
                target
            } else {
                self.current_opponent()
            }
        } else if target >= 4 && crate::join_score::either_side(id) {
            target - 4
        } else {
            return None;
        };
        (slot < self.opponent_count()).then_some(slot)
    }
    pub fn submit_hero_item(&mut self, id: usize, target: usize) {
        self.hero_action = PlannedAction {
            kind: ActionKind::Item,
            id,
            target,
        };
        // ITEM leaves the grid's cursor, `$82`, in `$C8DA`.
        self.story.set(0xc8da, 0x82);
        self.in_skill_menu = false;
        self.in_target_menu = false;
        self.tactic_menu = None;
        let foe = self.current_opponent();
        for i in 0..self.party.len().min(3) {
            if self.party[i].hp == 0 || self.round_acted & (1 << i) != 0 {
                continue;
            }
            self.planned_actions[i] = if self.party[i].tactic == rules::TACTIC_COMMAND as u8 {
                PlannedAction {
                    kind: ActionKind::Fight,
                    id: 255,
                    target: if self.story.get(0xf7f2) != 0 { foe } else { i },
                }
            } else {
                PlannedAction {
                    kind: ActionKind::Tactic,
                    id: 255,
                    target: 0,
                }
            };
            self.round_acted |= 1 << i;
        }
        self.resolve_battle_round();
    }
    pub fn submit_battle_action(&mut self, action: PlannedAction) {
        if self.active_index >= self.party.len() || self.party[self.active_index].hp == 0 {
            return;
        }
        self.planned_actions[self.active_index] = action;
        self.round_acted |= 1 << self.active_index;
        self.in_skill_menu = false;
        self.in_target_menu = false;
        if self.story.get(0xc8da) == 0x81 {
            self.plan_next();
            return;
        }
        if let Some(i) = self
            .party
            .iter()
            .enumerate()
            .position(|(i, m)| m.hp > 0 && self.round_acted & (1 << i) == 0)
        {
            self.active_index = i;
            self.menu_choice = 0;
            self.scene = Scene::Battle;
            self.save_game();
        } else {
            self.resolve_battle_round();
        }
    }
    /// `$53:$45CA`/`$4C50`: the curse's turn-start roll. Returns the text when
    /// the turn is lost; a curse that confuses (`$19`) adds confusion.
    /// `$53:$4C50`: `word` is the turn start's draw; `$C899` (its low byte
    /// here) decides whether the curse acts and `$C89A` how.
    fn curse_strikes(&mut self, w: Who, name: &str, planned: Who, word: u16) -> Option<String> {
        let (byte, byte2) = (word as u8, (word >> 8) as u8);
        let (max_hp, max_mp) = match w {
            Who::Party(i) => (self.party[i].stats.hp, self.party[i].stats.mp),
            Who::Enemy(_) => (self.enemy().stats.hp, self.enemy().stats.mp),
        };
        let lead_hp = self.party.first().map_or(0, |m| m.hp);
        let (hp, mp) = (self.who_hp(w), self.who_mp(w));
        match rules::curse_turn(byte, byte2, hp, max_hp, mp, max_mp, lead_hp) {
            rules::CurseTurn::Quiet => None,
            // `$53:$4C87`: `$1A`, the turn is lost.
            rules::CurseTurn::Frozen => Some(rom_text(0x1a, name, "", "")),
            // `$D9EE` = 5: after the HP and MP curses the monster still
            // acts, unless the HP loss took it to 0 (`$45E3`). `$4CA5`/`$4CCB`
            // return before any message.
            rules::CurseTurn::Hp(None) | rules::CurseTurn::Mp(0) => None,
            rules::CurseTurn::Hp(Some(n)) => {
                self.set_who_hp(w, hp - n);
                let text = rom_text(0x1b, name, &n.to_string(), "");
                if self.who_hp(w) == 0 {
                    return Some(text);
                }
                self.turn_note = text;
                None
            }
            rules::CurseTurn::Mp(n) => {
                self.set_who_mp(w, mp - n);
                self.turn_note = rom_text(0x1c, name, &n.to_string(), "");
                None
            }
            // `$4C70`: confusion, `$19`, then straight to the confused action
            // (state `$11`) this same turn.
            rules::CurseTurn::Confused => {
                self.update_ailments(w, |a| a.set(Ailments::CONFUSED));
                let action = self.confused_turn(w, name, planned);
                Some(format!("{} {action}", rom_text(0x19, name, "", "")))
            }
        }
    }
    /// The turn start of `$53:$4546`, in its order: paralysis (`$13`), the
    /// sleep check (`$4AEB` on the current `$C899`: `$0F`, or `$DB` on waking), the `$DB05` stuns
    /// (bits 2, 0, 1, 3, 4, 5: `$16 $12 $14 $15 $17 $18`), the curse roll and
    /// confusion (`$10`). Every skipped turn clears the stun bits (`$462C` ->
    /// `$4B39`). `planned` is the target the actor chose (`$DCED`), which a
    /// confused strike keeps. Returns the text when the planned action is
    /// replaced.
    pub fn turn_start(&mut self, w: Who, name: &str, planned: Who) -> Option<String> {
        let a = self.who_ailments(w);
        if a.has(Ailments::PARALYZED) {
            self.update_ailments(w, |a| a.clear(Ailments::STUNS));
            return Some(rom_text(0x13, name, "", ""));
        }
        if a.asleep() {
            // `$4AEB` draws nothing: it reads the `$C899` left by the last
            // draw (or the frame wait's idle steps).
            let byte = self.rng.rom().high();
            let outcome = rules::sleep_turn(a.sleep_counter(), byte);
            self.update_ailments(w, |a| {
                a.clear(Ailments::STUNS);
                match outcome {
                    None => a.wake(),
                    Some(left) => a.set_sleep_counter(left),
                }
            });
            return Some(rom_text(
                if outcome.is_none() { 0xdb } else { 0x0f },
                name,
                "",
                "",
            ));
        }
        for (bit, message) in [
            (2, 0x16),
            (0, 0x12),
            (1, 0x14),
            (3, 0x15),
            (4, 0x17),
            (5, 0x18),
        ] {
            if a.has(Ailments::stun(bit)) {
                self.update_ailments(w, |a| a.clear(Ailments::STUNS));
                return Some(rom_text(message, name, "", ""));
            }
        }
        // `$53:$45CA`: every turn that gets this far draws one word, which
        // only the curse (`$DB02` bit 5) reads.
        self.step_drawn = false;
        self.turn_note.clear();
        let word = self.rng.word();
        if a.has(Ailments::CURSED)
            && let Some(text) = self.curse_strikes(w, name, planned, word)
        {
            return Some(text);
        }
        if self.who_ailments(w).has(Ailments::CONFUSED) {
            let action = self.confused_turn(w, name, planned);
            return Some(format!("{} {action}", rom_text(0x10, name, "", "")));
        }
        None
    }
    /// A confused monster's turn: `$53:$4BEB` picks the action, `$58:$5806`
    /// gives its announcement, and the handler at `$52:$4E3A-$4EF8` runs it.
    fn confused_turn(&mut self, w: Who, name: &str, planned: Who) -> String {
        let enemy = matches!(w, Who::Enemy(_));
        let special = self.special_battle();
        let rng = &mut self.rng;
        let action = rules::confused_action(|| (rng.byte(), rng.byte()), enemy, special);
        // `$53:$4736`: the planned target stays. A fainted one is replaced
        // through `$53:$47B2`: both confused strikes carry bit 0 of their
        // `$54:$4013` record byte 2 (`$DCFC`), so `$58:$5498` re-runs their
        // targeting: HitEnemy (`$58:$642C`) the actor's opposite side, HitAlly
        // (`$6479`) its own side, taking living battler `C899 % count`.
        // `$53:$49DC` first: an actor whose INT is below 20 (`$DD0B` = 0,
        // `$51:$47A5`) keeps its fainted target, so the strike lands on no
        // one. `$4E01`'s tactic/menu test only matters for the party under
        // the COMMAND tactic and is not modelled.
        let dull = self.who_intelligence(w) < 20;
        let target = if self.who_hp(planned) > 0 {
            Some(planned)
        } else if dull {
            None
        } else if matches!(action, 0x99 | 0x9a) {
            let own_side = action == 0x99;
            let party_side = matches!(w, Who::Party(_)) == own_side;
            let living: Vec<Who> = if party_side {
                (0..self.party.len())
                    .filter(|&i| self.party[i].hp > 0)
                    .map(Who::Party)
                    .collect()
            } else {
                self.living_opponents()
                    .into_iter()
                    .map(Who::Enemy)
                    .collect()
            };
            let byte = self.rng.byte();
            (!living.is_empty()).then(|| living[usize::from(byte) % living.len()])
        } else {
            None
        };
        let other = target.map(|t| self.who_name(t)).unwrap_or_default();
        let mut text = rom_text(ANNOUNCEMENTS[action], name, "", &other);
        match action {
            0x99 | 0x9a => {
                let Some(t) = target else { return text };
                let byte = self.rng.byte();
                if rules::confused_strike_lands(action, byte) {
                    self.confused_strike(w, t, action, &mut text);
                } else {
                    let party = matches!(t, Who::Party(_));
                    text.push_str(&rom_line(
                        rules::failure_message(0xb6, action as u8, party),
                        &other,
                    ));
                }
            }
            // `$4EBE`: HitRandom always strikes the actor itself.
            0x9b => self.confused_strike(w, w, action, &mut text),
            // `$4ED8`: Trip sets `$DB05` bit 2, so the next turn is lost too.
            0x9e => self.update_ailments(w, |a| a.set(Ailments::stun(2))),
            // `$4EE7`: Paralyze and CANTMOVE paralyze the monster (`$CF`).
            0x9f | 0xa0 => {
                self.update_ailments(w, |a| a.set(Ailments::PARALYZED));
                text.push_str(&rom_line(0xcf, name));
            }
            0xa1 => self.enemy_runs(w, &mut text),
            // Scared and Dance (`$4EE3`) only show their announcement.
            _ => {}
        }
        text
    }
    /// `$52:$519A` -> `$60D7`: the ordinary physical formula with the battle
    /// stats and the slot-2 cut (`$61EC`), no critical or accuracy roll. The
    /// result is `$82`/`$83`, or `$B6`/`$B7` when nothing gets through
    /// (`$54EA` mode `$A8`); a hit may wake or unconfuse (`$5F29`).
    fn confused_strike(&mut self, actor: Who, target: Who, action: usize, text: &mut String) {
        let attack = self.who_base(actor).attack;
        let (defense, _) = self.who_defense_agility(target);
        let word = self.rng.word();
        let damage = rules::physical_damage(attack, defense, word, target == Who::Party(2));
        let party = matches!(target, Who::Party(_));
        let name = self.who_name(target);
        if damage == 0 {
            text.push_str(&rom_line(
                rules::failure_message(0xb6, action as u8, party),
                &name,
            ));
            return;
        }
        let message = if party {
            rules::party_result_message(0x82)
        } else {
            0x82
        };
        let hp = self.who_hp(target);
        self.set_who_hp(target, hp - damage);
        text.push_str(&format!(
            " {}",
            rom_text(message, &name, &damage.to_string(), "")
        ));
        if self.who_hp(target) == 0 {
            text.push_str(&knockout_line(&name, party));
        } else {
            self.struck(target, action, text);
        }
    }
    /// `$53:$51AA`: outside link play, `$DB73` = 1 (a fixed battle outside
    /// the arena) shields the opponents from Beat, Defeat, Sacrifice,
    /// Paralyze, PalsyAir and K.O.Dance (Kamikaze's entry is never reached).
    pub fn special_gate(&self) -> bool {
        self.boss_encounter && !self.arena_battle()
    }
    /// The target byte a party command leaves in `$DCED`: an ally for the
    /// ally-side skills, otherwise the selected opponent.
    fn party_planned_target(&self, i: usize) -> Who {
        let action = self.planned_actions.get(i).copied().unwrap_or_default();
        if action.kind == ActionKind::Skill
            && action.id < SKILLS.len()
            && matches!(SKILLS[action.id].target_mode, 0x21 | 0x22 | 0x41)
        {
            Who::Party(if SKILLS[action.id].target_mode == 0x41 {
                i
            } else {
                action.target.min(self.party.len().saturating_sub(1))
            })
        } else {
            Who::Enemy(self.current_opponent())
        }
    }
    pub fn actor_cannot_act(&mut self, result: &mut String) -> bool {
        let i = self.active_index;
        let name = String::from(self.party[i].display_name());
        let planned = self.party_planned_target(i);
        match self.turn_start(Who::Party(i), &name, planned) {
            Some(text) => {
                *result = text;
                true
            }
            None => false,
        }
    }
    fn battle_ended(&self) -> bool {
        self.enemy_hp == 0
            || self.scene == Scene::Farm
            || self.scene == Scene::Message && self.return_scene != Scene::Battle
    }
    /// Bank `$50`'s battle states 3-8 in one call. State 3 (`$5FC1`) clears
    /// `C8DA`, sets `DB79`-`DB82` to `$FF` (`$5D9F`, whose skip of the menu
    /// when no one can act tests the slot number instead of `$2F76`'s
    /// answer, so it never skips), resets the orders (`$600D`: `DCEC`/`DCED` = `$FF`,
    /// except that an airborne monster not marked in `C1CD` and not
    /// disobeying keeps its target byte for the landing) and clears `DB42`
    /// on; `$5FF8` keeps `DD03`'s low nibble for a standing monster and sets
    /// `$E0` on a fainted one. State 4 (`$6051`/`$6053` → `$4017`) is the
    /// menu (`battle_menu.rs`); state 5 (`$606F`) runs the command AI
    /// (`$58:$4000`) once the text is done; state 6 (`$50:$6079`, which seeds
    /// `C899` from the link partner in link play) clears the action
    /// counters and state 7 (`$50:$60B6`) runs the actions (`$52:$4000`)
    /// until they move the battle to state 8, after each frame rewriting
    /// the HP/MP digits (`$50:$79B4`) and copying each member's icon and
    /// digit rows to the screen (`$50:$7627` → `$7656`).
    pub fn resolve_battle_round(&mut self) {
        // `$50:$6ABC` ages the last round's states before the next command
        // phase reads them (LifeSong's `$DB07` step, the guard, HighJump).
        self.age_battle_round();
        // `$DB76`: a surprise opening round is round 0.
        if self.first_round == 2 {
            self.battle_round = self.battle_round.saturating_add(1);
        }
        // `$50:$68FC`: a surprised side gets no command (`$DD13` ≠ 1) and no
        // turn key, so it draws nothing this round.
        let (party_acts, enemies_act) = match self.first_round {
            0 => (true, false),
            1 => (false, true),
            _ => (true, true),
        };
        // `$58:$53DF`-`$5495` fixes the commands slot by slot (`$DB88` 0-7).
        // Each slot draws in turn: the obedience byte (`$57:$7A16`, every
        // monster that `$2F76` passes and is not confused), the action AI
        // (`$7129`), the target (`$5498`, skipped for an incapacitated
        // actor, which attacks) and, for party slots, the two tendency
        // passes (`$5A40`/`$5BA1`).
        // A monster that disobeys (`$6EF1`) sets `$DD03` bit 6 (`$6F11`).
        // `$DD72` is the grid's `$C8DA` (`$57:$6EC7`): after PLAN (`$81`,
        // also left by `$50:$48BB`/`$4EB2`) it takes `$7F5F`'s own action
        // there under any tactic (`$6F1F` → `$6F64`), so that action rolls
        // the tendencies and keys the turn. After FIGHT (`$80`) or ITEM
        // (`$82`) it gets the action AI instead (`$6F18` → `$7129`), with no
        // message. Only the ordered group's tendency differs by tactic
        // (`$78D4`). The port leaves `$C8DA` at 0 outside the menu (direct
        // orders), which counts as PLAN.
        let plan_round = !matches!(self.story.get(0xc8da), 0x80 | 0x82);
        self.story.set(0xc8da, 0);
        let mut own_actions: [Option<usize>; 4] = [None; 4];
        let mut tactic_driven = [false; 4];
        let mut round_flags = [0u8; 4];
        let guest = self.guest_index();
        for i in 0..self.party.len().min(3) {
            if Some(i) == guest {
                continue;
            }
            if !party_acts || self.party[i].hp == 0 {
                if self.planned_actions[i].kind == ActionKind::Tactic {
                    self.planned_actions[i] = PlannedAction::default();
                }
                continue;
            }
            let ordered = self.planned_actions[i].kind != ActionKind::Tactic;
            tactic_driven[i] = !ordered;
            // The cartridge never orders an airborne monster or one in
            // LifeSong's second turn (`$DB07` bit 4): PLAN's `$50:$5B07`
            // passes over them and `$46C6` lets them act on their own.
            // `$4EC9`'s `$DD13` = 2 sits on the order path for `C8DB` =
            // `$80`, which nothing sets (PLAN stores `$81`, `$4192`), so it
            // never runs. An order the port was given directly is dropped.
            if ordered && (self.party[i].wards.airborne() || self.party[i].wards.has(ST_SONG_TURN))
            {
                continue;
            }
            let free = self.rom_free(Who::Party(i));
            let mut ai_pick = !ordered;
            if free && !self.party[i].ailments.has(Ailments::CONFUSED) {
                let byte = self.rng.byte();
                let m = &self.party[i];
                // An ordered Item, Run or the like stands.
                let (rolls, tactic) = if ordered {
                    (
                        matches!(
                            self.planned_actions[i].kind,
                            ActionKind::Fight | ActionKind::Skill
                        ),
                        rules::TACTIC_COMMAND,
                    )
                } else {
                    (true, usize::from(m.tactic))
                };
                if rolls && rules::disobeys(m.wild, m.tendencies, tactic, byte) {
                    if plan_round {
                        own_actions[i] = Some(rules::disobedient_action(m.tendencies));
                    } else {
                        // `$6EF4` drops the order (`$DCEC` = `$FF`).
                        ai_pick = true;
                    }
                }
            }
            if ai_pick && own_actions[i].is_none() {
                self.planned_actions[i] = self.choose_party_tactic_action(i);
            }
            let action = self.planned_actions[i];
            if !free
                || matches!(
                    action.kind,
                    ActionKind::None | ActionKind::Run | ActionKind::Item
                )
            {
                continue;
            }
            // Each pass draws (`$5C3E`) before it tests `$DB06 & $0C`, so an
            // airborne actor spends both bytes and keeps no flags.
            let (first, second) = (self.rng.byte(), self.rng.byte());
            if self.party[i].wards.airborne() {
                continue;
            }
            let id = own_actions[i].unwrap_or(if action.kind == ActionKind::Skill {
                action.id
            } else {
                0x3a
            });
            round_flags[i] = rules::round_tendency_flags(
                id,
                self.party[i].tendencies,
                false,
                false,
                first,
                second,
            );
        }
        let mut actions = [PlannedAction::default(); 4];
        actions[..3].copy_from_slice(&self.planned_actions);
        // The called monster (slot 3, `$DD03` = `$FF`) draws no obedience
        // byte and no tendency passes: the action AI picks its command.
        // Native: the party target AI (`$58:$41E9`) and the AI's `$57:$7A95`
        // draws are not ported, as for tactic-driven members.
        if let Some(g) = guest {
            actions[g] = if party_acts && self.party[g].hp > 0 && self.rom_free(Who::Party(g)) {
                self.party_tactic_action(g, false)
            } else if party_acts && self.party[g].hp > 0 {
                PlannedAction {
                    kind: ActionKind::Fight,
                    id: 255,
                    target: g,
                }
            } else {
                PlannedAction::default()
            };
        }
        self.party_round_flags = round_flags[..3].try_into().unwrap();
        // `$DCED`: each opponent fixes its target with its action
        // (`$58:$5498`), before anyone acts.
        let mut enemy_skills = [None; 3];
        let mut enemy_targets = [0; 3];
        // Opponents never pick the called monster as a single target.
        let living_party: Vec<usize> = (0..self.party.len())
            .filter(|&i| self.party[i].hp > 0 && Some(i) != guest)
            .collect();
        let acting_opponents = if enemies_act {
            self.living_opponents()
        } else {
            vec![]
        };
        for &slot in &acting_opponents {
            self.select_opponent(slot);
            // Opponents draw no obedience byte: their `$DD03` is `$FF`, so
            // bit 6 sends `$57:$6E97` straight to `$7129`.
            let free = self.rom_free(Who::Enemy(slot));
            enemy_skills[slot] = self.choose_enemy_skill();
            if free && !living_party.is_empty() {
                let id = enemy_skills[slot].unwrap_or(0x3a);
                enemy_targets[slot] = self.enemy_action_target(id, &living_party);
            } else if let Some(&first) = living_party.first() {
                enemy_targets[slot] = first;
            }
        }
        // `$58:$5504` draws a key for each slot with a command, in slot order.
        // Slot 3, the called monster, keys after the party slots.
        let mut keys = vec![];
        let slots: Vec<usize> = (0..self.party.len())
            .filter(|&i| Some(i) != guest)
            .chain(guest)
            .collect();
        for i in slots {
            let action = actions[i];
            if !party_acts || self.party[i].hp == 0 || action.kind == ActionKind::None {
                continue;
            }
            let id = if self.party[i].wards.airborne() {
                0x42
            } else if self.party[i].wards.has(ST_SONG_TURN) {
                0x95
            } else if let Some(own) = own_actions[i] {
                own
            } else if action.kind == ActionKind::Skill {
                action.id
            } else {
                0x3a
            };
            let word = self.rng.word();
            keys.push((
                rules::turn_order_key(self.party[i].agility() as u16, id, word),
                i as u8,
            ));
        }
        for &slot in &acting_opponents {
            self.select_opponent(slot);
            let skill = enemy_skills[slot];
            let word = self.rng.word();
            keys.push((
                rules::turn_order_key(self.enemy_agility() as u16, skill.unwrap_or(0x3a), word),
                4 + slot as u8,
            ));
        }
        // `$58:$558C`: the hero's item order (`$DB77` ≠ `$FF`, set by
        // `$50:$5123`) joins after every slot with the fixed key `$0200` and
        // actor `$10`, which the executor (`$53:$453C`) runs as the hero's
        // turn. It draws no word.
        if party_acts && self.hero_action.kind == ActionKind::Item {
            keys.push((0x200, rules::HERO_ACTOR));
        }
        self.first_round = 2;
        // `$DB71` past the key table is never written while it holds 0.
        let order = rules::round_order(&keys, 0);
        self.last_round_order.clear();
        self.resolving_round = true;
        let mut summary = String::new();
        let mut ended = false;
        self.battle_anim.clear();
        self.record_screen(0);
        for (turn, actor) in order.into_iter().map(usize::from).enumerate() {
            self.round_turn = turn;
            let hero = actor == usize::from(rules::HERO_ACTOR);
            // A dispel may have sent the called monster away mid-round.
            if actor < 4 && self.party.get(actor).is_none_or(|m| m.hp == 0) {
                continue;
            }
            // The hero's item turn is recorded as battle slot 3.
            self.last_round_order.push(if hero { 3 } else { actor });
            self.scene = Scene::Battle;
            self.return_scene = Scene::Battle;
            if hero {
                let action = std::mem::take(&mut self.hero_action);
                let (party_hp, foe_hp) = self.battle_hp_snapshot();
                self.battle_message.clear();
                let foe = self.hero_item_opponent(action.id, action.target);
                let used = self.bag.iter().position(|&id| id == action.id);
                if let Some(slot) = used {
                    self.use_field_item(slot, action.target);
                } else {
                    self.battle_message = "That item is no longer in the bag.".into();
                }
                self.queue_hit_animations(None, false, summary.len(), &party_hp, &foe_hp);
                if let Some(slot) = foe.filter(|_| used.is_some()) {
                    self.queue_hero_item_effect(action.id, slot, summary.len());
                }
                summary.push_str(&self.battle_message);
                summary.push(' ');
            } else if actor >= 4 {
                let slot = actor - 4;
                if self.opponent(slot).hp == 0 {
                    continue;
                }
                self.select_opponent(slot);
                let iron = self.enemy_wards.iron;
                if iron != 0 {
                    let (left, worn) = rules::iron_round(iron);
                    self.enemy_wards.iron = left;
                    if worn {
                        summary.push_str(&iron_worn_text(&self.enemy_name()));
                        summary.push(' ');
                    }
                    continue;
                }
                let mut result = String::new();
                let (party_hp, foe_hp) = self.battle_hp_snapshot();
                self.planned_enemy_target = Some(enemy_targets[slot]);
                self.enemy_turn(&mut result, false, Some(enemy_skills[slot]));
                self.queue_hit_animations(
                    Some(enemy_skills[slot].unwrap_or(0x3a)),
                    true,
                    summary.len(),
                    &party_hp,
                    &foe_hp,
                );
                summary.push_str(&result);
                summary.push(' ');
            } else {
                let iron = self.party[actor].wards.iron;
                if iron != 0 {
                    // `$50:$6B2C`: the iron lump's turn is skipped.
                    let (left, worn) = rules::iron_round(iron);
                    self.party[actor].wards.iron = left;
                    if worn {
                        summary.push_str(&iron_worn_text(&String::from(
                            self.party[actor].display_name(),
                        )));
                        summary.push(' ');
                    }
                    continue;
                }
                self.active_index = actor;
                // `$50:$47C9` skips an airborne member's command; `$57:$75A2`
                // forces HighJump at the target it was given.
                let airborne = self.party[actor].wards.airborne();
                let action = if airborne {
                    PlannedAction {
                        kind: ActionKind::Skill,
                        id: 0x42,
                        target: actions[actor].target,
                    }
                } else {
                    actions[actor]
                };
                let living = self.living_opponents();
                if !living.is_empty() {
                    let slot = if self.story.get(0xf7f2) != 0
                        && matches!(action.kind, ActionKind::Fight | ActionKind::Skill)
                        && living.contains(&action.target)
                    {
                        action.target
                    } else {
                        living[0]
                    };
                    self.select_opponent(slot);
                }
                let mut result = String::new();
                self.battle_message.clear();
                let (party_hp, foe_hp) = self.battle_hp_snapshot();
                let animation_skill = match action.kind {
                    ActionKind::Fight => Some(0x3a),
                    ActionKind::Skill => Some(action.id),
                    _ => None,
                };
                // The turn start comes first; LifeSong's second turn then
                // takes the action.
                if (action.kind != ActionKind::Item && self.actor_cannot_act(&mut result))
                    || self.finish_song(crate::skill_effects::Who::Party(actor), &mut result)
                {
                    self.battle_message = result;
                } else {
                    // `$57:$6EDE-$6EF1`: an ignored order (decided in the
                    // command phase) shows `$B4` and takes `$7F5F`'s action:
                    // Attack, Defence or Daze.
                    let mut action = action;
                    let mut ignored = String::new();
                    let mut own = own_actions[actor].filter(|_| !airborne);
                    let mut silent = false;
                    // `$53:$46A8`: a tactic-driven member of class 2 runs
                    // `$57:$6E0E` again. One that disobeyed keeps `$7F5F`'s
                    // action (`$DD03` bit 6, `$6EA0` → `$6F64`); the others
                    // roll obedience again (`$6EDE`) and, if they now
                    // disobey, take it silently (`$6F1F` with `$D9ED` ≠ 1).
                    let id = match action.kind {
                        ActionKind::Fight => Some(0x3a),
                        ActionKind::Skill => Some(action.id),
                        _ => None,
                    };
                    if own.is_none()
                        && tactic_driven[actor]
                        && id.is_some_and(|id| {
                            self.ai_reenters(
                                crate::skill_effects::Who::Party(actor),
                                id,
                                round_flags[actor],
                            )
                        })
                    {
                        let byte = self.rng.byte();
                        let m = &self.party[actor];
                        if rules::disobeys(m.wild, m.tendencies, usize::from(m.tactic), byte) {
                            own = Some(rules::disobedient_action(m.tendencies));
                            silent = true;
                        } else {
                            action = self.party_tactic_action(actor, true);
                        }
                    }
                    if let Some(own) = own {
                        let name = String::from(self.party[actor].display_name());
                        if !silent {
                            ignored = rom_text(0xb4, &name, "", "");
                        }
                        action = match own {
                            0x3a => PlannedAction {
                                kind: ActionKind::Fight,
                                id: 255,
                                target: self.current_opponent(),
                            },
                            0x8d => PlannedAction {
                                kind: ActionKind::Skill,
                                id: 0x8d,
                                target: actor,
                            },
                            _ => {
                                ignored.push(' ');
                                ignored.push_str(&rom_text(ANNOUNCEMENTS[0x98], &name, "", ""));
                                PlannedAction::default()
                            }
                        };
                    }
                    let animation_skill = match action.kind {
                        ActionKind::Fight => Some(0x3a),
                        ActionKind::Skill => Some(action.id),
                        _ => None,
                    };
                    self.acting_flags = round_flags[actor];
                    let announcement = tendency_announcement(
                        round_flags[actor],
                        animation_skill,
                        &String::from(self.party[actor].display_name()),
                    );
                    match action.kind {
                        ActionKind::None => self.battle_message.clear(),
                        ActionKind::Skill => self.use_skill(action.id, action.target, false),
                        ActionKind::Item => {
                            if let Some(slot) = self.bag.iter().position(|&id| id == action.id) {
                                self.use_field_item(slot, action.target);
                            } else {
                                self.battle_message = "That item is no longer in the bag.".into();
                            }
                        }
                        ActionKind::Run => {
                            self.menu_choice = 3;
                            self.choose_battle();
                        }
                        _ => {
                            self.menu_choice = 0;
                            self.choose_battle();
                        }
                    }
                    self.acting_flags = 0;
                    if !announcement.is_empty() {
                        self.battle_message = format!("{announcement} {}", self.battle_message);
                    }
                    if !ignored.is_empty() {
                        self.battle_message = format!("{ignored} {}", self.battle_message)
                            .trim()
                            .to_string();
                    }
                    // An HP or MP curse speaks before the action it allows.
                    let note = std::mem::take(&mut self.turn_note);
                    if !note.is_empty() {
                        self.battle_message =
                            format!("{note} {}", self.battle_message).trim().to_string();
                    }
                }
                self.queue_hit_animations(
                    animation_skill,
                    false,
                    summary.len(),
                    &party_hp,
                    &foe_hp,
                );
                summary.push_str(&self.battle_message);
                summary.push(' ');
            }
            if self.in_battle() && !self.battle_ended() {
                let mut text = String::new();
                if self.paralysis_defeat(&mut text) {
                    summary.push_str(&text);
                }
            }
            ended = self.battle_ended();
            if ended {
                break;
            }
        }
        if !ended {
            let mut result = String::new();
            self.finish_battle_round(&mut result);
            if !result.trim().is_empty() {
                self.record_screen(summary.len());
            }
            summary.push_str(&result);
            ended = self.battle_ended();
        }
        self.planned_actions = [PlannedAction::default(); 3];
        self.hero_action = PlannedAction::default();
        self.party_round_flags = [0; 3];
        // The called monster takes no orders: the menus pass it by.
        self.round_acted = self.guest_index().map_or(0, |g| 1 << g);
        self.in_skill_menu = false;
        self.in_target_menu = false;
        if !ended {
            self.return_scene = Scene::Battle;
            if let Some(i) = (0..self.members()).find(|&i| self.party[i].hp > 0) {
                self.active_index = i;
            }
        } else if self.scene == Scene::Farm {
            self.return_scene = Scene::Farm;
        }
        self.resolving_round = false;
        self.scene = Scene::Message;
        self.battle_message = summary;
        self.place_turn_hits();
        self.menu_choice = 0;
        self.save_game();
    }
    /// `$50:$696D` → `$6974`: the encounter's group class (`$DB4C`) from the
    /// opponent count (`DA02`) and species (`DC40`-`DC42`): 0 one, 1 two
    /// alike, 2 two different, 1 three alike, 3 (first two alike), 4 (last
    /// two alike) or 5 (all different). Link play (`$6952`) names the other
    /// player instead.
    pub fn encounter_class(&self) -> u8 {
        let ids: Vec<usize> = (0..self.opponent_count())
            .map(|i| ENEMIES[self.opponent(i).id].species_id)
            .collect();
        match ids.as_slice() {
            [_] | [] => 0,
            [a, b] => {
                if a == b {
                    1
                } else {
                    2
                }
            }
            [a, b, c, ..] => match (a == b, b == c) {
                (true, true) => 1,
                (true, false) => 3,
                (false, true) => 4,
                (false, false) => 5,
            },
        }
    }
    /// The encounter lines (`$50:$69C4`, battle state 1, `$5F93`, after
    /// state 0 `$5F6D` classes the group and holds `DA33` = 5; a battle
    /// without a party, `CA8D` = 0, which the port never starts, would print
    /// `$0C00` and end at `$640A`): one by the class, printed through
    /// `$6AA0`/`$6AA3` (`C823`, `$4C00`),
    /// with the opponents' names from `$7D7F` (`$6A65`: slot 4; `$6A71`:
    /// slots 4 and 5; `$6A88`: 5; `$6A94`: 6). A three-opponent group of two
    /// kinds or more (class 3 to 5) sets `$DB4D` (`$6A57`) and, after the
    /// first line closes and `DA33` = 5 frames, `$6A26` adds the rest before
    /// `$6A4F` moves on: class 3 (X X Y) `$01` X then `$00` Y,
    /// class 4 (X Y Y) `$00` X then `$01` Y, class 5 `$02` X and Y then
    /// `$00` Z.
    pub fn encounter_lines(&self) -> String {
        let name = |slot: usize| {
            if slot < self.opponent_count() {
                String::from(species(ENEMIES[self.opponent(slot).id].species_id).name)
            } else {
                String::new()
            }
        };
        let (first, second) = match self.encounter_class() {
            0 => (rom_text(0, &name(0), "", ""), None),
            1 => (rom_text(1, &name(0), "", ""), None),
            2 => (rom_text(2, &name(0), &name(1), ""), None),
            3 => (
                rom_text(1, &name(0), "", ""),
                Some(rom_text(0, &name(2), "", "")),
            ),
            4 => (
                rom_text(0, &name(0), "", ""),
                Some(rom_text(1, &name(1), "", "")),
            ),
            _ => (
                rom_text(2, &name(0), &name(1), ""),
                Some(rom_text(0, &name(2), "", "")),
            ),
        };
        match second {
            Some(second) => format!("{first}{}{second}", crate::message::HOLD_STATE),
            None => first,
        }
    }
    /// Opens a battle with its encounter lines ([`Game::encounter_lines`])
    /// and, outside fixed battles (`$50:$5D29`, `$DB73` = 0), the surprise
    /// rolls: `$C899 & $1F = $1F` lets the party strike first (`$03`-`$08`),
    /// else `$C89A & $1F = $1F` is an ambush (`$09`-`$0E`) whose opening round
    /// the opponents play alone. Battle state 2 (`$5FAE`) prints the
    /// surprise line the frame after the last encounter line starts, and
    /// `$05B6` restarts the window over it: only the surprise line shows.
    pub fn open_encounter(&mut self, surprise: bool) {
        let class = self.encounter_class();
        let first = if self.opponent_count() > 0 {
            String::from(species(ENEMIES[self.opponent(0).id].species_id).name)
        } else {
            String::new()
        };
        let c = class.min(2);
        let mut text = self.encounter_lines();
        // The last line's start: the earlier one shows in full.
        let shown = text
            .rfind(crate::message::HOLD_STATE)
            .map_or(0, |at| at + crate::message::HOLD_STATE.len_utf8());
        self.first_round = 2;
        if surprise {
            let word = self.rng.word();
            let (c899, c89a) = (word as u8, (word >> 8) as u8);
            if c899 & 0x1f == 0x1f {
                text.truncate(shown);
                text.push_str(&rom_line(3 + (c89a & 1) * 3 + c, &first));
                self.first_round = 0;
            } else if c89a & 0x1f == 0x1f {
                text.truncate(shown);
                text.push_str(&rom_text(9 + (c899 & 1) * 3 + c, &first, "", ""));
                self.first_round = 1;
            }
        }
        if self.first_round == 1 {
            self.planned_actions = [PlannedAction::default(); 3];
            self.resolve_battle_round();
            self.battle_message = format!("{text} {}", self.battle_message);
        } else {
            self.battle_message = text;
            self.scene = Scene::Message;
            self.return_scene = Scene::Battle;
        }
        self.message_page = 0;
    }
    /// The current opponent's target (`$58:$441B`, see
    /// `rules::enemy_target`), chosen among the living party slots `living`.
    pub fn choose_enemy_target(&mut self, living: &[usize]) -> usize {
        let clamp = |v: i32| v.clamp(0, 0xffff) as u16;
        let me = Who::Enemy(self.current_opponent());
        let class = rules::ai_class(clamp(self.who_intelligence(me)), true);
        let mut slots = [(false, 0, 0); 3];
        for (i, slot) in slots.iter_mut().enumerate() {
            if living.contains(&i) {
                let (defense, _) = self.who_defense_agility(Who::Party(i));
                *slot = (true, clamp(self.party[i].hp), clamp(defense));
            }
        }
        let rng = &mut self.rng;
        rules::enemy_target(class, slots, || rng.byte()).unwrap_or(living[0])
    }
    /// `$58:$5498`: the current opponent's target for action `id`, by the
    /// action's routine in the table at `$58:$401D`. Attack's `$41E9` and
    /// the other single-foe routines pick by class (`$441B`); `$642C`
    /// (HighJump, QuadHits, CallHelp, YellHelp, HitEnemy, Trip) takes
    /// living slot `C899 % count` (`$63FD`) after a draw; group, self and
    /// ally routines draw nothing. The specialised single-foe routines
    /// (Sleep, Sap, the slashes and the like) are approximated by `$441B`.
    pub fn enemy_action_target(&mut self, id: usize, living: &[usize]) -> usize {
        match id {
            0x42 | 0x51 | 0x52 | 0x53 | 0x9a | 0x9e => {
                living[usize::from(self.rng.byte()) % living.len()]
            }
            // Massacre's `$6379` reads `$C899`/`$C89A` without a draw.
            0x3f => living[0],
            _ if SKILLS.get(id).is_some_and(|s| s.target_mode == 0x11) => {
                self.choose_enemy_target(living)
            }
            _ => living[0],
        }
    }
    /// `None` chooses an action; `Some(None)` is a previously planned basic attack.
    pub fn enemy_turn(
        &mut self,
        result: &mut String,
        finish_round: bool,
        planned: Option<Option<usize>>,
    ) {
        // The called monster is never an opponent's single target.
        let living: Vec<_> = (0..self.members())
            .filter(|&i| self.party[i].hp > 0)
            .collect();
        if living.is_empty() {
            self.retreat(result);
            return;
        }
        let planned_target = self.planned_enemy_target.take();
        let name = self.enemy_name();
        let me = Who::Enemy(self.current_opponent());
        // The turn start (`$53:$4546`) comes first; a confused strike keeps
        // the planned target even when it fainted.
        let kept = planned_target
            .filter(|&t| t < self.party.len())
            .unwrap_or(living[0]);
        let started = self.turn_start(me, &name, Who::Party(kept));
        let note = std::mem::take(&mut self.turn_note);
        if !note.is_empty() {
            result.push_str(&format!(" {note}"));
        }
        // LifeSong's second turn (`$DB07` bit 4) takes the turn's action.
        let mut song = String::new();
        let sang = started.is_none() && self.finish_song(me, &mut song);
        if sang {
            result.push_str(&format!(" {song}"));
        }
        if let Some(text) = started {
            result.push_str(&format!(" {text}"));
        } else if !sang {
            let (selected, target) =
                if planned.is_some_and(|plan| self.ai_reenters(me, plan.unwrap_or(0x3a), 0)) {
                    // `$46A8` → `$D9ED` = `$18`: the AI (`$57:$6E0E`) and its
                    // target pick run again with this turn's state.
                    let skill = self.pick_enemy_skill(true);
                    (
                        skill,
                        self.enemy_action_target(skill.unwrap_or(0x3a), &living),
                    )
                } else {
                    let target = match planned_target {
                        Some(t) if living.contains(&t) => {
                            let id = planned.flatten().unwrap_or(0x3a);
                            if self.turn_retargets(me, id) {
                                self.enemy_action_target(id, &living)
                            } else {
                                t
                            }
                        }
                        // `$53:$47B2`: a fainted target is replaced at the turn.
                        // Actions with bit 0 of record byte 2 (`$DCFC`, Attack
                        // among them) re-run `$58:$441B`; others take the first
                        // living party member (`$47E8`). `$49DC` would keep the
                        // fainted target of an actor with INT below 20; the port
                        // retargets it too (unverified).
                        Some(_) => {
                            let id = planned.flatten().unwrap_or(0x3a);
                            if SKILLS.get(id).is_some_and(|s| s.target_mode & 1 != 0) {
                                self.choose_enemy_target(&living)
                            } else {
                                living[0]
                            }
                        }
                        None => self.choose_enemy_target(&living),
                    };
                    let selected = if let Some(plan) = planned {
                        plan
                    } else {
                        self.choose_enemy_skill()
                    };
                    (selected, target)
                };
            let target_name = String::from(self.party[target].display_name());
            use crate::skill_effects::Reaction;
            let me = Who::Enemy(self.current_opponent());
            let landing = |g: &Self, id: usize| g.lands_high_jump(me, id);
            if let Some(id) = selected.filter(|&id| {
                id < SKILLS.len()
                    && (landing(self, id) || enemy_skill_cost(id, self.enemy_mp).is_some())
            }) {
                let landing = landing(self, id);
                let s = SKILLS[id];
                let blocked = if spell_blocked(self.enemy_ailments, s) {
                    Some(0x1e)
                } else {
                    crate::skill_effects::shut_message(self.enemy_wards, id)
                };
                if let Some(message) = blocked {
                    result.push_str(&format!(
                        " {}",
                        rom_text(message, &name, &String::from(s.name), "")
                    ));
                } else {
                    let cost = if landing {
                        0
                    } else {
                        enemy_skill_cost(id, self.enemy_mp).unwrap_or(0)
                    };
                    self.spent_mp = cost;
                    self.enemy_mp -= cost;
                    if landing {
                        result.push_str(&format!(" {}", rom_text(0x33, &name, "", "")));
                    } else {
                        result.push_str(&announcement(
                            id,
                            &name,
                            &String::from(s.name),
                            &target_name,
                        ));
                    }
                    // Every target's step (`target_step`) draws before its
                    // handler; strikes draw inside `physical_hit`.
                    if let Some(ward) = ward_skill(id) {
                        self.target_step();
                        self.enemy_cast_ward(ward, result);
                    } else if crate::skill_effects::is_special(id) {
                        let t = if matches!(s.target_mode, 0x21 | 0x22 | 0x41) {
                            me
                        } else {
                            Who::Party(target)
                        };
                        if !is_strike(id) {
                            self.target_step();
                        }
                        self.special_skill(id, me, t, result);
                        if self.scene == Scene::Message
                            && matches!(self.return_scene, Scene::Dungeon | Scene::Farm)
                        {
                            return;
                        }
                    } else if s.category >> 4 == 1
                        && !(s.damage_class == 3 && s.enemy_min == 0 && !is_physical_rider(id))
                    {
                        if s.enemy_min > 0 {
                            let targets = if s.target_mode == 0x12 {
                                living.clone()
                            } else {
                                vec![target]
                            };
                            for victim in targets {
                                let byte = self.target_step();
                                match self.skill_reaction(me, Who::Party(victim), id, result) {
                                    Reaction::Absorbed => break,
                                    Reaction::Reflected => continue,
                                    Reaction::None => {}
                                }
                                let raw = rules::skill_power(s.enemy_min, s.enemy_range, byte);
                                let fear = self.party_round_flags.get(victim).copied().unwrap_or(0)
                                    & rules::ROUND_FEAR_GUARD
                                    != 0;
                                if rules::iron_blocks(
                                    self.party[victim].wards.iron,
                                    id,
                                    s.flags8,
                                    true,
                                ) {
                                    result.push_str(&iron_text(&String::from(
                                        self.party[victim].display_name(),
                                    )));
                                    continue;
                                }
                                let damage = rules::guarded_damage(
                                    rules::barrier_damage(
                                        self.skill_damage_vs(id, raw, Who::Party(victim)),
                                        self.party[victim].wards.barrier,
                                        id,
                                    ),
                                    self.party[victim].wards.guard,
                                    s.flags7,
                                    fear,
                                );
                                self.party[victim].hp = (self.party[victim].hp - damage).max(0);
                                let who = String::from(self.party[victim].display_name());
                                result.push_str(&damage_line(&who, damage, true));
                                if self.party[victim].hp == 0 {
                                    result.push_str(&knockout_line(&who, true));
                                }
                                self.imitate_back(Who::Party(victim), me, id, result);
                            }
                        } else {
                            let passes = match id {
                                0x50 => 2,
                                0x51 => 4,
                                _ => 1,
                            };
                            let mut victim = target;
                            for pass in 0..passes {
                                let targets: Vec<_> = self
                                    .party
                                    .iter()
                                    .enumerate()
                                    .filter_map(|(i, m)| (m.hp > 0).then_some(i))
                                    .collect();
                                if targets.is_empty() {
                                    break;
                                }
                                // `$58:$63FD` before each later QuadHits pass.
                                if id == 0x51 && pass > 0 || self.party[victim].hp == 0 {
                                    victim = targets[usize::from(self.rng.byte()) % targets.len()];
                                }
                                match self.redirect_strike(me, Who::Party(victim), id, result) {
                                    Who::Party(other) => victim = other,
                                    other => {
                                        self.who_strike(me, other, id, result);
                                        if let Who::Enemy(slot) = me {
                                            self.select_opponent(slot);
                                        }
                                        if self.enemy_hp == 0 {
                                            self.complete_win(result);
                                            return;
                                        }
                                        continue;
                                    }
                                }
                                self.strike_pass = pass;
                                let hit = self.enemy_physical_hit(victim, id);
                                self.strike_pass = 0;
                                result.push_str(&self.enemy_counter_text(victim, hit));
                                self.party[victim].hp = (self.party[victim].hp - hit.damage).max(0);
                                let who = String::from(self.party[victim].display_name());
                                if hit.critical {
                                    result.push_str(&critical_line());
                                }
                                if !hit.dodged {
                                    result.push_str(&damage_line(&who, hit.damage, true));
                                }
                                if self.party[victim].hp == 0 {
                                    result.push_str(&knockout_line(&who, true));
                                } else if hit.damage > 0 {
                                    self.struck(Who::Party(victim), id, result);
                                }
                                if is_physical_rider(id)
                                    && hit.damage > 0
                                    && self.party[victim].hp > 0
                                    && self.enemy_hp > 0
                                {
                                    self.affect_party(victim, id, result);
                                }
                                if self.enemy_hp == 0 {
                                    self.complete_win(result);
                                    return;
                                }
                            }
                        }
                    } else if s.damage_class == 3 && s.enemy_min == 0 {
                        let targets = if s.target_mode == 0x12 {
                            living.clone()
                        } else {
                            vec![target]
                        };
                        for victim in targets {
                            self.target_step();
                            match self.skill_reaction(me, Who::Party(victim), id, result) {
                                Reaction::Absorbed => break,
                                Reaction::Reflected => continue,
                                Reaction::None => {}
                            }
                            self.affect_party(victim, id, result);
                            let m = &mut self.party[victim];
                            if m.ailments.has(Ailments::DOOMED) {
                                m.ailments.clear(Ailments::DOOMED);
                                m.hp = 0;
                            }
                            self.imitate_back(Who::Party(victim), me, id, result);
                        }
                    } else if s.category >> 4 == 2 && matches!(s.target_mode, 0x21 | 0x22 | 0x41) {
                        if is_stat_skill(id) {
                            let caster = self.current_opponent();
                            let friends = if s.target_mode == 0x22 {
                                self.living_opponents()
                            } else {
                                vec![caster]
                            };
                            for slot in friends {
                                self.select_opponent(slot);
                                self.target_step();
                                self.affect_enemy(id, result);
                            }
                            self.select_opponent(caster);
                        }
                    } else if s.category >> 4 == 2 {
                        let targets = if s.target_mode == 0x12 {
                            living.clone()
                        } else {
                            vec![target]
                        };
                        for victim in targets {
                            self.target_step();
                            match self.skill_reaction(me, Who::Party(victim), id, result) {
                                Reaction::Absorbed => break,
                                Reaction::Reflected => continue,
                                Reaction::None => {}
                            }
                            self.affect_party(victim, id, result);
                            let m = &mut self.party[victim];
                            if m.ailments.has(Ailments::DOOMED) {
                                m.ailments.clear(Ailments::DOOMED);
                                m.hp = 0;
                            }
                            self.imitate_back(Who::Party(victim), me, id, result);
                        }
                    } else if let Some(guard) = rules::guard_type(id) {
                        // The announcement (`$50`-`$55`) is the guard's message.
                        self.target_step();
                        self.enemy_wards.guard = guard;
                    } else if s.category >> 4 == 3 && s.enemy_min > 0 {
                        let caster = self.current_opponent();
                        let friends = if s.target_mode == 0x22 {
                            self.living_opponents()
                        } else {
                            vec![caster]
                        };
                        for slot in friends {
                            self.select_opponent(slot);
                            self.target_step();
                            self.enemy_hp =
                                (self.enemy_hp + s.enemy_min).min(self.enemy().stats.hp);
                            result.push_str(&rom_line(0x84, &self.enemy_name()));
                        }
                        self.select_opponent(caster);
                    } else if s.category >> 4 == 3 && is_stat_skill(id) {
                        self.target_step();
                        self.affect_enemy(id, result);
                    } else {
                        self.target_step();
                        self.enemy_support(id, result);
                    }
                }
            } else {
                result.push_str(&announcement(0x3a, &name, "", &target_name));
                'hit: {
                    let target = match self.redirect_strike(me, Who::Party(target), 0x3a, result) {
                        Who::Party(other) => other,
                        other => {
                            self.who_strike(me, other, 0x3a, result);
                            if let Who::Enemy(slot) = me {
                                self.select_opponent(slot);
                            }
                            break 'hit;
                        }
                    };
                    let hit = self.enemy_physical_hit(target, 0x3a);
                    result.push_str(&self.enemy_counter_text(target, hit));
                    self.party[target].hp = (self.party[target].hp - hit.damage).max(0);
                    let who = String::from(self.party[target].display_name());
                    if hit.critical {
                        result.push_str(&critical_line());
                    }
                    if !hit.dodged {
                        result.push_str(&damage_line(&who, hit.damage, true));
                    }
                    if self.party[target].hp == 0 {
                        result.push_str(&knockout_line(&who, true));
                    } else if hit.damage > 0 {
                        self.struck(Who::Party(target), 0x3a, result);
                    }
                }
            }
        }
        if finish_round {
            self.finish_battle_round(result);
        } else if self.enemy_hp == 0 {
            self.complete_win(result);
        } else if !self.party[..self.members()].iter().any(|m| m.hp > 0) {
            self.retreat(result);
        }
    }
    fn retreat(&mut self, result: &mut String) {
        let start = result.len();
        self.lose_battle(result);
        let text = result[start..].to_string();
        self.cue_battle_end(crate::battle_anim::WIPED_OUT_JINGLE, &text);
    }
    fn lose_battle(&mut self, result: &mut String) {
        self.dismiss_guest();
        if self.finish_master_battle_loss(result) {
            return;
        }
        if self.arena_battle() {
            self.finish_arena_match(false, result);
            return;
        }
        self.coliseum_battle_end(false);
        self.wipe_out(result);
    }
    /// The party is wiped out: `$50:$6559` in the story, else the native
    /// farm return. Shared with damage floors (`$01:$5EA9`).
    pub(crate) fn wipe_out(&mut self, result: &mut String) {
        if self.story.enabled {
            self.story.active = false;
            self.story.services = false;
            self.story.pages.clear();
            self.story.moves.clear();
            self.story.wait = 0;
            // $50:$6559: return to the King's recovery event, halve the
            // 24-bit purse, and keep only items marked persistent (bit 2).
            self.set_gold(self.gold() / 2);
            self.bag.retain(|&id| ITEMS[id].flags & 4 != 0);
            self.dungeon_depth = 1;
            self.boss_encounter = false;
            self.active_index = 0;
            self.story.set(0xd92b, 8);
            self.visit_rom_room(0, 14, 5);
            self.scene = Scene::Message;
            result.push(' ');
            result.push_str(&self.hero_text(loose_result(0x97)).to_ascii_uppercase());
            return;
        }
        for m in &mut self.party {
            m.hp = 1;
        }
        self.return_to_farm();
        // `$41:$50E4` (`$97`); the farm return outside the story is native.
        result.push(' ');
        result.push_str(&self.hero_text(loose_result(0x97)).to_ascii_uppercase());
    }
    /// `$52:$76C8` after every action (`$53:$4AC1`) and `$50:$6C9B` at the
    /// round end: a party whose members are all fainted or paralyzed loses
    /// (`$BA`). Enemy paralysis only counts in link play.
    pub fn paralysis_defeat(&mut self, result: &mut String) -> bool {
        // Native: the called monster does not hold the line alone.
        let members = &self.party[..self.members()];
        if members.iter().any(|m| m.hp > 0)
            && members
                .iter()
                .all(|m| m.hp == 0 || m.ailments.has(Ailments::PARALYZED))
        {
            self.retreat(result);
            return true;
        }
        false
    }
    pub fn finish_battle_round(&mut self, result: &mut String) {
        // `$50:$6B5E` walks slots 0-7: the party first, then the opponents.
        // Bit 0 is checked first, so ordinary poison wins over PoisonAir's.
        // The spread (`$6BC4`) draws nothing: it divides the current
        // `$C899:$C89A`.
        for m in &mut self.party {
            if m.hp == 0 || !m.ailments.poisoned() {
                continue;
            }
            let word = self.rng.rom().swapped();
            let heavy = !m.ailments.has(Ailments::POISON);
            let poison = rules::poison_damage(m.stats.hp, heavy, word);
            m.hp = (m.hp - poison).max(0);
            // `$50:$6B5E`: `$E1` for ordinary poison, `$E2` for PoisonAir.
            result.push_str(&format!(
                " {}",
                rom_text(
                    if heavy { 0xe2 } else { 0xe1 },
                    &String::from(m.display_name()),
                    &poison.to_string(),
                    ""
                )
            ));
        }
        // `$50:$6C59`-`$6C97`: an opponent that poison takes to 0 HP becomes
        // the joining slot `DD61`, as a knockout does (`$51:$543C`).
        let mut fainted = None;
        let selected = self.current_opponent();
        for slot in 0..self.opponent_count() {
            self.select_opponent(slot);
            if self.enemy_hp > 0 && self.enemy_ailments.poisoned() {
                let word = self.rng.rom().swapped();
                let heavy = !self.enemy_ailments.has(Ailments::POISON);
                let poison = rules::poison_damage(self.enemy().stats.hp, heavy, word);
                self.enemy_hp = (self.enemy_hp - poison).max(0);
                let name = self.enemy_name();
                result.push_str(&format!(
                    " {}",
                    rom_text(
                        if heavy { 0xe2 } else { 0xe1 },
                        &name,
                        &poison.to_string(),
                        ""
                    )
                ));
                if self.enemy_hp == 0 {
                    fainted = Some(slot);
                }
            }
        }
        let next = self.living_opponents().first().copied();
        if let Some(slot) = next.or(fainted).or(Some(selected)) {
            self.select_opponent(slot);
        }
        if self.paralysis_defeat(result) {
            return;
        }
        if let Some(i) = (0..self.members()).find(|&i| self.party[i].hp > 0) {
            self.active_index = i;
        } else {
            self.retreat(result);
            return;
        }
        if self.enemy_hp == 0 {
            self.complete_win(result);
        }
    }
    pub fn choose_battle(&mut self) {
        if !self.resolving_round && self.menu_choice == 0 && self.opponent_count() > 1 {
            self.story.set(0xf7f0, 1);
            self.story.set(0xf7f1, 0);
            self.target_choice = self.living_opponents().first().copied().unwrap_or(0);
            return;
        }
        if !self.resolving_round && matches!(self.menu_choice, 0 | 3) {
            self.submit_battle_action(PlannedAction {
                kind: if self.menu_choice == 0 {
                    ActionKind::Fight
                } else {
                    ActionKind::Run
                },
                id: 255,
                target: self.active_index,
            });
            return;
        }
        let actor = self.active_index;
        let mut result = String::new();
        match self.menu_choice {
            1 => {
                let skills = available_skills(&self.party[actor]);
                if !self.has_battle_skill(actor) {
                    // `$50:$4937` → `$4945`: page 2 line 2, then the order
                    // menu again (`$4E8A`).
                    self.battle_message = fill_text(
                        BATTLE_TEXT_2[2],
                        &String::from(self.party[actor].display_name()),
                        "",
                        "",
                    );
                    self.scene = Scene::Message;
                    self.return_scene = Scene::Battle;
                } else {
                    // `$50:$47FF`: the list opens on the slot's last skill
                    // (`C1CD` bits 0-1, the page in bit 2).
                    self.in_skill_menu = true;
                    let last = usize::from(self.story.get(0xc1cd + actor as u16) & 7);
                    self.skill_choice = last.min(skills.len().saturating_sub(1));
                }
                return;
            }
            2 => {
                self.return_scene = Scene::Battle;
                if let Some(text) = self.battle_item_refusal() {
                    self.battle_message = text;
                    self.scene = Scene::Message;
                    return;
                }
                self.scene = Scene::Inventory;
                self.item_choice = 0;
                self.in_target_menu = false;
                self.in_skill_menu = false;
                return;
            }
            0 => {
                let slot = self.current_opponent();
                let mut redirect = String::new();
                match self.redirect_strike(Who::Party(actor), Who::Enemy(slot), 0x3a, &mut redirect)
                {
                    Who::Enemy(other) => self.select_opponent(other),
                    ally => {
                        self.who_strike(Who::Party(actor), ally, 0x3a, &mut redirect);
                        self.battle_message = redirect.trim_start().to_string();
                        self.scene = Scene::Message;
                        self.return_scene = Scene::Battle;
                        return;
                    }
                }
                result.push_str(
                    announcement(
                        0x3a,
                        &String::from(self.party[actor].display_name()),
                        "",
                        &self.enemy_name(),
                    )
                    .trim_start(),
                );
                result.push_str(&redirect);
                let hit = self.party_physical_hit(actor, 0x3a);
                self.enemy_hp = (self.enemy_hp - hit.damage).max(0);
                let mut woke = String::new();
                if hit.damage > 0 {
                    self.struck(Who::Enemy(self.current_opponent()), 0x3a, &mut woke);
                }
                result.push_str(&self.party_counter_text(actor, hit));
                let name = self.enemy_name();
                if hit.critical {
                    result.push_str(&critical_line());
                }
                if !hit.dodged {
                    result.push_str(&damage_line(&name, hit.damage, false));
                }
                if self.enemy_hp == 0 {
                    result.push_str(&knockout_line(&name, false));
                }
                result.push_str(&woke);
                if self.enemy_hp == 0 {
                    self.complete_win(&mut result);
                    self.battle_message = result;
                    return;
                }
            }
            _ => {
                // `$50:$571E`: `$F5`, a fight that cannot be fled (`$DB73`
                // 1: `$51:$43C9`, any scripted fight, `$DA09` != 0).
                if self.boss_encounter || self.story.get(0xda09) != 0 {
                    self.battle_message = rom_text(0xf5, "", "", "");
                    self.scene = Scene::Message;
                    self.return_scene = Scene::Battle;
                    self.save_game();
                    return;
                }
                // `$50:$574C` names the hero (`$CD21`) in `$2A`; `$57AD`
                // decides, `$B9` (`$57F7`) when the way is blocked.
                result.push_str(&rom_text(0x2a, &self.hero_text("{HERO}"), "", ""));
                let foes = self.living_opponents();
                let foes_held = foes
                    .iter()
                    .all(|&s| rules::escape_holds(self.rom_state_bytes(Who::Enemy(s))));
                let best = |levels: Vec<i32>| levels.into_iter().max().unwrap_or(0);
                let party_level = best(
                    (0..self.members().min(3))
                        .filter(|&i| self.party[i].hp > 0)
                        .map(|i| self.party[i].level)
                        .collect(),
                );
                let foe_level = best(
                    foes.iter()
                        .map(|&s| ENEMIES[self.opponent(s).id].level)
                        .collect(),
                );
                let byte = if matches!(self.battle_round, 1..=3) {
                    self.rng.byte()
                } else {
                    0
                };
                if rules::escape_succeeds(
                    self.battle_round,
                    byte,
                    foes_held,
                    party_level,
                    foe_level,
                ) {
                    self.dismiss_guest();
                    // `$50:$5808` → `$590C`: the members standing learn from
                    // the escape.
                    for m in self.party.iter_mut().take(3).filter(|m| m.hp > 0) {
                        m.tendencies = rules::escape_training(m.tendencies, m.level);
                    }
                    self.battle_message = result;
                    self.scene = Scene::Message;
                    self.return_scene = self.gate_field_scene();
                    return;
                }
                result.push_str(&rom_line(0xb9, ""));
            }
        }
        self.battle_message = result;
        self.scene = Scene::Message;
        self.return_scene = Scene::Battle;
        self.save_game();
    }
}
