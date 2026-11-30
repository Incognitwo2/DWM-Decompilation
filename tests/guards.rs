mod common;
use common::*;
use dwm_port::{battle, combat_rules as rules, data::ENEMIES, game::*, rng::Rng};

fn guarded_party_game(guard: u8) -> (Game, TestDir) {
    let (mut g, dir) = new_game();
    g.enter_dungeon();
    let strong = ENEMIES
        .iter()
        .position(|r| r.stats.attack >= 150 && r.stats.hp > 0)
        .unwrap();
    g.start_battle(Some(strong), false);
    g.party[0].stats.hp = 999;
    g.party[0].hp = 999;
    g.party[0].stats.defense = 0;
    g.party[0].battle_defense = 0;
    g.party[0].wards.guard = guard;
    (g, dir)
}

fn enemy_hits(guard: u8, seed: u32) -> Vec<PhysicalHit> {
    let (mut g, _dir) = guarded_party_game(guard);
    g.rng = Rng::seeded(seed);
    (0..200).map(|_| g.enemy_physical_hit(0, 0x3a)).collect()
}

/// Guard announcements `$28`, `$54` and `$55` (`$58:$5806`).
fn guard_line(text: &str) -> bool {
    text.contains("DEFENDS ITSELF") || text.contains("PREPARES")
}

#[test]
fn guard_skills_are_guards_not_defense_debuffs() {
    assert!(!battle::is_stat_skill(0x8d));
    assert!(battle::is_stat_skill(0x1d));
    for id in [0x8d, 0x8e, 0x90] {
        assert!(battle::battle_skill_supported(id), "{id:#x}");
        let (mut g, _dir) = guarded_party_game(0);
        g.party[0].mp = 99;
        g.party[0].stats.defense = 40;
        g.party[0].battle_defense = 40;
        g.resolving_round = true;
        g.use_skill(id, 0, false);
        assert_eq!(g.party[0].wards.guard, rules::guard_type(id).unwrap());
        assert_eq!(g.party[0].battle_defense, 40, "{id:#x} must not lower DEF");
        assert!(guard_line(&g.battle_message));
    }
}

#[test]
fn defence_and_strongd_reduce_enemy_hits() {
    let open = enemy_hits(0, 9);
    let defence = enemy_hits(1, 9);
    let strong = enemy_hits(2, 9);
    for ((o, d), s) in open.iter().zip(&defence).zip(&strong) {
        assert_eq!(d.damage, o.damage / 2);
        assert_eq!(s.damage, o.damage / 10);
        assert!(d.counter.is_none() && s.counter.is_none());
    }
    assert!(open.iter().any(|h| h.damage >= 10));
}

#[test]
fn blade_guard_counters_physical_hits_and_halves_them() {
    let (mut g, _dir) = guarded_party_game(4);
    g.party[0].stats.attack = 300;
    let (mut countered, mut failed) = (false, false);
    for seed in 0..200 {
        g.rng = Rng::seeded(seed);
        g.enemy_hp = 999;
        let hit = g.enemy_physical_hit(0, 0x3a);
        match hit.counter {
            Some(0) => {
                failed = true;
                assert_eq!(g.enemy_hp, 999);
                assert!(g.enemy_counter_text(0, hit).contains("CAN'T COUNTERATTACK"));
            }
            Some(back) => {
                countered = true;
                assert_eq!(g.enemy_hp, 999 - back);
                assert!(hit.damage <= back / 2 + 1 || hit.critical);
                assert!(g.enemy_counter_text(0, hit).contains("COUNTERATTACKS"));
            }
            // `$52:$6ECF` runs after the hit lands: a miss is not answered.
            None => assert!(hit.damage == 0 && !hit.critical, "BladeD must answer a hit"),
        }
    }
    assert!(countered && failed);
    // The BladeD round flag makes every eligible counter succeed.
    g.party_round_flags[0] = rules::ROUND_BLADE_GUARD;
    for seed in 0..50 {
        g.rng = Rng::seeded(seed);
        g.enemy_hp = 999;
        let hit = g.enemy_physical_hit(0, 0x3a);
        if hit.counter.is_some_and(|n| n > 0) {
            assert!(g.enemy_counter_text(0, hit).contains("COUNTERS FIERCELY"));
        } else {
            assert_eq!(hit.counter, Some(0));
        }
    }
    // Later multi-hit passes are not countered.
    g.strike_pass = 1;
    assert!(g.enemy_physical_hit(0, 0x3a).counter.is_none());
}

#[test]
fn enemy_guards_persist_through_slots_and_saves() {
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    g.start_battle(Some(2), false);
    g.enemy_hp = 999;
    let mut result = String::new();
    g.enemy_turn(&mut result, false, Some(Some(0x8d)));
    assert_eq!(g.enemy_wards.guard, 1, "{result}");
    assert!(guard_line(&result));
    g.party[0].stats.attack = 200;
    g.rng = Rng::seeded(3);
    let guarded: Vec<_> = (0..50).map(|_| g.party_physical_hit(0, 0x3a)).collect();
    g.enemy_wards.guard = 0;
    g.rng = Rng::seeded(3);
    let open: Vec<_> = (0..50).map(|_| g.party_physical_hit(0, 0x3a)).collect();
    for (a, b) in guarded.iter().zip(&open) {
        assert_eq!(a.damage, b.damage / 2);
    }
    g.enemy_wards.guard = 4;
    g.party[0].wards.guard = 2;
    g.enemy_hp = 1;
    g.scene = Scene::Battle;
    g.save_game();
    let text = g.encode_save();
    assert!(text.contains("WARDS 4 0 0 0 0 2 0 0 0 0"));
    let mut loaded = Game::default();
    if let Err(e) = loaded.decode_save(&text) {
        panic!("{e}\n{text}");
    }
    assert_eq!(
        (loaded.enemy_wards.guard, loaded.party[0].wards.guard),
        (4, 2)
    );
    g.start_battle(Some(2), false);
    assert_eq!((g.enemy_wards.guard, g.party[0].wards.guard), (0, 0));

    g.start_formation(&[2, 3]);
    g.enemy_wards.guard = 1;
    g.select_opponent(1);
    assert_eq!(g.enemy_wards.guard, 0);
    g.select_opponent(0);
    assert_eq!(g.enemy_wards.guard, 1);
    assert_eq!(g.opponent(0).wards.guard, 1);
}

#[test]
fn guard_command_resolves_in_a_round_and_lasts_only_that_round() {
    let (mut g, _dir) = guarded_party_game(0);
    g.party[0].learned_skills[0] = 0x8e;
    g.party[0].mp = 10;
    g.enemy_hp = 1;
    g.submit_battle_action(PlannedAction {
        kind: ActionKind::Skill,
        id: 0x8e,
        target: 0,
    });
    assert!(guard_line(&g.battle_message), "{}", g.battle_message);
    assert_eq!(g.party[0].wards.guard, 2);
    assert_eq!(g.party[0].mp, 7);
    assert_eq!(g.party_round_flags, [0; 3]);
    dismiss(&mut g);
    if g.in_battle() {
        g.submit_battle_action(PlannedAction {
            kind: ActionKind::Fight,
            id: 255,
            target: 0,
        });
        // `$50:$6ABC` zeroes `$DB09` before the next round's first action.
        assert_eq!(g.party[0].wards.guard, 0, "guards last one round");
    }
}
