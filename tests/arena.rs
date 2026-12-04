mod common;
use common::*;
use dwm_port::{data::*, game::*};
fn until(g: &mut Game, target: Scene) {
    for _ in 0..40000 {
        assert!(g.story.error.is_none(), "{:?}", g.story.error);
        if g.scene == target {
            return;
        }
        if g.scene == Scene::Message {
            g.handle_key(13);
        }
        if !g.story.pages.is_empty() {
            g.handle_key(13);
        }
        g.tick_story();
    }
    panic!(
        "stalled {:?} at {:02x}:{:04x} pages {:?}",
        g.scene, g.story.bank, g.story.pc, g.story.pages
    );
}
fn registered_class(class: usize) -> (Game, TestDir) {
    let (mut g, dir) = new_game();
    g.story.enabled = true;
    g.story.set(0xcab4, class as u8);
    g.set_gold(99999);
    for flag in 0x30..0x30 + class as u16 {
        g.story.set_flag(flag, true);
    }
    g.story.set_flag(0x1d, true);
    for flag in [1, 2, 7, 8, 9] {
        g.story.set_flag(flag, true);
    }
    g.visit_rom_room(6, 13, 5);
    g.story.active = false;
    g.story.set(0xc850, 0);
    g.player_facing = (0, -1);
    g.interact();
    until(&mut g, Scene::Arena);
    g.handle_key(13);
    g.handle_key(13);
    until(&mut g, Scene::Battle);
    // The match fades in from white (`$51:$4033`) after the wipe.
    while g.story.get(0xc850) != 0 {
        g.tick_story();
    }
    (g, dir)
}
#[test]
fn registration_runs_the_original_three_match_event_and_unlocks_g_class() {
    let (mut g, _dir) = registered_class(0);
    let experience = g.party[0].experience;
    for round in 0..3 {
        assert!(g.arena_battle());
        assert_eq!(g.opponent_count(), 3);
        for i in 0..3 {
            assert_eq!(g.opponent(i).id, 224 + round * 3 + i);
        }
        for i in 0..3 {
            g.select_opponent(i);
            g.enemy_hp = 0;
            let mut result = String::new();
            g.complete_win(&mut result);
            g.battle_message = result;
        }
        if round < 2 {
            until(&mut g, Scene::Battle);
        }
    }
    for _ in 0..40000 {
        if g.scene == Scene::Message {
            g.handle_key(13);
        }
        if !g.story.pages.is_empty() {
            g.handle_key(13);
        }
        g.tick_story();
        if g.story.flag(0x30) {
            break;
        }
    }
    assert!(g.story.flag(0x30));
    assert_eq!(g.story.get(0xcab4), 1);
    assert_eq!(
        g.party[0].experience, experience,
        "Arena matches award no experience"
    );
    assert_eq!(
        g.story.get(0xd92f),
        2,
        "Original gate unlock event must run"
    );
}
#[test]
fn fees_cancel_insufficient_gold_and_progress_survive_loading() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.rom_room = Some(6);
    assert_eq!(ROM_ARENA_FEES, [0, 10, 50, 100, 500, 1000, 5000, 10000]);
    g.set_gold(9);
    g.story.set(0xcab4, 1);
    g.open_arena();
    g.handle_key(13);
    g.handle_key(13);
    assert_eq!(g.scene, Scene::Arena);
    assert_eq!(g.gold(), 9);
    g.set_gold(20);
    g.save_game();
    g = resume(&g);
    assert_eq!(g.scene, Scene::Arena);
    g.handle_key(13);
    assert_eq!(g.gold(), 10);
    assert_eq!(g.story.get(0xd9ce), 1);
    assert_eq!(g.scene, Scene::Farm);
    g.open_arena();
    g.handle_key(27);
    assert_eq!(g.story.get(0xd9cd), 255);
    assert_eq!(g.gold(), 10);
}
#[test]
fn opposing_statuses_damage_and_match_state_survive_save_load() {
    let (mut g, _dir) = registered_class(0);
    g.select_opponent(1);
    g.enemy_hp = 2;
    g.enemy_mp = 0;
    g.enemy_ailments = Ailments(Ailments::POISON | Ailments::CONFUSED | Ailments::CURSED);
    g.enemy_defense_stage = -1;
    g.enemy_battle_defense = 4;
    g.select_opponent(2);
    g.enemy_hp = 3;
    g.enemy_ailments = Ailments::from_legacy(1, 2);
    g.save_game();
    let loaded = resume(&g);
    assert_eq!(loaded.scene, Scene::Battle);
    assert!(loaded.arena_battle());
    assert_eq!(loaded.opponent_count(), 3);
    assert_eq!(loaded.opponent(1).hp, 2);
    assert_eq!(
        loaded.opponent(1).ailments,
        Ailments(Ailments::POISON | Ailments::CONFUSED | Ailments::CURSED),
        "stacked ailments survive the formation snapshot"
    );
    assert_eq!(loaded.opponent(1).battle_defense, 4);
    assert_eq!(loaded.opponent(2).hp, 3);
    assert_eq!(loaded.opponent(2).ailments.sleep_counter(), 2);
    assert_eq!((loaded.player_x, loaded.player_y), (g.player_x, g.player_y));
}
#[test]
fn give_up_keeps_gold_and_items_and_returns_to_reception() {
    let (mut g, _dir) = registered_class(0);
    g.set_gold(123);
    g.bag = vec![1, 2, 19];
    // RUN asks first, on NO (`$50:$5772`); NO returns to FIGHT.
    assert_eq!(g.rom_room, Some(0x5d));
    g.menu_choice = 3;
    g.handle_key(13);
    assert_eq!(g.give_up, Some(false));
    g.handle_key(13);
    assert_eq!((g.give_up, g.menu_choice), (None, 0));
    assert!(g.arena_battle());
    g.menu_choice = 3;
    g.handle_key(13);
    g.handle_key(dwm_port::input::UP);
    g.handle_key(13);
    assert!(
        said(&g.battle_message).ends_with("S GIVES UP THE BATTLE!"),
        "{}",
        g.battle_message
    );
    assert!(!g.arena_battle());
    assert_eq!(g.rom_room, Some(6));
    assert_eq!(g.gold(), 123);
    assert_eq!(g.bag, vec![1, 2, 19]);
    for _ in 0..1000 {
        if g.scene == Scene::Message {
            g.handle_key(13);
        }
        if !g.story.pages.is_empty() {
            g.handle_key(13);
        }
        g.tick_story();
        if !g.story.active && g.story.pages.is_empty() && g.story.get(0xc850) == 0 {
            break;
        }
    }
    assert!(!g.story.flag(0x30));
    assert!(g.party.iter().all(|m| m.hp == m.stats.hp));
}
#[test]
fn arena_fight_is_automatic_and_items_cannot_be_opened() {
    let (mut g, _dir) = registered_class(0);
    g.handle_key(b'i' as i32);
    assert_eq!(g.scene, Scene::Battle);
    g.handle_key(13);
    assert_eq!(g.scene, Scene::Message);
    assert!(g.last_round_order.iter().any(|&i| i >= 4));
    assert!(g.last_round_order.iter().any(|&i| i < 3));
}

