mod common;
use common::*;
use dwm_port::{data::*, game::*};

fn field() -> (Game, TestDir) {
    let (mut g, dir) = new_game();
    g.story.enabled = true;
    // Pick an authored, unobstructed room interior, away from event spots.
    'rooms: for room in ROM_ROOMS.iter().filter(|r| r.id < 32) {
        g.visit_rom_room(room.id, 0, 0);
        g.story.active = false;
        g.story.set(0xc850, 0);
        g.story.set(0xc856, 0);
        for y in 1..room.height - 3 {
            for x in 5..room.width - 3 {
                if (y..y + 3).all(|yy| (x..x + 3).all(|xx| g.rom_walkable(xx, yy)))
                    && (x / 10 == (x + 2) / 10)
                    && (y / 8 == (y + 2) / 8)
                    && g.rom_screen(x, y)
                        .is_some_and(|s| s.exits.is_empty() && s.spots.is_empty())
                {
                    g.player_x = x;
                    g.player_y = y;
                    g.refresh_story_actors();
                    g.reset_camera();
                    break 'rooms;
                }
            }
        }
    }
    g.player_facing = (1, 0);
    g.story.hero.facing = 3;
    assert!(g.rom_walkable(g.player_x + 2, g.player_y + 2));
    (g, dir)
}
#[test]
fn released_walking_finishes_the_cell_and_restores_partial_steps_from_saves() {
    let (mut g, _dir) = field();
    let origin = g.field_position();
    for frame in 1..=10 {
        g.tick_walking(Some((1, 0)));
        assert_eq!(g.field_position(), (origin.0 + frame * 3 / 4, origin.1));
    }
    assert_eq!((g.player_x * 16, g.player_y * 16), origin);
    g.save_game();
    let mut loaded = resume(&g);
    for _ in 0..40 {
        g.tick_walking(None);
        loaded.tick_walking(None);
        assert_eq!(g.field_position(), loaded.field_position());
    }
    assert_eq!(g.field_position(), (origin.0 + 16, origin.1));
    assert_eq!(g.player_x, origin.0 / 16 + 1);
    assert!(!g.walking_in_progress());
}
#[test]
fn turns_wait_for_cell_completion_and_followers_trace_the_pixels() {
    let (mut g, _dir) = field();
    let (x, y) = g.field_position();
    for _ in 0..43 {
        g.tick_walking(Some((1, 0)))
    }
    assert_eq!(g.field_position(), (x + 32, y));
    assert_eq!(g.player_x, x / 16 + 2);
    let trail = g.walking_trail().unwrap();
    // The walker starts with a trail seeded behind Terry, so it is full.
    assert_eq!(trail.len(), 48);
    assert_eq!(trail[15], (x + 16, y));
    assert_eq!(trail[31], (x, y));
    for _ in 0..30 {
        g.tick_walking(Some((0, 1)))
    }
    let trail = g.walking_trail().unwrap();
    assert!(
        trail
            .windows(2)
            .all(|p| (p[0].0 - p[1].0).abs() + (p[0].1 - p[1].1).abs() == 1)
    );
    assert!(trail.iter().any(|&(px, py)| px == x + 32 && py > y));
    assert!(trail.iter().any(|&(px, py)| px < x + 32 && py == y));
}
#[test]
fn menus_cutscenes_and_warps_take_control_without_position_leaks() {
    let (mut g, _dir) = field();
    for _ in 0..10 {
        g.tick_walking(Some((1, 0)))
    }
    let p = g.field_position();
    g.open_field_menu();
    for _ in 0..20 {
        g.tick_walking(Some((1, 0)))
    }
    assert_eq!(g.field_position(), p);
    g.handle_key(27);
    g.story.active = true;
    g.tick_walking(Some((1, 0)));
    assert_eq!(g.field_position(), p);
    g.visit_rom_room(47, 3, 12);
    assert_eq!(g.field_position(), (48, 192));
    assert!(g.walking_trail().is_none());
}
#[test]
fn walls_and_authored_npcs_block_pixel_walking() {
    let (mut g, _dir) = field();
    let room = g.rom_location().unwrap();
    // Walk toward the map edge for far longer than it takes to reach a wall.
    for _ in 0..room.width * 32 {
        g.tick_walking(Some((-1, 0)))
    }
    let stopped = g.field_position();
    for _ in 0..100 {
        g.tick_walking(Some((-1, 0)))
    }
    assert_eq!(g.field_position(), stopped);
    assert!(stopped.0 >= 0);
    assert!(g.walkable(g.player_x, g.player_y));
}

#[test]
fn authored_npc_occupancy_stops_the_player_before_overlap() {
    let (mut g, _dir) = field();
    let (x, y) = g.field_position();
    g.story.actors.push(dwm_port::story::Actor {
        x: x + 16,
        y,
        sprite: 1,
        ..Default::default()
    });
    for _ in 0..60 {
        g.tick_walking(Some((1, 0)))
    }
    let stop = g.field_position();
    assert!(stop.0 < x + 16);
    for _ in 0..60 {
        g.tick_walking(Some((1, 0)))
    }
    assert_eq!(stop, g.field_position());
    assert_eq!(g.player_facing, (1, 0));
}

