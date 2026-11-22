mod common;
use common::*;
use dwm_port::{
    combat_rules::{self as rules, TENDENCY_EVASION},
    data::*,
    game::*,
    rng::Rng,
};

#[test]
fn tendencies_come_from_enemy_rows_and_creation_scales_them() {
    let starter = PartyMonster::from_enemy(1);
    let ai = ENEMIES[1].ai;
    assert_eq!(starter.tendencies, [ai[0], ai[2], ai[1], ai[3]]);
    assert_eq!(PartyMonster::default().tendencies, [0x80; 4]);
    let eid = ENEMIES
        .iter()
        .position(|r| {
            (1..=99).contains(&r.level) && r.stats.hp > 0 && r.ai.iter().all(|&v| v >= 100)
        })
        .unwrap();
    let base = enemy_tendencies(eid);
    let mut varied = false;
    let mut result = String::new();
    for seed in 0..100 {
        let mut g = Game {
            rng: Rng::seeded(seed),
            ..Game::default()
        };
        assert!(g.recruit_monster(eid, &mut result));
        for (value, base) in g.party[0].tendencies.into_iter().zip(base) {
            assert!(value <= base && u32::from(value) >= u32::from(base) * 205 / 256);
            varied |= value < base;
        }
    }
    assert!(varied);
}

#[test]
fn full_force_forces_the_critical_path_and_battle_cry_multiplies() {
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    g.start_battle(Some(2), false);
    g.enemy_battle_defense = 999;
    g.enemy_ailments = Ailments::from_legacy(1, 0);
    g.party[0].stats.attack = 200;
    g.acting_flags = rules::ROUND_FULL_FORCE;
    for _ in 0..200 {
        let hit = g.party_physical_hit(0, 0x3a);
        assert!(hit.critical && (180..=220).contains(&hit.damage));
    }
    g.acting_flags = rules::ROUND_FULL_FORCE | rules::ROUND_BATTLE_CRY;
    for _ in 0..200 {
        let hit = g.party_physical_hit(0, 0x3a);
        assert!(hit.critical && (270..=330).contains(&hit.damage));
    }
    // Enemy hits never read the party actor's flags.
    let hit = g.enemy_physical_hit(0, 0x3a);
    assert!(hit.damage < 270);
}

#[test]
fn celestial_light_skips_mp_and_focus_lands_unless_immune() {
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    g.start_battle(Some(2), false);
    let heal = skill("Heal");
    g.party[0].learned_skills[0] = heal;
    g.party[0].mp = 50;
    g.party[0].hp = 1;
    g.resolving_round = true;
    g.acting_flags = rules::ROUND_CELESTIAL;
    g.use_skill(heal, 0, false);
    assert_eq!(g.party[0].mp, 50);
    assert!(g.party[0].hp > 1);
    g.scene = Scene::Battle;
    g.acting_flags = 0;
    g.use_skill(heal, 0, false);
    assert_eq!(g.party[0].mp, 50 - SKILLS[heal].mp_cost);

    let sleep = skill("Sleep");
    let partial = ENEMIES
        .iter()
        .position(|r| r.stats.hp > 0 && species(r.species_id).resistances[6] == 2)
        .unwrap();
    for seed in 0..50 {
        g.start_battle(Some(partial), false);
        g.rng = Rng::seeded(seed);
        g.acting_flags = rules::ROUND_FOCUS;
        let mut text = String::new();
        assert!(g.affect_enemy(sleep, &mut text), "seed {seed}: {text}");
        assert_eq!(g.enemy_ailments.to_legacy().0, 1);
    }
    let immune = ENEMIES
        .iter()
        .position(|r| r.stats.hp > 0 && species(r.species_id).resistances[6] == 3)
        .unwrap();
    g.start_battle(Some(immune), false);
    let mut text = String::new();
    assert!(!g.affect_enemy(sleep, &mut text));
    g.acting_flags = 0;
    g.resolving_round = false;
}

#[test]
fn rounds_announce_tendencies_and_victory_grows_evasion() {
    let mut announced = false;
    for seed in 0..400 {
        let (mut g, _dir) = new_game();
        g.party[0].tendencies = [0xff; 4];
        g.enter_dungeon();
        g.start_battle(Some(2), false);
        g.enemy_hp = 999;
        g.rng = Rng::seeded(seed);
        g.submit_battle_action(PlannedAction {
            kind: ActionKind::Fight,
            id: 255,
            target: 0,
        });
        assert_eq!(g.acting_flags, 0);
        if g.battle_message.contains("ATTACKS WITH FULL FORCE!")
            || g.battle_message.contains("SHOUTS A BATTLE CRY!")
        {
            announced = true;
            break;
        }
    }
    assert!(announced);

    let (mut g, _dir) = new_game();
    g.party[0].tendencies[TENDENCY_EVASION] = 0xfe;
    g.enter_dungeon();
    g.start_battle(Some(2), false);
    g.enemy_hp = 0;
    let mut result = String::new();
    g.complete_win(&mut result);
    assert_eq!(g.party[0].tendencies[TENDENCY_EVASION], 0xff);
    g.start_battle(Some(2), false);
    g.enemy_hp = 0;
    g.complete_win(&mut result);
    assert_eq!(g.party[0].tendencies[TENDENCY_EVASION], 0xff);
}

#[test]
fn tendency_trailer_round_trips_and_neutral_saves_are_unchanged() {
    let (mut g, _dir) = new_game();
    g.party[0].tendencies = [0x80; 4];
    assert!(!g.encode_save().contains("TENDENCIES"));
    g.party[0].tendencies = [1, 2, 254, 255];
    g.save_game();
    let text = g.encode_save();
    // Later optional trailers (WILD, BREED) may follow it.
    assert!(text.lines().any(|l| l == "TENDENCIES 1 2 254 255"));
    assert_eq!(resume(&g).party[0].tendencies, [1, 2, 254, 255]);
    let legacy = text.replace("TENDENCIES 1 2 254 255\n", "");
    let mut loaded = Game::default();
    loaded.decode_save(&legacy).unwrap();
    assert_eq!(loaded.party[0].tendencies, [0x80; 4]);
    let bad = text.replace("TENDENCIES 1 2 254 255", "TENDENCIES 1 2 254 256");
    assert!(Game::default().decode_save(&bad).is_err());
}