#[test]
fn every_class_has_three_authored_teams_and_its_original_unlock_event() {
    for class in 0..8 {
        let (mut g, _dir) = registered_class(class);
        for round in 0..3 {
            for i in 0..3 {
                assert_eq!(g.opponent(i).id, 224 + class * 9 + round * 3 + i);
            }
            for i in 0..3 {
                g.select_opponent(i);
                g.enemy_hp = 0;
                let mut result = String::new();
                g.complete_win(&mut result);
                g.battle_message = result;
            }
            if round < 2 {
                until(&mut g, Scene::Battle);
            }
        }
        for _ in 0..40000 {
            if g.scene == Scene::Message {
                g.handle_key(13);
            }
            if !g.story.pages.is_empty() {
                g.handle_key(13);
            }
            g.tick_story();
            if g.story.flag(0x30 + class as u16) {
                break;
            }
        }
        assert!(
            g.story.flag(0x30 + class as u16),
            "class {class}, pc {:04x}",
            g.story.pc
        );
        assert_eq!(g.story.get(0xcab4), class as u8 + 1);
    }
}
#[test]
fn full_teams_can_win_three_matches_through_combat_without_result_shortcuts() {
    let (mut g, _dir) = registered_class(0);
    g.party = vec![PartyMonster::from_enemy(300); 3];
    for m in &mut g.party {
        m.stats.hp = 999;
        m.hp = 999;
        m.stats.attack = 999;
        m.stats.defense = 999;
        m.stats.agility = 511;
        m.learned_skills = [255; 8];
    }
    let mut rounds = 0;
    for _ in 0..50000 {
        if g.scene == Scene::Battle {
            g.handle_key(13);
            rounds += 1;
        }
        if g.scene == Scene::Message {
            g.handle_key(13);
        }
        if !g.story.pages.is_empty() {
            g.handle_key(13);
        }
        g.tick_story();
        if g.story.flag(0x30) {
            break;
        }
    }
    assert!(g.story.flag(0x30));
    assert!(rounds >= 3);
}

