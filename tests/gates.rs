mod common;
use common::*;
use dwm_port::{data::*, game::*, input::*};
fn settle(g: &mut Game) {
    for _ in 0..10000 {
        g.tick_story();
        if !g.story.pages.is_empty() {
            g.handle_key(13);
        }
        if !g.story.active
            && g.story.pages.is_empty()
            && g.story.get(0xc850) == 0
            && !g.camera_scrolling()
        {
            return;
        }
    }
    panic!("stalled gate event {:?}", g.story.error);
}
#[test]
fn every_gate_uses_its_floor_count_terrain_pool_and_authored_boss_entrance() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    for (gate, &base) in ROM_GATE_ENCOUNTER_BASES.iter().enumerate() {
        g.rom_room = Some(35);
        g.enter_gate(gate);
        assert_eq!(g.active_gate(), gate);
        assert_eq!(g.scene, Scene::Dungeon);
        assert_eq!(g.dungeon_depth, 1);
        assert_eq!(g.story.get(0xc939), 0);
        assert!(g.floor_terrain() < 16);
        let pool = g.gate_pool_index();
        assert_eq!(pool, usize::from(base));
        assert!(g.walkable(g.player_x, g.player_y));
        let config = *g.gate_config();
        g.dungeon_depth = config.last_floor as i32 - 1;
        g.advance_gate_floor();
        assert_eq!(g.rom_room, Some(config.boss_map_type));
        assert_eq!(
            (g.player_x, g.player_y),
            (config.boss_x as i32, config.boss_y as i32)
        );
        assert_eq!(g.scene, Scene::Farm);
        g.story.active = false;
        g.story.pages.clear();
    }
}
#[test]
fn a_second_portal_enters_its_own_gate_through_the_original_room_exit() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.visit_rom_room(36, 3, 2);
    g.story.active = false;
    g.story.set(0xc850, 0);
    g.story.set(0xc856, 0);
    let mut held = HeldMovement::default();
    held.key_down(&mut g, LEFT);
    for _ in 0..100 {
        g.tick_walking(held.direction());
        g.tick_story();
        if g.scene == Scene::Dungeon {
            break;
        }
    }
    assert_eq!(g.scene, Scene::Dungeon);
    assert_eq!(g.active_gate(), 1);
    assert_ne!(g.gate_pool().enemy_ids, ENCOUNTER_POOLS[0].enemy_ids);
    g.save_game();
    let loaded = resume(&g);
    assert_eq!(loaded.active_gate(), 1);
    assert_eq!(loaded.floor_terrain(), g.floor_terrain());
    assert_eq!(loaded.gate_pool_index(), g.gate_pool_index());
}
#[test]
fn dragon_boss_keeps_its_encounter_recruit_and_continuation() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.story.set(0xc935, 1);
    for flag in [1, 2, 7, 8, 9] {
        g.story.set_flag(flag, true);
    }
    g.story.name = "Terry".into();
    g.visit_rom_room(49, 8, 4);
    settle(&mut g);
    for _ in 0..2 {
        g.player_facing = (0, -1);
        g.interact();
        settle(&mut g);
    }
    assert!(
        g.story.flag(0xb6),
        "the princess's original carry dialogue must finish"
    );
    g.player_x = 4;
    g.player_y = 3;
    g.refresh_story_actors();
    g.reset_walking();
    g.player_facing = (0, -1);
    g.interact();
    for _ in 0..10000 {
        g.tick_story();
        if !g.story.pages.is_empty() {
            g.handle_key(13);
        }
        if g.scene == Scene::Battle {
            break;
        }
        if g.scene == Scene::Message && g.return_scene == Scene::Battle {
            g.handle_key(13);
        }
    }
    assert_eq!(g.scene, Scene::Battle);
    assert_eq!(g.enemy_id, 31);
    assert!(g.boss_encounter);
    g.enemy_hp = 0;
    let mut result = String::new();
    g.complete_win(&mut result);
    while g.pending_join.is_some() {
        g.answer_join(true);
    }
    assert!(
        g.party
            .iter()
            .chain(&g.reserve)
            .any(|m| m.species == ENEMIES[484].species_id)
    );
    assert!(
        !g.party
            .iter()
            .chain(&g.reserve)
            .any(|m| m.nickname == "Hale")
    );
    g.battle_message = result;
    dismiss(&mut g);
    settle(&mut g);
    assert!(g.story.error.is_none(), "{:?}", g.story.error);
    assert_eq!(g.rom_room, Some(0));
}
#[test]
fn nonstory_gate_progress_uses_extended_saves_without_starting_the_intro() {
    let (mut g, _dir) = new_game();
    g.rom_room = Some(4);
    g.enter_gate(2);
    assert!(!g.story.enabled);
    let text = g.encode_save();
    assert!(text.starts_with("DWM_NATIVE_SAVE_15\n"));
    g.save_game();
    let loaded = resume(&g);
    assert!(!loaded.story.enabled);
    assert_eq!(loaded.active_gate(), 2);
    assert_eq!(loaded.floor_terrain(), g.floor_terrain());
    assert_eq!(loaded.scene, Scene::Dungeon);
}
#[test]
fn special_rooms_open_their_chests_and_continue_the_dive() {
    use dwm_port::{gates::special_room, rng::RomRng};
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.rom_room = Some(35);
    let gate = (1..GATE_FLOOR_CONFIGS.len())
        .find(|&i| FLOOR_TYPE_SELECTION2[GATE_FLOOR_CONFIGS[i].floor_type2][0] != 0)
        .unwrap();
    g.enter_gate(gate);
    // Floor 3 (index 2) with C899 bit 4 set and a treasure room chosen.
    let config = *g.gate_config();
    let seed = (0..=u16::MAX)
        .find(|&s| {
            let mut r = RomRng { state: s };
            s >> 8 & 0x10 != 0
                && special_room(&mut r, config.floor_type2, config.floor_type3).kind == 0
        })
        .unwrap();
    let room = special_room(
        &mut RomRng { state: seed },
        config.floor_type2,
        config.floor_type3,
    );
    g.dungeon_depth = 2;
    g.set_rom_rng(RomRng { state: seed });
    g.advance_gate_floor();
    assert_eq!(g.rom_room, Some(room.map));
    assert_eq!((g.player_x, g.player_y), (room.x, room.y));
    assert_eq!(g.story.get(0xc969), 0);
    assert_eq!(g.story.get(0xc926), 0xff);
    let chests = room.chests.unwrap();
    assert_eq!(
        (0..8).map(|i| g.story.get(0xd9cf + i)).collect::<Vec<_>>(),
        chests.to_vec()
    );
    // Open the first chest spot through its authored script.
    let spot = ROM_ROOMS.iter().find(|r| r.id == room.map).unwrap().screens[0].spots[0];
    (g.player_x, g.player_y, g.player_facing) = (spot.x, spot.y + 1, (0, -1));
    let bag = g.bag.len();
    g.interact();
    let mut shown = String::new();
    for _ in 0..2000 {
        g.tick_story();
        if !g.story.pages.is_empty() {
            shown += &g.story.pages.join(" ");
            g.handle_key(13);
        }
        if !g.story.active && g.story.pages.is_empty() {
            break;
        }
    }
    assert!(
        shown.contains(ITEMS[usize::from(chests[0])].name),
        "{shown}"
    );
    assert_eq!(g.bag.len(), bag + 1, "{:?}", g.story.error);
    assert_eq!(g.story.get(0xd9cf), 0);
    assert_eq!(*g.bag.last().unwrap(), usize::from(chests[0]));
    g.save_game();
    let loaded = resume(&g);
    assert_eq!(loaded.rom_room, Some(room.map));
    // The room's $80 exit is a staircase to the next maze floor.
    let exit = ROM_ROOMS.iter().find(|r| r.id == room.map).unwrap().screens[0].exits[0];
    assert_eq!(exit.gate, 0x80);
    g.resume_gate_dive();
    assert_eq!(g.scene, Scene::Dungeon);
    assert_eq!(g.dungeon_depth, 4);
    assert!(g.walkable(g.player_x, g.player_y));
}

