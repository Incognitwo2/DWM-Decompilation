//! Integer translations checked against bounded execution of the original SM83 bytes.
//! Addresses and known limits are recorded in docs/ROM_RESEARCH.md.
#![forbid(unsafe_code)]
pub fn physical_damage(attack: i32, defense: i32, word: u16, rear: bool) -> i32 {
    let (attack, defense) = (attack.clamp(0, 65535), defense.clamp(0, 65535));
    let (low, high) = (i32::from(word & 255), i32::from(word >> 8));
    let base = if attack > defense / 2 {
        (attack - defense / 2) / 2
    } else {
        0
    };
    let mut damage;
    if attack <= defense / 2 {
        damage = low & 1;
    } else if base <= attack / 16 {
        damage = if attack / 16 == 0 {
            low & 1
        } else {
            i32::from(word) % (attack / 16)
        };
    } else {
        damage = base;
        let spread = base / 8;
        if spread > 0 {
            let delta = (i32::from(word) % (spread + 1)) / 2;
            if high & 15 != 0 {
                damage += if high & 8 != 0 { delta } else { -delta };
            }
        }
        let jitter = low & 3;
        if jitter != 0 {
            damage += if jitter & 1 != 0 { 1 } else { -1 };
        }
    }
    if rear {
        damage = damage * 8 / 10;
    }
    if damage == 0 { high & 1 } else { damage }
}
pub fn critical_hit(rate: u8, byte: u8) -> bool {
    byte < if rate < 3 { rate } else { 4 }
}
pub fn evil_slash_lands(helpless: bool, byte: u8) -> bool {
    helpless || byte >= 160
}
pub fn critical_damage(attack: i32, word: u16, quad: bool) -> i32 {
    let mut base = attack.clamp(0, 65535);
    if quad {
        base /= 2;
    }
    let span = base / 10;
    if span == 0 {
        return base;
    }
    let mut r = i32::from(word & 1023);
    if r > span {
        r = (r - 1) % span + 1;
    }
    i32::from(
        (if r & 1 != 0 {
            base - r / 2
        } else {
            base + r / 2
        }) as u16,
    )
}
pub fn physical_skill_attack(attack: i32, id: usize) -> i32 {
    match id {
        0x50 => attack / 2 + attack / 4,
        0x51 => attack / 2 + attack / 8,
        _ => attack,
    }
}
pub fn elemental_slash_damage(d: i32, rank: u8, weakened: bool) -> i32 {
    if weakened {
        return match rank {
            0 => d,
            1 => d * 85 / 100,
            2 => d / 2,
            _ => 0,
        };
    }
    match rank {
        0 => i32::from((d + d / 4 + d / 16) as u16),
        1 => i32::from((d + d / 8 + d / 32) as u16),
        2 => d / 2 + d / 4,
        _ => (d * 6 / 10) / 2,
    }
}
/// Elemental slashes `$52:$6298-$62DB` → `$6782`: a target under MagicWall
/// (`$DB05` bit 6) takes the `$683C` ladder, otherwise `$6862`.
pub fn physical_skill_damage(
    d: i32,
    id: usize,
    rank: u8,
    family_match: bool,
    metal: bool,
    magic_wall: bool,
) -> i32 {
    if id == 0x3b || id == 0x56 || ((0x49..=0x4e).contains(&id) && family_match) {
        return i32::from((d + d / 2) as u16);
    }
    match id {
        0x55 => d * 8 / 10,
        0x44..=0x47 => elemental_slash_damage(d, rank, magic_wall),
        0x48 if metal => i32::from((d + d / 2 + 1) as u16),
        _ => d,
    }
}
pub fn join_threshold(tier: u8, score: u16, caught: bool) -> u16 {
    if caught {
        match tier {
            1 | 2 => score / 4,
            3..=5 => score / 8,
            6 => score / 20,
            _ => score,
        }
    } else {
        match tier {
            1 => score.wrapping_mul(5),
            2 => score.wrapping_mul(2),
            4 => score / 2,
            5 => score / 5,
            6 => score / 16,
            _ => score,
        }
    }
}
pub fn join_succeeded(tier: u8, score: u16, caught: bool, first: u16, second: u16) -> bool {
    if tier == 0 {
        return true;
    }
    if tier >= 7 {
        return false;
    }
    join_threshold(tier, score, caught) >= first % 91 + 10 && second % 100 < 90
}
pub fn fed_join_score(score: u16, power: u16, bad: bool) -> u16 {
    score
        .wrapping_add(if bad { 5 } else { power })
        .min(if bad { 1024 } else { 1600 })
}
pub fn created_stat(base: u16, byte: u8) -> u16 {
    ((u32::from(base) * (205 + u32::from(byte) % 52)) >> 8) as u16
}
pub fn defense_down(base: i32, current: i32) -> i32 {
    if current <= 1 {
        current
    } else {
        (current - base / 2).max(0)
    }
}
pub fn defense_up(base: i32, current: i32, enemy: bool) -> i32 {
    let cap = base * if enemy { 2 } else { 4 };
    if current >= 999 || current >= cap {
        return current;
    }
    let sum = current + base / 2;
    if sum > 999 { 999 } else { sum.min(cap) }
}
pub fn agility_down(base: i32, current: i32) -> i32 {
    if current < 2 {
        return current;
    }
    let amount = base / 2 - i32::from(current == base / 2);
    (current - amount).max(1)
}
pub fn agility_up(base: i32, current: i32, enemy: bool) -> i32 {
    let cap = base * if enemy { 2 } else { 4 };
    if current >= 511 || current >= cap {
        return current;
    }
    let sum = current + base / 2;
    if sum >= 511 { 511 } else { sum.min(cap) }
}
pub fn physical_rider_lands(rank: u8, byte: u8, amplified: bool) -> bool {
    if rank >= 3 {
        return false;
    }
    if amplified {
        return rank == 0 || byte < if rank == 1 { 216 } else { 127 };
    }
    byte < match rank {
        0 => 191,
        1 => 127,
        _ => 63,
    }
}
/// The `$52:$67EC`-`$6839` rungs draw (`$6890`-`$68B4`) only when the
/// outcome depends on `$C899`; rank 0 (or 1), immune targets and focus
/// bypasses settle without a draw. Every drawing threshold lies in
/// `$3F..=$D8`, so the outcome is byte-dependent exactly when byte 0 lands
/// and byte `$FF` fails.
pub fn lazy_roll(draw: impl FnOnce() -> u8, lands: impl Fn(u8) -> bool) -> bool {
    let low = lands(0);
    if low == lands(0xff) {
        low
    } else {
        lands(draw())
    }
}
pub fn stat_debuff_lands(rank: u8, byte: u8, flags: u8, sure_hit: bool) -> bool {
    if rank >= 3 {
        return false;
    }
    if sure_hit || rank == 0 {
        return true;
    }
    let threshold = if flags & 0x40 != 0 {
        if rank == 1 { 191 } else { 102 }
    } else if flags & 0x80 != 0 {
        if rank == 1 { 256 } else { 191 }
    } else if rank == 1 {
        216
    } else {
        127
    };
    i32::from(byte) < threshold
}
#[allow(clippy::too_many_arguments)]
pub fn attack_lands(
    flags7: u8,
    flags8: u8,
    marks: u8,
    agility: i32,
    can_dodge: bool,
    side_step: bool,
    airborne: bool,
    word: u16,
) -> bool {
    if flags7 & 0x80 != 0 && airborne {
        return false;
    }
    let (low, high) = (word & 255, word >> 8);
    if flags7 & 2 != 0 && ((marks & 1 != 0 && low < 160) || (marks & 2 != 0 && high < 96)) {
        return false;
    }
    if flags8 & 0x80 == 0 || !can_dodge {
        return true;
    }
    if side_step && low & 1 == 0 {
        return false;
    }
    low >= if agility < 32 {
        2
    } else if agility < 448 {
        8
    } else {
        43
    }
}
pub fn turn_order_key(agility: u16, action: usize, word: u16) -> u16 {
    let agl = i32::from(agility).max(1);
    let span = 1 + agl / 4 + agl / 16;
    let mut r = i32::from(word & 1023);
    if r > span {
        r = (r - 1) % span + 1;
    }
    let mut key = agl - span + r;
    if action == 0x55 {
        key += 0x200;
    }
    if action == 0x56 {
        key = 0;
    }
    key = key.max(2);
    if matches!(action, 0x2a | 0x7f | 0x88 | 0x89 | 0x8c..=0x90 | 0xdc) {
        key += 0x600;
    } else if action == 0x55 {
        key += 0x200;
    } else if action == 0x56 {
        key = 1;
    }
    key as u16
}
/// `$58:$55C2`-`$565B`: the round's acting order from `(key, actor)` pairs in
/// slot order (at most eight). A bubble sort: pass `d` = 8 down to 1 visits
/// the pairs `(e, e+1)` for `e` below `d`, swapping both the keys (`$DB61`) and
/// the actors (`$DB4C`) unless the later key is lower, so equal keys trade
/// places on every comparison. The first pass's last pair reads one entry
/// past the cleared table: key `tail` at `$DB71` (no other code uses it) with
/// actor `$DB54` = `$FF`.
/// The order is copied to `$DB79` up to the first `$FF`.
/// The order's actor byte for the hero's item turn (`$58:$55B1`).
pub const HERO_ACTOR: u8 = 0x10;
pub fn round_order(keys: &[(u16, u8)], tail: u16) -> Vec<u8> {
    assert!(keys.len() <= 8);
    let mut key = [0u16; 9];
    let mut actor = [0xffu8; 9];
    for (k, &(value, who)) in keys.iter().enumerate() {
        key[k] = value;
        actor[k] = who;
    }
    key[8] = tail;
    for d in (1..=8).rev() {
        for e in 0..d {
            // `$2F45`: carry (no swap) when the later key is lower.
            if key[e + 1] >= key[e] {
                key.swap(e, e + 1);
                actor.swap(e, e + 1);
            }
        }
    }
    actor[..8]
        .iter()
        .take_while(|&&a| a != 0xff)
        .copied()
        .collect()
}
/// Tendency group order used by the per-slot battle arrays: physical
/// (`$DC44`), status (`$DC4C`), support (`$DC54`) and dodge/cry (`$DC5C`).
pub const TENDENCY_PHYSICAL: usize = 0;
pub const TENDENCY_STATUS: usize = 1;
pub const TENDENCY_SUPPORT: usize = 2;
pub const TENDENCY_EVASION: usize = 3;
/// `$DB42` round flags set by `$58:$5A40/$5BA1`.
pub const ROUND_FULL_FORCE: u8 = 0x01;
pub const ROUND_FEAR_GUARD: u8 = 0x02;
pub const ROUND_FOCUS: u8 = 0x04;
pub const ROUND_BLADE_GUARD: u8 = 0x08;
pub const ROUND_CELESTIAL: u8 = 0x10;
pub const ROUND_DODGE_COUNTER: u8 = 0x20;
pub const ROUND_BATTLE_CRY: u8 = 0x40;
pub const ROUND_EASY_DODGE: u8 = 0x80;
/// `$58:$5B25`: chance out of 256 for a tendency above neutral.
pub fn tendency_high_chance(value: u8) -> u8 {
    match value {
        0..=0x80 => 0,
        0x81..=0xa1 => 1,
        0xa2..=0xc2 => 2,
        0xc3..=0xe3 => 4,
        _ => 8,
    }
}
/// `$58:$5B63`: chance out of 256 for a tendency below neutral.
pub fn tendency_low_chance(value: u8) -> u8 {
    match value {
        0x80..=0xff => 0,
        0x60..=0x7f => 2,
        0x3f..=0x5f => 4,
        0x1e..=0x3e => 8,
        _ => 16,
    }
}
/// First pass `$58:$5A63–$5B62`: `(group, high_path, flag)` for an action.
pub fn tendency_first_pass(action: usize) -> Option<(usize, bool, u8)> {
    let (group, high, flag) = match action {
        0x12
        | 0x13
        | 0x15..=0x1a
        | 0x1c..=0x1d
        | 0x20
        | 0x21
        | 0x6a..=0x76
        | 0x78..=0x7d
        | 0x82
        | 0x91
        | 0x92 => (TENDENCY_STATUS, true, ROUND_FOCUS),
        0x2b..=0x31 | 0x33..=0x36 | 0x81 | 0x93..=0x95 => (TENDENCY_SUPPORT, true, ROUND_CELESTIAL),
        0x3a | 0x44..=0x4e | 0x50 | 0x51 | 0x55 | 0x67..=0x69 | 0xd6..=0xd8 => {
            (TENDENCY_PHYSICAL, true, ROUND_FULL_FORCE)
        }
        0x77 => (TENDENCY_EVASION, false, ROUND_EASY_DODGE),
        0x8c => (TENDENCY_SUPPORT, false, ROUND_DODGE_COUNTER),
        0x8d | 0x8e | 0x90 => (TENDENCY_PHYSICAL, false, ROUND_FEAR_GUARD),
        _ => return None,
    };
    Some((group, high, flag))
}
/// Second pass `$58:$5BC4–$5C0A`: battle cry or BladeD's status-row guard.
pub fn tendency_second_pass(action: usize) -> Option<(usize, bool, u8)> {
    match action {
        0x90 => Some((TENDENCY_STATUS, false, ROUND_BLADE_GUARD)),
        0..=0x11 | 0x3a | 0x44..=0x51 | 0x55..=0x69 | 0xd6..=0xd9 => {
            Some((TENDENCY_EVASION, true, ROUND_BATTLE_CRY))
        }
        _ => None,
    }
}
fn tendency_roll(rule: Option<(usize, bool, u8)>, tendencies: [u8; 4], byte: u8) -> u8 {
    let Some((group, high, flag)) = rule else {
        return 0;
    };
    let value = tendencies[group];
    let chance = if high {
        tendency_high_chance(value)
    } else {
        tendency_low_chance(value)
    };
    if byte < chance { flag } else { 0 }
}
/// Both command-time passes for one party slot. `held` is the actor's
/// `$DB06 & $0C` state and `forced_dodge` its `$DB07 & $0C` state; each pass
/// consumes its own RNG byte.
pub fn round_tendency_flags(
    action: usize,
    tendencies: [u8; 4],
    held: bool,
    forced_dodge: bool,
    first: u8,
    second: u8,
) -> u8 {
    if held {
        return 0;
    }
    if forced_dodge {
        return tendency_roll(
            Some((TENDENCY_EVASION, false, ROUND_EASY_DODGE)),
            tendencies,
            first,
        );
    }
    tendency_roll(tendency_first_pass(action), tendencies, first)
        | tendency_roll(tendency_second_pass(action), tendencies, second)
}
/// `$53:$59CF`: battle cry raises the computed damage by half.
pub fn battle_cry_damage(damage: i32) -> i32 {
    let d = damage.clamp(0, 0xffff) as u32;
    ((d + d / 2) & 0xffff) as i32
}
/// Guard type written to `$DB09` bits 0-2 by `$52:$4C81`: `action - $8C`
/// for Dodge/Defence/StrongD, and 4 for BladeD.
pub fn guard_type(action: usize) -> Option<u8> {
    match action {
        0x8d => Some(1),
        0x8e => Some(2),
        0x90 => Some(4),
        _ => None,
    }
}
/// `$53:$59EC–$5A42` for guard types 1..7: Defence/type 3 halve and StrongD
/// divides by ten when flags7 bit 0 is set; BladeD (type 4) halves bit-7
/// damage. A guard that applied is halved again by the target's fear flag.
pub fn guarded_damage(damage: i32, guard: u8, flags7: u8, fear: bool) -> i32 {
    let mut d = damage.clamp(0, 0xffff);
    let guard = guard & 7;
    if guard == 0 {
        return d;
    }
    if guard & 3 == 0 {
        if flags7 & 0x80 == 0 {
            return d;
        }
        d /= 2;
    } else {
        if flags7 & 1 == 0 {
            return d;
        }
        d = if guard & 1 != 0 { d / 2 } else { d / 10 };
    }
    if fear { d / 2 } else { d }
}
/// `$52:$6ECF`: a BladeD target answers a physical first hit with a counter.
pub fn blade_counter_applies(guard: u8, flags7: u8, first_hit: bool) -> bool {
    first_hit && guard & 4 != 0 && flags7 & 0x80 != 0
}
/// `$52:$7C19–$7C47`: the counter succeeds on an even RNG byte, or always
/// with the BladeD round flag, unless half the incoming damage is zero.
pub fn blade_counter_succeeds(damage: i32, byte: u8, fierce: bool) -> bool {
    damage.clamp(0, 0xffff) / 2 != 0 && (fierce || byte & 1 == 0)
}
/// `$53:$56E8–$5713`: an iron target ignores flags8-bit-2 actions. `$5844`
/// exempts HighJump (`$42`) only while its actor is not airborne
/// (`$DB06 & $0C`); the port resolves HighJump as its airborne landing strike.
pub fn iron_blocks(iron: u8, action: usize, flags8: u8, airborne: bool) -> bool {
    iron != 0 && flags8 & 4 != 0 && (action != 0x42 || airborne)
}
/// `$50:$6B2C–$6B5D`: an iron slot loses one count per round and skips its
/// turn, including the round in which Ironize wears off. Returns the new count
/// and whether it wore off.
pub fn iron_round(iron: u8) -> (u8, bool) {
    match iron {
        0 => (0, false),
        1 => (0, true),
        n => (n - 1, false),
    }
}
/// `$52:$5539` from the fire/ice breath handlers `$4932/$493C`.
pub fn barrier_damage(damage: i32, barrier: bool, action: usize) -> i32 {
    if barrier && (0x5c..=0x63).contains(&action) {
        damage / 2
    } else {
        damage
    }
}
/// `$53:$5919–$593E`: TwinHits doubles the handler damage of flags8-bit-5
/// actions and skips the critical path.
pub fn twin_hits_applies(twin: bool, flags8: u8) -> bool {
    twin && flags8 & 0x20 != 0
}
pub fn twin_hits_damage(damage: i32) -> i32 {
    ((damage.clamp(0, 0xffff) as u32 * 2) & 0xffff) as i32
}
/// Status checks `$52:$5C8F–$5EB4` select their resistance ladder per action:
/// `Some(true)` is `$6710` (MagicWall-aware), `Some(false)` is `$6749`, and
/// `None` is an action whose check has not been traced.
pub fn ailment_ladder(action: usize) -> Option<bool> {
    match action {
        0x15 | 0x17 | 0x18 | 0x1a | 0x1c | 0x1d | 0x20 | 0x21 | 0x73 | 0x75 | 0x76 | 0x79 => {
            Some(true)
        }
        0x16 | 0x19 | 0x6a | 0x6e | 0x72 | 0x7a => Some(false),
        _ => None,
    }
}
/// `$6710` (`resistant`) and `$6749` with the target's `$DB05` byte: bit 6
/// (MagicWall) picks `$680F`, bit 7 picks `$6802`/`$67EC`, otherwise `$67EC`
/// or `$6825`.
pub fn ailment_lands(resistant: bool, rank: u8, byte: u8, db05: u8) -> bool {
    if resistant {
        stat_debuff_lands(rank, byte, db05 & 0xc0, false)
    } else if db05 & 0x80 != 0 {
        stat_debuff_lands(rank, byte, 0, false)
    } else {
        rank < 3 && byte < [0xbf, 0x7f, 0x3f][rank as usize]
    }
}
/// `$52:$6756`: resistance scaling of handler damage by rank. `$DB05` bit 6
/// (MagicWall) selects `$684F`, bit 7 (EerieLite) `$6862`, otherwise `$683C`.
pub fn resist_scale(damage: i32, rank: u8, db05: u8) -> i32 {
    let x = damage.clamp(0, 0xffff) as u32;
    let r = |n: u32| (n & 0xffff) as i32;
    // `$1DE6` returns a 24-bit product; `$1E1E` keeps a 16-bit quotient.
    let pct = |n: u32, p: u32| r(n * p / 100);
    let three_quarter = |n: u32| r(n / 2 + n / 4);
    let tenths = |n: u32, t: u32| (n * t / 10) & 0xffff;
    match (db05 & 0x40 != 0, db05 & 0x80 != 0, rank.min(3)) {
        (true, _, 0) | (false, false, 0) => r(x),
        (true, _, 1) => three_quarter(x),
        (true, _, 2) => r(tenths(x, 8) / 2),
        (false, true, 0) => r(x + x / 4 + x / 16),
        (false, true, 1) => r(x + x / 8 + x / 32),
        (false, true, 2) => three_quarter(x),
        (false, true, _) => r(tenths(x, 6) / 2),
        (false, false, 1) => pct(x, 85),
        (false, false, 2) => r(x / 2),
        _ => 0,
    }
}
/// `$52:$6733`: Kamikaze's success ladder (`$680F`, `$6825`, `$6802`).
pub fn kamikaze_lands(rank: u8, byte: u8, db05: u8) -> bool {
    let limits: [u16; 4] = if db05 & 0x40 != 0 {
        [0xbf, 0x7f, 0x3f, 0]
    } else if db05 & 0x80 != 0 {
        [0x100, 0x100, 0xbf, 0]
    } else {
        [0x100, 0xbf, 0x66, 0]
    };
    u16::from(byte) < limits[rank.min(3) as usize]
}
/// `$52:$69B7` then `inc`: Ramming damage and its recoil use HP * 8 / 10 + 1.
pub fn ramming_damage(hp: i32) -> i32 {
    (((hp.clamp(0, 0xffff) as u32 * 8 / 10) & 0xffff) + 1) as i32
}
/// `$52:$6232`: Kamikaze takes the target to 1 HP in ordinary battles;
/// fixed, boss and link battles (`$DB73 != 0`) use (actor HP - 1) / 2.
pub fn kamikaze_damage(target_hp: i32, actor_hp: i32, special: bool) -> i32 {
    if special {
        ((actor_hp - 1) / 2).max(1)
    } else {
        (target_hp - 1).max(1)
    }
}
/// `$52:$6304` family: Smashlime, Sheldodge and Branching gain `$6979`
/// (x + x / 2) against Slime, Bug and Plant monsters respectively.
pub fn family_bonus(damage: i32) -> i32 {
    let x = damage.clamp(0, 0xffff);
    (x + x / 2) & 0xffff
}
/// RainSlash: the `$DD69` target index cuts later victims to 80/60/40%.
pub fn rain_slash_damage(damage: i32, index: u8) -> i32 {
    let x = damage.clamp(0, 0xffff) as u32;
    let tenths = |t: u32| ((x * t / 10) & 0xffff) as i32;
    match index {
        0 => x as i32,
        1 => tenths(8),
        2 => tenths(6),
        _ => tenths(8) / 2,
    }
}
/// `$52:$653E`: MegaMagic damage is 2 MP + 2 level, spread by
/// +/- (`$C89A:$C899` % base) with base = sum * 0.8 / 8 (`$69E1`, `$6B3F`);
/// the low random bit picks the sign. A zero base leaves the sum as is.
pub fn mega_magic_damage(mp: i32, level: i32, word: u16) -> i32 {
    let sum = ((mp.clamp(0, 0xffff) * 2 + level.clamp(0, 255) * 2) & 0xffff) as u32;
    let base = ((sum * 8 / 10) & 0xffff) / 2 / 4;
    if base == 0 {
        return sum as i32;
    }
    let spread = u32::from(word) % base;
    (if word & 1 != 0 {
        sum.wrapping_sub(spread)
    } else {
        sum + spread
    } & 0xffff) as i32
}
/// CallHelp/YellHelp strikes: level * 2 for the party, level * 1.5 for enemies.
pub fn help_strike_damage(level: i32, enemy: bool) -> i32 {
    if enemy { level + level / 2 } else { level * 2 }
}
/// `$52:$5D7A`: OddDance/RobMagic/RobDance take min(level / 4 + 5, MP).
pub fn mp_theft(level: i32, target_mp: i32) -> i32 {
    (level / 4 + 5).min(target_mp).max(0)
}
/// `$53:$670E`: Sacrifice spares rank 3, and rank 2 resists unless byte < $C0.
pub fn sacrifice_lands(rank: u8, byte: u8) -> bool {
    match rank {
        0 | 1 => true,
        2 => byte < 0xc0,
        _ => false,
    }
}
/// Chance (`$52:$4E8A` family): 0 echoes, 1 heals everyone, otherwise a
/// `$A0 + n` boss special. Fixed battles reroll the specials without
/// record byte 9 bit 1; enemies also reroll CALLHOROR and Smashed.
pub fn chance_outcome(
    n: u8,
    special_battle: bool,
    enemy: bool,
    flags9: impl Fn(usize) -> u8,
) -> Option<usize> {
    let id = match n & 0x0f {
        0 => 0xa9,
        1 => 0xa3,
        n => 0xa0 + usize::from(n),
    };
    if (special_battle && flags9(id) & 2 == 0) || (enemy && matches!(id, 0xa2 | 0xa4)) {
        None
    } else {
        Some(id)
    }
}
/// Landing checks of the debuff specials. `$5C51` sends actions below `$72` to
/// `$6749`, UltraDown (`$82`) to `$6733` and the rest (EerieLite) to `$6710`;
/// `$5D25` (OddDance/RobMagic/RobDance) lands outright for a focused caster
/// (`$6ADC`), then uses `$6710`, as do DanceShut (`$6692`), MouthShut (`$669E`)
/// and Ahhh (`$65E3`). SickLick's `$5DCC` has the same focus bypass, then `$6749`.
pub fn special_debuff_lands(id: usize, rank: u8, byte: u8, db05: u8, focus: bool) -> bool {
    match id {
        0x82 => kamikaze_lands(rank, byte, db05),
        // `$6ADC` never counts an immune (rank 3) target as focused.
        0x1a | 0x75 | 0x76 | 0x7a if focus && rank != 3 => true,
        0x7a => ailment_lands(false, rank, byte, db05),
        _ => ailment_lands(true, rank, byte, db05),
    }
}
/// UltraDown (`$53:$65C8`): half of `$DD72` (base DEF), at least 1
/// (`$66E1`), cut back to DEF - 1 when it would reach zero (`$66E8`).
pub fn ultra_down_cut(base: i32, defense: i32) -> i32 {
    let cut = (base.clamp(0, 0xffff) / 2).max(1);
    if defense - cut <= 0 {
        (defense - 1) & 0xffff
    } else {
        cut
    }
}
/// Dodge redirection (`$53:$5091`), transcribed slot for slot. Slots are
/// global (`0-2` party, `4-6` enemies). `byte`/`rand` are `$C899`/`$C89A`,
/// `counter` is the dodger's `$DB42` bit 5, and `valid` is `$5192`/`$2FA5`
/// (alive and not airborne). `None` is the failed dodge (message `$7F`).
pub fn dodge_redirect(
    dodger: u8,
    byte: u8,
    rand: u8,
    counter: bool,
    valid: impl Fn(u8) -> bool,
) -> Option<u8> {
    let c = dodger;
    let commit = |e: u8| valid(e).then_some(e);
    // `$5021`: dodger side slots 0, 1, then 2 unconditionally.
    let band_a = || {
        let flipped = if c & 4 == dodger & 4 { c ^ 4 } else { c };
        let e = (flipped & 4) ^ 4;
        [e, e + 1]
            .into_iter()
            .find(|&s| valid(s))
            .or_else(|| commit(e + 2))
    };
    // `$5048`: opposite side slot 0 or 2 by `rand` bit 1, the other, then 1.
    let band_b = || {
        let d = (c & 4) ^ 4;
        let e = (rand & 2) | d;
        [e, e ^ 2]
            .into_iter()
            .find(|&s| valid(s))
            .or_else(|| commit(d + 1))
    };
    // `$506B`: base + (1 or 2), then base - (2 or 1), then base.
    let band_c = || {
        let d = (rand & 1) + 1;
        let base = (c & 4) ^ 4;
        let second = base.wrapping_sub(d ^ 3);
        [base + d, second]
            .into_iter()
            .find(|&s| valid(s))
            .or_else(|| commit(base))
    };
    let fail = || if counter { band_a() } else { None };
    // `$5130`: a fresh band from the same byte.
    let retry = || {
        match byte {
            0..=0x54 => band_a(),
            0x55..=0xa9 => band_b(),
            _ => band_c(),
        }
        .or_else(fail)
    };
    let result = match byte {
        0..=0x32 => return fail(),
        0x33..=0x65 => band_a(),
        0x66..=0x98 => band_b(),
        0x99..=0xcb => band_c(),
        _ => {
            let side = c & 4;
            let mut d = rand & 1;
            match c & 3 {
                1 => {
                    let order = if d == 0 {
                        [c.wrapping_sub(1), c + 1]
                    } else {
                        [c + 1, c.wrapping_sub(1)]
                    };
                    match order.into_iter().find(|&s| valid(s)) {
                        Some(s) => Some(s),
                        None if d == 0 => return fail(),
                        None => return retry(),
                    }
                }
                low => {
                    d += 1;
                    let first = if low == 0 { d } else { low.wrapping_sub(d) } | side;
                    let mut other = d ^ 3;
                    if other == 3 {
                        other = 1;
                    }
                    match [first, other | side].into_iter().find(|&s| valid(s)) {
                        Some(s) => Some(s),
                        None => return retry(),
                    }
                }
            }
        }
    };
    result.or_else(fail)
}
/// Sacrifice on one target (`$53:$67B4`): `None` has no effect, `Some(hp)` is
/// an outright kill (message `$E9`), otherwise the damage dealt (`$82`). One
/// `$4E33` roll gives `byte` (rank-2 gate) and `rand` (kill gate).
pub fn sacrifice_outcome(rank: u8, byte: u8, rand: u8, hp: i32) -> Option<i32> {
    if !sacrifice_lands(rank, byte) {
        return None;
    }
    if rand < 0x7f {
        return Some(hp);
    }
    let left = (hp / 100).max(1);
    Some(if hp - left <= 0 { hp } else { hp - left })
}
/// `$52:$676C`: the breath ladder (breaths, RockThrow, BigBang, MegaMagic).
/// Bit 6 selects `$6879`, bit 7 `$6862` (as in `$6756`), otherwise `$684F`.
pub fn breath_scale(damage: i32, rank: u8, db05: u8) -> i32 {
    if db05 & 0x40 != 0 {
        let x = damage.clamp(0, 0xffff);
        match rank.min(3) {
            0 => (x / 2 + x / 4) & 0xffff,
            1 => x / 2,
            2 => x / 4,
            _ => 0,
        }
    } else if db05 & 0x80 != 0 {
        resist_scale(damage, rank, 0x80)
    } else {
        resist_scale(damage, rank, 0x40)
    }
}
/// Handler damage after resistance: `$676C` for the breath-ladder skills
/// (`$6506-$653A`, `$65AA`), `$6756` for spells (`$5BFF-$5C4D`).
pub fn skill_resist(id: usize, damage: i32, rank: u8, db05: u8) -> i32 {
    if matches!(id, 0x5b..=0x63 | 0x65 | 0x66) {
        breath_scale(damage, rank, db05)
    } else {
        resist_scale(damage, rank, db05)
    }
}
/// `$52:$679C`: skill power is the record minimum plus `$C899` modulo
/// (range + 1); a zero range adds nothing.
pub fn skill_power(min: i32, range: i32, byte: u8) -> i32 {
    let span = (range.clamp(0, 254) + 1) as u8;
    min + i32::from(if range <= 0 { 0 } else { byte % span })
}
/// `$53:$4AEB`: a sleeper wakes on its own turn when `$C899` is at most
/// `$60/$A0/$E0/$FF` for counter 3/2/1/0; otherwise the counter drops by one.
/// The turn is lost either way. Returns the new counter, or `None` on waking.
pub fn sleep_turn(counter: u8, byte: u8) -> Option<u8> {
    let limit = [0xff, 0xe0, 0xa0, 0x60][usize::from(counter.min(3))];
    if byte <= limit {
        None
    } else {
        Some(counter.min(3).saturating_sub(1))
    }
}
/// `$53:$5F29`: a hit from a skill with record byte 9 bit 3 wakes a sleeping
/// or confused target (`$DB02 & $90`) when `$C899` is below `$40` (enemy
/// target outside link play) or `$AA` (party target). Clears both (`& $63`).
pub fn hit_snaps_status(flags9: u8, enemy_target: bool, byte: u8) -> bool {
    flags9 & 8 != 0 && byte < if enemy_target { 0x40 } else { 0xaa }
}
/// `$50:$6B5E`: end-of-round poison. Normal poison (`$DB02` bit 0, `$E1`)
/// deals max HP/16, PoisonAir's (bit 1, `$E2`) max HP/6, at least 1. A share
/// of 10 (30) or more becomes 10 + word mod 6 (30 + word mod 11).
pub fn poison_damage(max_hp: i32, heavy: bool, word: u16) -> i32 {
    let (div, cap, spread) = if heavy { (6, 30, 11) } else { (16, 10, 6) };
    let share = (max_hp.clamp(0, 0xffff) / div).max(1);
    if share < cap {
        share
    } else {
        cap + i32::from(word % spread)
    }
}
/// What a curse does on the cursed monster's turn (`$53:$45CA`/`$4C50`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurseTurn {
    /// `$C899` >= `$40`: the curse stays quiet.
    Quiet,
    /// `$1A`: the turn is lost.
    Frozen,
    /// `$1B`: HP falls by max HP/6 (to no less than 0); the monster still
    /// acts unless that took it to 0. The message shows even for a loss of 0.
    /// `$4CE5` tests slot 0's HP (`$DBA3`, unindexed) instead of the cursed
    /// monster's, so with a fainted party lead nothing happens (`None`).
    Hp(Option<i32>),
    /// `$1C`: MP falls by max MP/6 (at most the MP left); the monster still
    /// acts. A loss of 0 is silent.
    Mp(i32),
    /// `$19`: the monster becomes confused and acts confused this turn.
    Confused,
}
pub fn curse_turn(
    byte: u8,
    byte2: u8,
    hp: i32,
    max_hp: i32,
    mp: i32,
    max_mp: i32,
    lead_hp: i32,
) -> CurseTurn {
    if byte >= 0x40 {
        return CurseTurn::Quiet;
    }
    match byte2 {
        0..0x40 => CurseTurn::Frozen,
        0x40..0x80 => CurseTurn::Hp((lead_hp != 0).then(|| (max_hp.clamp(0, 0xffff) / 6).min(hp))),
        0x80..0xc0 => CurseTurn::Mp((max_mp.clamp(0, 0xffff) / 6).min(mp)),
        _ => CurseTurn::Confused,
    }
}
/// Every ailment skill's landing check, as its handler runs it: the `$6710`
/// (`true`) or `$6749` (`false`) ladder on the skill's status rank.
pub fn ailment_check_ladder(id: usize) -> Option<bool> {
    ailment_ladder(id).or(match id {
        // PalsyAir `$65B5`, poisons `$65C9`, Curse `$65D5`, Beat/Defeat/
        // K.O.Dance via `$5C51` (actions below `$72`).
        0x6b | 0x6c | 0x6d | 0x6f | 0x12 | 0x13 | 0x71 => Some(false),
        // The riders' follow-ups (`$52:$7B31-$7BB7`) reuse the poison
        // (`$65C9`), Sleep (`$5C8F`) and PalsyAir (`$65B5`) checks.
        0x67..=0x69 => Some(false),
        // `$65E3`: actions below `$7C` use `$6710`, the rest `$6749`.
        0x78 | 0x7b => Some(true),
        0x7c | 0x7d => Some(false),
        _ => None,
    })
}
/// Whether ailment skill `id` lands on a target of `rank` (`$C899` = `byte`).
/// Sleep (`$5C8F`), StopSpell (`$5CBC`), Surround/SandStorm/Radiant
/// (`$5CDA`), PanicAll/PaniDance (`$5D05`) and NapAttack's follow-up ask
/// `$6ADC` first: a focused caster (`$DB42` bit 2) lands outright unless the
/// target is immune (rank 3). The other checks ignore focus.
pub fn ailment_check(id: usize, rank: u8, byte: u8, db05: u8, focus: bool) -> bool {
    if focus
        && rank != 3
        && matches!(
            id,
            0x15 | 0x16 | 0x6a | 0x68 | 0x17 | 0x18 | 0x72 | 0x73 | 0x19 | 0x6e
        )
    {
        return true;
    }
    match ailment_check_ladder(id) {
        Some(resistant) => ailment_lands(resistant, rank, byte, db05),
        None => false,
    }
}
/// `$53:$4BEB`: the action a confused monster takes instead of its own, from
/// `$4E33` rolls (`$C899`, `$C89A`). Bit 1 of the first byte picks HitAlly
/// (`$99`), bit 0 HitEnemy (`$9A`). Otherwise an opponent outside link play
/// takes `$9A + (byte2 & 7)`, rolling again for RUN (`$A1`) in a special
/// battle (`$DB73` != 0); the party (or link play) trips (`$9E`) below `$55`,
/// else hits itself (`$9B`) or is scared (`$9C`) by bit 0.
pub fn confused_action(mut roll: impl FnMut() -> (u8, u8), enemy: bool, special: bool) -> usize {
    loop {
        let (byte, byte2) = roll();
        if byte & 2 != 0 {
            return 0x99;
        }
        if byte & 1 != 0 {
            return 0x9a;
        }
        if enemy {
            let action = 0x9a + usize::from(byte2 & 7);
            if action == 0xa1 && special {
                continue;
            }
            return action;
        }
        return if byte2 < 0x55 {
            0x9e
        } else {
            0x9b + usize::from(byte2 & 1)
        };
    }
}
/// HitAlly (`$52:$4E8A`) misses below `$40`, HitEnemy (`$4EA4`) below `$C0`.
pub fn confused_strike_lands(action: usize, byte: u8) -> bool {
    byte >= if action == 0x99 { 0x40 } else { 0xc0 }
}
/// `$53:$5BC6`: the variant a party target (`$DB89` < 4) gets of a result
/// message shown with mode bit 3 (`$5469`/`$54AF`/`$54D2`/`$54EA`).
pub fn party_result_message(id: u8) -> u8 {
    match id {
        0x82 | 0xcc | 0x88 | 0x8a | 0x86 | 0x8e | 0x95 | 0xb0 | 0xb2 => id + 1,
        0xe8 => 0xe3,
        0xb5 => 0xd2,
        _ => id,
    }
}
/// `$53:$5C07`: the variant of a failure message shown with `$5469` (mode
/// `$88`), by the action (`$DB8A`) and whether the target is in the party.
pub fn failure_message(id: u8, action: u8, party: bool) -> u8 {
    match id {
        0xca | 0xc9 if party => {
            if action == 0x7d {
                0xc4
            } else {
                0xc7
            }
        }
        0xc3 if !party => 0xb8,
        0xb6 if party => 0xb7,
        0xb8 if party => match action {
            0x6b..=0x6d => 0xc3,
            0x6f => 0xc4,
            0x70 => 0xca,
            0x72..=0x74 => action + 0x53,
            _ => 0xb8,
        },
        _ => id,
    }
}