#[test]
fn starry_night_finals_reach_the_celebration_and_resume_the_kings_dialogue() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.story.set(0xd9ce, 8);
    g.story.set(0xd9cd, 0);
    g.visit_rom_room(93, 7, 5);
    g.setup_arena_actors();
    until(&mut g, Scene::Battle);
    for round in 0..3 {
        for i in 0..3 {
            assert_eq!(g.opponent(i).id, 296 + round * 3 + i);
        }
        for i in 0..3 {
            g.select_opponent(i);
            g.enemy_hp = 0;
            let mut result = String::new();
            g.complete_win(&mut result);
            g.battle_message = result;
        }
        if round < 2 {
            until(&mut g, Scene::Battle);
        }
    }
    let mut scenes = std::collections::HashSet::new();
    for _ in 0..40000 {
        if g.scene == Scene::StoryCinema {
            scenes.insert(g.story.get(0xf7b0));
            if scenes.len() == 1 && g.story.get(0xf7b1) == 10 {
                g.save_game();
                g = resume(&g);
                assert_eq!(g.scene, Scene::StoryCinema);
            }
        }
        if g.scene == Scene::Message {
            g.handle_key(13);
        }
        if !g.story.pages.is_empty() {
            g.handle_key(13);
        }
        g.tick_story();
        if g.story.flag(0xe5) && !g.story.active && g.story.pages.is_empty() {
            break;
        }
    }
    assert!(g.story.error.is_none(), "{:?}", g.story.error);
    assert!(g.story.flag(0xe4));
    assert!(g.story.flag(0xe5));
    assert_eq!(scenes, std::collections::HashSet::from([1, 2]));
    assert_eq!(g.rom_room, Some(4));
    // Talk to the Master in the celebration's original farm state.
    g.visit_rom_room(4, 24, 6);
    for _ in 0..100 {
        g.tick_story();
    }
    g.player_facing = (0, -1);
    g.interact();
    for _ in 0..40000 {
        assert!(g.story.error.is_none(), "{:?}", g.story.error);
        if !g.story.pages.is_empty() {
            g.handle_key(13);
        }
        g.tick_story();
        if g.rom_room == Some(47) && g.story.flag(0xe9) && !g.story.active {
            break;
        }
    }
    assert_eq!(
        g.rom_room,
        Some(47),
        "The Master's escort and spirit must return Terry home"
    );
    assert!(g.story.flag(0xe9));
}

