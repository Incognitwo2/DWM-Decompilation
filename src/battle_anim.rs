//! Battle hit animations: bank `$5F` entry 4 (`$4A60`, start) and entry 5
//! (`$4B1B`, tick).
//!
//! The ROM starts an animation from `$52:$5AD4` only when the damage word
//! `DB56/DB57` is nonzero. Entry 4 accepts the skill ID in `DB8A` from the
//! ranges in [`animates`] and selects type 2 (blink the target portrait) for
//! enemy slots or type 3 (shake the screen) for party slots. Entry 5 advances
//! one phase every fifth call (`DA34`); the battle loop waits until `DA82`
//! reports completion.
//!
//! Entry 6 (`$52F0`) runs as a skill starts and picks a command from the
//! caster side's table (`$5433`): types 4 (flash), 5 (darken), 6 (invert)
//! and, for a party member's TwinSlash, Ramming or Kamikaze, 3 (shake). The
//! port plays it once per action, before the hits; `$52F0` filters repeat
//! calls by the action state (`$D9EC`-`$D9EF`), which is not modelled.
//! Commands 0-3 start the sprite effects, played from recordings of the
//! cartridge ([`SpellEffect`]). Types 7-13 (the `$5AA9` table and mirrored
//! battles) are not translated.
#![forbid(unsafe_code)]

use crate::game::{Game, Scene};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitAnimation {
    /// Type 2 (`$5F:$4B6A`): hide, show, hide, show the enemy portrait.
    Blink(usize),
    /// Type 3 (`$5F:$4C02`): SCY 2, 0, 2, then 0.
    Shake,
    /// Type 4 (`$4C4A`): every palette shade 0, normal, three times.
    Flash,
    /// Type 5 (`$4C89`): four darkening steps (`$506E`), ten runs held,
    /// then the normal palettes.
    Darken,
    /// Type 6 (`$4CD8`): the palette registers inverted twelve times.
    Invert,
    /// Commands 0-3 (`$5591`-`$55B1`): a recorded sprite effect
    /// ([`SpellEffect`]); it runs beside the animations queued after it.
    Effect(u16),
}

/// The battle spell effects as the cartridge draws them, recorded by
/// `tools/effect_recorder.py`: OBJ palette 0, the effect's bank-0 tiles and
/// the shadow OAM and sound requests of each frame from the effect's start
/// (`DA80` = 1, whose frame loads the tiles) until its sprite script ends
/// (`DD62` = 0). The battle does not wait for it (`$53:$536E` only waits for
/// the load), and the target's hit animation starts two frames after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpellEffect {
    pub recording: usize,
    /// The frame shown.
    pub frame: usize,
    /// Byte offset of that frame in the recording.
    at: usize,
}

/// Effect classes (`effect_recorder.py`): a party caster on an opponent, an
/// opponent on its own side, and an opponent on the party.
const PARTY_ON_ENEMY: usize = 0;
const ENEMY_ON_ENEMY: usize = 1;
const ENEMY_ON_PARTY: usize = 2;

/// The recording for `skill` cast by a party member (`enemy` false) or by
/// opponent `caster`, landing on opponent `target` among `count`. Party
/// casts on the party and opponents' casts on the party (other than the
/// `$5630` special skills) draw nothing.
pub fn effect_recording(
    skill: usize,
    enemy: bool,
    on_party: bool,
    count: usize,
    caster: usize,
    target: usize,
) -> Option<u16> {
    let class = match (enemy, on_party) {
        (false, false) => PARTY_ON_ENEMY,
        (true, false) => ENEMY_ON_ENEMY,
        (true, true) => ENEMY_ON_PARTY,
        (false, true) => return None,
    };
    let key = *crate::data::ROM_EFFECT_KEY[class].get(skill)?;
    let n = count.clamp(1, 3);
    let (caster, target) = (caster.min(n - 1), target.min(n - 1));
    // `effect_recorder.placements`: by count, then caster, then target.
    let place = match class {
        PARTY_ON_ENEMY => [0, 1, 3][n - 1] + target,
        ENEMY_ON_PARTY => [0, 1, 3][n - 1] + caster,
        _ => [0, 1, 5][n - 1] + caster * n + target,
    };
    crate::data::ROM_EFFECT_PLACES
        .get(usize::from(key))?
        .get(place)
        .copied()
}

