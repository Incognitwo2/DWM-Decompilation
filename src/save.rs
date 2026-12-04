//! Atomic saves with transactional readers for legacy/story formats 1-15.
#![forbid(unsafe_code)]
use crate::{data::*, game::*};
use std::{
    borrow::Cow,
    fmt::Write as _,
    fs::{self, File},
    io::{self, Read as _, Write as _},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    str::{FromStr, SplitWhitespace},
    sync::atomic::{AtomicU64, Ordering},
};

// The story hex is capped at 1,000,000 bytes. Leave room for every other
// section, including the full roster and optional battle trailers.
const MAX_SAVE_FILE_BYTES: u64 = 2 * 1024 * 1024;

struct Reader<'a>(SplitWhitespace<'a>);
impl<'a> Reader<'a> {
    fn get<T: FromStr>(&mut self) -> Result<T, String> {
        self.0
            .next()
            .ok_or_else(|| "Truncated save".into())
            .and_then(|s| s.parse().map_err(|_| format!("Invalid save value: {s}")))
    }
    fn bounded(&mut self, min: i32, max: i32) -> Result<i32, String> {
        let n = self.get()?;
        if (min..=max).contains(&n) {
            Ok(n)
        } else {
            Err(format!("Save value {n} outside {min}..{max}"))
        }
    }
    fn state(&mut self) -> Result<[i32; 5], String> {
        Ok([
            self.bounded(0, 10)?,
            self.bounded(0, 255)?,
            self.bounded(-3, 3)?,
            self.bounded(-3, 3)?,
            self.bounded(-3, 3)?,
        ])
    }
    fn battle_stats(&mut self) -> Result<(i32, i32), String> {
        Ok((self.bounded(-1, 999)?, self.bounded(-1, 511)?))
    }
}
fn staged(value: i32, stage: i32) -> i32 {
    (value * [25, 33, 50, 100, 150, 200, 250][(stage.clamp(-3, 3) + 3) as usize] / 100).max(1)
}

fn regular_save_metadata(path: &Path) -> io::Result<fs::Metadata> {
    let metadata = fs::metadata(path)?;
    if metadata.is_file() {
        Ok(metadata)
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Save path must be a regular file",
        ))
    }
}

fn oversized_save() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Save exceeds 2 MiB")
}

fn read_save_file(path: &Path) -> io::Result<Vec<u8>> {
    let metadata = regular_save_metadata(path)?;
    if metadata.len() > MAX_SAVE_FILE_BYTES {
        return Err(oversized_save());
    }
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_SAVE_FILE_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_SAVE_FILE_BYTES {
        return Err(oversized_save());
    }
    Ok(bytes)
}