/// `$50:$6197`: each counted party member's share of the battle experience.
/// The 24-bit total is divided by the member count (`$1E1E`); three members
/// get one more point and a lone member one less (two divide exactly).
pub fn experience_share(total: u32, members: u8) -> u32 {
    let total = total & 0xff_ffff;
    if members == 0 {
        return 0;
    }
    let share = total / u32::from(members);
    match members {
        2 => share,
        3 => (share + 1) & 0xff_ffff,
        _ => share.wrapping_sub(1) & 0xff_ffff,
    }
}
/// `$50:$61FA`: a farm monster gets a sixteenth of the total.
pub fn farm_experience(total: u32) -> u32 {
    (total & 0xff_ffff) / 16
}
/// `$50:$57AD`: whether the party gets away. Round `$DB76` 0 (a surprise
/// opening) or 4+ always works; rounds 1-3 need `$C899` (`byte`) below `$40`,
/// `$80` or `$C0`. Failing that it still works when every living opponent is
/// held (`$58A6`) or the party's best level beats the opponents' best by more
/// than 4 (`$58D0`, each side's standing levels read from `DB9B` by
/// `$5900`); otherwise `$B9`, the way is blocked.
pub fn escape_succeeds(
    round: u8,
    byte: u8,
    foes_held: bool,
    party_level: i32,
    foe_level: i32,
) -> bool {
    let bar = match round {
        1 => 0x40,
        2 => 0x80,
        3 => 0xc0,
        _ => return true,
    };
    byte < bar || foes_held || foe_level + 4 < party_level
}
/// `$58A6`: an opponent is held while `$DB02 & $D0`, `$DB05 & $3F` or
/// `$DB07 & $C0` (Ironize) is set.
pub fn escape_holds(state: [u8; 8]) -> bool {
    state[0] & 0xd0 != 0 || state[3] & 0x3f != 0 || state[5] & 0xc0 != 0
}
/// `$58:$441B`: the party slot an opponent of AI class `class` (`$DD0B`)
/// targets, from each party slot's (alive, HP, DEF). Class 0 takes living
/// slot `C899 % count` (`$642C`). Class 2 first sorts the living slots by
/// HP/2 + DEF/2 (`$448A`): the lowest to the front (`$5CEF`, two comparisons
/// when two or more live) and, with three alive, the highest to the back
/// (`$5D86`); each comparison rolls, and a tie moves on a roll of `$80` or
/// more. Classes 1 and 2 then take list entry 0 for one monster, 0 or 1
/// (a roll of `$AA` or more) for two, and for three 0 below `$80`, else 1 or
/// 2 by a second roll against `$AA` (`$4436`).
pub fn enemy_target(
    class: u8,
    slots: [(bool, u16, u16); 3],
    mut roll: impl FnMut() -> u8,
) -> Option<usize> {
    let mut list: Vec<usize> = (0..3).filter(|&s| slots[s].0).collect();
    let n = list.len();
    if n == 0 {
        return None;
    }
    if class == 0 {
        return Some(list[usize::from(roll()) % n]);
    }
    if class == 2 && n >= 2 {
        // `$66E7` keeps the scores aligned with the living list, `$FFFF`
        // (a fainted slot) last.
        let mut score = [0xffff_u16; 3];
        for (k, &s) in list.iter().enumerate() {
            score[k] = (slots[s].1 >> 1).wrapping_add(slots[s].2 >> 1);
        }
        let mut best = 0;
        for e in 1..3 {
            let byte = roll();
            if score[e] < score[best] || score[e] == score[best] && byte >= 0x80 {
                best = e;
            }
        }
        list.swap(0, best);
        score.swap(0, best);
        if n == 3 {
            let mut best = 0;
            for e in 1..3 {
                let byte = roll();
                if score[e] > score[best] || score[e] == score[best] && byte >= 0x80 {
                    best = e;
                }
            }
            list.swap(2, best);
        }
    }
    let index = match n {
        1 => 0,
        2 => usize::from(roll() >= 0xaa),
        _ => {
            if roll() < 0x80 {
                0
            } else if roll() < 0xaa {
                1
            } else {
                2
            }
        }
    };
    Some(list[index])
}
/// `$50:$625B`: experience saturates at 9,999,999 (`$98967F`).
pub const EXPERIENCE_CAP: i64 = 9_999_999;
/// `$57:$7997`: the obedience bonus, 27 entries per tactic (CHARGE, MIXED,
/// CAUTIOUS, COMMAND), indexed by the physical, support and status buckets.
const OBEDIENCE: [u8; 108] = [
    25, 25, 25, 20, 20, 25, 25, 25, 25, 20, 15, 10, 20, 20, 20, 20, 15, 20, 5, 15, 10, 20, 10, 10,
    20, 5, 5, 20, 10, 5, 20, 5, 10, 15, 10, 5, 25, 20, 25, 25, 15, 20, 20, 20, 10, 25, 15, 10, 20,
    10, 20, 25, 15, 5, 20, 5, 5, 20, 5, 10, 5, 15, 5, 25, 20, 25, 25, 20, 20, 20, 10, 10, 25, 20,
    10, 15, 10, 10, 15, 25, 5, 20, 5, 5, 5, 5, 10, 5, 5, 5, 25, 15, 10, 25, 20, 10, 5, 5, 5, 25,
    20, 15, 20, 20, 25, 20, 25, 5,
];
/// The COMMAND tactic (`$DD03` = 3), which the port's per-monster orders use.
pub const TACTIC_COMMAND: usize = 3;
/// `$57:$6EDE-$6EEE` → `$7A5D`: whether a monster with wildness `wild`
/// (`$DC23`) ignores its order. `byte` is the refreshed `$C899` (`$7F2C`).
pub fn disobeys(wild: u8, tendencies: [u8; 4], tactic: usize, byte: u8) -> bool {
    if wild < 0x15 {
        return false;
    }
    if wild >= 0xf0 {
        return true;
    }
    let tenth = |v: u8| v / 10;
    // `$78D4`: the ordered group's tendency / 10 (none under COMMAND).
    let ordered = match tactic {
        TACTIC_COMMAND => 0,
        1 => tenth(tendencies[TENDENCY_STATUS]),
        2 => tenth(tendencies[TENDENCY_SUPPORT]),
        _ => tenth(tendencies[TENDENCY_PHYSICAL]),
    };
    // `$7905`: evasion / 10.
    let evasion = tenth(tendencies[TENDENCY_EVASION]);
    // `$791A`: three-level buckets of physical, support and status.
    let bucket = |v: u8, steps: [u8; 3]| match v {
        0xc0.. => steps[0],
        0x40.. => steps[1],
        _ => steps[2],
    };
    let index = bucket(tendencies[TENDENCY_PHYSICAL], [0, 9, 0x12])
        + bucket(tendencies[TENDENCY_SUPPORT], [0, 3, 6])
        + bucket(tendencies[TENDENCY_STATUS], [0, 1, 2]);
    let bonus = OBEDIENCE[usize::from(index) + tactic.min(3) * 27];
    // `$7A03`/`$7A16`: wildness / 4 plus a roll below its bucket.
    let span = match wild {
        0..0x20 => 5,
        0x20..0x40 => 7,
        0x40..0x60 => 9,
        0x60..0x90 => 11,
        0x90..0xc0 => 13,
        _ => 15,
    };
    let mut roll = byte & 0x3f;
    if roll >= span {
        loop {
            roll -= span;
            if roll == 0 {
                roll = span;
                break;
            }
            if roll < span {
                break;
            }
        }
    }
    let will = (wild / 4).wrapping_add(roll);
    let obedience = ordered.wrapping_add(evasion).wrapping_add(bonus);
    obedience < will
}
/// `$57:$7F5F`: what a disobedient monster does instead: Daze (`$98`) when no
/// physical, status or support tendency reaches `$3F`; Attack when physical
/// does and is not below the other two; otherwise Defence (`$8D`).
pub fn disobedient_action(tendencies: [u8; 4]) -> usize {
    let physical = tendencies[TENDENCY_PHYSICAL];
    let status = tendencies[TENDENCY_STATUS];
    let support = tendencies[TENDENCY_SUPPORT];
    if physical < 0x3f && status < 0x3f && support < 0x3f {
        0x98
    } else if physical >= 0x3f && physical >= status && physical >= support {
        0x3a
    } else {
        0x8d
    }
}
use crate::data::SKILLS;
// Bank `$57` action AI (`$57:$7129` onward). Action ids follow the skill
// table: Attack `$3A`, Defence `$8D`.
pub const AI_ATTACK: u8 = 0x3a;
pub const AI_DEFENCE: u8 = 0x8d;
/// `$DD03` = 2: the CAUTIOUS tactic, the only one that guards.
pub const TACTIC_CAUTIOUS: u8 = 2;
/// `$DD03` for opponents: battle setup (`$51:$428C`) fills it with `$FF`.
pub const TACTIC_NONE: u8 = 0xff;
/// `$DD0B`, the action AI class. `$51:$47A5` uses a party monster's INT word
/// (0 below 20, 1 below 179); `$51:$48A4` tests only the low byte of an
/// opponent's INT (0 below 21, 1 below 181). Class 2 otherwise.
pub fn ai_class(intelligence: u16, opponent: bool) -> u8 {
    let (value, low, high) = if opponent {
        (intelligence & 0xff, 0x15, 0xb5)
    } else {
        (intelligence, 0x14, 0xb3)
    };
    if value < low {
        0
    } else if value < high {
        1
    } else {
        2
    }
}
/// One battle slot as the action AI reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AiSlot {
    /// `$2FA5`: present and not fainted.
    pub alive: bool,
    /// In the battle at all (`$DD1B` not `$FF`), fainted or not.
    pub present: bool,
    /// `$DB8B` bit 4: the species can fly (record byte 4).
    pub flier: bool,
    /// `$DB8B` bit 0: a metal body (record byte 5).
    pub metal: bool,
    /// `$DA33` for the slot's species (`$DC3C`): 0 Slime .. 9 Boss.
    pub family: u8,
    /// The stored base DEF and AGL (`$57:$424A`, `$457D`) that caps a boost.
    pub base_defense: u16,
    pub base_agility: u16,
    /// `$DBA3`, `$DBB3`, `$DBC3`, `$DBE3`, `$DBF3`.
    pub hp: u16,
    pub max_hp: u16,
    pub mp: u16,
    pub attack: u16,
    pub defense: u16,
    /// `$DC03` and `$DBD3`.
    pub agility: u16,
    pub max_mp: u16,
    /// The slot's `$DB02..$DB09` state bytes.
    pub state: [u8; 8],
    /// `$DC65[slot*16]`: known skill ids, `$FF` for empty.
    pub skills: [u8; 8],
    /// Resistance ranks 1-27, packed into `$DD28 + 7·slot` by `$51:$4404`.
    pub ranks: [u8; 27],
}
impl Default for AiSlot {
    fn default() -> Self {
        Self {
            alive: false,
            present: false,
            flier: false,
            metal: false,
            family: 0,
            base_defense: 0,
            base_agility: 0,
            hp: 0,
            max_hp: 0,
            mp: 0,
            attack: 0,
            defense: 0,
            agility: 0,
            max_mp: 0,
            state: [0; 8],
            skills: [0xff; 8],
            ranks: [0; 27],
        }
    }
}
/// Everything `$57:$7129` reads for one actor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AiInput {
    /// ROM slot: 0-2 party, 4-6 opponents (`$DB88`).
    pub slot: usize,
    /// `$DD03[slot]`: 0 CHARGE, 1 MIXED, 2 CAUTIOUS, 3 COMMAND, `$FF` opponents.
    pub tactic: u8,
    pub class: u8,
    /// Physical, status, support, evasion (`$DC44`/`$DC4C`/`$DC54`/`$DC5C`).
    pub tendencies: [u8; 4],
    /// `$DC65`: up to eight skill ids, `$FF` for empty.
    pub skills: [u8; 8],
    /// `$DB76`, the round counter (0 in a surprise opening round).
    pub round: u8,
    /// `$DB00` (party) and `$DB01` (opponents) side flags.
    pub side_flags: [u8; 2],
    /// `$DB74`/`$DB75`: party and opponent counts.
    pub counts: [u8; 2],
    /// `$DB6B`, which the class-0 scan reads one entry past its table.
    pub stale: u8,
    /// `$DB73`: 0 an ordinary battle, 1 a fixed one, 2 the arena.
    pub battle_kind: u8,
    /// `$D9ED` ≥ `$15`: the turn's re-entry (`$53:$46A8`) rather than the
    /// command phase. A weak rank-3 group then never guards.
    pub reentry: bool,
    /// `$C8DA` = `$81`: the round came from the battle menu (`$50:$48BB`,
    /// `$4EB2`). Party slots then skip the powered-up and round-0 terms.
    pub menu: bool,
    /// `$DB50`-`$DB52`, added to the physical, status and support scores:
    /// `$2D` on the tactic's group for an obedient party slot (`$57:$6FBC`).
    pub group_bonus: [u8; 3],
    pub slots: [AiSlot; 8],
}
fn ai_group(id: u8) -> u8 {
    if id == 0xff || usize::from(id) >= SKILLS.len() {
        0
    } else {
        SKILLS[usize::from(id)].category >> 4
    }
}
fn ordinary_opponent(slot: usize) -> bool {
    slot >= 3
}
/// `$71B9`/`$72CE` and `$719B`: the physical, status and support scores.
fn ai_scores(input: &AiInput, word: &mut dyn FnMut() -> u16) -> [u8; 3] {
    let me = &input.slots[input.slot];
    let enemy = ordinary_opponent(input.slot);
    let mut score = |tendency: u8, bonus: u8| -> u8 {
        let roll = word();
        let divisor = if enemy {
            match tendency {
                0..0x32 => 30,
                0x32..0x64 => 25,
                0x64..0x96 => 20,
                _ => 10,
            }
        } else {
            10
        };
        // `$72CE`: bonus + tendency / 10, then the roll.
        bonus
            .wrapping_add(tendency / 10)
            .wrapping_add((roll % divisor) as u8)
    };
    let mut scores = [0u8; 3];
    // `$71C7`: only party slots 0-2 read `$DB50`.
    let physical = if input.slot < 3 {
        input.group_bonus[0]
    } else {
        0
    };
    scores[0] = score(input.tendencies[TENDENCY_PHYSICAL], physical);
    // `$7206`: a powered-up actor (`$DB03 & $0C`: TwinHits/ALLCHANGE;
    // `$DB06 & $33`: ChargeUP/SuckAir) leans physical, except party slots
    // 0-2 in a menu round (`$7202`).
    let menu_party = input.slot < 3 && input.menu;
    if !menu_party && (me.state[1] & 0x0c != 0 || me.state[4] & 0x33 != 0) {
        scores[0] = scores[0].wrapping_add(30);
    }
    scores[1] = score(input.tendencies[TENDENCY_STATUS], input.group_bonus[1]);
    scores[2] = score(input.tendencies[TENDENCY_SUPPORT], input.group_bonus[2]);
    // `$7267`: class 2 supports harder when an ally is below a sixth of its
    // max HP and the actor knows a heal.
    if input.class == 2 {
        let base = input.slot & 4;
        let count = usize::from(input.counts[base / 4]);
        let low = (base..base + count).filter(|&s| s < 8).any(|s| {
            let ally = &input.slots[s];
            ally.alive && ally.hp.wrapping_mul(6) < ally.max_hp
        });
        let heals = input
            .skills
            .iter()
            .take_while(|&&id| id != 0xff)
            .any(|&id| matches!(id, 0x2b..=0x2f | 0x93 | 0x94));
        if low && heals {
            scores[2] = scores[2].wrapping_add(30);
        }
    }
    // `$719B`: slots 0-3 skip it in a menu round (`$71A2`).
    if input.round == 0 && !(input.slot < 4 && input.menu) {
        scores[2] = scores[2].saturating_sub(30);
    }
    scores
}
/// `$7322`: groups 1-3 ranked by score (ties keep the earlier group). When
/// physical does not come first it gains 30, and only ranks 2 and 3 are
/// compared again.
fn ai_rank(scores: &mut [u8; 3]) -> [u8; 3] {
    let mut rank = [1u8, 2, 3];
    let mut best = scores[0];
    if scores[0] < scores[1] {
        best = scores[1];
        rank = [2, 1, 3];
    }
    if best < scores[2] {
        rank.swap(0, 2);
    }
    if rank[1] == 1 || rank[2] == 1 {
        scores[0] = scores[0].wrapping_add(30);
    }
    if scores[usize::from(rank[1] - 1)] < scores[usize::from(rank[2] - 1)] {
        rank.swap(1, 2);
    }
    rank
}
/// `$77B4`: CAUTIOUS guards when an opponent's ATK reaches half the actor's
/// HP plus DEF, or when the actor's ATK reaches no opponent's half max HP plus
/// DEF. Ordinary opponents and slots 3/7 never guard here.
fn ai_should_guard(input: &AiInput) -> bool {
    if input.slot & 3 == 3 || input.slot & 4 != 0 {
        return false;
    }
    let me = &input.slots[input.slot];
    let base = (input.slot ^ 4) & 4;
    let foes = || {
        (base..base + 3)
            .map(|s| &input.slots[s])
            .filter(|s| s.alive)
    };
    let mine = (me.hp >> 1).wrapping_add(me.defense >> 1);
    if foes().any(|f| f.attack >= mine) {
        return true;
    }
    foes().all(|f| me.attack < (f.max_hp >> 1).wrapping_add(f.defense >> 1))
}
/// `$58:$67BA`: the weight Attack must beat in the physical group. It starts
/// at 20 and gains 10 for each of 1, 1.5, 2 and 2.5 times the lowest living
/// opponent DEF that the actor's ATK reaches, 30 when powered up (`$DB03 &
/// $0C`, `$DB06 & $03`), and drops to 1 when every living opponent is
/// airborne (`$DB06 & $0C`), dodging (`$DB08` bit 5) or under BladeD
/// (`$DB09` bit 2).
pub fn ai_attack_weight(input: &AiInput) -> u8 {
    let me = &input.slots[input.slot];
    let base = (input.slot ^ 4) & 4;
    let lowest = (base..base + 3)
        .map(|s| {
            let f = &input.slots[s];
            if f.alive { f.defense } else { 0xffff }
        })
        .fold(0xffff_u16, |best, d| if d < best { d } else { best });
    // `$68DC`: the first two compare, then the third; ties keep the earlier.
    let mut weight = 20u8;
    let half = lowest >> 1;
    for need in [
        lowest,
        lowest.wrapping_add(half),
        lowest.wrapping_add(lowest),
        lowest.wrapping_add(lowest).wrapping_add(half),
    ] {
        if me.attack < need {
            break;
        }
        weight = weight.saturating_add(10);
    }
    if me.state[1] & 0x0c != 0 || me.state[4] & 0x03 != 0 {
        weight = weight.saturating_add(30);
    }
    let reachable = (base..base + 3).any(|s| {
        let f = &input.slots[s];
        f.alive && f.state[4] & 0x0c == 0 && f.state[6] & 0x20 == 0 && f.state[7] & 0x04 == 0
    });
    if reachable { weight } else { 1 }
}
/// `$45F2`: the usability script every group runs first. It rejects a skill
/// whose record MP byte exceeds the actor's MP, or one blocked by StopSpell,
/// DanceShut or MouthShut (record byte 7 bits 6/5/4), or a spell (`$83` or bit
/// 6) while the actor's side holds `$DB00/$DB01` bit 3.
pub fn ai_skill_usable(input: &AiInput, id: u8) -> bool {
    let s = SKILLS[usize::from(id)];
    let me = &input.slots[input.slot];
    let cost = (s.record_mp_cost & 0xff) as u16;
    if cost != 0 && me.mp < cost {
        return false;
    }
    let db03 = me.state[1];
    let blocked = (s.flags7 & 0x40 != 0 && db03 & 0x01 != 0)
        || (s.flags7 & 0x20 != 0 && db03 & 0x40 != 0)
        || (s.flags7 & 0x10 != 0 && db03 & 0x80 != 0);
    let seal = input.side_flags[usize::from(input.slot >= 4)] & 0x08 != 0;
    !blocked && !((id == 0x83 || s.flags7 & 0x40 != 0) && seal)
}
/// `$57:$7129`-`$7859`: the action an automatic actor picks, or `None` for a
/// party member under COMMAND, which keeps its order. `word` yields each
/// refreshed `$C899:$C89A` (`$7F2C`) in ROM order. The group scripts at
/// `$57:$4302` run through [`crate::ai_scripts`]; `native` may reject more
/// skills (ones the native engine cannot run).
pub fn ai_action(
    input: &AiInput,
    native: &dyn Fn(u8) -> bool,
    word: &mut dyn FnMut() -> u16,
) -> Option<u8> {
    let party = input.slot < 4;
    if party && input.slot != 3 && input.tactic == TACTIC_COMMAND as u8 {
        return None;
    }
    let mut scores = ai_scores(input, word);
    let rank = ai_rank(&mut scores);
    // `$DCFC..$DD02`: scores, ranks, then the rank cursor.
    let mut mem = [
        scores[0], scores[1], scores[2], rank[0], rank[1], rank[2], 3,
    ];
    let cautious = input.tactic == TACTIC_CAUTIOUS;
    let me = &input.slots[input.slot];
    let skill = |k: usize| input.skills[k];
    let guard_or_attack = || {
        if cautious && ai_should_guard(input) {
            AI_DEFENCE
        } else {
            AI_ATTACK
        }
    };
    let forced = || {
        // `$75A2`: confusion, HighJump's airborne half and LifeSong's second
        // turn fix the action.
        if me.state[0] & 0x10 != 0 {
            Some(AI_ATTACK)
        } else if me.state[4] & 0x04 != 0 {
            Some(0x42)
        } else if me.state[5] & 0x10 != 0 {
            Some(0x95)
        } else {
            None
        }
    };
    if input.class == 0 {
        if let Some(action) = forced() {
            return Some(action);
        }
        // `$76DF`: a random 1..8 for each skill of the ranked group, plus
        // Attack (physical) or Defence (anything else) unless it is status.
        loop {
            let group = mem[usize::from(mem[6])];
            let mut table = [0u8; 11];
            table[10] = input.stale;
            let mut found = 0;
            for (entry, &id) in table.iter_mut().zip(&input.skills) {
                if ai_group(id) == group {
                    *entry = (word() & 7) as u8 + 1;
                    found += 1;
                }
            }
            let high = (word() >> 8) as u8;
            if group != 2 {
                table[if group == 1 { 8 } else { 9 }] = (high & 7) + 1;
                found += 1;
            }
            if found == 0 {
                mem[6] += 1;
                continue;
            }
            let Some(first) = table[..10].iter().position(|&v| v != 0) else {
                return Some(AI_ATTACK);
            };
            let (mut best, mut pick) = (table[first], first);
            for (k, &v) in table.iter().enumerate().skip(first + 1) {
                if v >= best {
                    best = v;
                    pick = k;
                }
            }
            return Some(match pick {
                8 => AI_ATTACK,
                9.. => {
                    if cautious {
                        AI_DEFENCE
                    } else {
                        AI_ATTACK
                    }
                }
                _ => skill(pick),
            });
        }
    }
    let mut weights = [0u8; 8];
    loop {
        // `$73B9`: choose the group for the rank cursor.
        let cursor = mem[6];
        let group = match cursor {
            6.. => return Some(AI_ATTACK),
            // `$73F1`: under re-entry (`$73FF`) a rank-3 first group attacks.
            4 => match mem[3] {
                1 => return Some(AI_ATTACK),
                3 if input.reentry => return Some(AI_ATTACK),
                3 if cautious => return Some(guard_or_attack()),
                _ => mem[4],
            },
            5 if mem[4] == 1 => return Some(AI_ATTACK),
            _ => mem[usize::from(cursor)],
        };
        // `$7529`: each skill's record weight plus a 0..15 roll, saturating.
        for (k, w) in weights.iter_mut().enumerate() {
            if skill(k) == 0xff {
                continue;
            }
            *w = w.saturating_add(SKILLS[usize::from(skill(k))].ai_weight);
            *w = w.saturating_add((word() % 16) as u8);
        }
        // `$7439`: other groups drop out; the group scripts may reject.
        let mut scratch = crate::ai_scripts::Scratch::default();
        for k in 0..8 {
            let g = ai_group(skill(k));
            if g == 0 {
                weights[k..].fill(0);
                break;
            }
            if g != group {
                weights[k] = 0;
                continue;
            }
            // `$78A2`: a rejected skill drops out; otherwise bonus − penalty
            // (0 on underflow) is added with 8-bit wrap.
            match crate::ai_scripts::run(input, group, skill(k), &mut scratch) {
                Some(adjust) if native(skill(k)) => weights[k] = weights[k].wrapping_add(adjust),
                _ => weights[k] = 0,
            }
        }
        if let Some(action) = forced() {
            return Some(action);
        }
        // `$75D0`: the heaviest skill; each tie flips a coin.
        let mut best = 0u8;
        let mut pick = 0usize;
        for (k, &w) in weights.iter().enumerate() {
            if best == 0 {
                best = w;
                pick = k;
            } else if w == best {
                if word() & 1 != 0 {
                    pick = k;
                }
            } else if w > best {
                best = w;
                pick = k;
            }
        }
        if best == 0 {
            mem[6] += 1;
            continue;
        }
        let at = usize::from(mem[6]);
        return Some(match mem[at] {
            1 => {
                if ai_attack_weight(input) >= best || skill(pick) == 0xff {
                    AI_ATTACK
                } else {
                    skill(pick)
                }
            }
            2 => skill(pick),
            _ if best >= 0x14 => skill(pick),
            // `$7614`: re-entry moves on without the guard check.
            _ if !cautious || input.reentry => {
                mem[6] += 1;
                continue;
            }
            _ => guard_or_attack(),
        });
    }
}