fn idle(g: &mut Game) -> std::collections::HashSet<u8> {
    let mut movies = std::collections::HashSet::new();
    for _ in 0..60000 {
        assert!(g.story.error.is_none(), "{:?}", g.story.error);
        if g.scene == Scene::StoryCinema {
            movies.insert(g.story.get(0xf7b0));
        }
        answer_save_prompt(g);
        if g.scene == Scene::Message {
            g.handle_key(13);
        }
        if !g.story.pages.is_empty() {
            g.handle_key(13);
        }
        g.tick_story();
        if g.scene == Scene::Farm
            && !g.story.active
            && g.story.pages.is_empty()
            && g.story.get(0xc850) == 0
            && !g.camera_scrolling()
        {
            return movies;
        }
    }
    panic!(
        "stalled ending {:?} {:02x}:{:04x}",
        g.scene, g.story.bank, g.story.pc
    );
}
#[test]
fn homecoming_reunion_credits_and_watabou_epilogue_are_playable() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    for flag in [0, 1, 2, 7, 8, 9, 0x10, 0xe4, 0xe5] {
        g.story.set_flag(flag, true);
    }
    g.story.set(0xd974, 2);
    g.story.set(0xd975, 0);
    g.visit_rom_room(47, 3, 12);
    idle(&mut g);
    assert!(g.story.flag(0xe9));
    // Both bedrooms use the original interactable spots and entry scripts.
    g.visit_rom_room(47, 18, 10);
    idle(&mut g);
    g.player_facing = (0, -1);
    g.interact();
    idle(&mut g);
    assert!(g.story.flag(0xea));
    g.visit_rom_room(47, 4, 12);
    idle(&mut g);
    assert!(g.story.flag(0xeb) || g.story.flag(0xec));
    g.visit_rom_room(47, 2, 12);
    idle(&mut g);
    g.move_rom_field(0, -1);
    let movies = idle(&mut g);
    assert!(g.story.flag(0xed));
    assert!(movies.contains(&3), "The original staff roll must run");
    assert!(g.story.flag(0xee));
    assert_eq!(g.rom_room, Some(47));
    g.save_game();
    let loaded = resume(&g);
    assert!(loaded.story.flag(0xee));
    assert_eq!(loaded.party, g.party);
}

#[test]
fn anger_quest_runs_egg_guardian_battle_rex_and_reopens_the_arena() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.story.set(0xc935, 10);
    for flag in [0, 1, 2, 7, 8, 9, 0x10, 0x30, 0x31, 0x32, 0x33, 0x69] {
        g.story.set_flag(flag, true);
    }
    g.visit_rom_room(60, 2, 6);
    idle(&mut g);
    g.start_rom_script(1);
    until(&mut g, Scene::Battle);
    assert_eq!(g.enemy_id, 349);
    g.complete_win(&mut String::new());
    idle(&mut g);
    assert!(g.story.flag(0x6f));
    g.start_rom_script(8);
    idle(&mut g);
    assert!(g.story.flag(0x77));
    g.start_rom_script(8);
    until(&mut g, Scene::Battle);
    assert_eq!(g.enemy_id, 101);
    assert!(g.boss_encounter);
    g.complete_win(&mut String::new());
    idle(&mut g);
    assert!(g.story.flag(0x1d));
    assert_eq!(g.rom_room, Some(0));
}
#[test]
fn reflection_quest_runs_bodyguards_terry_dhuran_and_unlocks_the_finals() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.story.set(0xc935, 21);
    for flag in [
        0, 1, 2, 7, 8, 9, 0x10, 0x1d, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x9a,
    ] {
        g.story.set_flag(flag, true);
    }
    g.visit_rom_room(69, 4, 7);
    until(&mut g, Scene::Battle);
    assert!(!g.arena_battle());
    assert_eq!(g.opponent_count(), 2);
    assert_eq!(g.opponent(0).id, 342);
    assert_eq!(g.opponent(1).id, 342);
    for slot in 0..2 {
        g.select_opponent(slot);
        g.enemy_hp = 0;
        g.complete_win(&mut String::new());
    }
    until(&mut g, Scene::Battle);
    assert_eq!(g.enemy_id, 343);
    g.complete_win(&mut String::new());
    until(&mut g, Scene::Battle);
    assert_eq!(g.enemy_id, 199);
    assert!(g.boss_encounter);
    g.complete_win(&mut String::new());
    idle(&mut g);
    assert!(g.story.flag(0x25));
    assert_eq!(g.rom_room, Some(0));
}

