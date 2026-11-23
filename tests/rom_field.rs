mod common;
use common::*;
use dwm_port::{data::*, game::*};
use std::collections::{HashSet, VecDeque};
fn path(g: &Game, start: (i32, i32), end: (i32, i32)) -> Vec<(i32, i32)> {
    let mut queue = VecDeque::from([(start, vec![])]);
    let mut seen = HashSet::from([start]);
    while let Some(((x, y), steps)) = queue.pop_front() {
        if (x, y) == end {
            return steps;
        }
        for (dx, dy) in [(0, -1), (0, 1), (-1, 0), (1, 0)] {
            let next = (x + dx, y + dy);
            if seen.insert(next) && g.rom_walkable(next.0, next.1) {
                let mut p = steps.clone();
                p.push((dx, dy));
                queue.push_back((next, p));
            }
        }
    }
    panic!(
        "No field path from {start:?} to {end:?} in {:?}",
        g.rom_room
    );
}
#[test]
fn new_journey_uses_rom_rooms_and_persists_its_floor_graphics() {
    let (mut g, _dir) = new_game();
    g.start_sandbox_game();
    assert_eq!(g.rom_room, Some(4));
    assert!(g.rom_walkable(17, 13));
    // The Farm door leads into the original Castle's lower-right screen.
    g.player_x = 17;
    g.player_y = 14;
    g.move_player(0, -1);
    assert_eq!(g.rom_room, Some(0));
    let steps = path(&g, (g.player_x, g.player_y), (12, 13));
    for (dx, dy) in steps {
        g.move_player(dx, dy);
    }
    assert_eq!(g.rom_room, Some(3));
    g.player_facing = (0, 1);
    g.interact();
    assert_eq!(g.rom_room, Some(35));
    let steps = path(&g, (g.player_x, g.player_y), (8, 2));
    for (dx, dy) in steps {
        g.move_player(dx, dy);
    }
    assert_eq!(g.scene, Scene::Dungeon);
    g.save_game();
    let loaded = resume(&g);
    assert_eq!(loaded.rom_room, g.rom_room);
    assert_eq!(loaded.rom_maze_cells, g.rom_maze_cells);
    assert_eq!(loaded.rom_maze_pattern, g.rom_maze_pattern);
    assert_eq!(loaded.dungeon_map, g.dungeon_map);
    assert!(g.encode_save().starts_with("DWM_NATIVE_SAVE_13"));
    let before = g.encode_save();
    // Truncate the required body, not the optional tendency trailer.
    let body = before
        .split_once("TENDENCIES")
        .map_or(before.as_str(), |(body, _)| body);
    assert!(
        g.decode_save(body.trim_end().rsplit_once('\n').unwrap().0)
            .is_err()
    );
    assert_eq!(g.encode_save(), before);
}
#[test]
fn original_boss_room_is_playable_before_the_boss_fight() {
    let (mut g, _dir) = new_game();
    g.start_sandbox_game();
    g.enter_dungeon();
    g.dungeon_depth = GATE_FLOOR_CONFIGS[0].last_floor as i32 - 1;
    g.player_x = g.stairs_x;
    g.player_y = g.stairs_y;
    g.interact();
    assert_eq!(g.rom_room, Some(48));
    assert_eq!(g.scene, Scene::Farm);
    let steps = path(&g, (g.player_x, g.player_y), (1, 3));
    for (dx, dy) in steps {
        g.move_player(dx, dy);
    }
    g.player_facing = (0, -1);
    g.interact();
    assert_eq!(
        g.return_scene,
        Scene::Battle,
        "the encounter line comes first"
    );
    dismiss(&mut g);
    assert_eq!(g.scene, Scene::Battle);
    assert!(g.boss_encounter);
    assert_eq!(g.enemy_id, GATE_BOSS_ENCOUNTERS[0].fight_eid);
    let mut result = String::new();
    g.complete_win(&mut result);
    assert_eq!(g.rom_room, Some(4));
    assert_eq!(g.return_scene, Scene::Farm);
    assert!(g.rom_walkable(g.player_x, g.player_y));
}

#[test]
fn a_step_across_a_screen_edge_is_never_blocked_by_the_next_screen() {
    // ROM0 `$1E31` gives class `$0F` for a probe outside the visible screen,
    // so only the map bounds block it. Find a solid cell just past an edge.
    let (mut g, _dir) = new_game();
    let mut checked = 0;
    for room in ROM_ROOMS.iter().filter(|r| r.width > 10) {
        g.visit_rom_room(room.id, 9, 0);
        g.scene = Scene::Farm;
        for y in 0..room.height.min(8) {
            let Some(next) = g.rom_screen(10, y) else {
                continue;
            };
            if next.collision[(y % 8 * 10) as usize] || g.rom_screen(9, y).is_none() {
                continue;
            }
            g.player_x = 9;
            g.player_y = y;
            g.reset_camera();
            assert!(
                g.can_walk_from(9 * 16, y * 16, 1, 0),
                "room {} row {y}",
                room.id
            );
            checked += 1;
        }
    }
    assert!(checked > 0);
    // The map edge still blocks.
    g.visit_rom_room(4, 0, 0);
    g.reset_camera();
    assert!(!g.can_walk_from(0, 0, -1, 0));
}
