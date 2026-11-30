//! HighJump's airborne half (`$52:$46CF`) and the per-round state aging at
//! `$50:$6ABC`.
mod common;
use common::*;
use dwm_port::{combat_rules as rules, game::*, rng::Rng};

fn jump_game() -> (Game, TestDir) {
    let (mut g, dir) = new_game();
    g.enter_dungeon();
    g.start_battle(Some(2), false);
    g.enemy_hp = 999;
    g.party[0].stats.hp = 999;
    g.party[0].hp = 999;
    g.party[0].stats.mp = 99;
    g.party[0].mp = 20;
    g.party[0].learned_skills[0] = 0x42;
    (g, dir)
}

#[test]
fn round_aging_follows_the_rom_slot_walk() {
    let mut w = Wards {
        guard: 4,
        cover: 2,
        iron: 2,
        twin: true,
        states: ST_AIRBORNE
            | ST_SIDE_STEP
            | ST_DODGE
            | ST_BESERK
            | ST_IMITATE
            | ST_SUCK_ALL
            | ST_TRANSFORMED
            | ST_ULTRA_DOWN,
        ..Wards::default()
    };
    w.age_round();
    assert_eq!((w.guard, w.cover, w.iron, w.twin), (0, 0, 2, true));
    assert_eq!(
        w.states,
        ST_LANDING | ST_SIDE_STEP | ST_TRANSFORMED | ST_ULTRA_DOWN
    );
    assert!(w.airborne(), "$0C ages to $04, still bit 2");
    w.age_round();
    assert!(!w.airborne(), "$04 ages to 0");
}

#[test]
fn party_high_jump_takes_two_rounds_and_lands_harder() {
    let (mut g, _dir) = jump_game();
    g.submit_battle_action(PlannedAction {
        kind: ActionKind::Skill,
        id: 0x42,
        target: 0,
    });
    let jump = g.battle_message.clone();
    assert!(jump.contains("FLIES HIGH IN THE SKY"), "{jump}");
    assert!(g.party[0].wards.has(ST_AIRBORNE));
    assert_eq!(g.party[0].mp, 15, "the jump pays the MP");
    assert_eq!(g.enemy_hp, 999, "the jump deals no damage");
    dismiss(&mut g);
    assert!(g.in_battle());

    // Whatever was ordered, the next turn is the landing (`$57:$75A2`).
    g.submit_battle_action(PlannedAction {
        kind: ActionKind::Fight,
        id: 255,
        target: 0,
    });
    let land = g.battle_message.clone();
    assert!(land.contains("DIVES DOWN WITH FORCE"), "{land}");
    assert!(!land.contains("FLIES HIGH"), "{land}");
    assert!(!g.party[0].wards.airborne());
    assert_eq!(g.party[0].mp, 15, "landing costs nothing");
}

#[test]
fn strikes_cannot_reach_an_airborne_target() {
    let (mut g, _dir) = jump_game();
    g.party[0].wards.states |= ST_AIRBORNE;
    for _ in 0..50 {
        let hit = g.enemy_physical_hit(0, 0x3a);
        assert!(hit.unreached && hit.dodged && hit.damage == 0);
        assert!(g.enemy_counter_text(0, hit).contains("DOESN'T REACH"));
    }
    g.enemy_wards.states |= ST_LANDING;
    assert!(g.party_physical_hit(0, 0x3a).unreached);
    g.party[0].wards.states = 0;
    assert!(!g.enemy_physical_hit(0, 0x3a).unreached);
}

#[test]
fn airborne_opponent_is_forced_to_land() {
    let (mut g, _dir) = jump_game();
    g.enemy_wards.states |= ST_AIRBORNE;
    assert_eq!(g.choose_enemy_skill(), Some(0x42));
}

#[test]
fn landing_scales_the_ordinary_strike_by_half_again() {
    let mut compared = 0;
    for seed in 1..400 {
        let (mut g, _dir) = jump_game();
        g.enemy_wards.guard = 0;
        g.rng = Rng::seeded(seed);
        let attack = g.party_physical_hit(0, 0x3a);
        // Attack draws step, accuracy, critical gate and damage words;
        // HighJump has no critical gate (flags8 bit 4), so one word ahead
        // its damage roll reads the same word.
        g.rng = Rng::seeded(seed);
        g.rng.word();
        let landing = g.party_physical_hit(0, 0x42);
        if attack.critical || attack.damage == 0 || landing.damage == 0 {
            continue;
        }
        assert_eq!(
            landing.damage,
            rules::family_bonus(attack.damage),
            "seed {seed}"
        );
        compared += 1;
    }
    assert!(compared > 50, "{compared}");
}
