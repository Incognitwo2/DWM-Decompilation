//! Battle hit animations: bank `$5F` entry 4 (`$4A60`, start) and entry 5
//! (`$4B1B`, tick).
//!
//! The ROM starts an animation from `$52:$5AD4` only when the damage word
//! `DB56/DB57` is nonzero. Entry 4 accepts the skill ID in `DB8A` from the
//! ranges in [`animates`] and selects type 2 (blink the target portrait) for
//! enemy slots or type 3 (shake the screen) for party slots. Entry 5 advances
//! one phase every fifth call (`DA34`); the battle loop waits until `DA82`
//! reports completion. Type 4 (`$4C4A`, a BG palette flash for skills
//! `$84..=$87`) and types 5..13 are not translated.
#![forbid(unsafe_code)]

use crate::game::{Game, Scene, upper};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitAnimation {
    /// Type 2 (`$5F:$4B6A`): hide, show, hide, show the enemy portrait.
    Blink(usize),
    /// Type 3 (`$5F:$4C02`): SCY 2, 0, 2, then 0.
    Shake,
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
    pub fn busy(&self) -> bool {
        self.active.is_some()
    }
    pub fn clear(&mut self) {
        *self = Self::default();
    }
    fn start(&mut self, kind: HitAnimation) {
        self.active = Some(kind);
        self.phase = 0;
        self.divider = 0;
    }
    /// One entry-5 call. Phase 1 is the first visible change, applied on
    /// the fifth call. The blink table (`$4B9B`) has five steps and the
    /// shake table (`$4C0D`) four; the last step reports completion.
    fn tick(&mut self) {
        let Some(kind) = self.active else {
            return;
        };
        self.divider += 1;
        if self.divider < 5 {
            return;
        }
        self.divider = 0;
        self.phase += 1;
        let steps = match kind {
            HitAnimation::Blink(_) => 5,
            HitAnimation::Shake => 4,
        };
        if self.phase >= steps {
            self.active = None;
            self.phase = 0;
        }
    }
}

/// Starting byte offset of each wrapped message line, matching
/// [`Game::message_lines`].
fn line_starts(message: &str) -> Vec<usize> {
    let text = upper(message);
    let mut starts = vec![];
    let mut at = 0;
    while at < text.len() {
        starts.push(at);
        let remaining = &text[at..];
        let mut split = remaining
            .chars()
            .take(18)
            .map(char::len_utf8)
            .sum::<usize>();
        if split < remaining.len()
            && remaining.as_bytes()[split] != b' '
            && let Some(space) = remaining[..split].rfind(' ')
            && space > 0
        {
            split = space;
        }
        at += split;
        at += text[at..].len() - text[at..].trim_start_matches(' ').len();
    }
    starts
}

impl Game {
    fn message_page_of(&self, offset: usize) -> usize {
        let starts = line_starts(&self.battle_message);
        let line = starts.iter().rposition(|&s| s <= offset).unwrap_or(0);
        line / 3
    }
    /// Called once per frame. Starts queued animations when their message
    /// page is visible and advances the active one.
    pub fn tick_battle_animation(&mut self) {
        if self.scene != Scene::Message || self.return_scene != Scene::Battle {
            if !self.battle_anim.queue.is_empty() || self.battle_anim.busy() {
                self.battle_anim.clear();
            }
            return;
        }
        if self.battle_anim.busy() {
            self.battle_anim.tick();
            return;
        }
        self.sync_message_page();
        let page = self.message_page;
        let queue = std::mem::take(&mut self.battle_anim.queue);
        let mut rest = vec![];
        let mut next = None;
        for hit in queue {
            let hit_page = self.message_page_of(hit.offset);
            if hit_page < page {
                continue;
            }
            if next.is_none() && hit_page == page {
                next = Some(hit.kind);
            } else {
                rest.push(hit);
            }
        }
        self.battle_anim.queue = rest;
        if let Some(kind) = next {
            self.battle_anim.start(kind);
        }
    }
    /// Queues animations for the HP lost by one action (`$52:$5AD4` runs
    /// per damaged target).
    pub(crate) fn queue_hit_animations(
        &mut self,
        skill: Option<usize>,
        offset: usize,
        party_before: &[i32],
        foes_before: &[i32],
    ) {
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
        let mut hidden = vec![];
        for _ in 0..26 {
            hidden.push(a.hidden_slot().is_some());
            a.tick();
        }
        assert!(!hidden[..5].iter().any(|&h| h));
        assert!(hidden[5..10].iter().all(|&h| h));
        assert!(!hidden[10..15].iter().any(|&h| h));
        assert!(hidden[15..20].iter().all(|&h| h));
        assert!(!a.busy());
        a.start(HitAnimation::Shake);
        for _ in 0..5 {
            a.tick();
        }
        assert_eq!(a.scroll_y(), 2);
    }

    #[test]
    fn line_starts_match_message_lines() {
        let message = "SLIME ATTACKS! TERRY'S DRAKSLIME TAKES 4 DAMAGE. DRACKY IS DEFEATED.";
        let g = Game {
            battle_message: message.into(),
            ..Game::default()
        };
        let lines = g.message_lines();
        let starts = line_starts(message);
        assert_eq!(starts.len(), lines.len());
        for (start, line) in starts.iter().zip(&lines) {
            assert!(upper(message)[*start..].starts_with(line.as_str()));
        }
    }
}