#[test]
fn dungeon_gold_can_fund_entry_and_persists_with_a_full_bag() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.rom_room = Some(36);
    let mut gold_floors = 0;
    for _ in 0..60 {
        g.enter_gate(1);
        gold_floors += usize::from(g.floor_items.iter().any(|i| i.item == 0));
    }
    assert!(gold_floors > 0);
    g.bag = vec![1; 20];
    g.set_gold(0);
    let (x, y) = [(-1, 0), (1, 0), (0, -1), (0, 1)]
        .into_iter()
        .map(|(dx, dy)| (g.player_x + dx, g.player_y + dy))
        .find(|&(x, y)| g.walkable(x, y))
        .unwrap();
    g.floor_items = vec![GroundItem { x, y, item: 0 }];
    g.save_game();
    g = resume(&g);
    assert_eq!(g.floor_items[0].item, 0);
    let (dx, dy) = (x - g.player_x, y - g.player_y);
    g.move_player(dx, dy);
    assert!((7..=19).contains(&g.gold()));
    assert!(g.floor_items.is_empty());
    assert_eq!(g.bag.len(), 20);
    g.save_game();
    let loaded = resume(&g);
    assert_eq!(loaded.gold(), g.gold());
    assert!(loaded.floor_items.is_empty());
}
#[test]
fn group_spells_hit_each_opponent_charge_mp_once_and_preserve_individual_status() {
    let (mut g, _dir) = registered_class(0);
    let id = skill("Firebal");
    g.party[0].learned_skills = [255; 8];
    g.party[0].learned_skills[0] = id;
    g.party[0].stats.mp = 99;
    g.party[0].mp = 99;
    g.resolving_round = true;
    let before: Vec<_> = (0..3).map(|i| g.opponent(i).hp).collect();
    g.use_skill(id, 0, false);
    for (i, hp) in before.into_iter().enumerate() {
        assert!(g.opponent(i).hp < hp);
    }
    assert_eq!(g.party[0].mp, 99 - SKILLS[id].mp_cost);
    g.resolving_round = false;
}

#[test]
#[ignore = "Requires SDL video; make check uses SDL_VIDEODRIVER=dummy"]
fn tournament_teams_registration_and_credits_render_with_rom_assets() {
    use dwm_port::{platform::Platform, render};
    let (mut g, _dir) = registered_class(0);
    let mut platform = Platform::new().unwrap();
    for (name, scene, mode) in [
        ("arena-team", Scene::Battle, 0),
        ("arena-entry", Scene::Arena, 0),
        ("starry-night", Scene::StoryCinema, 2),
        ("staff-credits", Scene::StoryCinema, 3),
    ] {
        g.scene = scene;
        g.story.set(0xc850, 0);
        g.story.set(0xc856, 0);
        g.story.set(0xf7b0, mode);
        g.story.set(0xf7b1, 0);
        g.story.set(0xf7b2, 0);
        if scene == Scene::Arena {
            g.open_arena();
        }
        render::draw(&mut g, &mut platform);
        let pixels = platform.pixels().unwrap();
        let distinct: std::collections::HashSet<_> = pixels.as_chunks::<4>().0.iter().collect();
        assert!(distinct.len() >= 2, "{name} is blank");
        if let Ok(directory) = std::env::var("DWM_SCREENSHOT_DIR") {
            std::fs::create_dir_all(&directory).unwrap();
            let mut ppm = b"P6\n640 576\n255\n".to_vec();
            for pixel in pixels.as_chunks::<4>().0 {
                ppm.extend_from_slice(&pixel[..3]);
            }
            std::fs::write(
                std::path::Path::new(&directory).join(format!("{name}.ppm")),
                ppm,
            )
            .unwrap();
        }
    }
}

