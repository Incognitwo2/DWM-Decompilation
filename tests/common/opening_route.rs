//! Shared fresh-game opening route; combat outcomes are injected at the boss.
use super::*;
use dwm_port::{data::*, input::*};
use std::collections::{HashSet, VecDeque};
/// Advance cutscenes with the same confirmations as the player. The only
/// service selection is Pulio's first PICK UP, followed by leaving the menu.
pub fn settle(g: &mut Game) {
    for _ in 0..30000 {
        assert!(g.story.error.is_none(), "{:?}", g.story.error);
        // Pulio's farm (`$12:$442D`): PICK UP the starter while the party is
        // empty, then leave.
        if g.story.pages.is_empty()
            && let Some(f) = &g.farm
            && let Some(c) = f.active
        {
            use dwm_port::farm::Cursor;
            let key = match c {
                Cursor::Main if g.party.is_empty() && f.main & 0x7f != 1 => DOWN,
                Cursor::Main if g.party.is_empty() => 13,
                Cursor::Grid => 13,
                Cursor::Confirm if f.confirm & 0x7f != 1 => DOWN,
                Cursor::Confirm => 13,
                _ => 27,
            };
            g.handle_key(key);
        }
        if let Some(key) = super::naming_key(g) {
            g.handle_key(key);
        } else if !g.story.pages.is_empty() {
            g.handle_key(13);
        }
        if g.story_waiting_for_direction() {
            g.handle_key(DOWN);
        }
        if !g.story.active
            && g.story.pages.is_empty()
            && !g.story.naming
            && g.story.get(0xc850) == 0
            && g.story.get(0xf310) == 0
            && !g.camera_scrolling()
        {
            return;
        }
        g.tick_story();
    }
    panic!(
        "Event stalled at {:02x}:{:04x} {:?}",
        g.story.bank, g.story.pc, g.naming
    );
}
fn path(g: &Game, target: impl Fn(i32, i32) -> bool) -> Vec<(i32, i32)> {
    let start = (g.player_x, g.player_y);
    let mut seen = HashSet::from([start]);
    let mut queue = VecDeque::from([(start, vec![])]);
    while let Some(((x, y), steps)) = queue.pop_front() {
        if target(x, y) {
            return steps;
        }
        for (dx, dy) in [(0, -1), (0, 1), (-1, 0), (1, 0)] {
            let next = (x + dx, y + dy);
            if seen.insert(next) && g.walkable(next.0, next.1) {
                let mut p = steps.clone();
                p.push((dx, dy));
                queue.push_back((next, p));
            }
        }
    }
    panic!("No path in {:?} from {start:?}", g.rom_room);
}
pub fn walk_to(g: &mut Game, map: usize, target: (i32, i32)) {
    let mut held = HeldMovement::default();
    for _ in 0..400 {
        if g.rom_room != Some(map) || (g.player_x, g.player_y) == target {
            return;
        }
        let (dx, dy) = path(g, |x, y| (x, y) == target)[0];
        let key = match (dx, dy) {
            (0, -1) => UP,
            (0, 1) => DOWN,
            (-1, 0) => LEFT,
            _ => RIGHT,
        };
        let old = (g.player_x, g.player_y);
        held.key_down(g, key);
        for _ in 0..100 {
            g.tick_walking(held.direction());
            g.tick_story();
            if g.scene == Scene::Message {
                dismiss(g);
            }
            if !g.field_control_available() {
                held.release(key);
                settle(g);
                break;
            }
            if (g.player_x, g.player_y) != old {
                break;
            }
        }
        held.release(key);
    }
    panic!(
        "Walking stalled in {:?} at {:?}",
        g.rom_room,
        g.field_position()
    );
}
pub fn talk_up(g: &mut Game) {
    g.player_facing = (0, -1);
    g.handle_key(13);
    settle(g);
}
pub fn opening_to_gate(g: &mut Game) {
    g.start_new_game();
    settle(g);
    assert_eq!(g.rom_room, Some(47));
    assert!(g.party.is_empty());
    walk_to(g, 47, (10, 12)); // Warubou emerges from the right-hand wardrobe.
    walk_to(g, 47, (9, 12)); // Milayou's kidnapping and Watabou's arrival.
    walk_to(g, 47, (18, 10));
    talk_up(g);
    assert_eq!(g.rom_room, Some(0));
    assert!(g.story.flag(1));
    walk_to(g, 0, (14, 5));
    assert!(g.story.flag(2));
    assert!(g.party.is_empty());
    assert_eq!(
        g.reserve.len(),
        1,
        "The King gives Slib before the farm visit"
    );
    assert_eq!(g.reserve[0].display_name(), "Slib");
    walk_to(g, 0, (17, 13));
    assert_eq!(g.rom_room, Some(4));
    walk_to(g, 4, (15, 12));
    talk_up(g);
    assert_eq!(g.party.len(), 1);
    assert_eq!(g.party[0].species, 8);
    assert_eq!(g.party[0].display_name(), "Slib");
    assert!(g.story.flag(7));
    assert!(g.reserve.is_empty());
    walk_to(g, 4, (17, 13));
    walk_to(g, 0, (14, 5));
    assert!(g.story.flag(8));
    assert_eq!(g.story.get(0xd92b), 1);
    assert!(
        !g.story.flag(0xf1),
        "Later tournament scenes must not run during the opening"
    );
    // Both original chests unlock after the King asks Terry to catch Hale.
    walk_to(g, 0, (3, 3));
    talk_up(g);
    assert!(g.story.flag(0x3a));
    assert_eq!(g.bag, vec![1]);
    walk_to(g, 0, (4, 3));
    talk_up(g);
    assert!(g.story.flag(0x3b));
    assert_eq!(g.bag, vec![1, 1]);
    talk_up(g);
    assert_eq!(g.bag, vec![1, 1], "Opened chest cannot give another Herb");
    walk_to(g, 0, (12, 13));
    assert_eq!(g.rom_room, Some(3));
    walk_to(g, 3, (14, 1));
    assert_eq!(g.rom_room, Some(35));
    walk_to(g, 35, (8, 6));
    talk_up(g);
    walk_to(g, 35, (7, 2));
    for _ in 0..24 {
        g.tick_walking(Some((1, 0)));
        settle(g);
        if g.scene == Scene::Dungeon {
            break;
        }
    }
    assert_eq!(g.scene, Scene::Dungeon);
}
pub fn through_hale() -> (Game, TestDir) {
    let (mut g, dir) = new_game();
    opening_to_gate(&mut g);
    assert_eq!(g.rom_maze_cells.unwrap().len(), 16);
    g.save_game();
    g = resume(&g);
    for _ in 0..10 {
        // Combat has independent round tests. This route check suppresses random
        // battles so it can exercise every floor and the original boss event.
        g.encounter_counter = 100000;
        let (sx, sy) = (g.stairs_x, g.stairs_y);
        let mut target = (g.player_x, g.player_y);
        for (dx, dy) in path(&g, |x, y| (x - sx).abs() + (y - sy).abs() <= 1) {
            target.0 += dx;
            target.1 += dy;
        }
        let room = g.rom_room.unwrap();
        walk_to(&mut g, room, target);
        g.handle_key(13);
        settle(&mut g);
        if g.rom_room == Some(48) {
            break;
        }
    }
    assert_eq!(g.rom_room, Some(48));
    walk_to(&mut g, 48, (1, 3));
    g.player_facing = (0, -1);
    g.handle_key(13);
    for _ in 0..10000 {
        if g.scene == Scene::Battle {
            break;
        }
        // The encounter line (`$50:$5D29`) opens the battle once the
        // `$51:$4033` fade-in has run.
        if g.scene == Scene::Message && g.return_scene == Scene::Battle {
            g.handle_key(13);
            g.tick_story();
            continue;
        }
        if !g.story.pages.is_empty() {
            g.handle_key(13);
        }
        g.tick_story();
    }
    assert_eq!(g.scene, Scene::Battle);
    assert!(g.boss_encounter);
    assert_eq!(g.enemy_id, GATE_BOSS_ENCOUNTERS[0].fight_eid);
    g.save_game();
    g = resume(&g);
    // The combat engine's victory callback must resume this exact event.
    g.complete_win(&mut String::new());
    dismiss(&mut g);
    settle(&mut g);
    assert_eq!(g.rom_room, Some(0));
    assert_eq!(g.scene, Scene::Farm);
    assert!(g.party.iter().chain(&g.reserve).any(|m| m.species == 9));
    assert!(g.story.flag(0x10));
    assert_eq!(g.story.get(0xd968), 1);
    assert_eq!(g.story.get(0xd976), 1);
    assert!(!g.story.services);
    assert_eq!(g.dungeon_depth, 1);
    assert!(
        g.party
            .iter()
            .chain(&g.reserve)
            .any(|m| m.display_name() == "Hale")
    );
    g.save_game();
    let loaded = resume(&g);
    assert_eq!(loaded.story.encode(), g.story.encode());
    assert_eq!(loaded.party, g.party);
    assert_eq!(loaded.reserve, g.reserve);
    (g, dir)
}