#[test]
fn exploring_every_screen_of_a_floor_sets_the_exploration_code() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.rom_room = Some(35);
    g.enter_gate(1);
    assert_eq!(g.story.get(0xc969), 1);
    let used: Vec<i32> = (0..16)
        .filter(|&i| g.story.get(0xc940 + i as u16) & 0xf0 != 0xf0)
        .collect();
    assert!(used.iter().any(|&i| g.story.get(0xc950 + i as u16) == 1));
    g.story.set(0xc92d, 0);
    for &i in &used[1..] {
        g.mark_screen_explored(i % 4 * 10 + 3, i / 4 * 8 + 3);
    }
    g.mark_screen_explored(used[0] % 4 * 10, used[0] / 4 * 8);
    g.note_floor_exploration();
    let want = match used.len() {
        16 => 5,
        2 => 6,
        _ => 0,
    };
    assert_eq!(g.story.get(0xc92d), want, "{} screens", used.len());
}

#[test]
fn an_empty_floor_object_is_a_mimic_battle() {
    let mut found = None;
    for gate in 1..GATE_FLOOR_CONFIGS.len() {
        for _ in 0..40 {
            let (mut g, dir) = new_game();
            g.story.enabled = true;
            g.rom_room = Some(35);
            g.story.set(0xcab4, 2);
            g.enter_gate(gate);
            let mimic = g.floor_objects().into_iter().find(|r| r[1] == 0xff);
            if let Some(r) = mimic {
                found = Some((g, dir, r));
                break;
            }
        }
        if found.is_some() {
            break;
        }
    }
    let (mut g, _dir, r) = found.expect("no floor rolled a Mimic object");
    let (x, y) = (i32::from(r[2]), i32::from(r[3]));
    let (dx, dy) = [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|&(dx, dy)| g.walkable(x + dx, y + dy))
        .unwrap();
    g.player_x = x + dx;
    g.player_y = y + dy;
    g.move_player(-dx, -dy);
    assert_eq!((g.player_x, g.player_y), (x, y));
    assert_eq!(g.enemy_id, MIMIC_ENEMIES[2]);
    assert_eq!(g.scene, Scene::Message);
    assert_eq!(g.return_scene, Scene::Battle);
    assert!(g.battle_message.starts_with(&MIMIC_TEXT.replace('\n', " ")));
    let at = g
        .floor_objects()
        .iter()
        .position(|o| o[2..] == r[2..])
        .unwrap();
    assert_ne!(g.floor_objects()[at][0] & 0x80, 0);
}