#[test]
fn opposing_target_selection_works_with_one_ally_and_survives_pending_commands() {
    use dwm_port::input::DOWN;
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.rom_room = Some(69);
    g.start_formation(&[342, 342]);
    g.story.services = true;
    g.party[0].stats.attack = 999;
    g.party[0].stats.agility = 511;
    g.party[0].stats.hp = 999;
    g.party[0].hp = 999;
    for slot in 0..2 {
        g.select_opponent(slot);
        g.enemy_ailments = Ailments::from_legacy(1, 10);
    }
    let before = g.opponent(0).hp;
    g.party[0].tactic = dwm_port::combat_rules::TACTIC_COMMAND as u8;
    // PLAN, COMMAND, then ATK asks which opponent.
    g.menu_choice = 1;
    g.handle_key(13);
    for _ in 0..3 {
        g.handle_key(DOWN);
    }
    g.handle_key(13);
    assert_eq!(g.tactic_menu.map(|m| m.orders), Some(true));
    g.handle_key(13);
    assert_eq!(g.story.get(0xf7f0), 1);
    g.handle_key(DOWN);
    assert_eq!(g.target_choice, 1);
    g.handle_key(13);
    assert_eq!(g.opponent(0).hp, before);
    assert!(
        g.opponent(1).hp < ENEMIES[342].stats.hp,
        "{} {:?} selected {}",
        g.battle_message,
        g.last_round_order,
        g.current_opponent()
    );
    assert_eq!(g.scene, Scene::Message);
    g.save_game();
    let loaded = resume(&g);
    assert_eq!(loaded.opponent(1).hp, g.opponent(1).hp);
}
#[test]
fn actual_arena_defeat_restores_monsters_without_castle_penalties() {
    let (mut g, _dir) = registered_class(0);
    g.set_gold(231);
    g.bag = vec![1, 19];
    g.party[0].hp = 1;
    g.party[0].stats.defense = 0;
    g.party[0].stats.agility = 0;
    g.party[0].learned_skills = [255; 8];
    for _ in 0..100 {
        if !g.arena_battle() {
            break;
        }
        g.handle_key(13);
        g.tick_story();
    }
    assert!(!g.arena_battle());
    idle(&mut g);
    assert_eq!(g.rom_room, Some(6));
    assert_eq!(g.gold(), 231);
    assert_eq!(g.bag, vec![1, 19]);
    assert_eq!(g.party[0].hp, g.party[0].stats.hp);
}

#[test]
fn enemy_group_magic_and_healing_address_the_correct_teams() {
    let (mut g, _dir) = registered_class(0);
    g.party = vec![PartyMonster::from_enemy(300); 3];
    for m in &mut g.party {
        m.stats.hp = 999;
        m.hp = 999;
    }
    g.select_opponent(0);
    g.enemy_mp = 100;
    g.enemy_ailments = Ailments::from_legacy(0, 0);
    let fire = skill("Firebal");
    g.enemy_turn(&mut String::new(), false, Some(Some(fire)));
    assert!(g.party.iter().all(|m| m.hp < 999));
    assert_eq!(g.enemy_mp, 100 - SKILLS[fire].mp_cost);
    for i in 0..3 {
        g.select_opponent(i);
        g.enemy_hp = 1;
    }
    g.select_opponent(0);
    g.enemy_mp = 100;
    let heal = skill("HealUs");
    g.enemy_turn(&mut String::new(), false, Some(Some(heal)));
    assert!((0..3).all(|i| g.opponent(i).hp > 1));
    assert_eq!(g.enemy_mp, 100 - SKILLS[heal].mp_cost);
}