#[test]
#[ignore = "Requires SDL video; make check uses the dummy driver"]
fn room_camera_stays_on_its_pane_during_a_partial_step() {
    use dwm_port::{platform::Platform, render};
    let (mut g, _dir) = field();
    let mut p = Platform::new().unwrap();
    render::draw(&mut g, &mut p);
    let before = p.pixels().unwrap();
    let camera = g.camera_position();
    let cell = (g.player_x, g.player_y);
    for _ in 0..2 {
        g.tick_walking(Some((1, 0)));
        g.tick_story();
    }
    assert_eq!((g.player_x, g.player_y), cell);
    assert_eq!(g.camera_position(), camera);
    render::draw(&mut g, &mut p);
    let after = p.pixels().unwrap();
    assert_ne!(before, after, "Terry's partial step must be visible");
    assert_eq!(
        &before[..640 * 48 * 4],
        &after[..640 * 48 * 4],
        "the upper background must stay fixed"
    );
}

#[test]
fn pixel_walking_enters_a_door_through_the_normal_fade_transition() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    for flag in [1, 2, 7, 8] {
        g.story.set_flag(flag, true)
    }
    g.visit_rom_room(4, 16, 13);
    g.story.active = false;
    g.story.set(0xc850, 0);
    g.story.set(0xc856, 0);
    for _ in 0..40 {
        g.tick_walking(Some((1, 0)));
        if g.story.get(0xf310) != 0 {
            break;
        }
    }
    assert_eq!(
        g.story.get(0xf310),
        1,
        "the authored Farm exit must trigger"
    );
    for _ in 0..100 {
        g.tick_story();
        if g.rom_room == Some(0) {
            break;
        }
    }
    assert_eq!(g.rom_room, Some(0));
    assert!(g.walking_trail().is_none());
}

#[test]
fn dungeon_steps_roll_encounters_once_per_cell_and_survive_partial_step_saves() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.visit_rom_room(35, 7, 6);
    g.story.active = false;
    g.story.set(0xc850, 0);
    g.story.set(0xc856, 0);
    g.enter_dungeon();
    g.encounter_counter = 5000;
    g.floor_items.clear();
    let (x, y) = (1..30)
        .find_map(|y| {
            (1..37)
                .find(|&x| (x..x + 3).all(|xx| g.walkable(xx, y)))
                .map(|x| (x, y))
        })
        .unwrap();
    g.player_x = x;
    g.player_y = y;
    g.reset_walking();
    g.player_facing = (1, 0);
    let before = g.steps_since_fight;
    for _ in 0..43 {
        g.tick_walking(Some((1, 0)))
    }
    assert_eq!(g.steps_since_fight, before + 2);
    assert_eq!(g.field_position(), ((x + 2) * 16, y * 16));
    for _ in 0..8 {
        g.tick_walking(Some((-1, 0)))
    }
    g.save_game();
    let mut loaded = resume(&g);
    assert_eq!(loaded.field_position(), g.field_position());
    g.tick_walking(Some((-1, 0)));
    loaded.tick_walking(Some((-1, 0)));
    assert_eq!(loaded.field_position(), g.field_position());
}

#[test]
fn terry_can_walk_after_the_actual_bedroom_intro() {
    let (mut g, _dir) = new_game();
    g.start_new_game();
    for _ in 0..10000 {
        g.tick_story();
        if !g.story.pages.is_empty() {
            g.handle_key(13)
        }
        if g.story_waiting_for_direction() {
            g.handle_key(dwm_port::input::DOWN);
        }
        if !g.story.active && g.story.pages.is_empty() && g.story.get(0xc850) == 0 {
            break;
        }
    }
    assert_eq!(g.rom_room, Some(47));
    assert!(g.field_control_available());
    let landing = g.field_position();
    assert!(g.walkable(g.player_x, g.player_y));
    g.save_game();
    g = resume(&g);
    assert_eq!(g.field_position(), landing);
    assert_eq!((g.player_x, g.player_y), (4, 12));
    let mut held = dwm_port::input::HeldMovement::default();
    held.key_down(&mut g, dwm_port::input::DOWN);
    let before = g.field_position();
    for _ in 0..30 {
        g.tick_walking(held.direction());
        g.tick_story()
    }
    held.release(dwm_port::input::DOWN);
    assert!(
        g.field_position().1 > before.1,
        "Terry must leave his landing position"
    );
}