/// `$58:$6379`: Massacre's target slot (0-7) from `C899`/`C89A` as they
/// stand, without a draw: `C899 & 7` if it stands (`$2FA5`), else
/// `C89A & 7`, then `(C89A & 7 | C899) & 7` (c), `c | C89A`, `C89A + c`,
/// and last the slots below `C89A` counting down.
pub fn massacre_slot(state: u16, alive: impl Fn(u8) -> bool) -> u8 {
    let (c899, mut b) = ((state >> 8) as u8, state as u8);
    if alive(c899 & 7) {
        return c899 & 7;
    }
    if alive(b & 7) {
        return b & 7;
    }
    let c = ((b & 7) | c899) & 7;
    for slot in [c, (c | b) & 7, b.wrapping_add(c) & 7] {
        if alive(slot) {
            return slot;
        }
    }
    for _ in 0..8 {
        b = b.wrapping_sub(1);
        if alive(b & 7) {
            return b & 7;
        }
    }
    0
}

/// `$50:$59B6`: the escape training rows (physical, status, support,
/// evasion), four by level and four more when evasion is `$97` or more.
const ESCAPE_TRAINING: [[i8; 4]; 8] = [
    [-4, 0, 0, -10],
    [-3, 0, 0, -5],
    [-2, 0, 0, -3],
    [-1, 0, 0, -2],
    [-8, 0, 0, -15],
    [-6, 0, 0, -10],
    [-4, 0, 0, -5],
    [-2, 0, 0, -3],
];
/// `$50:$590C`: a successful escape (`$5808`) moves each standing party
/// member's four tendencies (`$DC44`/`$DC4C`/`$DC54`/`$DC5C`) by the row
/// `$DB9B` (its level) picks: 0 below 10, 1 below 20, 2 below 30, else 3,
/// plus 4 when evasion (`$DC5C`) is `$97` or more. `$599F` saturates at 0
/// and `$FF`.
pub fn escape_training(tendencies: [u8; 4], level: i32) -> [u8; 4] {
    let band = match level {
        ..10 => 0,
        10..20 => 1,
        20..30 => 2,
        _ => 3,
    };
    let row = ESCAPE_TRAINING[band
        + if tendencies[TENDENCY_EVASION] >= 0x97 {
            4
        } else {
            0
        }];
    let mut out = tendencies;
    for (value, delta) in out.iter_mut().zip(row) {
        *value = value.saturating_add_signed(delta);
    }
    out
}