fn win_scripted_team(g: &mut Game) {
    let count = g.opponent_count();
    for slot in 0..count {
        g.select_opponent(slot);
        g.enemy_hp = 0;
        let mut text = String::new();
        g.complete_win(&mut text);
        g.battle_message = text;
    }
}
fn win_three_matches(g: &mut Game) {
    for round in 0..3 {
        assert!(g.arena_battle());
        win_scripted_team(g);
        if round < 2 {
            until(g, Scene::Battle);
        }
    }
}
#[test]
fn one_fresh_journey_connects_opening_all_ranks_mandatory_gates_and_the_ending() {
    let (mut g, _dir) = opening_route::through_hale();
    // Resource fixtures avoid grinding. Narrative flags are set only by events.
    for class in 0..8 {
        g.set_gold(99999);
        g.visit_rom_room(6, 13, 5);
        idle(&mut g);
        g.player_facing = (0, -1);
        g.interact();
        until(&mut g, Scene::Arena);
        assert_eq!(g.story.get(0xf780), class);
        g.handle_key(13);
        g.handle_key(13);
        until(&mut g, Scene::Battle);
        win_three_matches(&mut g);
        idle(&mut g);
        assert!(g.story.flag(0x30 + u16::from(class)));
        if class == 3 {
            assert!(
                g.story.flag(0x69),
                "The King must request Anger before C class"
            );
            g.enter_gate(10);
            g.dungeon_depth = g.gate_config().last_floor as i32 - 1;
            g.advance_gate_floor();
            idle(&mut g);
            g.start_rom_script(1);
            until(&mut g, Scene::Battle);
            win_scripted_team(&mut g);
            idle(&mut g);
            g.start_rom_script(8);
            idle(&mut g);
            g.start_rom_script(8);
            until(&mut g, Scene::Battle);
            win_scripted_team(&mut g);
            idle(&mut g);
            assert!(g.story.flag(0x1d));
        }
        g.save_game();
        g = resume(&g);
    }
    assert!(
        g.story.flag(0x9a),
        "The King's Reflection invitation must follow S class"
    );
    g.enter_gate(21);
    g.dungeon_depth = g.gate_config().last_floor as i32 - 1;
    g.advance_gate_floor();
    for _ in 0..3 {
        until(&mut g, Scene::Battle);
        win_scripted_team(&mut g);
    }
    idle(&mut g);
    assert!(g.story.flag(0x25));
    g.visit_rom_room(6, 13, 5);
    idle(&mut g);
    g.player_facing = (0, -1);
    g.interact();
    until(&mut g, Scene::Battle);
    assert_eq!(g.story.get(0xd9ce), 8);
    win_three_matches(&mut g);
    idle(&mut g);
    assert!(g.story.flag(0xe4));
    assert!(g.story.flag(0xe5));
    g.visit_rom_room(4, 24, 6);
    idle(&mut g);
    g.player_facing = (0, -1);
    g.interact();
    for _ in 0..40000 {
        if !g.story.pages.is_empty() {
            g.handle_key(13);
        }
        g.tick_story();
        assert!(g.story.error.is_none(), "{:?}", g.story.error);
        if g.rom_room == Some(47) && g.story.flag(0xe9) && !g.story.active {
            break;
        }
    }
    assert!(g.story.flag(0xe9));
    g.visit_rom_room(47, 18, 10);
    idle(&mut g);
    g.player_facing = (0, -1);
    g.interact();
    idle(&mut g);
    assert!(g.story.flag(0xea));
    g.visit_rom_room(47, 4, 12);
    idle(&mut g);
    g.visit_rom_room(47, 2, 12);
    idle(&mut g);
    g.move_rom_field(0, -1);
    assert!(idle(&mut g).contains(&3));
    assert!(g.story.flag(0xee));
    g.save_game();
    let loaded = resume(&g);
    assert!(loaded.story.flag(0xee));
}