#[test]
fn runtime_routes_arrows_to_dialogue_choices_and_naming_before_walking() {
    use dwm_port::input::*;
    let (mut g, _dir) = field();
    let mut held = HeldMovement::default();
    held.key_down_from(&mut g, InputSource::ControllerStick(1), RIGHT);
    assert_eq!(held.direction(), Some((1, 0)));
    g.story_say(0x24);
    while g.story.page + 1 < g.story.pages.len() {
        held.key_down(&mut g, 13)
    }
    while !g.story.dialogue_ready() {
        g.tick_story();
    }
    let p = g.field_position();
    held.key_down_from(&mut g, InputSource::ControllerButton(1), DOWN);
    assert_eq!(g.story.answer, 1);
    assert_eq!(held.direction(), None);
    g.tick_walking(held.direction());
    assert_eq!(g.field_position(), p);
    held.key_down(&mut g, 13);
    assert_eq!(g.story.get(0xc83c), 1);
    assert!(g.story.pages.is_empty());
    g.story.naming = true;
    g.open_naming(dwm_port::naming::NameTarget::Hero);
    g.tick_naming();
    held.key_down(&mut g, b'w' as i32);
    // Up from the grid's top row wraps to its last (`$09:$634D`).
    assert_eq!(g.naming.as_ref().map(|n| n.row), Some(4));
    assert_eq!(held.direction(), None);
}

#[test]
fn hero_animation_uses_original_walk_and_idle_frame_delays() {
    let (mut g, _dir) = field();
    // $02:$41D1: frame 1/$0B, frame 0/$0B; the loader tick adds one.
    for tick in 0..25 {
        g.tick_walking(Some((1, 0)));
        assert_eq!(g.walk_frame, tick % 25 < 12);
    }
    // Release completes the current cell before selecting the idle sequence.
    for _ in 0..40 {
        if !g.walking_in_progress() {
            break;
        }
        g.tick_walking(None);
    }
    // $02:$41BF: frame 0/$20, frame 1/$20 when standing.
    for tick in 0..67 {
        g.tick_walking(None);
        assert_eq!(g.walk_frame, tick % 67 >= 33);
    }
    g.tick_walking(Some((0, 1)));
    assert!(g.walk_frame, "turning starts the original walking sequence");
}

#[test]
fn camera_scrolls_in_eight_pixel_steps_and_cutscenes_keep_their_screen() {
    let (mut g, _dir) = field();
    let room = g.rom_location().unwrap();
    assert!(room.width >= 20);
    g.player_x = 9;
    g.player_y = 2;
    g.refresh_story_actors();
    g.reset_walking();
    g.reset_camera();
    g.story.hero.x = 145;
    g.tick_camera();
    assert!(g.camera_scrolling());
    assert_eq!(g.camera_position(), (0, 0));
    for _ in 0..3 {
        g.tick_camera();
    }
    for x in 1..=20 {
        g.tick_camera();
        assert_eq!(g.camera_position(), (x * 8, 0));
    }
    assert!(!g.camera_scrolling());
    g.visit_rom_room(47, 3, 12);
    let camera = g.camera_position();
    assert_eq!(camera, (0, 128));
    g.story.hero.x = 180;
    g.story.hero.y = 160;
    for _ in 0..50 {
        g.tick_camera();
    }
    assert_eq!(
        g.camera_position(),
        camera,
        "a script must not drag the camera"
    );
}

#[test]
fn decorative_carpet_subtiles_cannot_trap_a_committed_step() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    let mut checked = 0;
    for map in [0, 47] {
        let room = ROM_ROOMS.iter().find(|r| r.id == map).unwrap();
        for screen in room.screens.iter().filter(|s| s.state == 0) {
            for y in 1..7 {
                for x in 1..9 {
                    let at = (y * 2 + 1) * 32 + x * 2 + 1;
                    let mixed = screen.layout[at] >= room.threshold
                        && [at - 33, at - 32, at - 1]
                            .iter()
                            .any(|&i| screen.layout[i] < room.threshold);
                    if !mixed {
                        continue;
                    }
                    let target = (
                        (screen.index % 4 * 10 + x) as i32,
                        (screen.index / 4 * 8 + y) as i32,
                    );
                    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        let start = (target.0 - dx, target.1 - dy);
                        g.visit_rom_room(map, start.0, start.1);
                        g.story.active = false;
                        g.story.set(0xc850, 0);
                        g.story.set(0xc856, 0);
                        g.story.actors.clear();
                        if !g.walkable(start.0, start.1)
                            || !g.can_walk_from(start.0 * 16, start.1 * 16, dx, dy)
                        {
                            continue;
                        }
                        g.player_facing = (dx, dy);
                        for _ in 0..3 {
                            g.tick_walking(Some((dx, dy)));
                        }
                        for _ in 0..50 {
                            g.tick_walking(None);
                        }
                        assert_eq!(
                            (g.player_x, g.player_y),
                            target,
                            "map {map} carpet {target:?} from {start:?}"
                        );
                        assert_eq!(g.field_position(), (target.0 * 16, target.1 * 16));
                        checked += 1;
                    }
                }
            }
        }
    }
    assert!(
        checked >= 4,
        "must exercise real mixed decorative tiles: {checked}"
    );
}
