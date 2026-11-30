mod common;
use common::*;
use dwm_port::{battle, data::*, game::*, rng::Rng};

fn battle_game() -> (Game, TestDir) {
    let (mut g, dir) = new_game();
    g.enter_dungeon();
    g.start_battle(Some(2), false);
    g.enemy_hp = 999;
    g.party[0].mp = 99;
    g.resolving_round = true;
    (g, dir)
}

#[test]
fn ward_skills_are_supported_and_cast_by_the_party() {
    for name in ["Barrier", "TwinHits", "MagicWall", "Ironize"] {
        assert!(battle::battle_skill_supported(skill(name)), "{name}");
    }
    let (mut g, _dir) = battle_game();
    g.use_skill(skill("Barrier"), 0, false);
    assert!(g.party[0].wards.barrier);
    assert!(
        g.battle_message.contains("A VEIL OF LIGHT COVERS"),
        "{}",
        g.battle_message
    );
    g.scene = Scene::Battle;
    g.use_skill(skill("Barrier"), 0, false);
    // `$52:$43F7`: a second Barrier changes nothing and says nothing more.
    assert_eq!(g.battle_message, "SLIME CASTS BARRIER!");
    g.scene = Scene::Battle;
    g.use_skill(skill("TwinHits"), 0, false);
    assert!(g.party[0].wards.twin);
    assert!(g.battle_message.contains("ATTACK POWER IS DOUBLED"));
    g.scene = Scene::Battle;
    g.use_skill(skill("MagicWall"), 0, false);
    assert!(g.party[0].wards.magic_wall);
    g.scene = Scene::Battle;
    g.use_skill(skill("Ironize"), 0, false);
    assert_eq!(g.party[0].wards.iron, 3);
    // A lone member gets `$94`; MagicWall said nothing.
    assert!(g.battle_message.contains("TURNS INTO AN IRON LUMP"));
    g.party.push(g.party[0].clone());
    g.scene = Scene::Battle;
    g.use_skill(skill("Ironize"), 0, false);
    assert!(g.battle_message.contains("GANG BECOME IRON LUMPS"));
}

#[test]
fn twin_hits_doubles_attacks_and_iron_blocks_them() {
    let (mut g, _dir) = battle_game();
    g.party[0].stats.attack = 150;
    g.enemy_battle_defense = 0;
    // TwinHits skips the critical gate's word (`$53:$58AA`), so one word
    // ahead its damage roll reads the same word as the open strike's.
    let hits = |g: &mut Game, skip: bool| -> Vec<PhysicalHit> {
        (0..100)
            .map(|seed| {
                g.rng = Rng::seeded(seed);
                if skip {
                    g.rng.word();
                }
                g.party_physical_hit(0, 0x3a)
            })
            .collect()
    };
    let open = hits(&mut g, false);
    g.party[0].wards.twin = true;
    let twin = hits(&mut g, true);
    assert!(twin.iter().all(|h| !h.critical));
    let doubled = open
        .iter()
        .zip(&twin)
        .filter(|(o, t)| !o.critical && t.damage == o.damage * 2)
        .count();
    assert!(doubled > 50, "{doubled}");
    g.enemy_wards.iron = 2;
    let hit = g.party_physical_hit(0, 0x3a);
    assert!(hit.iron && hit.damage == 0);
}

#[test]
fn barrier_halves_breaths_against_the_party() {
    let breath = skill("FireAir");
    let (mut g, _dir) = battle_game();
    g.party[0].hp = 999;
    g.party[0].stats.hp = 999;
    let mut damage = |barrier: bool| {
        g.party[0].wards.barrier = barrier;
        g.party[0].hp = 999;
        g.enemy_mp = 99;
        g.rng = Rng::seeded(11);
        let mut text = String::new();
        g.enemy_turn(&mut text, false, Some(Some(breath)));
        999 - g.party[0].hp
    };
    let open = damage(false);
    let shielded = damage(true);
    assert!(open > 1, "{open}");
    assert_eq!(shielded, open / 2);
}

#[test]
fn ironize_skips_three_turns_and_wears_off() {
    let (mut g, _dir) = battle_game();
    g.resolving_round = false;
    g.party[0].wards.iron = 3;
    g.party[0].hp = 999;
    g.party[0].stats.hp = 999;
    let mut worn = false;
    for round in 0..3 {
        if !g.in_battle() {
            break;
        }
        g.scene = Scene::Battle;
        g.enemy_hp = 999;
        g.submit_battle_action(PlannedAction {
            kind: ActionKind::Fight,
            id: 255,
            target: 0,
        });
        assert_eq!(g.enemy_hp, 999, "round {round}: iron lumps cannot attack");
        worn |= g.battle_message.contains("IRONIZE WEARS OFF");
        dismiss(&mut g);
    }
    assert!(worn);
    assert_eq!(g.party[0].wards.iron, 0);
}

#[test]
fn magic_wall_resists_status_and_wards_survive_saves() {
    let sleep = skill("Sleep");
    let resisting = ENEMIES
        .iter()
        .position(|r| r.stats.hp > 0 && species(r.species_id).resistances[7] == 2)
        .unwrap();
    let landed = |wall: bool| {
        let (mut g, _dir) = battle_game();
        let mut n = 0;
        for seed in 0..300 {
            g.start_battle(Some(resisting), false);
            g.enemy_wards.magic_wall = wall;
            g.rng = Rng::seeded(seed);
            let mut text = String::new();
            n += usize::from(g.affect_enemy(sleep, &mut text));
        }
        n
    };
    let (open, walled) = (landed(false), landed(true));
    assert!(walled < open, "{walled} >= {open}");

    let (mut g, _dir) = battle_game();
    g.resolving_round = false;
    g.enemy_wards = Wards {
        guard: 4,
        barrier: true,
        magic_wall: false,
        twin: true,
        iron: 2,
        ..Wards::default()
    };
    g.party[0].wards.magic_wall = true;
    g.enemy_hp = 1;
    g.party[0].mp = g.party[0].stats.mp;
    g.scene = Scene::Battle;
    g.save_game();
    let text = g.encode_save();
    assert!(text.contains("WARDS 4 1 0 1 2 0 0 1 0 0"), "{text}");
    let mut loaded = Game::default();
    loaded.decode_save(&text).unwrap();
    assert_eq!(loaded.enemy_wards, g.enemy_wards);
    assert!(loaded.party[0].wards.magic_wall);
    let bad = text.replace("WARDS 4 1 0 1 2", "WARDS 4 1 0 1 4");
    assert!(Game::default().decode_save(&bad).is_err());
    g.start_battle(Some(2), false);
    assert_eq!(g.enemy_wards, Wards::default());
    assert_eq!(g.party[0].wards, Wards::default());
}