fn effect_bytes(recording: usize) -> &'static [u8] {
    let offsets = &crate::data::ROM_EFFECT_OFFSETS;
    let (start, end) = (offsets[recording] as usize, offsets[recording + 1] as usize);
    &crate::data::ROM_EFFECTS[start..end]
}

/// Where the frames start: after the palette, the tile count and the tiles.
fn first_frame(data: &[u8]) -> usize {
    8 + 1 + usize::from(data[8]) * 16 + 2
}

/// The sounds and OAM entries of the frame at `at`, and the next frame's offset.
fn frame_at(data: &[u8], at: usize) -> (&[u8], &[u8], usize) {
    let sounds = usize::from(data[at]);
    let entries_at = at + 1 + sounds;
    let entries = usize::from(data[entries_at]) * 4;
    (
        &data[at + 1..entries_at],
        &data[entries_at + 1..entries_at + 1 + entries],
        entries_at + 1 + entries,
    )
}

impl SpellEffect {
    fn start(recording: usize) -> Self {
        Self {
            recording,
            frame: 0,
            at: first_frame(effect_bytes(recording)),
        }
    }
    fn frames(self) -> usize {
        let data = effect_bytes(self.recording);
        let at = first_frame(data) - 2;
        usize::from(u16::from_le_bytes([data[at], data[at + 1]]))
    }
    /// OBJ palette 0 as CGB colour words.
    pub fn palette(self) -> &'static [u8] {
        &effect_bytes(self.recording)[..8]
    }
    /// The effect's tiles from OBJ tile 0, 16 bytes each.
    pub fn tiles(self) -> &'static [u8] {
        let data = effect_bytes(self.recording);
        &data[9..9 + usize::from(data[8]) * 16]
    }
    /// The shown frame's OAM entries (Y, X, tile, attributes).
    pub fn sprites(self) -> &'static [u8] {
        frame_at(effect_bytes(self.recording), self.at).1
    }
    /// The shown frame's sound requests.
    fn sounds(self) -> &'static [u8] {
        frame_at(effect_bytes(self.recording), self.at).0
    }
    /// Moves to the next frame, or `None` after the last.
    fn advance(self) -> Option<Self> {
        (self.frame + 1 < self.frames()).then(|| Self {
            frame: self.frame + 1,
            at: frame_at(effect_bytes(self.recording), self.at).2,
            ..self
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueuedHit {
    /// Byte offset in `battle_message` where the action's text begins.
    pub offset: usize,
    pub kind: HitAnimation,
}

#[derive(Clone, Debug, Default)]
pub struct BattleAnimation {
    pub queue: Vec<QueuedHit>,
    pub active: Option<HitAnimation>,
    /// `DA84`: the phase index within the selected routine.
    pub phase: u8,
    /// `DA34`: counts calls; a phase runs on every fifth.
    pub divider: u8,
    /// `DB54` = `$80`: the next run plays the hit sound instead of a phase.
    pub hit_sound: bool,
    /// Sounds tied to battle lines: (action offset, sound, line text).
    pub cues: Vec<(usize, u8, String)>,
    /// The sprite effect on screen; a new one replaces it.
    pub effect: Option<SpellEffect>,
    /// Frames before the queue goes on after an effect starts.
    pub hold: u8,
    /// The battle-end jingle and the line whose page plays it.
    pub end_cue: Option<(u8, String)>,
    /// What the screen shows after each turn of the round, from its text
    /// offset; the first entry is the round's start.
    pub screen: Vec<ScreenState>,
    /// Entries the text has reached.
    pub screen_shown: usize,
}

/// The status window's HP and MP and the opponents still drawn. The
/// cartridge writes a hit's HP after its line and animation (`$50` state
/// 7, `D9ED` = 4): the status digits and a fallen opponent's portrait
/// change in that frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScreenState {
    pub offset: usize,
    pub party: Vec<(i32, i32)>,
    pub foes: Vec<i32>,
}

/// `$52:$7743`: music 2, then sound `$69` when every opponent has dropped
/// out (`$7727`, `DB55` = 0) or `$4F` when the party is wiped out (`$76F6`,
/// line `$EB`).
pub const VICTORY_JINGLE: u8 = 0x69;
pub const WIPED_OUT_JINGLE: u8 = 0x4f;

/// `$52:$7C8C` sets `DB54` to `$80` after starting a hit animation, and
/// entry 5 (`$4B2E`) spends its next run playing sound `$6C`.
const HIT_SOUND: u8 = 0x6c;

/// The sound the ROM plays with battle line `id` (`$53:$544E`-`$58DA`,
/// `$669B`, `$684A`; `$52:$5123`-`$5194`).
pub fn line_sound(id: u8) -> Option<u8> {
    match id {
        // Misses, dodges and no effect.
        0x6e | 0x78 | 0xb6 | 0xb7 | 0xb8 | 0xbb | 0xc1 => Some(0x6f),
        // "An illusion engulfs ...".
        0x98 => Some(0x84),
        // "... collapses!" / "... falls to pieces!" (`$DD73` = `$9C`).
        0xe3 | 0xe9 => Some(0x9c),
        _ => None,
    }
}

thread_local! {
    /// Cue lines built since the last action was queued.
    static LINES: std::cell::RefCell<Vec<(u8, String)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Records a battle line as [`crate::battle::rom_text`] builds it.
pub fn note_line(id: u8, text: &str) {
    // Outside a round nothing drains the log, so it keeps only the latest
    // lines; each round start clears it.
    const CAP: usize = 32;
    if let Some(sound) = line_sound(id) {
        LINES.with(|l| {
            let mut lines = l.borrow_mut();
            if lines.len() >= CAP {
                lines.remove(0);
            }
            lines.push((sound, text.to_string()));
        });
    }
}

/// `$17` normal shades: BGP, OBP0 and OBP1 (`$C89B`-`$C89D`).
const NORMAL: [u8; 3] = [0xd2, 0xd2, 0xe2];

/// `$5F:$506E`: each two-bit shade one step darker, `n` times.
fn darken(n: u8) -> [u8; 3] {
    NORMAL.map(|mut register| {
        for _ in 0..n {
            register = (0..4).fold(0, |out, field| {
                let shade = (register >> (field * 2) & 3).saturating_add(1).min(3);
                out | shade << (field * 2)
            });
        }
        register
    })
}

/// Entry 6's cast animation for skill `skill` from an enemy or party caster.
pub fn cast_animation(skill: usize, enemy: bool) -> Option<HitAnimation> {
    // Each starter calls `$4A60` first, which leaves `DA82` done (no
    // animation) for a skill outside its ranges.
    if !animates(skill) && !(0x84..0x88).contains(&skill) {
        return None;
    }
    match crate::data::ROM_BATTLE_EFFECTS[usize::from(enemy)].get(skill)? {
        4 => Some(HitAnimation::Flash),
        5 => Some(HitAnimation::Darken),
        6 => Some(HitAnimation::Invert),
        14 => Some(HitAnimation::Shake),
        _ => None,
    }
}

/// `$5F:$4A60`: skill IDs that start a hit animation.
pub fn animates(skill: usize) -> bool {
    const RANGES: [(usize, usize); 19] = [
        (0x00, 0x12),
        (0x37, 0x41),
        (0x42, 0x43),
        (0x44, 0x54),
        (0x55, 0x6a),
        (0x73, 0x75),
        (0x7d, 0x7f),
        (0x81, 0x84),
        (0x99, 0x9c),
        (0xa5, 0xa6),
        (0xab, 0xac),
        (0xaf, 0xb0),
        (0xc7, 0xc9),
        (0xca, 0xcc),
        (0xd4, 0xd5),
        (0xd6, 0xda),
        (0xdd, 0xde),
        (0xdf, 0xe0),
        (0x39, 0x3a),
    ];
    RANGES
        .iter()
        .any(|&(start, end)| (start..end).contains(&skill))
}

impl BattleAnimation {
    /// The enemy slot hidden by the current blink phase, if any.
    pub fn hidden_slot(&self) -> Option<usize> {
        match self.active {
            Some(HitAnimation::Blink(slot)) if self.phase % 2 == 1 => Some(slot),
            _ => None,
        }
    }
    /// The current shadow SCY (`$FFBB`) written by the shake routine.
    pub fn scroll_y(&self) -> i32 {
        match self.active {
            Some(HitAnimation::Shake) if self.phase % 2 == 1 => 2,
            _ => 0,
        }
    }
    /// The palette registers a palette animation has written, if any.
    pub fn palette(&self) -> Option<[u8; 3]> {
        let odd = self.phase % 2 == 1;
        match self.active? {
            HitAnimation::Flash => Some(if odd { [0; 3] } else { NORMAL }),
            HitAnimation::Darken => Some(if self.phase >= 15 {
                NORMAL
            } else {
                darken(self.phase.min(4))
            }),
            HitAnimation::Invert => Some(if odd { NORMAL.map(|r| !r) } else { NORMAL }),
            _ => None,
        }
    }
    /// An animation runs, or an effect has just started and the queue waits.
    pub fn busy(&self) -> bool {
        self.active.is_some() || self.hold > 0
    }
    pub fn clear(&mut self) {
        *self = Self::default();
        LINES.with(|l| l.borrow_mut().clear());
    }
    fn start(&mut self, kind: HitAnimation) {
        self.active = Some(kind);
        self.phase = 0;
        self.divider = 0;
        self.hit_sound = matches!(kind, HitAnimation::Blink(_) | HitAnimation::Shake);
    }
    /// One entry-5 call. Phase 1 is the first visible change, applied on
    /// the fifth call. The blink table (`$4B9B`) has five steps, the shake
    /// table (`$4C0D`) four, the flash (`$4C4E`) seven, the darkening 16
    /// (4 + 10 + restore + end) and the inversion (`$4CDC`) 13; the last
    /// step reports completion.
    /// Returns the sound a run plays.
    fn tick(&mut self) -> Option<u8> {
        let kind = self.active?;
        self.divider += 1;
        if self.divider < 5 {
            return None;
        }
        self.divider = 0;
        if std::mem::take(&mut self.hit_sound) {
            return Some(HIT_SOUND);
        }
        self.phase += 1;
        let steps = match kind {
            HitAnimation::Blink(_) => 5,
            HitAnimation::Shake => 4,
            HitAnimation::Flash => 7,
            HitAnimation::Darken => 16,
            HitAnimation::Invert => 13,
            HitAnimation::Effect(_) => 1,
        };
        if self.phase >= steps {
            self.active = None;
            self.phase = 0;
        }
        None
    }
}

/// Starting byte offset of each wrapped message line, matching
/// [`Game::message_lines`].
impl Game {
    /// Whether the shown page still has animations to play: one runs, or
    /// one queued for the page has yet to start (on the next tick).
    pub fn battle_animation_pending(&self) -> bool {
        let page = self.message_page;
        self.battle_anim.busy()
            || self
                .battle_anim
                .queue
                .iter()
                .any(|hit| self.message_page_of(hit.offset) == page)
    }
    /// Called once per frame. Starts queued animations when their message
    /// page is visible and advances the active one.
    /// Queues the battle-end jingle on the first sentence of `text`, the
    /// line the port shows where the cartridge plays it.
    pub(crate) fn cue_battle_end(&mut self, jingle: u8, text: &str) {
        let text = text.trim();
        let end = text.find(['!', '.']).map_or(text.len(), |i| i + 1);
        if end > 0 {
            self.battle_anim.end_cue = Some((jingle, text[..end].to_string()));
        }
        self.battle_closing = Some(text[..end].to_string());
    }
    /// The jingle plays once its line's page is shown; it outlives the
    /// battle scene, as the result pages follow it.
    fn tick_battle_end_cue(&mut self) {
        let Some((jingle, text)) = self.battle_anim.end_cue.clone() else {
            return;
        };
        if self.scene != Scene::Message {
            self.battle_anim.end_cue = None;
            return;
        }
        self.sync_message_page();
        // It plays once its line is typed out (`$52:$7743` runs after the
        // last action's text), a frame after the page's own line sounds.
        let shown = self.battle_message.find(&text).is_none_or(|at| {
            let page = self.message_page_of(at);
            page < self.message_page || (page == self.message_page && self.message_page_typed())
        }) && !self
            .battle_anim
            .cues
            .iter()
            .any(|(offset, _, _)| self.message_page_of(*offset) <= self.message_page);
        if shown {
            self.play_music(2);
            self.play_sound(jingle);
            self.battle_anim.end_cue = None;
        }
    }
    /// Advances the battle menus' cursor blink (`$50:$784D`), restarting it
    /// when a menu opens or its cursor moves.
    pub fn tick_battle_cursor(&mut self) {
        let place = [
            usize::from(self.scene == Scene::Battle)
                | usize::from(self.scene == Scene::Inventory) << 1
                | self.item_choice << 2
                | self.item_side.map_or(0, |s| s + 1) << 16,
            self.menu_choice,
            self.active_index,
            usize::from(self.in_skill_menu) << 16 | self.skill_choice,
            usize::from(self.in_target_menu) << 16
                | usize::from(self.story.get(0xf7f0) != 0) << 17
                | self.target_choice,
            self.tactic_menu
                .map_or(usize::MAX, |t| usize::from(t.orders) << 16 | t.cursor),
        ];
        self.battle_cursor.advance(place);
    }
    pub fn tick_battle_animation(&mut self) {
        self.tick_battle_end_cue();
        if !self.battle_text_up() {
            if !self.battle_anim.queue.is_empty()
                || self.battle_anim.busy()
                || self.battle_anim.effect.is_some()
            {
                let cue = self.battle_anim.end_cue.take();
                self.battle_anim.clear();
                self.battle_anim.end_cue = cue;
            }
            return;
        }
        self.sync_message_page();
        self.tick_screen_state();
        let page = self.message_page;
        // A line's sound plays once its page is shown, one per frame.
        let cues = std::mem::take(&mut self.battle_anim.cues);
        let mut rest = vec![];
        let mut played = false;
        for (offset, sound, text) in cues {
            let Some(at) = self
                .battle_message
                .get(offset..)
                .and_then(|m| m.find(&text))
            else {
                continue;
            };
            let cue_page = self.message_page_of(offset + at);
            if cue_page < page {
                continue;
            }
            if !played && cue_page == page {
                self.play_sound(sound);
                played = true;
            } else {
                rest.push((offset, sound, text));
            }
        }
        self.battle_anim.cues = rest;
        // The sprite effect runs beside everything else, one frame a call.
        if let Some(effect) = self.battle_anim.effect {
            self.battle_anim.effect = effect.advance();
            if let Some(next) = self.battle_anim.effect {
                for &sound in next.sounds() {
                    self.play_sound(sound);
                }
            }
        }
        if self.battle_anim.hold > 0 {
            self.battle_anim.hold -= 1;
            return;
        }
        if self.battle_anim.busy() {
            if let Some(sound) = self.battle_anim.tick() {
                self.play_sound(sound);
            }
            return;
        }
        let queue = std::mem::take(&mut self.battle_anim.queue);
        let shown = self.message_shown_offset();
        let typed = self.message_page_typed();
        let mut rest = vec![];
        let mut next = None;
        let mut waiting = false;
        for hit in queue {
            let hit_page = self.message_page_of(hit.offset);
            if hit_page < page {
                continue;
            }
            // A hit waits for its line to be typed; later ones queue behind.
            if next.is_none() && !waiting && hit_page == page && (typed || hit.offset <= shown) {
                next = Some(hit.kind);
            } else {
                waiting |= hit_page == page;
                rest.push(hit);
            }
        }
        self.battle_anim.queue = rest;
        match next {
            Some(HitAnimation::Effect(recording)) => {
                let effect = SpellEffect::start(usize::from(recording));
                for &sound in effect.sounds() {
                    self.play_sound(sound);
                }
                self.battle_anim.effect = Some(effect);
                // Blaze's blink, for one, starts two frames after the effect
                // (frames 21 and 23 of the cartridge's round): one held frame,
                // then the next queued animation.
                self.battle_anim.hold = 1;
            }
            Some(kind) => self.battle_anim.start(kind),
            None => {}
        }
    }
    /// Queues one action's cast animation (entry 6): its sprite effect
    /// ([`Game::spell_effect`]) or palette effect, and the animations for the
    /// HP it took (`$52:$5AD4` runs per damaged target).
    /// Logs what the screen shows once the text reaches `offset`.
    pub(crate) fn record_screen(&mut self, offset: usize) {
        let state = ScreenState {
            offset,
            party: self.party.iter().map(|m| (m.hp, m.mp)).collect(),
            foes: (0..self.opponent_count())
                .map(|slot| self.opponent(slot).hp)
                .collect(),
        };
        self.battle_anim.screen.push(state);
        if self.battle_anim.screen.len() == 1 {
            self.battle_anim.screen_shown = 1;
        }
    }
    /// The values the battle screen draws: those the round's text has
    /// reached while it shows, else the current ones.
    pub fn screen_state(&self) -> Option<&ScreenState> {
        if !self.battle_text_up() {
            return None;
        }
        let shown = self.battle_anim.screen_shown.max(1);
        self.battle_anim.screen.get(shown - 1)
    }
    /// Battle text over the battle screen: a round's, or the closing pages
    /// of the last one.
    pub fn battle_text_up(&self) -> bool {
        self.scene == Scene::Message
            && (self.return_scene == Scene::Battle || self.battle_closing.is_some())
    }
    /// Applies the logged turns whose page is typed out and whose
    /// animations have run.
    fn tick_screen_state(&mut self) {
        let shown = self.message_shown_offset();
        let typed = self.message_page_typed();
        let page = self.message_page;
        while let Some(next) = self.battle_anim.screen.get(self.battle_anim.screen_shown) {
            let at = next.offset;
            let on = self.message_page_of(at);
            let held = self.battle_anim.busy()
                || self
                    .battle_anim
                    .queue
                    .iter()
                    .any(|hit| hit.offset <= at && self.message_page_of(hit.offset) >= page);
            if on > page || (on == page && at > shown && !typed) || held {
                break;
            }
            self.battle_anim.screen_shown += 1;
        }
    }
    /// Moves each turn's blinks and shakes to the end of its damage lines,
    /// in order: `$52:$7C76` starts a hit after its line (`$82`/`$83`) has
    /// printed. A turn's screen values change after its last hit, or once
    /// its text is out when nothing is hit.
    pub(crate) fn place_turn_hits(&mut self) {
        let text = self.battle_message.to_ascii_uppercase();
        let mut turns: Vec<usize> = self
            .battle_anim
            .screen
            .iter()
            .skip(1)
            .map(|s| s.offset)
            .collect();
        turns.dedup();
        for (k, &start) in turns.iter().enumerate() {
            let end = turns
                .get(k + 1)
                .copied()
                .unwrap_or(text.len())
                .min(text.len());
            let Some(turn) = text.get(start..end) else {
                continue;
            };
            // "takes/receives N damage pts!" (`$82`/`$83`), broken anywhere.
            let lines: Vec<usize> = turn
                .match_indices("PTS!")
                .filter(|(at, _)| {
                    turn[..*at]
                        .trim_end_matches(|c: char| c == ' ' || c.is_control())
                        .ends_with("DAMAGE")
                })
                .map(|(at, m)| start + at + m.len())
                .collect();
            let mut next = lines.iter();
            let mut last = None;
            for hit in self.battle_anim.queue.iter_mut().filter(|h| {
                h.offset == start && matches!(h.kind, HitAnimation::Blink(_) | HitAnimation::Shake)
            }) {
                if let Some(&at) = next.next() {
                    hit.offset = at;
                }
                last = Some(hit.offset);
            }
            let applies = last.unwrap_or(start + turn.trim_end().len());
            for state in self.battle_anim.screen.iter_mut().skip(1) {
                if state.offset == start {
                    state.offset = applies;
                }
            }
        }
    }
    pub(crate) fn queue_hit_animations(
        &mut self,
        skill: Option<usize>,
        enemy: bool,
        offset: usize,
        party_before: &[i32],
        foes_before: &[i32],
    ) {
        self.record_screen(offset);
        for (sound, text) in LINES.with(|l| std::mem::take(&mut *l.borrow_mut())) {
            self.battle_anim.cues.push((offset, sound, text));
        }
        if let Some(recording) = skill.and_then(|id| self.spell_effect(id, enemy, foes_before)) {
            self.battle_anim.queue.push(QueuedHit {
                offset,
                kind: HitAnimation::Effect(recording),
            });
        }
        if let Some(kind) = skill.and_then(|id| cast_animation(id, enemy)) {
            self.battle_anim.queue.push(QueuedHit { offset, kind });
        }
        let Some(skill) = skill.filter(|&id| animates(id)) else {
            return;
        };
        for (slot, &hp) in foes_before.iter().enumerate() {
            if slot < self.opponent_count() && self.opponent(slot).hp < hp {
                self.battle_anim.queue.push(QueuedHit {
                    offset,
                    kind: HitAnimation::Blink(slot),
                });
            }
        }
        // `$5F:$4C02` ends immediately for Surge (`$81`).
        if skill == 0x81 {
            return;
        }
        for (i, &hp) in party_before.iter().enumerate() {
            if self.party.get(i).is_some_and(|m| m.hp < hp) {
                self.battle_anim.queue.push(QueuedHit {
                    offset,
                    kind: HitAnimation::Shake,
                });
            }
        }
    }
    /// The hero's item turn (actor `$10`): `$53:$453C` runs it with skill
    /// `item + $AF` (`$52:$73A1` copies `DB77`/`DB78` to `DB89`/`DB8A`), and
    /// `$5F:$5630` starts the party-on-opponent effect `$56ED[skill]` when the
    /// target is an opponent (none on the party). The recordings are a party
    /// monster's: the hero's run shows the same sprites, a few frames one
    /// frame earlier or later.
    pub(crate) fn queue_hero_item_effect(&mut self, item: usize, slot: usize, offset: usize) {
        let count = self.opponent_count();
        if let Some(recording) = effect_recording(0xaf + item, false, false, count, 0, slot) {
            self.battle_anim.queue.push(QueuedHit {
                offset,
                kind: HitAnimation::Effect(recording),
            });
        }
    }
    /// The recorded effect for the action just taken. A party caster's
    /// `DB89` is its target; a group spell (`$x2`) restarts the effect at
    /// each opponent standing, in slot order (`$5F:$52F0`, `$5696`), so the
    /// last one's plays. An opponent's own-side skill lands on the first
    /// opponent it healed, or on itself.
    fn spell_effect(&self, skill: usize, enemy: bool, foes_before: &[i32]) -> Option<u16> {
        let mode = crate::data::SKILLS.get(skill).map_or(0, |s| s.target_mode);
        let on_opponents = mode >> 4 == 1;
        let count = self.opponent_count();
        if !enemy {
            let target = if on_opponents && mode & 0x0f == 2 {
                (0..count)
                    .rfind(|&slot| foes_before.get(slot).is_some_and(|&hp| hp > 0))
                    .unwrap_or(0)
            } else {
                self.current_opponent()
            };
            return effect_recording(skill, false, !on_opponents, count, 0, target);
        }
        let caster = self.current_opponent();
        let target = (0..count)
            .find(|&slot| {
                foes_before
                    .get(slot)
                    .is_some_and(|&hp| self.opponent(slot).hp > hp)
            })
            .unwrap_or(caster);
        effect_recording(skill, true, on_opponents, count, caster, target)
    }
    pub(crate) fn battle_hp_snapshot(&self) -> (Vec<i32>, Vec<i32>) {
        (
            self.party.iter().map(|m| m.hp).collect(),
            (0..self.opponent_count())
                .map(|slot| self.opponent(slot).hp)
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rom_skill_ranges() {
        assert!(animates(0x3a)); // Attack
        assert!(animates(0x00)); // Blaze
        assert!(animates(0x39)); // Chance
        assert!(!animates(0x2b)); // Heal
        assert!(!animates(0x84)); // TatsuCall uses the type-4 flash instead
        assert!(animates(0xdf));
        assert!(!animates(0xe0));
    }

    #[test]
    fn blink_and_shake_timing() {
        let mut a = BattleAnimation::default();
        a.start(HitAnimation::Blink(1));
        let (mut hidden, mut sounds) = (vec![], vec![]);
        for frame in 0..31 {
            hidden.push(a.hidden_slot().is_some());
            if let Some(sound) = a.tick() {
                sounds.push((frame, sound));
            }
        }
        // The first run plays the hit sound; the blink follows.
        assert_eq!(sounds, [(4, HIT_SOUND)]);
        assert!(!hidden[..10].iter().any(|&h| h));
        assert!(hidden[10..15].iter().all(|&h| h));
        assert!(!hidden[15..20].iter().any(|&h| h));
        assert!(hidden[20..25].iter().all(|&h| h));
        assert!(!a.busy());
        a.start(HitAnimation::Shake);
        for _ in 0..10 {
            a.tick();
        }
        assert_eq!(a.scroll_y(), 2);
    }

    #[test]
    fn cast_animations_follow_the_rom_tables() {
        use HitAnimation::*;
        for (skill, party, enemy) in [
            (0x39, Some(Invert), Some(Invert)), // Chance
            (0x3b, Some(Shake), None),          // TwinSlash: type 3 / 13
            (0x73, Some(Flash), Some(Flash)),   // Radiant
            (0x81, Some(Flash), Some(Flash)),   // Surge
            (0x82, Some(Darken), Some(Darken)), // UltraDown
            (0x84, Some(Flash), Some(Flash)),   // TatsuCall
            (0xa5, Some(Darken), Some(Darken)), // FilthZone
            (0x00, None, None),                 // Blaze: effect sprites
            (0x3a, None, None),                 // Attack
        ] {
            assert_eq!(cast_animation(skill, false), party, "{skill:#x}");
            assert_eq!(cast_animation(skill, true), enemy, "{skill:#x}");
        }
    }

    #[test]
    fn palette_animations_follow_their_tables() {
        let run = |kind| {
            let mut a = BattleAnimation::default();
            a.start(kind);
            let mut seen = vec![];
            while a.busy() {
                for _ in 0..5 {
                    a.tick();
                }
                seen.push(a.palette());
            }
            seen
        };
        let flash = run(HitAnimation::Flash);
        assert_eq!(flash.len(), 7);
        assert_eq!(flash[0], Some([0; 3]));
        assert_eq!(flash[1], Some([0xd2, 0xd2, 0xe2]));
        // `$506E`: $D2 (3,1,0,2) darkens to $E7, $FB, $FF, $FF.
        let dark = run(HitAnimation::Darken);
        assert_eq!(dark.len(), 16);
        assert_eq!(dark[0], Some([0xe7, 0xe7, 0xf7]));
        assert_eq!(dark[3], Some([0xff; 3]));
        assert_eq!(dark[13], Some([0xff; 3]));
        assert_eq!(dark[14], Some([0xd2, 0xd2, 0xe2]));
        let invert = run(HitAnimation::Invert);
        assert_eq!(invert.len(), 13);
        assert_eq!(invert[0], Some([0x2d, 0x2d, 0x1d]));
        assert_eq!(invert[11], Some([0xd2, 0xd2, 0xe2]));
    }

    #[test]
    fn battle_lines_play_their_sounds_when_shown() {
        use crate::audio::AudioEvent;
        let mut g = Game {
            scene: Scene::Message,
            return_scene: Scene::Battle,
            ..Game::default()
        };
        g.battle_anim.clear();
        let opening = crate::battle::rom_text(0x82, "SLIME", "3", "");
        let miss = crate::battle::rom_text(0xb8, "DRACKY", "", "");
        g.queue_hit_animations(None, false, 0, &[], &[]);
        g.battle_message = format!("{opening} {miss}");
        g.tick_battle_animation();
        assert_eq!(g.audio_events, [AudioEvent::Sound(0x6f)]);
        assert!(g.battle_anim.cues.is_empty());
        for _ in 0..100 {
            crate::battle::rom_text(0xb8, "DRACKY", "", "");
        }
        assert_eq!(LINES.with(|l| l.borrow().len()), 32);
        g.battle_anim.clear();
        // A cue on a later page waits for it.
        g.audio_events.clear();
        let collapse = crate::battle::rom_text(0xe3, "DRACKY", "", "");
        g.queue_hit_animations(None, false, 0, &[], &[]);
        g.battle_message = format!("{opening} {opening} {opening} {collapse}");
        g.tick_battle_animation();
        assert!(g.audio_events.is_empty());
        g.message_page = g.message_page_of(g.battle_message.find(&collapse).unwrap());
        assert!(g.message_page > 0);
        g.tick_battle_animation();
        assert_eq!(g.audio_events, [AudioEvent::Sound(0x9c)]);
    }
}