#[test]
fn arena_matches_open_behind_the_encounter_wipe() {
    // `$04:$5E5E` (op `$20`) sets `C8EB` bit 6, so the next match starts
    // behind `$13:$7366`'s wipe and jingle like a field encounter.
    let (mut g, _dir) = registered_class(0);
    for i in 0..3 {
        g.select_opponent(i);
        g.enemy_hp = 0;
        let mut result = String::new();
        g.complete_win(&mut result);
        g.battle_message = result;
    }
    let mut wiped = false;
    for _ in 0..40000 {
        if g.encounter_wipe.is_some() {
            wiped = true;
            assert!(matches!(g.scene, Scene::Farm | Scene::Dungeon));
        } else if g.scene == Scene::Battle {
            break;
        } else if g.scene == Scene::Message {
            g.handle_key(13);
        }
        if !g.story.pages.is_empty() {
            g.handle_key(13);
        }
        g.tick_story();
    }
    assert!(wiped);
    assert!(g.arena_battle());
}

/// Arena FIGHT gives every member command 3 (`$50:$4620`), so the tactic AI
/// (`$57:$6F9A`) acts for them: under COMMAND it attacks (`$6F9E`), under
/// another tactic it may cast.
#[test]
fn arena_members_act_by_their_own_tactics() {
    let blaze = skill("Blaze");
    let spent = |tactic: u8| {
        let (mut g, _dir) = registered_class(0);
        for m in &mut g.party {
            m.tactic = tactic;
            m.hp = 999;
            m.stats.hp = 999;
            m.mp = 999;
            m.stats.mp = 999;
            m.learned_skills = [blaze, 255, 255, 255, 255, 255, 255, 255];
        }
        for slot in 0..g.opponent_count() {
            g.select_opponent(slot);
            g.enemy_hp = 999;
        }
        for _ in 0..6 {
            g.menu_choice = 0;
            g.handle_key(13);
            for _ in 0..4000 {
                if g.scene != Scene::Message {
                    break;
                }
                g.tick_story();
                if !g.battle_anim.busy() {
                    g.handle_key(13);
                }
            }
            if g.scene != Scene::Battle {
                break;
            }
        }
        g.party.iter().any(|m| m.mp < 999)
    };
    assert!(!spent(dwm_port::combat_rules::TACTIC_COMMAND as u8));
    assert!(spent(0));
}

#[test]
fn arena_matches_refuse_items_and_plan_has_no_orders() {
    use dwm_port::{combat_rules::TACTIC_COMMAND, input::DOWN};
    let (mut g, _dir) = registered_class(0);
    // `$50:$4FE2`: items are refused with `$F4`.
    g.menu_choice = 2;
    g.handle_key(13);
    assert_eq!(g.scene, Scene::Message);
    assert_eq!(said(&g.battle_message), "CAN'T USE ITEMS IN THIS BATTLE!");
    dismiss(&mut g);
    assert_eq!(g.scene, Scene::Battle);
    // Outside the arena hall RUN is refused with `$F5`.
    g.rom_room = Some(6);
    g.menu_choice = 3;
    g.handle_key(13);
    assert_eq!(g.give_up, None);
    assert_eq!(said(&g.battle_message), "CAN'T RUN FROM THIS BATTLE!");
    dismiss(&mut g);
    // PLAN's last row (NO SP SK, `$4550`) is stored as a tactic (`$5C2F`).
    g.menu_choice = 1;
    g.handle_key(13);
    for _ in 0..3 {
        g.handle_key(DOWN);
    }
    g.handle_key(13);
    assert_ne!(g.tactic_menu.map(|m| m.orders), Some(true));
    assert_eq!(g.party[0].tactic, TACTIC_COMMAND as u8);
}
