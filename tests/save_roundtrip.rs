//! Every save section and the newer story-memory states survive a save and a
//! reload, and a reloaded game writes the same save again.
mod common;
use common::*;
use dwm_port::game::*;

fn reload(g: &Game) -> Game {
    let mut loaded = Game::default();
    loaded.decode_save(&g.encode_save()).unwrap();
    assert_eq!(
        loaded.encode_save(),
        g.encode_save(),
        "a reload writes the same save"
    );
    loaded
}

#[test]
fn every_trailer_and_story_state_round_trips() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.visit_rom_room(4, 17, 13);
    // Gate floor, coliseum, conveyor, boss-fight and music states.
    for (at, value) in [
        (0xc935u16, 7u8),
        (0xc939, 3),
        (0xc93a, 9),
        (0xc93b, 0x37),
        (0xc93e, 3),
        (0xd9cd, 1),
        (0xd9cf, 2),
        (0xd9d1, 0x21),
        (0xd9d9, 0x39),
        (0xf40c, 1),
        (dwm_port::story::GATE_BOSS_FIGHT, 1),
        (0xc8b5, 0x2a),
        (0xda09, 3),
    ] {
        g.story.set(at, value);
    }
    let m = &mut g.party[0];
    m.nickname = "Slimy".into();
    m.tendencies = [1, 2, 3, 4];
    m.wild = 7;
    m.egg = false;
    m.parents = [3, 9];
    m.resistances = Some([1; 27]);
    m.skill_candidates = Some([5; 25]);
    m.tactic = 1;
    m.last_plan = 2;
    m.ailments = Ailments(0x0102);
    let mut joiner = g.party[0].clone();
    joiner.nickname = "Joiner".into();
    joiner.wild = 4;
    g.pending_join = Some(PendingJoin {
        monster: joiner,
        stage: JoinStage::ALL[1],
        cursor: 2,
    });
    let text = g.encode_save();
    for tag in ["TENDENCIES", "AILMENTS", "JOIN", "WILD", "BREED", "TACTICS"] {
        assert!(text.contains(tag), "{tag} missing");
    }
    let l = reload(&g);
    for at in [
        0xc935u16,
        0xc939,
        0xc93a,
        0xc93b,
        0xc93e,
        0xd9cd,
        0xd9cf,
        0xd9d1,
        0xd9d9,
        0xf40c,
        dwm_port::story::GATE_BOSS_FIGHT,
        0xc8b5,
        0xda09,
    ] {
        assert_eq!(l.story.get(at), g.story.get(at), "{at:#06x}");
    }
    let (a, b) = (&l.party[0], &g.party[0]);
    assert_eq!(
        (a.tendencies, a.wild, a.parents, a.tactic, a.last_plan),
        (b.tendencies, b.wild, b.parents, b.tactic, b.last_plan)
    );
    assert_eq!(
        (a.resistances, a.skill_candidates, a.ailments.0),
        (b.resistances, b.skill_candidates, b.ailments.0)
    );
    assert_eq!(a.nickname, "Slimy");
    let join = l.pending_join.as_ref().expect("join");
    assert_eq!(
        (
            join.monster.wild,
            join.cursor,
            join.monster.nickname.as_str()
        ),
        (4, 2, "Joiner")
    );
    assert_eq!(l.rom_rng().state, g.rom_rng().state);
}

#[test]
fn a_wild_formation_battle_round_trips_mid_fight() {
    let (mut g, _dir) = new_game();
    // A sandbox game in a gate has a field room and writes format 15.
    g.visit_rom_room(35, 7, 6);
    g.enter_gate(9);
    assert!(g.encode_save().starts_with("DWM_NATIVE_SAVE_15"));
    g.start_formation(&[0x70, 0x71, 0x72]);
    g.open_encounter(true);
    dismiss(&mut g);
    assert_eq!(g.scene, Scene::Battle);
    g.battle_round = 2;
    let l = reload(&g);
    assert_eq!(l.scene, Scene::Battle);
    assert_eq!(l.opponent_count(), 3);
    for i in 0..3 {
        assert_eq!(l.opponent(i).id, g.opponent(i).id);
        assert_eq!(l.opponent(i).hp, g.opponent(i).hp);
    }
    assert_eq!(l.battle_round, 2);
    assert_eq!(l.dungeon_depth, g.dungeon_depth);
}

#[test]
fn an_authored_gate_room_and_a_conveyor_slide_reload_in_place() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.story.set(0xc935, 5);
    g.dungeon_depth = 3;
    g.visit_rom_room(0x54, 4, 6);
    g.story.set(0xc969, 0);
    g.save_game();
    let l = resume(&g);
    assert_eq!(l.rom_room, Some(0x54));
    assert_eq!(l.scene, Scene::Farm);
    assert_eq!((l.player_x, l.player_y), (4, 6));
    assert_eq!(l.dungeon_depth, 3);
}

/// Saves written by 99c3905^ (before the WILD, BREED, TACTICS and ROUND
/// trailers) for each format it writes.
fn load_fixture(text: &str) -> Game {
    let mut g = Game::default();
    g.decode_save(text).unwrap();
    // The current writer's save of the loaded game reloads unchanged.
    reload(&g);
    g
}

#[test]
fn saves_from_before_the_newer_trailers_still_load() {
    let command = dwm_port::combat_rules::TACTIC_COMMAND as u8;
    let town = load_fixture(include_str!("fixtures/v13_sandbox_town.save"));
    assert_eq!(town.rom_room, Some(4));
    assert!(!town.story.enabled);
    assert_eq!(town.party[0].nickname, "Slib");
    let gate = load_fixture(include_str!("fixtures/v15_sandbox_gate.save"));
    assert_eq!(gate.active_gate(), 5);
    assert_eq!(gate.dungeon_depth, 2);
    assert!(!gate.story.enabled);
    assert!(gate.rom_maze_cells.is_some() || gate.rom_room.is_some());
    let story = load_fixture(include_str!("fixtures/v14_story_after_hale.save"));
    assert!(story.story.enabled);
    assert_eq!(story.party.len(), 2);
    for g in [&town, &gate, &story] {
        // Missing trailers load their documented defaults.
        for m in g.party.iter().chain(&g.reserve) {
            assert_eq!(
                (m.wild, m.tactic, m.last_plan, m.egg),
                (0, command, 0, false)
            );
        }
        assert_eq!(g.battle_round, 0);
    }
}