fn create_private_file_near(
    path: &Path,
    prefix: &str,
    suffix: &str,
) -> io::Result<(PathBuf, File)> {
    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

    loop {
        let sequence = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
        let temp = path.with_file_name(format!(
            "{prefix}-{}-{sequence}.{suffix}",
            std::process::id()
        ));
        if temp.file_name() == path.file_name() {
            continue;
        }
        match File::options()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temp)
        {
            Ok(file) => return Ok((temp, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
}

fn resolve_save_path(path: &Path) -> io::Result<Cow<'_, Path>> {
    let mut path = Cow::Borrowed(path);
    loop {
        match fs::canonicalize(&path) {
            Ok(resolved) => return Ok(Cow::Owned(resolved)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        // A symlink can point to the location of a save that has yet to be made.
        match fs::read_link(&path) {
            Ok(target) => {
                path = Cow::Owned(path.parent().unwrap_or(Path::new("")).join(target));
            }
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::InvalidInput | io::ErrorKind::NotFound
                ) =>
            {
                return Ok(path);
            }
            Err(error) => return Err(error),
        }
    }
}

fn write_atomic(path: &Path, contents: &str) -> io::Result<()> {
    if contents.len() as u64 > MAX_SAVE_FILE_BYTES {
        return Err(oversized_save());
    }
    let path = resolve_save_path(path)?;
    let path = path.as_ref();
    let permissions = match regular_save_metadata(path) {
        Ok(metadata) => {
            if metadata.len() == contents.len() as u64
                && read_save_file(path).is_ok_and(|bytes| bytes == contents.as_bytes())
            {
                return Ok(());
            }
            Some(metadata.permissions())
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };
    // Keep the staging file beside the save so the rename stays on one filesystem.
    let (temp, mut file) = create_private_file_near(path, ".dwm-save", "tmp")?;
    let result = (|| {
        file.write_all(contents.as_bytes())?;
        if let Some(permissions) = permissions {
            file.set_permissions(permissions)?;
        }
        file.sync_all()
    })();
    drop(file);
    let result = result.and_then(|()| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

impl Game {
    pub fn in_battle(&self) -> bool {
        self.scene == Scene::Battle
            || matches!(self.scene, Scene::Message | Scene::Party | Scene::Inventory)
                && self.return_scene == Scene::Battle
    }
    pub fn in_dungeon(&self) -> bool {
        matches!(self.scene, Scene::Dungeon | Scene::Battle)
            || matches!(
                self.scene,
                Scene::Party
                    | Scene::FieldSkills
                    | Scene::FieldMenu
                    | Scene::Inventory
                    | Scene::MapOverview
            ) && matches!(self.return_scene, Scene::Dungeon | Scene::Battle)
            || self.scene == Scene::Message && self.return_scene == Scene::Dungeon
    }
    pub fn encode_save(&self) -> String {
        self.encode_save_with_rng(self.legacy_rng_at_load)
    }
    fn encode_save_with_rng(&self, legacy_rng: Option<u16>) -> String {
        let mut encoded = self.encode_save_body();
        let state = self.rng.rom().state;
        if !self.story.enabled && !self.extended_legacy_save() && legacy_rng != Some(state) {
            writeln!(encoded, "RNG {state}").unwrap();
        }
        // Optional TEXT SPD trailer (`C8EE`) for saves without the story
        // memory, which holds it otherwise. Saves without it load speed 4.
        let speed = self.message_speed();
        if !self.story.enabled && speed != crate::message::DEFAULT_MESSAGE_SPEED {
            writeln!(encoded, "SPEED {speed}").unwrap();
        }
        encoded
    }
    fn extended_legacy_save(&self) -> bool {
        !self.story.enabled && self.rom_room.is_some() && self.active_gate() != 0
    }
    fn encode_save_body(&self) -> String {
        // The called monster is never saved: a resumed battle goes on without it.
        if self.called_guest {
            let mut copy = self.clone();
            copy.dismiss_guest();
            copy.round_acted &= (1 << copy.party.len()) - 1;
            return copy.encode_save_body();
        }
        // The sleeping box rides at the end of the roster, so every roster
        // trailer covers it, and `SLEEP n` marks how many entries it holds.
        if !self.sleeping.is_empty() {
            let mut copy = self.clone();
            let asleep = copy.sleeping.len();
            let sleeping = std::mem::take(&mut copy.sleeping);
            copy.reserve.extend(sleeping);
            let mut s = copy.encode_save_body();
            writeln!(s, "SLEEP {asleep}").unwrap();
            return s;
        }
        let battle = self.in_battle();
        let roster: Vec<_> = self.party.iter().chain(&self.reserve).collect();
        let extended_legacy = self.extended_legacy_save();
        let mut s = String::new();
        writeln!(
            s,
            "DWM_NATIVE_SAVE_{}\n{} {} {} {}\n{} {}",
            if self.story.enabled {
                14
            } else if extended_legacy {
                15
            } else if self.rom_room.is_some() {
                13
            } else {
                12
            },
            if battle {
                2
            } else if self.in_dungeon() {
                1
            } else {
                0
            },
            self.player_x,
            self.player_y,
            self.dungeon_depth,
            self.party.len(),
            roster.len()
        )
        .unwrap();
        for m in &roster {
            write!(
                s,
                "{} {} {} {} {} {} {} {}",
                m.species,
                m.level,
                m.experience,
                m.hp,
                m.mp,
                m.plus,
                u8::from(m.female),
                m.max_level
            )
            .unwrap();
            for value in m.stats.values() {
                write!(s, " {value}").unwrap();
            }
            for id in m.learned_skills {
                write!(s, " {id}").unwrap();
            }
            s.push('\n');
        }
        writeln!(
            s,
            "{} {} {} {} {}\n{} {}",
            self.active_index,
            self.round_acted,
            self.encounter_counter,
            self.stairs_x,
            self.stairs_y,
            self.dungeon_map[0].len(),
            self.dungeon_map.len()
        )
        .unwrap();
        for row in &self.dungeon_map {
            writeln!(s, "{}", String::from_utf8_lossy(row)).unwrap();
        }
        writeln!(
            s,
            "{} {} {} {} {} {} {} {} {}",
            self.enemy_id,
            u8::from(self.boss_encounter),
            if battle { self.enemy_hp } else { 0 },
            if battle { self.enemy_mp } else { 0 },
            self.enemy_ailments.to_legacy().0,
            self.enemy_ailments.to_legacy().1,
            self.enemy_attack_stage,
            self.enemy_defense_stage,
            self.enemy_agility_stage
        )
        .unwrap();
        for m in &roster {
            writeln!(
                s,
                "{} {} {} {} {}",
                m.ailments.to_legacy().0,
                m.ailments.to_legacy().1,
                m.attack_stage,
                m.defense_stage,
                m.agility_stage
            )
            .unwrap();
        }
        write!(s, "{}", self.bag.len()).unwrap();
        for id in &self.bag {
            write!(s, " {id}").unwrap();
        }
        writeln!(s, "\n{}", self.floor_items.len()).unwrap();
        for item in &self.floor_items {
            writeln!(s, "{} {} {}", item.x, item.y, item.item).unwrap();
        }
        write!(s, "{}", self.recruitment_score).unwrap();
        for &caught in &self.caught_species {
            write!(s, " {}", u8::from(caught)).unwrap();
        }
        writeln!(
            s,
            "\n{} {}",
            self.enemy_battle_defense, self.enemy_battle_agility
        )
        .unwrap();
        for m in &roster {
            writeln!(s, "{} {}", m.battle_defense, m.battle_agility).unwrap();
        }
        for a in self.planned_actions {
            writeln!(s, "{} {} {}", a.kind as u8, a.id, a.target).unwrap();
        }
        write!(s, "{}", self.enemy_accuracy_marks).unwrap();
        for m in roster {
            write!(s, " {}", m.accuracy_marks).unwrap();
        }
        s.push('\n');
        if let Some(room) = self.rom_room {
            writeln!(
                s,
                "{room} {} {}",
                u8::from(self.rom_maze_cells.is_some()),
                u8::from(self.rom_maze_pattern)
            )
            .unwrap();
            if let Some(cells) = self.rom_maze_cells {
                for cell in cells {
                    write!(s, "{cell} ").unwrap();
                }
                s.push('\n');
            }
        }
        if self.story.enabled || extended_legacy {
            writeln!(s, "{}", self.formation_snapshot().encode()).unwrap();
            for monster in self.party.iter().chain(&self.reserve) {
                writeln!(
                    s,
                    "{}",
                    if monster.nickname.is_empty() {
                        "-".into()
                    } else {
                        escape_name(&monster.nickname)
                    }
                )
                .unwrap();
            }
            if extended_legacy {
                writeln!(s, "0").unwrap();
            }
        }
        // Optional trailer: earlier readers stop before it, and saves without
        // it load neutral tendencies. Neutral rosters keep their old bytes.
        let roster: Vec<_> = self.party.iter().chain(&self.reserve).collect();
        if roster.iter().any(|m| m.tendencies != [0x80; 4]) {
            s.push_str("TENDENCIES");
            for m in &roster {
                for value in m.tendencies {
                    write!(s, " {value}").unwrap();
                }
            }
            s.push('\n');
        }
        let neutral = Wards::default();
        let all = || std::iter::once(self.enemy_wards).chain(roster.iter().map(|m| m.wards));
        let plain = |w: Wards| Wards::from_values(w.values());
        if battle && all().any(|w| plain(w) != neutral) {
            s.push_str("WARDS");
            for wards in all() {
                for value in wards.values() {
                    write!(s, " {value}").unwrap();
                }
            }
            s.push('\n');
        }
        // Optional skill states (`ST_*`) and cover slots; older saves omit it.
        if battle && all().any(|w| w.states != 0 || w.cover != 0) {
            s.push_str("STATES");
            for wards in all() {
                write!(s, " {} {}", wards.states, wards.cover).unwrap();
            }
            s.push('\n');
        }
        // Optional full ailment sets, written only when the legacy columns
        // above cannot express them (`Ailments::from_legacy`).
        let ailments =
            || std::iter::once(self.enemy_ailments).chain(roster.iter().map(|m| m.ailments));
        let lossy = |a: Ailments| {
            let (status, turns) = a.to_legacy();
            Ailments::from_legacy(status, turns) != a
        };
        if ailments().any(lossy) {
            s.push_str("AILMENTS");
            for a in ailments() {
                write!(s, " {}", a.0).unwrap();
            }
            s.push('\n');
        }
        // Optional nicknames for the formats above that do not store them.
        let named = self.story.enabled || extended_legacy;
        if !named && roster.iter().any(|m| !m.nickname.is_empty()) {
            s.push_str("NAMES");
            for m in &roster {
                write!(
                    s,
                    " {}",
                    if m.nickname.is_empty() {
                        "-".into()
                    } else {
                        escape_name(&m.nickname)
                    }
                )
                .unwrap();
            }
            s.push('\n');
        }
        // Optional join exchange still waiting on an answer (`$51:$5C33`).
        if let Some(join) = &self.pending_join {
            let m = &join.monster;
            let stage = JoinStage::ALL
                .iter()
                .position(|&st| st == join.stage)
                .unwrap_or(0);
            write!(
                s,
                "JOIN {stage} {} {} {} {} {} {} {} {} {}",
                join.cursor,
                m.species,
                m.level,
                m.experience,
                m.hp,
                m.mp,
                m.plus,
                u8::from(m.female),
                m.max_level
            )
            .unwrap();
            for value in m.stats.values() {
                write!(s, " {value}").unwrap();
            }
            for id in m.learned_skills {
                write!(s, " {id}").unwrap();
            }
            for value in m.tendencies {
                write!(s, " {value}").unwrap();
            }
            let name = if m.nickname.is_empty() {
                "-".into()
            } else {
                escape_name(&m.nickname)
            };
            writeln!(s, " {name}").unwrap();
        }
        // Optional first-strike round (`$DB55` = 0) not yet played.
        if battle && self.first_round != 2 {
            writeln!(s, "OPENING {}", self.first_round).unwrap();
        }
        // Optional round counter (`$DB76`) for the escape odds; older saves
        // resume at 0, where fleeing always works.
        if battle && self.battle_round != 0 {
            writeln!(s, "ROUND {}", self.battle_round).unwrap();
        }
        // Optional WLD trailer (roster `+$60`): party, farm, then a pending
        // newcomer. Saves without it load 0 (always obedient).
        let pending = self.pending_join.as_ref().map(|j| j.monster.wild);
        let roster: Vec<_> = self.party.iter().chain(&self.reserve).collect();
        if roster.iter().any(|m| m.wild != 0) || pending.is_some_and(|w| w != 0) {
            s.push_str("WILD");
            for m in &roster {
                write!(s, " {}", m.wild).unwrap();
            }
            if let Some(wild) = pending {
                write!(s, " {wild}").unwrap();
            }
            s.push('\n');
        }
        // Optional breeding trailer (roster `+$63`, `+$15/+$16`, `+$68`,
        // `+$31`): egg flag, parents, then resistances and candidates as
        // comma lists or `-` for the species defaults.
        let bred = |m: &&PartyMonster| {
            m.egg
                || m.parents != [255; 2]
                || m.resistances.is_some()
                || m.skill_candidates.is_some()
        };
        if roster.iter().any(bred) {
            s.push_str("BREED");
            let list = |values: Option<&[u8]>| {
                values.map_or_else(
                    || "-".to_string(),
                    |v| v.iter().map(u8::to_string).collect::<Vec<_>>().join(","),
                )
            };
            for m in &roster {
                write!(
                    s,
                    " {} {} {} {} {}",
                    u8::from(m.egg),
                    m.parents[0],
                    m.parents[1],
                    list(m.resistances.as_ref().map(|r| &r[..])),
                    list(m.skill_candidates.as_ref().map(|c| &c[..])),
                )
                .unwrap();
            }
            s.push('\n');
        }
        // Optional tactics trailer (record byte 2 bits 4-7): the tactic and
        // the last one other than COMMAND. Saves without it load COMMAND.
        let command = crate::combat_rules::TACTIC_COMMAND as u8;
        if roster
            .iter()
            .any(|m| m.tactic != command || m.last_plan != 0)
        {
            s.push_str("TACTICS");
            for m in &roster {
                write!(s, " {} {}", m.tactic, m.last_plan).unwrap();
            }
            s.push('\n');
        }
        // `255` keeps a record the next frame assigns (`normalize_roster`).
        // Saves whose records follow the roster order leave it out.
        if roster
            .iter()
            .enumerate()
            .any(|(i, m)| usize::from(m.slot) != i % crate::farm::ROSTER_SLOTS)
        {
            s.push_str("SLOTS");
            for m in &roster {
                write!(s, " {}", m.slot).unwrap();
            }
            s.push('\n');
        }
        s
    }
    pub fn save_game(&self) {
        if let Err(error) = self.autosave() {
            eprintln!("Save failed for {}: {error}", self.save_path.display());
        }
    }

    /// Save a checkpoint when autosaving is allowed. A skipped save is successful.
    pub fn autosave(&self) -> io::Result<()> {
        // The on-screen save prompt owns the decision while it is active.
        if self.can_save()
            && self.scene != Scene::Title
            && (self.scene != Scene::StoryCinema || self.story.get(0xf7b0) != 5)
        {
            self.write_checkpoint()?;
        }
        Ok(())
    }
    pub(crate) fn try_save_game(&self) -> bool {
        if !self.can_save() {
            return false;
        }
        if let Err(error) = self.write_checkpoint() {
            eprintln!("Save failed for {}: {error}", self.save_path.display());
            return false;
        }
        true
    }

    fn can_save(&self) -> bool {
        self.save_enabled && (!self.party.is_empty() || self.story.enabled) && !self.resolving_round
    }

    fn write_checkpoint(&self) -> io::Result<()> {
        write_atomic(&self.save_path, &self.encode_save_with_rng(None))
    }

    /// Keep a byte-for-byte recovery copy before starting over from an unreadable save.
    pub(crate) fn preserve_unreadable_save(&self) -> io::Result<Option<PathBuf>> {
        if !self.save_enabled {
            return Ok(None);
        }
        let bytes = match read_save_file(&self.save_path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        if std::str::from_utf8(&bytes).is_ok_and(|text| Game::default().decode_save(text).is_ok()) {
            return Ok(None);
        }
        let (archive, mut file) = create_private_file_near(&self.save_path, "dwm-recovery", "sav")?;
        let result = file.write_all(&bytes).and_then(|()| file.sync_all());
        drop(file);
        if result.is_err() {
            let _ = fs::remove_file(&archive);
        }
        result.map(|()| Some(archive))
    }
    pub fn load_game(&mut self) -> bool {
        if !self.save_enabled {
            return false;
        }
        let result = match read_save_file(&self.save_path) {
            Ok(bytes) => std::str::from_utf8(&bytes)
                .map_err(|error| error.to_string())
                .and_then(|text| self.decode_save(text)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return false,
            Err(error) => Err(error.to_string()),
        };
        if let Err(error) = result {
            eprintln!("Load failed for {}: {error}", self.save_path.display());
            return false;
        }
        true
    }
    pub fn decode_save(&mut self, text: &str) -> Result<(), String> {
        let mut next = Self {
            save_path: self.save_path.clone(),
            save_enabled: self.save_enabled,
            rng: self.rng.clone(),
            ..Self::default()
        };
        next.read_save(text)?;
        *self = next;
        Ok(())
    }
    fn read_save(&mut self, text: &str) -> Result<(), String> {
        let mut r = Reader(text.split_whitespace());
        let magic: String = r.get()?;
        let version: u8 = magic
            .strip_prefix("DWM_NATIVE_SAVE_")
            .ok_or("Invalid save header")?
            .parse()
            .map_err(|_| "Invalid save version")?;
        if !(1..=15).contains(&version) {
            return Err("Unsupported save version".into());
        }
        let saved_scene = r.bounded(0, if version >= 5 { 2 } else { 1 })?;
        let mut x = r.bounded(0, if version >= 6 { 39 } else { 9 })?;
        let mut y = r.bounded(0, if version >= 6 { 31 } else { 7 })?;
        self.dungeon_depth = r.bounded(1, 999)?;
        let count = r.bounded(if version >= 14 { 0 } else { 1 }, 3)? as usize;
        let total = if version >= 8 {
            // Up to 20 roster records and 20 sleeping ones (`SLEEP`).
            r.bounded(count as i32, 2 * crate::farm::ROSTER_SLOTS as i32)? as usize
        } else {
            count
        };
        let skill_slots = if version >= 3 {
            8
        } else if version == 2 {
            4
        } else {
            0
        };
        let mut roster = vec![];
        for _ in 0..total {
            let id = r.bounded(0, SPECIES.len() as i32 - 1)? as usize;
            let level = r.bounded(1, 99)?;
            let xp = r.get::<i64>()?;
            if !(0..=u32::MAX as i64).contains(&xp) {
                return Err("Invalid experience".into());
            }
            let hp = r.bounded(0, 999)?;
            let mp = if skill_slots > 0 {
                r.bounded(0, 999)?
            } else {
                0
            };
            let (plus, female, max_level) = if version >= 4 {
                (r.bounded(0, 99)?, r.bounded(0, 1)? != 0, r.bounded(0, 99)?)
            } else {
                (0, self.roll_female(id), 0)
            };
            let mut values = [0; 6];
            for i in 0..6 {
                values[i] = r.bounded(if i == 0 { 1 } else { 0 }, STAT_CAPS[i])?;
            }
            if hp > values[0] || mp > values[1] {
                return Err("Current HP/MP exceeds maximum".into());
            }
            let mut m = PartyMonster {
                species: id,
                level,
                experience: xp,
                hp,
                mp: if skill_slots > 0 { mp } else { values[1] },
                stats: Stats::from_values(values),
                plus,
                female,
                max_level: if max_level == 0 {
                    species(id).level_cap
                } else {
                    max_level
                },
                ..PartyMonster::default()
            };
            for skill in &mut m.learned_skills[..skill_slots] {
                *skill = r.bounded(0, 255)? as usize;
            }
            roster.push(m);
        }
        self.active_index = 0;
        self.round_acted = 0;
        self.enemy_id = 2;
        self.boss_encounter = false;
        self.enemy_hp = 0;
        self.enemy_mp = 0;
        self.enemy_ailments = Ailments::NONE;
        let mut enemy_legacy = (0, 0);
        let mut legacy = vec![(0u8, 0u8); roster.len()];
        self.enemy_attack_stage = 0;
        self.enemy_defense_stage = 0;
        self.enemy_agility_stage = 0;
        self.enemy_battle_defense = -1;
        self.enemy_battle_agility = -1;
        self.enemy_accuracy_marks = 0;
        self.encounter_counter = 0;
        self.stairs_x = 1;
        self.stairs_y = 1;
        self.dungeon_map = vec![vec![b'#'; 10]; 8];
        if version >= 5 {
            self.active_index = r.bounded(0, (count as i32 - 1).max(0))? as usize;
            self.round_acted = r.bounded(0, 7)? as u8;
            self.encounter_counter = r.bounded(0, 6000)?;
            self.stairs_x = r.bounded(0, if version >= 6 { 39 } else { 9 })?;
            self.stairs_y = r.bounded(0, if version >= 6 { 31 } else { 7 })?;
            let (w, h) = if version >= 6 {
                (r.get::<usize>()?, r.get::<usize>()?)
            } else {
                (10, 8)
            };
            if !matches!((w, h), (10, 8) | (40, 32))
                || self.stairs_x as usize >= w
                || self.stairs_y as usize >= h
                || (saved_scene != 0 && (x as usize >= w || y as usize >= h))
            {
                return Err("Invalid map geometry".into());
            }
            self.dungeon_map.clear();
            for _ in 0..h {
                let row: String = r.get()?;
                if row.len() != w || !row.bytes().all(|b| b"#.SGTD".contains(&b)) {
                    return Err("Invalid map row".into());
                }
                self.dungeon_map.push(row.into_bytes());
            }
            self.enemy_id = r.bounded(0, ENEMIES.len() as i32 - 1)? as usize;
            let boss = r.bounded(0, 1)? != 0;
            self.boss_encounter = saved_scene == 2 && boss;
            self.enemy_hp = r.bounded(0, self.enemy().stats.hp)?;
            self.enemy_mp = r.bounded(0, self.enemy().stats.mp)?;
            let e = r.state()?;
            enemy_legacy = (e[0] as u8, e[1] as u8);
            self.enemy_attack_stage = e[2];
            self.enemy_defense_stage = e[3];
            self.enemy_agility_stage = e[4];
            if saved_scene == 2 && self.enemy_hp == 0 {
                return Err("Saved battle has no opponent".into());
            }
            for (m, legacy) in roster.iter_mut().zip(&mut legacy) {
                let a = r.state()?;
                *legacy = (a[0] as u8, a[1] as u8);
                m.attack_stage = a[2];
                m.defense_stage = a[3];
                m.agility_stage = a[4];
            }
        }
        self.bag.clear();
        self.floor_items.clear();
        if version >= 7 {
            let n = r.bounded(0, 20)?;
            for _ in 0..n {
                self.bag
                    .push(r.bounded(1, ITEMS.len() as i32 - 1)? as usize);
            }
            let n = r.bounded(0, 32)?;
            for _ in 0..n {
                let x = r.bounded(0, self.dungeon_map[0].len() as i32 - 1)?;
                let y = r.bounded(0, self.dungeon_map.len() as i32 - 1)?;
                let item =
                    r.bounded(if version >= 14 { 0 } else { 1 }, ITEMS.len() as i32 - 1)? as usize;
                if self.dungeon_map[y as usize][x as usize] == b'#' {
                    return Err("Loot in wall".into());
                }
                self.floor_items.push(GroundItem { x, y, item });
            }
        }
        self.recruitment_score = 10;
        self.caught_species = [false; 221];
        if version >= 9 {
            self.recruitment_score = r.bounded(0, 65535)? as u16;
            for caught in &mut self.caught_species {
                *caught = r.bounded(0, 1)? != 0;
            }
        }
        if version >= 10 {
            (self.enemy_battle_defense, self.enemy_battle_agility) = r.battle_stats()?;
            for m in &mut roster {
                (m.battle_defense, m.battle_agility) = r.battle_stats()?;
            }
        } else if saved_scene == 2 {
            self.enemy_battle_defense =
                staged(self.enemy().stats.defense, self.enemy_defense_stage).min(999);
            self.enemy_battle_agility =
                staged(self.enemy().stats.agility, self.enemy_agility_stage).min(511);
            for m in &mut roster {
                m.battle_defense = staged(m.stats.defense, m.defense_stage).min(999);
                m.battle_agility = staged(m.stats.agility, m.agility_stage).min(511);
            }
            // Legacy Sap/Slow states 6/7 drop out in `Ailments::from_legacy`.
        }
        self.planned_actions = [PlannedAction::default(); 3];
        if version >= 11 {
            for i in 0..3 {
                let kind = r.bounded(0, 255)?;
                let id = r.bounded(0, 255)? as usize;
                let target = r.bounded(0, 2)? as usize;
                let kind = match kind {
                    0 => ActionKind::Fight,
                    1 => ActionKind::Skill,
                    2 => ActionKind::Item,
                    3 => ActionKind::Run,
                    4 => ActionKind::Tactic,
                    255 => ActionKind::None,
                    _ => return Err("Invalid action".into()),
                };
                if kind != ActionKind::None && (i >= count || self.round_acted & (1 << i) == 0) {
                    return Err("Action without selected actor".into());
                }
                if kind == ActionKind::Skill && id >= SKILLS.len()
                    || kind == ActionKind::Item && !(1..ITEMS.len()).contains(&id)
                {
                    return Err("Invalid queued resource".into());
                }
                self.planned_actions[i] = PlannedAction { kind, id, target };
            }
        }
        if version >= 12 {
            self.enemy_accuracy_marks = r.bounded(0, 3)? as u8;
            for m in &mut roster {
                m.accuracy_marks = r.bounded(0, 3)? as u8;
            }
        } else {
            for (m, legacy) in roster.iter_mut().zip(&legacy) {
                if legacy.0 == 8 {
                    m.accuracy_marks = 1;
                }
            }
            if enemy_legacy.0 == 8 {
                self.enemy_accuracy_marks = 1;
            }
        }
        self.enemy_ailments = Ailments::from_legacy(enemy_legacy.0, enemy_legacy.1);
        for (m, legacy) in roster.iter_mut().zip(&legacy) {
            m.ailments = Ailments::from_legacy(legacy.0, legacy.1);
        }
        self.rom_room = if version >= 13 {
            let id = r.bounded(0, 106)? as usize;
            if !ROM_ROOMS.iter().any(|room| room.id == id) {
                return Err("Unsupported field room".into());
            }
            Some(id)
        } else {
            None
        };
        self.rom_maze_cells = None;
        self.rom_maze_pattern = false;
        self.walking = None;
        self.follower_path.clear();
        if version >= 13 {
            let has_cells = r.bounded(0, 1)? != 0;
            self.rom_maze_pattern = r.bounded(0, 1)? != 0;
            if has_cells {
                let mut cells = [0; 16];
                for cell in &mut cells {
                    *cell = r.bounded(0, 255)? as u8;
                }
                self.rom_maze_cells = Some(cells);
            }
        }
        self.story = if version >= 14 {
            crate::story::Story::decode(&r.get::<String>()?)?
        } else {
            crate::story::Story::default()
        };
        // The snapshot's `$C899:$C89A` is the shared generator's state.
        let high = self.story.memory.remove(&0xc899);
        let low = self.story.memory.remove(&0xc89a);
        let snapshot_has_rng = high.is_some() || low.is_some();
        if snapshot_has_rng {
            self.rng.set_rom(crate::rng::RomRng {
                state: u16::from_be_bytes([high.unwrap_or(0), low.unwrap_or(0)]),
            });
        }
        if version >= 14 {
            for monster in &mut roster {
                let name = r.get::<String>()?;
                if name != "-" {
                    monster.nickname = unescape_name(&name).ok_or("Invalid monster name")?;
                }
            }
        }
        if version >= 15 {
            self.story.enabled = r.bounded(0, 1)? != 0;
        }
        if r.0.clone().next() == Some("TENDENCIES") {
            r.get::<String>()?;
            for monster in &mut roster {
                for value in &mut monster.tendencies {
                    *value = r.bounded(0, 255)? as u8;
                }
            }
        }
        if r.0.clone().next() == Some("WARDS") {
            r.get::<String>()?;
            let read = |r: &mut Reader| -> Result<Wards, String> {
                let mut v = [0u8; 5];
                for (i, value) in v.iter_mut().enumerate() {
                    *value = r.bounded(0, [7, 1, 1, 1, 3][i])? as u8;
                }
                Ok(Wards::from_values(v))
            };
            self.enemy_wards = read(&mut r)?;
            for monster in &mut roster {
                monster.wards = read(&mut r)?;
            }
        }
        if r.0.clone().next() == Some("STATES") {
            r.get::<String>()?;
            let read = |r: &mut Reader, w: &mut Wards| -> Result<(), String> {
                w.states = r.bounded(0, ST_ALL as i32)? as u32;
                w.cover = r.bounded(0, 6)? as u8;
                Ok(())
            };
            read(&mut r, &mut self.enemy_wards)?;
            for monster in &mut roster {
                read(&mut r, &mut monster.wards)?;
            }
        }
        if r.0.clone().next() == Some("AILMENTS") {
            r.get::<String>()?;
            self.enemy_ailments = Ailments(r.bounded(0, 0xffff)? as u16);
            for monster in &mut roster {
                monster.ailments = Ailments(r.bounded(0, 0xffff)? as u16);
            }
        }
        if r.0.clone().next() == Some("NAMES") {
            r.get::<String>()?;
            for monster in &mut roster {
                let name = r.get::<String>()?;
                if name != "-" {
                    monster.nickname = unescape_name(&name).ok_or("Invalid monster name")?;
                }
            }
        }
        self.pending_join = None;
        if r.0.clone().next() == Some("JOIN") {
            r.get::<String>()?;
            let stage = JoinStage::ALL[r.bounded(0, JoinStage::ALL.len() as i32 - 1)? as usize];
            let cursor = r.bounded(0, 20)? as usize;
            let id = r.bounded(0, SPECIES.len() as i32 - 1)? as usize;
            let level = r.bounded(1, 99)?;
            let experience = r.get::<i64>()?;
            if !(0..=u32::MAX as i64).contains(&experience) {
                return Err("Invalid experience".into());
            }
            let hp = r.bounded(0, 999)?;
            let mp = r.bounded(0, 999)?;
            let plus = r.bounded(0, 99)?;
            let female = r.bounded(0, 1)? != 0;
            let max_level = r.bounded(1, 99)?;
            let mut values = [0; 6];
            for (i, value) in values.iter_mut().enumerate() {
                *value = r.bounded(if i == 0 { 1 } else { 0 }, STAT_CAPS[i])?;
            }
            if hp > values[0] || mp > values[1] {
                return Err("Current HP/MP exceeds maximum".into());
            }
            let mut monster = PartyMonster {
                species: id,
                level,
                experience,
                hp,
                mp,
                stats: Stats::from_values(values),
                plus,
                female,
                max_level,
                ..PartyMonster::default()
            };
            for skill in &mut monster.learned_skills {
                *skill = r.bounded(0, 255)? as usize;
            }
            for value in &mut monster.tendencies {
                *value = r.bounded(0, 255)? as u8;
            }
            let name = r.get::<String>()?;
            if name != "-" {
                monster.nickname = unescape_name(&name).ok_or("Invalid monster name")?;
            }
            self.pending_join = Some(PendingJoin {
                monster,
                stage,
                cursor,
            });
        }
        self.first_round = 2;
        if r.0.clone().next() == Some("OPENING") {
            r.get::<String>()?;
            self.first_round = r.bounded(0, 1)? as u8;
        }
        self.battle_round = 0;
        if r.0.clone().next() == Some("ROUND") {
            r.get::<String>()?;
            self.battle_round = r.bounded(0, 255)? as u8;
        }
        if r.0.clone().next() == Some("WILD") {
            r.get::<String>()?;
            for monster in &mut roster {
                monster.wild = r.bounded(0, 255)? as u8;
            }
            if let Some(join) = &mut self.pending_join {
                join.monster.wild = r.bounded(0, 255)? as u8;
            }
        }
        if r.0.clone().next() == Some("BREED") {
            r.get::<String>()?;
            fn list<const N: usize>(token: &str, max: u8) -> Result<Option<[u8; N]>, String> {
                if token == "-" {
                    return Ok(None);
                }
                let mut out = [0u8; N];
                let mut values = token.split(',');
                for slot in &mut out {
                    let value: u8 = values
                        .next()
                        .and_then(|v| v.parse().ok())
                        .ok_or("Invalid breeding list")?;
                    if value > max && value != 255 {
                        return Err("Invalid breeding value".into());
                    }
                    *slot = value;
                }
                if values.next().is_some() {
                    return Err("Invalid breeding list".into());
                }
                Ok(Some(out))
            }
            for monster in &mut roster {
                monster.egg = r.bounded(0, 1)? != 0;
                for parent in &mut monster.parents {
                    *parent = r.bounded(0, 255)? as u8;
                }
                monster.resistances = list(&r.get::<String>()?, 3)?;
                monster.skill_candidates = list(&r.get::<String>()?, 254)?;
            }
        }
        if r.0.clone().next() == Some("TACTICS") {
            r.get::<String>()?;
            for monster in &mut roster {
                monster.tactic = r.bounded(0, 3)? as u8;
                monster.last_plan = r.bounded(0, 2)? as u8;
            }
        } else {
            // Saves from before tactics keep their per-monster orders.
            for monster in &mut roster {
                monster.tactic = crate::combat_rules::TACTIC_COMMAND as u8;
                monster.last_plan = 0;
            }
        }
        // Optional roster-record trailer (`$CAC1` record indices), then the
        // sleeping box: its count of trailing roster entries (`$B124`).
        // Saves without them assign the records in roster order.
        if r.0.clone().next() == Some("SLOTS") {
            r.get::<String>()?;
            for monster in &mut roster {
                let slot = r.bounded(0, 255)? as u8;
                if usize::from(slot) >= crate::farm::ROSTER_SLOTS && slot != crate::farm::NO_SLOT {
                    return Err("Invalid roster record".into());
                }
                monster.slot = slot;
            }
        } else {
            for (i, monster) in roster.iter_mut().enumerate() {
                monster.slot = (i % crate::farm::ROSTER_SLOTS) as u8;
            }
        }
        self.sleeping.clear();
        if r.0.clone().next() == Some("SLEEP") {
            r.get::<String>()?;
            let asleep = r.bounded(1, crate::farm::ROSTER_SLOTS as i32)? as usize;
            if asleep > roster.len() - count {
                return Err("Invalid sleeping box".into());
            }
            self.sleeping = roster.split_off(roster.len() - asleep);
        }
        self.legacy_rng_at_load = None;
        if r.0.clone().next() == Some("RNG") {
            r.get::<String>()?;
            self.rng.set_rom(crate::rng::RomRng { state: r.get()? });
        } else if !snapshot_has_rng {
            self.legacy_rng_at_load = Some(self.rng.rom().state);
        }
        if r.0.clone().next() == Some("SPEED") {
            r.get::<String>()?;
            let speed = r.bounded(0, 7)? as u8;
            self.set_message_speed(speed);
        }
        if roster.len() > crate::farm::ROSTER_SLOTS {
            return Err("Too many monsters".into());
        }
        for (list, name) in [(&roster, "roster"), (&self.sleeping, "sleeping box")] {
            let mut used = [false; crate::farm::ROSTER_SLOTS];
            for m in list.iter().filter(|m| m.slot != crate::farm::NO_SLOT) {
                if std::mem::replace(&mut used[usize::from(m.slot)], true) {
                    return Err(format!("Duplicate {name} record"));
                }
            }
        }
        if self.story.get(0xf7f2) == 0
            && self
                .planned_actions
                .iter()
                .filter(|a| !(a.kind == ActionKind::Item && crate::battle::is_battle_staff(a.id)))
                .any(|a| a.target >= count.max(1))
        {
            return Err("Invalid saved action target".into());
        }
        for action in &self.planned_actions {
            let allied = action.kind == ActionKind::Item
                && !crate::battle::is_battle_staff(action.id)
                || action.kind == ActionKind::Skill
                    && SKILLS
                        .get(action.id)
                        .is_some_and(|s| matches!(s.target_mode, 0x21 | 0x22 | 0x41));
            if action.kind != ActionKind::None
                && (allied && action.target >= count
                    || action.kind == ActionKind::Item && !allied && action.target >= 3
                    || !allied
                        && action.kind != ActionKind::Item
                        && self.story.get(0xf7f2) != 0
                        && action.target >= self.opponent_count())
            {
                return Err("Invalid saved action target".into());
            }
        }
        let scripted_battle = saved_scene == 2 && self.story.enabled && self.story.services;
        if version >= 6
            && saved_scene != 0
            && !scripted_battle
            && self.dungeon_map[self.stairs_y as usize][self.stairs_x as usize] != b'S'
        {
            return Err("Missing saved stairs".into());
        }
        if self.story.get(0xf700) > 3 || self.story.get(0xf701) >= self.story.get(0xf700).max(1) {
            return Err("Invalid opposing team".into());
        }
        for slot in 0..self.opponent_count() {
            let m = self.opponent(slot);
            let Some(row) = ENEMIES.get(m.id) else {
                return Err("Invalid opponent".into());
            };
            if m.hp < 0
                || m.hp > row.stats.hp.max(1)
                || m.mp < 0
                || m.mp > row.stats.mp
                || !(-3..=3).contains(&m.attack)
                || !(-3..=3).contains(&m.defense)
                || !(-3..=3).contains(&m.agility)
                || !(-1..=999).contains(&m.battle_defense)
                || !(-1..=511).contains(&m.battle_agility)
                || m.accuracy > 3
            {
                return Err("Invalid opposing team state".into());
            }
        }
        for m in &roster {
            self.caught_species[m.species] = true;
        }
        for m in &self.sleeping {
            self.caught_species[m.species] = true;
        }
        if roster.iter().take(count).any(|m| m.egg) {
            return Err("An egg cannot travel in the party".into());
        }
        self.reserve = roster.split_off(count);
        self.party = roster;
        self.party_choice = self.active_index;
        self.item_choice = 0;
        self.resolving_round = false;
        self.in_skill_menu = false;
        self.in_target_menu = false;
        self.tactic_menu = None;
        // A battle saved in an authored gate room returns to that room.
        self.scene = if saved_scene == 0 || scripted_battle || self.authored_gate_room() {
            Scene::Farm
        } else {
            Scene::Dungeon
        };
        self.return_scene = if saved_scene == 2 {
            Scene::Battle
        } else {
            self.scene
        };
        if version < 5 && self.scene == Scene::Dungeon {
            self.build_dungeon_floor();
            self.seed_encounter_counter();
        }
        let authored_pose = self.story.enabled
            && self.scene == Scene::Farm
            && self.rom_location().is_some_and(|r| {
                let (hx, hy) = (self.story.hero.x, self.story.hero.y);
                hx >= 0
                    && hy >= 0
                    && hx < r.width * 16
                    && hy < r.height * 16
                    && ((hx / 16, hy / 16) == (x, y) || ((hx + 8) / 16, (hy + 8) / 16) == (x, y))
            });
        if !(self.walkable(x, y)
            || authored_pose
            || self.story.enabled && self.story.active && self.scene == Scene::Farm)
        {
            if self.scene == Scene::Farm {
                if let Some(room) = self.rom_location() {
                    if let Some((nx, ny)) = (0..room.height)
                        .flat_map(|yy| (0..room.width).map(move |xx| (xx, yy)))
                        .find(|&(xx, yy)| self.rom_walkable(xx, yy))
                    {
                        x = nx;
                        y = ny;
                    }
                } else {
                    x = 1;
                    y = 5;
                }
            } else {
                for (yy, row) in self.dungeon_map.iter().enumerate() {
                    for (xx, &cell) in row.iter().enumerate() {
                        if cell != b'#' {
                            x = xx as i32;
                            y = yy as i32;
                        }
                    }
                }
            }
        }
        self.player_x = x;
        self.player_y = y;
        if saved_scene == 2 {
            self.scene = Scene::Battle;
        } else if self.story.enabled && self.story.get(0xfff1) == 1 {
            self.scene = Scene::Shop;
            self.return_scene = Scene::Farm;
        } else if self.story.enabled && self.story.get(0xfff1) == 5 && self.story.get(0xf7b0) == 5 {
            // The save prompt (`$5F:$421E`) records the field with no script
            // running; the port's saves from that screen resume there too.
            for at in [0xf7b0, 0xf7b1, 0xf7b2, 0xfff1, 0xc88a, 0xc88b] {
                self.story.set(at, 0);
            }
            self.story.set(0xc88a, 1);
            self.story.active = false;
            self.story.pages.clear();
            self.scene = Scene::Farm;
        } else if self.story.enabled && self.story.get(0xfff1) == 5 {
            self.scene = Scene::StoryCinema;
            self.return_scene = Scene::Farm;
        } else if self.story.enabled && self.story.get(0xfff1) == 4 {
            self.scene = Scene::Arena;
            self.return_scene = Scene::Farm;
        } else if self.story.enabled && self.story.get(0xfff1) == 3 {
            // Saves from the port's old native storage screen resume on the
            // field after the farm menu (`$04` menu 3 now runs src/farm.rs).
            self.story.set(0xfff1, 0);
            self.scene = Scene::Farm;
        }
        // A join exchange saved mid-answer asks its question again.
        if saved_scene != 2 && self.pending_join.is_some() {
            self.return_scene = self.scene;
            self.scene = Scene::Message;
            self.battle_message = self.join_prompt();
            self.message_page = 0;
        }
        self.audio_events.clear();
        self.audio_events
            .push(crate::audio::AudioEvent::Music(if saved_scene == 2 {
                0x27
            } else if self.story.enabled {
                self.story.get(0xc8b5)
            } else {
                self.field_music()
            }));
        self.status = "YOUR JOURNEY CONTINUES.".into();
        Ok(())
    }
}

/// Characters the naming screen's letter page (`$09:$7DC9`) adds to letters
/// and digits; `…` is its one-tile ellipsis (`$61`).
pub const NAME_SYMBOLS: &str = "',.;… !?";
/// A nickname as one save token: bytes other than ASCII letters and digits
/// become `%XX`, so alphanumeric names keep their old spelling.
pub fn escape_name(name: &str) -> String {
    let mut out = String::new();
    for b in name.bytes() {
        if b.is_ascii_alphanumeric() {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
/// Reverses [`escape_name`]; `None` unless the result is 1-12 bytes of
/// letters, digits and [`NAME_SYMBOLS`].
pub fn unescape_name(token: &str) -> Option<String> {
    let mut bytes = Vec::new();
    let mut rest = token.as_bytes();
    while let Some((&b, tail)) = rest.split_first() {
        if b == b'%' {
            let hex = std::str::from_utf8(tail.get(..2)?).ok()?;
            bytes.push(u8::from_str_radix(hex, 16).ok()?);
            rest = &tail[2..];
        } else {
            bytes.push(b);
            rest = tail;
        }
    }
    let name = String::from_utf8(bytes).ok()?;
    (!name.is_empty()
        && name.len() <= 12
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || NAME_SYMBOLS.contains(c)))
    .then_some(name)
}
