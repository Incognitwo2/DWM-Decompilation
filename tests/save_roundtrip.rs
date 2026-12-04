//! Every save section and the newer story-memory states survive a save and a
//! reload, and a reloaded game writes the same save again.
mod common;
use common::*;
use dwm_port::game::*;
use std::{
    fs,
    os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt, symlink},
    process::Command,
};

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
fn saving_leaves_an_existing_tmp_file_intact() {
    let (mut g, dir) = new_game();
    let existing = dir.0.join("dwm-save.dat.tmp");
    fs::write(&existing, "previous save backup").unwrap();

    g.player_x = 2;
    g.save_game();

    assert_eq!(resume(&g).player_x, 2);
    assert_eq!(
        fs::read_to_string(existing).unwrap(),
        "previous save backup"
    );
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 2);
}

#[test]
fn a_failed_save_removes_its_temporary_file() {
    let (mut g, dir) = new_game();
    let previous = fs::read(&g.save_path).unwrap();
    let original = g.save_path.clone();
    // The path passes the initial existence check, but rename to a path
    // with a trailing slash requires an existing directory.
    g.save_path = dir.0.join("missing-directory/");

    assert!(g.autosave().is_err());

    assert!(!g.save_path.exists());
    assert_eq!(fs::read(original).unwrap(), previous);
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
}

#[test]
fn a_named_pipe_at_the_save_path_is_preserved() {
    let (mut g, dir) = new_game();
    g.save_path = dir.0.join("named-pipe");
    assert!(
        Command::new("mkfifo")
            .arg(&g.save_path)
            .status()
            .unwrap()
            .success()
    );

    g.save_game();

    assert!(fs::metadata(&g.save_path).unwrap().file_type().is_fifo());
}

#[test]
fn writing_a_save_preserves_its_permissions() {
    let (mut g, _dir) = new_game();
    let mode = || fs::metadata(&g.save_path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode() & 0o077, 0, "new saves should be private");

    fs::set_permissions(&g.save_path, fs::Permissions::from_mode(0o640)).unwrap();
    g.player_x = 2;
    g.save_game();

    assert_eq!(mode(), 0o640);
    assert_eq!(resume(&g).player_x, 2);
}

#[test]
fn saving_an_unchanged_checkpoint_leaves_its_file_in_place() {
    let (mut g, _dir) = new_game();
    let initial = fs::metadata(&g.save_path).unwrap();

    g.save_game();
    let unchanged = fs::metadata(&g.save_path).unwrap();
    assert_eq!(unchanged.ino(), initial.ino());
    assert_eq!(unchanged.modified().unwrap(), initial.modified().unwrap());

    g.player_x = 2;
    g.save_game();
    assert_eq!(resume(&g).player_x, 2);
}

#[test]
fn saving_through_a_symlink_updates_its_target() {
    let (mut g, dir) = new_game();
    for (target, link) in [
        (g.save_path.clone(), dir.0.join("profile-link")),
        (dir.0.join("new-profile"), dir.0.join("new-profile-link")),
    ] {
        symlink(target.file_name().unwrap(), &link).unwrap();
        g.save_path = link;
        g.player_x = 2;

        g.save_game();

        assert!(fs::symlink_metadata(&g.save_path).unwrap().is_symlink());
        g.save_path = target;
        assert_eq!(resume(&g).player_x, 2);
    }
}

#[test]
fn closing_the_title_preserves_the_save_even_with_a_loaded_party() {
    let (mut g, _dir) = new_game();
    let before = fs::read(&g.save_path).unwrap();
    g.player_x = 2;
    g.boot_front_end();

    g.autosave().unwrap();

    assert!(fs::read(&g.save_path).unwrap() == before);
}

#[test]
fn sandbox_saves_restore_random_state_after_optional_roster_data() {
    use dwm_port::rng::RomRng;

    let (mut g, _dir) = new_game();
    g.sleeping.push(g.party[0].clone());
    for state in [0x4241, 0] {
        g.rng.set_rom(RomRng { state });
        g.save_game();

        let mut loaded = Game {
            save_path: g.save_path.clone(),
            ..Game::default()
        };
        loaded.rng.set_rom(RomRng { state: 0x1234 });
        assert!(loaded.load_game());
        assert_eq!(loaded.rng, g.rng);
        assert_eq!(loaded.sleeping, g.sleeping);
        assert_eq!(loaded.encode_save(), g.encode_save());
    }
}

#[test]
fn resaving_an_old_sandbox_save_adds_a_random_checkpoint() {
    use dwm_port::rng::RomRng;

    let (mut g, _dir) = new_game();
    let older = include_str!("fixtures/cpp_v12.save");
    g.rng.set_rom(RomRng { state: 0 });
    g.decode_save(older).unwrap();
    assert_eq!(g.encode_save(), older);
    g.save_game();

    let mut loaded = Game {
        save_path: g.save_path.clone(),
        ..Game::default()
    };
    loaded.rng.set_rom(RomRng { state: 0xfedc });
    assert!(loaded.load_game());
    assert_eq!(loaded.rng, g.rng);
}

#[test]
fn new_game_preserves_an_unreadable_save_before_replacing_it() {
    let (mut g, dir) = new_game();
    let unreadable = b"damaged save\xff";
    fs::write(&g.save_path, unreadable).unwrap();

    g.start_new_game();
    assert!(resume(&g).story.enabled);

    let paths: Vec<_> = fs::read_dir(&dir.0)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path != &g.save_path)
        .collect();
    assert_eq!(paths.len(), 1);
    assert_eq!(fs::read(&paths[0]).unwrap(), unreadable);
    assert_eq!(
        fs::metadata(&paths[0]).unwrap().permissions().mode() & 0o077,
        0
    );

    g.start_new_game();
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 2);
}

#[test]
fn an_oversized_file_at_the_save_path_is_preserved() {
    let (mut g, dir) = new_game();
    let size = 8 * 1024 * 1024;
    fs::File::create(&g.save_path)
        .unwrap()
        .set_len(size)
        .unwrap();

    assert!(!g.load_game());
    g.start_new_game();

    assert!(!g.story.enabled);
    assert_eq!(fs::metadata(&g.save_path).unwrap().len(), size);
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
}

#[test]
fn loading_a_checkpoint_discards_stale_overlays() {
    use dwm_port::naming::NameTarget;

    let (saved, _dir) = new_game();
    let mut game = Game {
        save_path: saved.save_path.clone(),
        save_enabled: false,
        ..Game::default()
    };
    game.open_naming(NameTarget::Hero);
    game.begin_encounter_wipe(Scene::Farm);

    assert!(game.decode_save("invalid").is_err());
    assert!(game.naming.is_some());
    assert!(game.encounter_wipe.is_some());

    game.decode_save(&saved.encode_save()).unwrap();
    assert!(game.naming.is_none());
    assert!(game.encounter_wipe.is_none());
    assert_eq!(game.scene, Scene::Farm);
    assert_eq!(game.save_path, saved.save_path);
    assert!(!game.save_enabled);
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
