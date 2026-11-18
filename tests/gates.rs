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
