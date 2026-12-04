//! Owned game state. No SDL handles or unsafe code enter the gameplay modules.
#![forbid(unsafe_code)]
use crate::{data::*, rng::Rng};
use std::path::PathBuf;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scene {
    #[default]
    Title,
    Farm,
    Dungeon,
    Battle,
    Party,
    Breeding,
    FieldSkills,
    FieldMenu,
    Inventory,
    Storage,
    Shop,
    Arena,
    StoryCinema,
    MapOverview,
    Message,
    GameOver,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum ActionKind {
    Fight = 0,
    Skill = 1,
    Item = 2,
    Run = 3,
    /// CHARGE, MIXED or CAUTIOUS: `$57:$7129` picks the action when the round
    /// resolves.
    Tactic = 4,
    #[default]
    None = 255,
}
/// PLAN's windows for the active monster (`$50:$441B`): the tactic list
/// (`$6F60`, cursor `$C8DC`) or, after COMMAND, its order menu (`$4794`,
/// window `$70C9`: ATK, SKIL, DEF; cursor `$C8DE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TacticMenu {
    pub orders: bool,
    pub cursor: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlannedAction {
    pub kind: ActionKind,
    pub id: usize,
    pub target: usize,
}
impl Default for PlannedAction {
    fn default() -> Self {
        Self {
            kind: ActionKind::None,
            id: 255,
            target: 0,
        }
    }
}
/// The ailments one battler carries at once. The low byte is the ROM's
/// `$DB02` byte bit for bit; the high bits hold StopSpell (`$DB03` bit 0),
/// the stun bits of `$DB05` (bits 0-5) and a transient instant-death mark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ailments(pub u16);
impl Ailments {
    /// `$DB02` bit 0: ordinary poison (`$E1`).
    pub const POISON: u16 = 1 << 0;
    /// `$DB02` bit 1: PoisonAir's heavier poison (`$E2`).
    pub const POISON_AIR: u16 = 1 << 1;
    /// `$DB02` bits 2-3: the sleep counter.
    pub const SLEEP_COUNTER: u16 = 3 << 2;
    pub const CONFUSED: u16 = 1 << 4;
    pub const CURSED: u16 = 1 << 5;
    pub const PARALYZED: u16 = 1 << 6;
    pub const ASLEEP: u16 = 1 << 7;
    /// `$DB03` bit 0.
    pub const STOP_SPELL: u16 = 1 << 8;
    /// `$DB05` bits 0-5, shifted up by 9: one-turn stuns.
    pub const STUNS: u16 = 0x3f << 9;
    /// Beat/Defeat/K.O.Dance landed; the caller faints the target.
    pub const DOOMED: u16 = 1 << 15;
    pub const ALL: u16 = u16::MAX;
    pub const NONE: Self = Self(0);

    pub fn has(self, bits: u16) -> bool {
        self.0 & bits != 0
    }
    pub fn set(&mut self, bits: u16) {
        self.0 |= bits;
    }
    pub fn clear(&mut self, bits: u16) {
        self.0 &= !bits;
    }
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
    /// `$DB05` stun bit `n` (0-5).
    pub fn stun(n: u8) -> u16 {
        1 << (9 + n.min(5))
    }
    pub fn poisoned(self) -> bool {
        self.has(Self::POISON | Self::POISON_AIR)
    }
    pub fn asleep(self) -> bool {
        self.has(Self::ASLEEP)
    }
    pub fn sleep_counter(self) -> u8 {
        (self.0 >> 2 & 3) as u8
    }
    /// `$52:$4235`: `DB02 |= $8C` puts a monster to sleep at counter 3.
    pub fn fall_asleep(&mut self) {
        self.set(Self::ASLEEP | Self::SLEEP_COUNTER);
    }
    pub fn set_sleep_counter(&mut self, counter: u8) {
        self.0 = self.0 & !Self::SLEEP_COUNTER | u16::from(counter.min(3)) << 2;
    }
    pub fn wake(&mut self) {
        self.clear(Self::ASLEEP | Self::SLEEP_COUNTER);
    }
    /// Asleep, paralyzed, stunned or confused: EvilSlash's helpless target.
    pub fn helpless(self) -> bool {
        self.has(Self::ASLEEP | Self::PARALYZED | Self::STUNS | Self::CONFUSED | Self::DOOMED)
    }
    /// Asleep, paralyzed or stunned: the turn start skips the monster.
    pub fn held(self) -> bool {
        self.has(Self::ASLEEP | Self::PARALYZED | Self::STUNS)
    }
    /// Convert the single native status of saves before `AILMENTS`.
    pub fn from_legacy(status: u8, turns: u8) -> Self {
        Self(match status {
            1 => Self::ASLEEP | u16::from(turns.min(3)) << 2,
            2 if turns == 0 => Self::PARALYZED,
            2 => Self::stun(1),
            3 if turns == 1 => Self::POISON_AIR,
            3 => Self::POISON,
            4 => Self::CONFUSED,
            5 => Self::STOP_SPELL,
            9 => Self::CURSED,
            _ => 0,
        })
    }
    /// The most visible ailment as the legacy (status, turns) pair, still
    /// written so that earlier builds read a sensible state.
    pub fn to_legacy(self) -> (u8, u8) {
        if self.asleep() {
            (1, self.sleep_counter())
        } else if self.has(Self::PARALYZED) {
            (2, 0)
        } else if self.has(Self::STUNS) {
            (2, 1)
        } else if self.has(Self::CONFUSED) {
            (4, 0)
        } else if self.has(Self::CURSED) {
            (9, 0)
        } else if self.has(Self::STOP_SPELL) {
            (5, 0)
        } else if self.has(Self::POISON) {
            (3, 0)
        } else if self.has(Self::POISON_AIR) {
            (3, 1)
        } else {
            (0, 0)
        }
    }
}
/// Protective and skill states held in each slot's `$DB02` block; some age per
/// round ([`Wards::age_round`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wards {
    /// `$DB09` bits 0-2: Defence 1, StrongD 2, BladeD 4.
    pub guard: u8,
    /// `$DB04` bit 2 (Barrier): halves fire and ice breaths.
    pub barrier: bool,
    /// `$DB05` bit 6 (MagicWall): selects the resistant status ladder.
    pub magic_wall: bool,
    /// `$DB03` bit 2 (TwinHits): doubles eligible physical damage.
    pub twin: bool,
    /// `$DB07` bits 6-7 (Ironize): remaining own turns as an iron lump.
    pub iron: u8,
    /// Other per-battle skill states (`ST_*`), saved on the `STATES` line.
    pub states: u32,
    /// Cover/Guardian: the protecting slot plus one (party index or enemy slot).
    pub cover: u8,
}
pub const ST_CHARGE: u32 = 1 << 0; // $DB06 bits 0-1 (ChargeUP)
pub const ST_SUCK_AIR: u32 = 1 << 1; // $DB06 bits 4-5 (SuckAir)
pub const ST_FOCUS: u32 = 1 << 2; // $DB06 bit 7 (Focus)
pub const ST_BESERK: u32 = 1 << 3; // $DB08 bit 2
pub const ST_DODGE: u32 = 1 << 4; // $DB08 bit 5
pub const ST_SIDE_STEP: u32 = 1 << 5; // $DB07 bits 2-3
pub const ST_IMITATE: u32 = 1 << 6; // $DB08 bit 3
pub const ST_TAIL_WIND: u32 = 1 << 7; // $DB04 bit 6
pub const ST_SUCK_ALL: u32 = 1 << 8; // $DB08 bit 1 + side bit 6
pub const ST_TAKE_MAGIC: u32 = 1 << 9; // $DB04 bit 0
pub const ST_MAGIC_BACK: u32 = 1 << 10; // $DB04 bit 5
pub const ST_BOUNCE: u32 = 1 << 11; // $DB04 bit 1
pub const ST_TRANSFORMED: u32 = 1 << 12; // $DB08 bits 6-7
pub const ST_EERIE: u32 = 1 << 13; // $DB05 bit 7
pub const ST_DANCE_SHUT: u32 = 1 << 14; // $DB03 bit 6
pub const ST_MOUTH_SHUT: u32 = 1 << 15; // $DB03 bit 7
pub const ST_ULTRA_DOWN: u32 = 1 << 16; // $DB08 bit 7
pub const ST_SINGING: u32 = 1 << 17; // $DB07 bit 5 (LifeSong)
pub const ST_CALLED: u32 = 1 << 18; // side bit 2: a Call was used
pub const ST_POWER: u32 = 1 << 19; // $DB03 bit 3 (ALLCHANGE)
pub const ST_FLED: u32 = 1 << 20; // an opponent that ran away
/// HighJump (`$52:$46CF`): `$DB06` bits 2-3 in the round of the jump.
pub const ST_AIRBORNE: u32 = 1 << 21;
/// `$DB06` bit 2 alone: the next round's aging (`$50:$6ABC`) of [`ST_AIRBORNE`].
pub const ST_LANDING: u32 = 1 << 22;
/// `$DB07` bit 4: LifeSong's second turn, aged from [`ST_SINGING`].
pub const ST_SONG_TURN: u32 = 1 << 23;
/// An opponent another opponent's Call brought in (the ROM's slot 7).
pub const ST_SUMMONED: u32 = 1 << 24;
pub const ST_ALL: u32 = (1 << 25) - 1;
impl Wards {
    pub fn has(self, state: u32) -> bool {
        self.states & state != 0
    }
    /// `$DB06 & $0C`: in the air after HighJump, until it lands or the
    /// second round's aging brings it down.
    pub fn airborne(self) -> bool {
        self.has(ST_AIRBORNE | ST_LANDING)
    }
    /// `$50:$6ABC`, run once per round before the first action (battle state
    /// 10, substate 0). Per slot it clears `$DB09` (the guard), keeps only
    /// `$DB08 & $C0` (dropping SuckAll, Beserker, Imitate, Cover and Dodge,
    /// bits 1-5; `$DB00/$DB01` lose SuckAll's side bit 6) and shifts `$DB06`
    /// right under `$55`: a jump's `$0C` becomes `$04` and then 0. `$DB07`
    /// is rewritten only while LifeSong's bits 4-5 are set (`$6B06`): bit 5
    /// moves to bit 4 and an old bit 4 clears, so SideStep and Ironize stay.
    /// ChargeUP, SuckAir and Focus age as well in the ROM; the port still
    /// holds them until used.
    pub fn age_round(&mut self) {
        self.guard = 0;
        self.cover = 0;
        let landing = self.has(ST_AIRBORNE);
        let singing = self.has(ST_SINGING);
        self.states &= !(ST_BESERK
            | ST_DODGE
            | ST_IMITATE
            | ST_SUCK_ALL
            | ST_AIRBORNE
            | ST_LANDING
            | ST_SINGING
            | ST_SONG_TURN);
        if landing {
            self.states |= ST_LANDING;
        }
        if singing {
            self.states |= ST_SONG_TURN;
        }
    }
    pub fn values(self) -> [u8; 5] {
        [
            self.guard,
            u8::from(self.barrier),
            u8::from(self.magic_wall),
            u8::from(self.twin),
            self.iron,
        ]
    }
    pub fn from_values(v: [u8; 5]) -> Self {
        Self {
            guard: v[0] & 7,
            barrier: v[1] != 0,
            magic_wall: v[2] != 0,
            twin: v[3] != 0,
            iron: v[4].min(3),
            ..Self::default()
        }
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct PhysicalHit {
    pub damage: i32,
    pub critical: bool,
    /// BladeD counter attempt: `Some(0)` failed, `Some(n)` dealt `n` back.
    pub counter: Option<i32>,
    /// The target was an iron lump (`$53:$56E8`).
    pub iron: bool,
    /// The target easily dodged it (`$DB42` bit 7, `$53:$5640`, `$6E`).
    pub dodged: bool,
    /// The target was airborne (`$DB06` bit 2): `$C1` "But it doesn't reach".
    /// Set together with `dodged`, so no damage line follows.
    pub unreached: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroundItem {
    pub x: i32,
    pub y: i32,
    pub item: usize,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartyMonster {
    pub species: usize,
    pub nickname: String,
    pub level: i32,
    pub experience: i64,
    pub stats: Stats,
    pub hp: i32,
    pub mp: i32,
    pub learned_skills: [usize; 8],
    pub ailments: Ailments,
    pub attack_stage: i32,
    pub defense_stage: i32,
    pub agility_stage: i32,
    pub battle_defense: i32,
    pub battle_agility: i32,
    pub accuracy_marks: u8,
    pub plus: i32,
    pub max_level: i32,
    pub female: bool,
    /// Record `+$25..+$28` tendencies in battle-array order: physical, status,
    /// support and evasion (`$DC44/$DC4C/$DC54/$DC5C`). `$80` is neutral.
    pub tendencies: [u8; 4],
    /// WLD, roster `+$60` (`$CB21`), copied to `$DC23` in battle: the
    /// disobedience input of `$57:$7A5D`. 0 for bred and gift monsters.
    pub wild: u8,
    /// Battle-long protective states.
    pub wards: Wards,
    /// Roster `+$31`: up to 25 skill-line candidates that `$06:$4F9A` may
    /// teach without prerequisites. `None` is the creation default
    /// (`$14:$42AD`): the species skills minus lines already learned.
    pub skill_candidates: Option<[u8; 25]>,
    /// Roster `+$68` resistance ranks; `None` uses the species row.
    pub resistances: Option<[u8; 27]>,
    /// Roster `+$63`: an unhatched egg waiting at the farm.
    pub egg: bool,
    /// Roster `+$15/+$16`: father and mother species, `255` when unknown.
    pub parents: [u8; 2],
    /// Record byte 2 bits 4-5 (`$51:$44F7` → `$DD03`, written back by
    /// `$51:$4AC0`): 0 CHARGE, 1 MIXED, 2 CAUTIOUS, 3 COMMAND.
    pub tactic: u8,
    /// Record byte 2 bits 6-7 (`$C876`): the last tactic other than COMMAND
    /// (`$50:$473D`).
    pub last_plan: u8,
    /// The `$CAC1` roster record (0-19), or the sleeping box's record;
    /// [`crate::farm::NO_SLOT`] until [`Game::normalize_roster`] assigns
    /// the first free one.
    pub slot: u8,
}
impl Default for PartyMonster {
    fn default() -> Self {
        Self {
            species: 8,
            nickname: String::new(),
            level: 1,
            experience: 0,
            stats: Stats {
                hp: 30,
                mp: 0,
                attack: 10,
                defense: 6,
                agility: 5,
                intelligence: 1,
            },
            hp: 30,
            mp: 0,
            learned_skills: [255; 8],
            ailments: Ailments::NONE,
            attack_stage: 0,
            defense_stage: 0,
            agility_stage: 0,
            battle_defense: -1,
            battle_agility: -1,
            accuracy_marks: 0,
            plus: 0,
            max_level: 0,
            female: false,
            tendencies: [0x80; 4],
            wild: 0,
            wards: Wards::default(),
            skill_candidates: None,
            resistances: None,
            egg: false,
            parents: [255; 2],
            // `$14:$401D` clears the record, so a new monster fights
            // under CHARGE; saves from before tactics load COMMAND.
            tactic: 0,
            last_plan: 0,
            slot: crate::farm::NO_SLOT,
        }
    }
}
/// Enemy row bytes 17..20 load to `$DA29..$DA2C`; `$51:$48EF` places them in
/// `$DC44`, `$DC54`, `$DC4C` and `$DC5C`.
pub fn enemy_tendencies(eid: usize) -> [u8; 4] {
    let ai = ENEMIES[eid].ai;
    [ai[0], ai[2], ai[1], ai[3]]
}
impl PartyMonster {
    pub fn display_name(&self) -> &str {
        if self.egg {
            "Egg"
        } else if self.nickname.is_empty() {
            species(self.species).name
        } else {
            &self.nickname
        }
    }
    pub fn from_enemy(eid: usize) -> Self {
        let row = ENEMIES[eid];
        let mut skills = [255; 8];
        skills[..4].copy_from_slice(&row.skills);
        Self {
            species: row.species_id,
            level: row.level,
            experience: EXPERIENCE[SPECIES[row.species_id].exp_curve]
                [(row.level.max(1) - 1) as usize],
            stats: row.stats,
            hp: row.stats.hp,
            mp: row.stats.mp,
            learned_skills: skills,
            max_level: SPECIES[row.species_id].level_cap,
            tendencies: enemy_tendencies(eid),
            ..Self::default()
        }
    }
    pub fn defense(&self) -> i32 {
        if self.battle_defense < 0 {
            self.stats.defense
        } else {
            self.battle_defense
        }
    }
    pub fn agility(&self) -> i32 {
        if self.battle_agility < 0 {
            self.stats.agility
        } else {
            self.battle_agility
        }
    }
    pub fn reset_battle(&mut self) {
        // Poison outlasts the battle; everything else ends with it.
        self.ailments.0 &= Ailments::POISON | Ailments::POISON_AIR;
        self.accuracy_marks = 0;
        self.attack_stage = 0;
        self.defense_stage = 0;
        self.agility_stage = 0;
        self.battle_defense = self.stats.defense;
        self.battle_agility = self.stats.agility;
        self.wards = Wards::default();
    }
    /// `$06:$4F9A`, repeated until nothing new is learnable
    /// ([`crate::breeding::learn_skills`]).
    pub fn learn_eligible_skills(&mut self) {
        crate::breeding::learn_skills(self);
    }
    pub fn grant_experience(&mut self, amount: i32) -> String {
        self.gain_experience(amount, true)
    }
    /// A farm monster's experience (`$50:$6208`): `$51:$5B31` raises its
    /// level and stats one level at a time without a message or new skills.
    pub fn grant_farm_experience(&mut self, amount: i32) {
        self.gain_experience(amount, false);
    }
    fn gain_experience(&mut self, amount: i32, party: bool) -> String {
        let info = species(self.species);
        let cap = if self.max_level > 0 {
            self.max_level
        } else {
            info.level_cap.max(1)
        };
        // `$50:$6286`/`$6230`: a monster at level 99 or at its own limit
        // gets nothing; the total saturates at 9,999,999.
        if self.level >= 99 || self.level >= cap {
            return String::new();
        }
        self.experience =
            (self.experience + i64::from(amount.max(0))).min(crate::combat_rules::EXPERIENCE_CAP);
        // `$50:$689E`: a travelling monster (roster status 2) below a limit
        // under 99 keeps at most one point short of leaving its limit level
        // (`$50:$6383` with the level byte set to the limit, `$13:$4000`); a
        // farm monster (status 1) keeps the whole total.
        if party && cap < 99 {
            let ceiling = EXPERIENCE[info.exp_curve][cap as usize] - 1;
            self.experience = self.experience.min(ceiling);
        }
        let mut message = String::new();
        while self.level < cap
            && self.level < 99
            && self.experience >= EXPERIENCE[info.exp_curve][self.level as usize]
        {
            let mut values = self.stats.values();
            for (i, value) in values.iter_mut().enumerate() {
                *value =
                    (*value + GROWTH[info.growth[i]][(self.level - 1) as usize]).min(STAT_CAPS[i]);
            }
            self.level += 1;
            // The learner (`$51:$575F`) runs before the last state (`$5AE5`)
            // calls `$5B31`, which raises the level byte and adds the gains:
            // it sees the new level (its `level + 1`) but the old stats.
            let before = self.learned_skills;
            if party {
                self.learn_eligible_skills();
            }
            self.stats = Stats::from_values(values);
            // `$51:$5BE1`: current HP/MP stay, clamped to the new maxima.
            self.hp = self.hp.min(self.stats.hp);
            self.mp = self.mp.min(self.stats.mp);
            if !party {
                continue;
            }
            // Results `$01` (a level) or `$02` (a level and a new skill),
            // bank `$41` page `$0B`; the monster's name is `{0}`.
            let name = self.display_name().to_string();
            let level = self.level.to_string();
            let line = match self
                .learned_skills
                .iter()
                .find(|&&id| id < SKILLS.len() && !before.contains(&id))
            {
                Some(&id) => crate::battle::result_text(2, &name, &level, SKILLS[id].name),
                None => crate::battle::result_text(1, &name, &level, ""),
            };
            if !message.is_empty() {
                message.push(' ');
            }
            message.push_str(&line);
        }
        message
    }
}
pub const STAT_CAPS: [i32; 6] = [999, 999, 999, 999, 511, 255];
pub const FARM_MAP: [&[u8]; 8] = [
    b"##########",
    b"#....h...#",
    b"#..K.h...#",
    b"#....h...#",
    b"#........#",
    b"#........#",
    b"#......G.#",
    b"##########",
];
pub fn species(id: usize) -> &'static Species {
    &SPECIES[id.min(SPECIES.len() - 1)]
}
/// OPTN (`$07:$5C94`): its list, or the screen one of its entries opened.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Optn {
    #[default]
    List,
    /// TEXT SPD (`$7AE7`) with its cursor, 0-7.
    Speed(u8),
    /// CH ORDER (`$5DBD`): the members placed so far (party indices), how
    /// many, and the cursor in the list of the rest.
    Order {
        placed: [u8; 3],
        count: u8,
        cursor: u8,
    },
    /// CH PLAN (`$634F`): the member and the tactic cursor.
    Plan { member: u8, cursor: u8 },
}
pub fn upper(text: &str) -> String {
    text.to_ascii_uppercase()
}
/// Where the post-battle join exchange (`$51:$5C33`, state `$D9F4`) waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinStage {
    /// `$10` "Want to take X into your party?" (states 1-3).
    Ask,
    /// `$11` "Cannot take any more monsters! ... take a new one in?" (4-6).
    RosterFull,
    /// `$13` "Choose a monster to release." (7-`$0D`).
    Release,
    /// `$17` "Please name X." (`$15`, `$23`): up to four letters.
    Name,
    /// `$15` "Want to take X with you on your quest?" (`$0E`-`$11`).
    Quest,
    /// `$18` "Choose a monster back to farm." (`$12`-`$18`).
    Swap,
}
impl JoinStage {
    pub const ALL: [Self; 6] = [
        Self::Ask,
        Self::RosterFull,
        Self::Release,
        Self::Name,
        Self::Quest,
        Self::Swap,
    ];
}
/// A monster that got up after the battle, waiting on the join exchange.
#[derive(Clone, Debug)]
pub struct PendingJoin {
    pub monster: PartyMonster,
    pub stage: JoinStage,
    /// The highlighted monster in the release and swap lists.
    pub cursor: usize,
}
/// `$50:$784D` draws a battle menu's cursor `$E8` while `D9FB` bit 4 is
/// clear and counts `D9FB` up once a frame, so it shows for 16 frames and
/// hides for 16. A move clears `D9FB` (`$7817`), as does opening a menu
/// (`$7848`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CursorBlink {
    pub frames: u8,
    /// The menus and cursors last seen; a change restarts the blink.
    place: [usize; 6],
}
impl CursorBlink {
    pub fn shown(&self) -> bool {
        self.frames & 0x10 == 0
    }
    pub fn advance(&mut self, place: [usize; 6]) {
        if place == self.place {
            self.frames = self.frames.wrapping_add(1);
        } else {
            *self = Self { frames: 0, place };
        }
    }
}
#[derive(Clone, Debug)]
pub struct Game {
    pub pending_join: Option<PendingJoin>,
    /// `$DB55` for the opening round: 0 the party strikes first, 1 an
    /// ambush, 2 an ordinary round.
    pub first_round: u8,
    pub audio_events: Vec<crate::audio::AudioEvent>,
    pub scene: Scene,
    pub return_scene: Scene,
    pub rng: Rng,
    /// State inherited when loading an older save without a random checkpoint.
    pub legacy_rng_at_load: Option<u16>,
    pub save_path: PathBuf,
    /// File-backed persistence can be disabled for in-memory simulations.
    pub save_enabled: bool,
    pub party: Vec<PartyMonster>,
    pub reserve: Vec<PartyMonster>,
    /// The sleeping box in cartridge RAM (`$B124`, 20 records), filled by
    /// Pulio's SLEEP (`$12:$5F4F`).
    pub sleeping: Vec<PartyMonster>,
    /// Pulio's farm menu (`$04` menu 3) while it runs.
    pub farm: Option<crate::farm::FarmMenu>,
    /// The naming screen (`$09:$6120`, src/naming.rs).
    pub naming: Option<crate::naming::NameEntry>,
    pub storage_choice: usize,
    pub bag: Vec<usize>,
    pub floor_items: Vec<GroundItem>,
    pub item_choice: usize,
    pub active_index: usize,
    pub party_choice: usize,
    pub player_x: i32,
    pub player_y: i32,
    /// None preserves compact legacy farm saves; new journeys use ROM rooms.
    pub rom_room: Option<usize>,
    pub story: crate::story::Story,
    pub rom_maze_cells: Option<[u8; 16]>,
    pub rom_maze_pattern: bool,
    pub follower_path: Vec<(i32, i32)>,
    /// Last attempted walking direction, used only by the field renderer.
    pub player_facing: (i32, i32),
    pub walk_frame: bool,
    pub walking: Option<crate::walking::Walking>,
    /// The field-to-battle wipe in progress (`$13:$7366`), never saved.
    pub encounter_wipe: Option<crate::wipe::EncounterWipe>,
    pub steps_since_fight: i32,
    pub encounter_counter: i32,
    pub menu_choice: usize,
    pub field_menu_choice: usize,
    pub field_options: bool,
    pub optn: Optn,
    /// A battle item's WHO window (`US`/`FOE`): its cursor, before the
    /// member or opponent list.
    pub item_side: Option<usize>,
    pub skill_choice: usize,
    pub target_choice: usize,
    pub breed_phase: usize,
    pub breed_cursor: usize,
    pub breed_parent_a: Option<usize>,
    pub breed_parent_b: Option<usize>,
    pub breed_result: Option<usize>,
    pub breed_plus: i32,
    /// Pages of the current breeding text and the one shown.
    pub breed_pages: Vec<String>,
    pub breed_page: usize,
    /// Phase a breeding notice returns to.
    pub breed_next: usize,
    /// Farm index of the egg or newborn being handled.
    pub breed_egg: Option<usize>,
    /// Menu 5: the NPC's monster (temporary slot `$15`) and the text base.
    pub breed_partner: Option<PartyMonster>,
    pub breed_base: usize,
    pub in_skill_menu: bool,
    pub in_target_menu: bool,
    /// The field SKIL menu's caster (`$07:$53E1`, cursor `$C8DB`); `None`
    /// while the party list asks who casts.
    pub field_caster: Option<usize>,
    /// PLAN's windows (`$50:$441B`), when open.
    pub tactic_menu: Option<TacticMenu>,
    /// The battle menus' cursor blink (`$50:$784D`).
    pub battle_cursor: CursorBlink,
    /// The arena's "Give up the battle?" (`$50:$5772`), `Some(yes)` while
    /// asked (cursor `$C1D5`).
    pub give_up: Option<bool>,
    pub dungeon_depth: i32,
    pub enemy_id: usize,
    pub boss_encounter: bool,
    pub round_acted: u8,
    /// `$DB76`: rounds begun this battle; a surprise opening round is 0.
    pub battle_round: u8,
    pub planned_actions: [PlannedAction; 3],
    /// A party Call's monster (`$52:$6648`, battle slot 3) rides as the last
    /// `party` entry until the battle ends or a dispel sends it away. It takes
    /// no orders, gains nothing and is never saved.
    pub called_guest: bool,
    /// The hero's item (`$50:$4FBB`, battle slot 3), taken in its own turn.
    pub hero_action: PlannedAction,
    /// The party target an opponent fixed with its action (`$DCED`), taken
    /// by its next `enemy_turn`.
    pub planned_enemy_target: Option<usize>,
    /// `$DB42` tendency flags of the party monster whose action is executing.
    pub acting_flags: u8,
    /// `$DB42` flags of every party slot during round resolution.
    pub party_round_flags: [u8; 3],
    /// Current opponent's battle-long protective states.
    pub enemy_wards: Wards,
    /// Multi-hit pass index (`$DD6E`); only pass 0 can be countered.
    pub strike_pass: usize,
    /// The strike's step word (`$53:$5421`) was already drawn by the dodge
    /// check (`$5091`) that runs between it and the accuracy roll.
    pub step_drawn: bool,
    /// Text a turn start shows before the action still goes ahead (the HP
    /// and MP curses, `$53:$4C97`/`$4CB9`).
    pub turn_note: String,
    /// `$DB82`: the acting entry's index in the round order, fainted
    /// entries included; 0 is the round's first actor.
    pub round_turn: usize,
    /// RainSlash target index (`$DD69`) for the per-target damage cut.
    pub sweep_index: u8,
    /// MP spent by the executing skill (all MP for Farewell/MegaMagic).
    pub spent_mp: i32,
    /// Set while an Imitate echo or reflection resolves, so it cannot chain.
    pub reacting: bool,
    pub resolving_round: bool,
    pub last_round_order: Vec<usize>,
    pub recruitment_score: u16,
    pub caught_species: [bool; 221],
    pub enemy_hp: i32,
    pub enemy_mp: i32,
    pub enemy_ailments: Ailments,
    pub enemy_attack_stage: i32,
    pub enemy_defense_stage: i32,
    pub enemy_agility_stage: i32,
    pub enemy_battle_defense: i32,
    pub enemy_battle_agility: i32,
    pub enemy_accuracy_marks: u8,
    pub status: String,
    pub battle_message: String,
    pub message_page: usize,
    pub displayed_message: String,
    /// Frames since the shown message page began to type (ROM0 `$0618`).
    pub message_frames: u16,
    /// The page `message_frames` counts for.
    pub typed_page: usize,
    /// Frames of the `$EC` wait after the page is typed.
    pub message_wait: u16,
    /// The first line of the battle's closing text, while it shows.
    pub battle_closing: Option<String>,
    pub battle_anim: crate::battle_anim::BattleAnimation,
    pub dungeon_map: Vec<Vec<u8>>,
    pub stairs_x: i32,
    pub stairs_y: i32,
    /// The intro, title screen and title menu (`$C88A` = 0).
    pub front_end: crate::intro::FrontEnd,
}
impl Default for Game {
    fn default() -> Self {
        Self {
            audio_events: vec![],
            scene: Scene::Title,
            return_scene: Scene::Farm,
            rng: Rng::default(),
            legacy_rng_at_load: None,
            save_path: "dwm-save.dat".into(),
            save_enabled: true,
            party: vec![],
            reserve: vec![],
            sleeping: vec![],
            farm: None,
            naming: None,
            storage_choice: 0,
            bag: vec![],
            floor_items: vec![],
            item_choice: 0,
            active_index: 0,
            party_choice: 0,
            player_x: 1,
            player_y: 5,
            rom_room: None,
            story: crate::story::Story::default(),
            rom_maze_cells: None,
            rom_maze_pattern: false,
            follower_path: vec![],
            player_facing: (0, 1),
            walk_frame: false,
            walking: None,
            encounter_wipe: None,
            steps_since_fight: 0,
            encounter_counter: 0,
            menu_choice: 0,
            field_menu_choice: 0,
            field_options: false,
            optn: Optn::List,
            item_side: None,
            skill_choice: 0,
            target_choice: 0,
            breed_phase: 0,
            breed_cursor: 0,
            breed_parent_a: None,
            breed_parent_b: None,
            breed_result: None,
            breed_plus: 0,
            breed_pages: Vec::new(),
            breed_page: 0,
            breed_next: 0,
            breed_egg: None,
            breed_partner: None,
            breed_base: 0,
            in_skill_menu: false,
            in_target_menu: false,
            field_caster: None,
            tactic_menu: None,
            give_up: None,
            dungeon_depth: 1,
            enemy_id: 2,
            boss_encounter: false,
            round_acted: 0,
            battle_round: 0,
            planned_actions: [PlannedAction::default(); 3],
            called_guest: false,
            hero_action: PlannedAction::default(),
            planned_enemy_target: None,
            acting_flags: 0,
            party_round_flags: [0; 3],
            enemy_wards: Wards::default(),
            strike_pass: 0,
            step_drawn: false,
            turn_note: String::new(),
            round_turn: 0,
            sweep_index: 0,
            spent_mp: 0,
            reacting: false,
            resolving_round: false,
            last_round_order: vec![],
            recruitment_score: 10,
            pending_join: None,
            first_round: 2,
            caught_species: [false; 221],
            enemy_hp: 8,
            enemy_mp: 0,
            enemy_ailments: Ailments::NONE,
            enemy_attack_stage: 0,
            enemy_defense_stage: 0,
            enemy_agility_stage: 0,
            enemy_battle_defense: -1,
            enemy_battle_agility: -1,
            enemy_accuracy_marks: 0,
            status: String::new(),
            battle_message: String::new(),
            message_page: 0,
            displayed_message: String::new(),
            message_frames: 0,
            typed_page: 0,
            message_wait: 0,
            battle_closing: None,
            battle_anim: Default::default(),
            battle_cursor: CursorBlink::default(),
            dungeon_map: vec![vec![b'#'; 10]; 8],
            stairs_x: 8,
            stairs_y: 1,
            front_end: Default::default(),
        }
    }
}
impl Game {
    pub fn enemy(&self) -> &'static EnemyRow {
        &ENEMIES[self.enemy_id]
    }
    pub fn enemy_defense(&self) -> i32 {
        if self.enemy_battle_defense < 0 {
            self.enemy().stats.defense
        } else {
            self.enemy_battle_defense
        }
    }
    pub fn enemy_agility(&self) -> i32 {
        if self.enemy_battle_agility < 0 {
            self.enemy().stats.agility
        } else {
            self.enemy_battle_agility
        }
    }
    pub fn roll_female(&mut self, id: usize) -> bool {
        self.rng.range(0, 255) < [0, 26, 128, 214][species(id).female_ratio.min(3)]
    }
    pub fn start_new_game(&mut self) {
        self.start_opening();
    }
    pub fn start_sandbox_game(&mut self) {
        *self = self.new_sandbox_game();
        self.save_game();
    }
    pub(crate) fn new_sandbox_game(&self) -> Self {
        let mut game = Self {
            save_path: self.save_path.clone(),
            save_enabled: self.save_enabled,
            rng: self.rng.clone(),
            ..Self::default()
        };
        // The same `$14:$4158` creation roll as a story gift; the legacy
        // sandbox keeps the species name instead of "Slib".
        let starter = game
            .create_recruit(1)
            .unwrap_or_else(|| PartyMonster::from_enemy(1));
        game.caught_species[starter.species] = true;
        game.party.push(starter);
        game.scene = Scene::Farm;
        game.rom_room = Some(4);
        game.player_x = 17;
        game.player_y = 13;
        game.status = "R FARM  B BREED  ENTER TALK".into();
        game
    }
    /// Adds a joining monster straight to the roster (party first).
    pub fn recruit_monster(&mut self, eid: usize, result: &mut String) -> bool {
        if eid >= ENEMIES.len() || self.party.len() + self.reserve.len() >= 20 {
            result.push(' ');
            result.push_str(&self.roster_full_text());
            return false;
        }
        let Some(monster) = self.create_recruit(eid) else {
            return false;
        };
        let name = String::from(monster.display_name());
        if self.party.len() < 3 {
            self.party.push(monster);
        } else {
            self.reserve.push(monster);
            result.push(' ');
            result.push_str(&crate::battle::result_text(0x16, &name, "", ""));
        }
        true
    }
    /// Results `$11`'s first sentence (the roster is full).
    fn roster_full_text(&self) -> String {
        let text = crate::battle::result_text(0x11, "", "", "");
        text.split_inclusive('!')
            .next()
            .unwrap_or("")
            .trim()
            .to_string()
    }
    /// Rolls a joining monster's stats (`$14:$41FB`), as `$51` creates it.
    pub(crate) fn create_recruit(&mut self, eid: usize) -> Option<PartyMonster> {
        let row = ENEMIES[eid];
        if !(1..=99).contains(&row.level) || row.stats.hp == 0 || row.species_id >= SPECIES.len() {
            return None;
        }
        let mut monster = PartyMonster::from_enemy(eid);
        let mut stats = row.stats.values();
        for i in [0, 1, 2, 3, 5] {
            stats[i] = i32::from(crate::combat_rules::created_stat(
                stats[i] as u16,
                self.rng.byte(),
            ));
        }
        stats[0] = stats[0].max(1);
        monster.stats = Stats::from_values(stats);
        // `$14:$41FB–$4234` scales each tendency with the same 205..256 roll.
        for value in &mut monster.tendencies {
            *value = crate::combat_rules::created_stat(u16::from(*value), self.rng.byte()) as u8;
        }
        monster.hp = stats[0];
        monster.mp = stats[1];
        monster.max_level =
            (species(monster.species).level_cap + self.rng.range(0, 255) % 5 - 2).clamp(2, 99);
        monster.female = self.created_female(eid, monster.species);
        // `$14:$4237-$426F`: WLD = level × 5 − cleared classes (`$CAB4`) × 10,
        // clamped to 0..=255.
        let cleared = i32::from(self.story.get(0xcab4));
        monster.wild = (monster.level * 5 - cleared * 10).clamp(0, 255) as u8;
        monster.learn_eligible_skills();
        self.caught_species[monster.species] = true;
        Some(monster)
    }
    /// Offers a monster that got up after the battle (results `$10`); the
    /// answer comes through [`Game::answer_join`].
    fn offer_join(&mut self, eid: usize, nickname: Option<&str>, result: &mut String) -> bool {
        if eid >= ENEMIES.len() {
            return false;
        }
        let Some(mut monster) = self.create_recruit(eid) else {
            return false;
        };
        if let Some(name) = nickname {
            monster.nickname = name.into();
        }
        result.push(' ');
        result.push_str(&crate::battle::result_text(
            0x10,
            &String::from(monster.display_name()),
            "",
            "",
        ));
        self.pending_join = Some(PendingJoin {
            monster,
            stage: JoinStage::Ask,
            cursor: 0,
        });
        true
    }
    /// The monsters the current join list offers: the whole roster for a
    /// release (`$51:$5F64`, party first here), the party and the newcomer
    /// for a swap (`$64AC`).
    pub fn join_choices(&self) -> Vec<String> {
        let Some(join) = &self.pending_join else {
            return vec![];
        };
        let roster = self.party.iter().chain(&self.reserve);
        match join.stage {
            JoinStage::Release => roster.map(|m| m.display_name().to_string()).collect(),
            JoinStage::Swap => self
                .party
                .iter()
                .chain(std::iter::once(&join.monster))
                .map(|m| m.display_name().to_string())
                .collect(),
            _ => vec![],
        }
    }
    /// The question the current join stage shows.
    pub fn join_prompt(&self) -> String {
        let Some(join) = &self.pending_join else {
            return String::new();
        };
        let id = match join.stage {
            JoinStage::Ask => 0x10,
            JoinStage::RosterFull => 0x11,
            JoinStage::Release => 0x13,
            JoinStage::Name => 0x17,
            JoinStage::Quest => 0x15,
            JoinStage::Swap => 0x18,
        };
        let mut monster = join.monster.clone();
        if join.stage == JoinStage::Name {
            monster.nickname.clear();
        }
        crate::battle::result_text(id, &String::from(monster.display_name()), "", "")
    }
    /// Moves the release/swap cursor.
    pub fn move_join_cursor(&mut self, down: bool) {
        let count = self.join_choices().len();
        if let Some(join) = &mut self.pending_join
            && count > 0
        {
            join.cursor = if down {
                (join.cursor + 1) % count
            } else {
                (join.cursor + count - 1) % count
            };
        }
    }
    /// Answers the current join stage with A (`yes`) or B and returns the
    /// next message (empty when the exchange is over).
    ///
    /// - `$10`: no → `$12` "looks sad and leaves"; yes → naming (`$17`), or
    ///   `$11` when all 20 roster slots are taken (`$5E34`).
    /// - `$11`: no → `$12`; yes → `$13`, the release list. B there asks `$11`
    ///   again; A releases the monster (`$14`) and moves on to naming, except
    ///   that the lead cannot go when no other party member stands (`$24`,
    ///   `$51:$624C`).
    /// - Naming confirms the typed name; an empty one keeps the species name.
    /// - `$15`: no → the farm (`$16`); yes → the party, or with three members
    ///   `$18`, the swap list. B there asks `$15` again; A sends the chosen
    ///   one to the farm (`$19`), and the newcomer takes the last place.
    pub fn answer_join(&mut self, yes: bool) -> String {
        let Some(mut join) = self.pending_join.take() else {
            return String::new();
        };
        let name = String::from(join.monster.display_name());
        let text = |id: usize, name: &str| crate::battle::result_text(id, name, "", "");
        let mut next = None;
        let message = match (join.stage, yes) {
            (JoinStage::Ask | JoinStage::RosterFull, false) => text(0x12, &name),
            (JoinStage::Ask, true) if self.party.len() + self.reserve.len() >= 20 => {
                next = Some(JoinStage::RosterFull);
                text(0x11, &name)
            }
            (JoinStage::Ask, true) => {
                next = Some(JoinStage::Name);
                text(0x17, &name)
            }
            (JoinStage::RosterFull, true) => {
                next = Some(JoinStage::Release);
                text(0x13, &name)
            }
            (JoinStage::Release, false) => {
                next = Some(JoinStage::RosterFull);
                text(0x11, &name)
            }
            (JoinStage::Release, true) => {
                let lead_alone =
                    self.party.len() == 1 || self.party.get(1).is_some_and(|m| m.hp == 0);
                if join.cursor == 0 && lead_alone && !self.party.is_empty() {
                    next = Some(JoinStage::Release);
                    text(0x24, &name)
                } else {
                    let released = if join.cursor < self.party.len() {
                        let m = self.party.remove(join.cursor);
                        if self.active_index >= self.party.len() {
                            self.active_index = 0;
                        }
                        m
                    } else {
                        self.reserve.remove(join.cursor - self.party.len())
                    };
                    next = Some(JoinStage::Name);
                    format!(
                        "{} {}",
                        text(0x14, &String::from(released.display_name())),
                        text(0x17, &name)
                    )
                }
            }
            (JoinStage::Name, _) => {
                next = Some(JoinStage::Quest);
                text(0x15, &name)
            }
            (JoinStage::Quest, false) => {
                self.reserve.push(join.monster.clone());
                text(0x16, &name)
            }
            (JoinStage::Quest, true) if self.party.len() < 3 => {
                self.party.push(join.monster.clone());
                String::new()
            }
            (JoinStage::Quest, true) => {
                next = Some(JoinStage::Swap);
                text(0x18, &name)
            }
            (JoinStage::Swap, false) => {
                next = Some(JoinStage::Quest);
                text(0x15, &name)
            }
            (JoinStage::Swap, true) => {
                let leaving = if join.cursor < self.party.len() {
                    let m = self.party.remove(join.cursor);
                    self.party.push(join.monster.clone());
                    m
                } else {
                    join.monster.clone()
                };
                let message = text(0x19, &String::from(leaving.display_name()));
                self.reserve.push(leaving);
                message
            }
        };
        if let Some(stage) = next {
            join.stage = stage;
            if stage != JoinStage::Release || join.cursor >= self.join_choices_len(&join) {
                join.cursor = 0;
            }
            self.pending_join = Some(join);
        }
        self.save_game();
        message
    }
    fn join_choices_len(&self, join: &PendingJoin) -> usize {
        match join.stage {
            JoinStage::Release => self.party.len() + self.reserve.len(),
            JoinStage::Swap => self.party.len() + 1,
            _ => 0,
        }
    }
    /// Replaces the ROM's `$F6` hero name (`{HERO}` once upper-cased).
    pub fn hero_text(&self, text: &str) -> String {
        // A game without story state still has the default hero name.
        let hero = String::from(if self.story.name.is_empty() {
            "Terry"
        } else {
            &self.story.name
        });
        text.replace("{HERO}", &hero).replace("{hero}", &hero)
    }
    pub fn try_post_battle_join(&mut self, eid: usize, result: &mut String) {
        self.try_join_named(eid, None, result);
    }
    /// A full roster still rolls and prompts; the ROM answers yes with `$11`.
    fn try_join_named(&mut self, eid: usize, nickname: Option<&str>, result: &mut String) {
        if eid >= ENEMIES.len() {
            return;
        }
        let row = ENEMIES[eid];
        let tier = row.joinability as u8;
        if tier >= 7 || row.species_id >= 221 {
            return;
        }
        if tier == 0 {
            self.offer_join(eid, nickname, result);
            return;
        }
        let caught = self.caught_species[row.species_id];
        let first = self.rng.word();
        if crate::combat_rules::join_threshold(tier, self.recruitment_score, caught)
            < first % 91 + 10
        {
            return;
        }
        let second = self.rng.word();
        if crate::combat_rules::join_succeeded(tier, self.recruitment_score, caught, first, second)
        {
            self.offer_join(eid, nickname, result);
        }
    }
    pub fn complete_win(&mut self, result: &mut String) {
        let start = result.len();
        self.finish_win(result);
        if self.return_scene != Scene::Battle {
            let text = result[start..].to_string();
            self.cue_battle_end(crate::battle_anim::VICTORY_JINGLE, &text);
        }
    }
    fn finish_win(&mut self, result: &mut String) {
        if self.opponent_count() > 1
            && let Some(next) = self.living_opponents().first().copied()
        {
            self.select_opponent(next);
            self.scene = Scene::Message;
            self.return_scene = Scene::Battle;
            return;
        }
        // The called monster leaves with the battle: no experience, no
        // tendency write-back.
        self.dismiss_guest();
        // `$51:$4B18–$4B2E`: the battle write-back raises each surviving
        // member's evasion tendency by one, saturating at `$FF`, when
        // `$DB55` holds the victory outcome 0 (`$50:$6CBE`); an escape leaves
        // 1 or 2 (`$50:$581E`) and a defeat 1 (`$6CE8`). Arena wins count.
        for monster in self.party.iter_mut().filter(|m| m.hp > 0) {
            let value = &mut monster.tendencies[crate::combat_rules::TENDENCY_EVASION];
            *value = value.saturating_add(1);
        }
        if self.arena_battle() {
            self.finish_arena_match(true, result);
            return;
        }
        // `$50:$5C40` sums the 24-bit experience (`DC33`, three bytes an
        // opponent) of every opponent marked fallen in `DD1F` (1); an escape
        // marks them all `$FF` (`$5815`), so nothing is earned.
        let total: i32 = (0..self.opponent_count())
            .map(|i| self.opponent(i))
            .filter(|o| !o.wards.has(ST_FLED))
            .map(|o| ENEMIES[o.id].experience)
            .sum();
        // `$50:$61CD`/`$62DD` counts the members still standing (roster
        // `+$4A` bit 7 clear) and `$6197` splits the total between them.
        let standing = self.party.iter().filter(|m| m.hp > 0).count() as u8;
        let share = crate::combat_rules::experience_share(total.max(0) as u32, standing) as i32;
        let farm = crate::combat_rules::farm_experience(total.max(0) as u32) as i32;
        // Victory `$EC`-`$EE` by the number of opponents (`$50:$5CAE`), then
        // results `$0D` (`$41:$735E`) with the share, unless nothing was
        // earned (`$50:$6150`).
        let defeated: Vec<_> = (0..self.opponent_count())
            .map(|i| self.opponent(i))
            .filter(|o| !o.wards.has(ST_FLED))
            .collect();
        // `$50:$5C8A`: `$EC` + the encounter class (capped at 2) when any
        // opponent fell, else the fled lines from `$EF`.
        //
        // Not ported: link play's ending. Bank `$50`'s `$5C78` takes
        // `$5CB4` instead, which names the winner from `CACD` or the
        // partner's `CD21` (`$5D1A`/`$5D1F`) in `$EB` or `$ED`; battle
        // states 16-17 (`$65DC`, `$65E6`) then hand the loser's chosen
        // record to the winner (`$66CC` copies it, `$66B9` saves the
        // roster to cartridge RAM bank `$0A`, `$50:$669F` renumbers the party)
        // and reset the link flags.
        let class = self.encounter_class().min(2);
        let victory = if defeated.is_empty() {
            None
        } else {
            Some(0xec + class)
        };
        if let Some(message) = victory {
            let first = defeated
                .first()
                .map(|o| species(ENEMIES[o.id].species_id).name)
                .unwrap_or("");
            result.push(' ');
            result.push_str(&self.hero_text(&crate::battle::rom_text(message, first, "", "")));
        }
        if total > 0 {
            result.push(' ');
            // `$50:$6172`: `$23` (a full stop) when one member stands, else `$0E`.
            result.push_str(&self.hero_text(&crate::battle::result_text(
                if standing == 1 { 0x23 } else { 0x0e },
                &share.to_string(),
                "",
                "",
            )));
            // `$50:$6208` walks all 20 roster slots: standing party members
            // get the share, farm monsters a sixteenth of the total. Party
            // level-ups are announced (`$50:$62F0` → `$51:$5578`, from
            // battle state 12, `$50:$63C1`, after a win); the farm's
            // are silent (`$6316` → `$51:$5B31`).
            for monster in self.party.iter_mut().filter(|m| m.hp > 0) {
                let m = monster.grant_experience(share);
                if !m.is_empty() {
                    result.push(' ');
                    result.push_str(&String::from(&m));
                }
            }
            for monster in self.reserve.iter_mut().filter(|m| !m.egg) {
                monster.grant_farm_experience(farm);
            }
        }
        if self.story.enabled && self.story.services {
            self.story.set(0xc88b, 1);
            self.story.services = false;
            // Only the gate's own boss fight joins here. Other `DA09` = 3
            // fights ($5A/$5B: Sidoh, gate 17's doors) keep the boss rules
            // but join, as in the ROM, only through the regular pick that
            // `$50:$63EA` swaps by the joining monster's id.
            if self.story.get(crate::story::GATE_BOSS_FIGHT) != 0 {
                let nickname = (self.story.get(0xc935) == 0).then_some("Hale");
                self.try_join_named(self.boss_join_eid(), nickname, result);
                self.dungeon_depth = 1;
                self.story.set(crate::story::GATE_BOSS_FIGHT, 0);
            }
            self.boss_encounter = false;
            self.coliseum_battle_end(true);
            self.scene = Scene::Message;
            self.return_scene = Scene::Farm;
            self.save_game();
            return;
        }
        self.scene = Scene::Message;
        if self.boss_encounter {
            self.try_post_battle_join(self.boss_join_eid(), result);
            self.dungeon_depth = 1;
            self.return_scene = Scene::Farm;
            self.player_x = 7;
            self.player_y = 5;
            if self.rom_room.is_some() {
                self.visit_rom_room(4, 17, 13);
                self.scene = Scene::Message;
            }
            self.boss_encounter = false;
        } else {
            if !self.master_battle() {
                self.try_post_battle_join(self.enemy_id, result);
            }
            self.return_scene = self.gate_field_scene();
        }
        self.save_game();
    }
}
