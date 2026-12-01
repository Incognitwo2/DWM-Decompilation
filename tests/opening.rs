mod common;
use common::*;
use dwm_port::{data::*, game::*, input::*, story::dialogue_pages};
use std::collections::HashSet;

use opening_route::{opening_to_gate, settle, walk_to};
#[test]
fn bedroom_hub_chests_first_gate_and_boss_story_form_one_playthrough() {
    let _ = opening_route::through_hale();
}

#[test]
fn bedroom_sleep_wake_and_kidnapping_use_scripted_poses_and_positions() {
    let (mut g, _dir) = new_game();
    g.start_new_game();
    let mut sleeping = false;
    let mut dance_step_checked = false;
    let mut walked_to_bed = false;
    let mut waking = false;
    let mut repositioned = false;
    let mut carried_sideways = false;
    let mut reached_wardrobe = false;
    let mut bedside = None;
    for _ in 0..10_000 {
        if !g.story.pages.is_empty() {
            g.handle_key(13);
        }
        let before = (g.story.hero.x, g.story.actors[0].x);
        let dance_step = g.story.bedroom_event_at(0x43a4)
            && g.story.moves.len() == 2
            && (34..64).contains(&before.0);
        // The movers read `C8A4` before the frame advances it; a lag
        // frame moves nobody.
        let still = g.story.frame & 3 == 1 || g.story.get(dwm_port::effects::VBLANK_BUSY) != 0;
        g.tick_story();
        if dance_step {
            let distance = if still { 0 } else { 2 };
            assert_eq!(g.story.hero.x, before.0 - distance);
            assert_eq!(g.story.actors[0].x, before.1 - distance);
            dance_step_checked |= distance == 2;
        }
        assert!(g.story.error.is_none(), "{:?}", g.story.error);
        let hero = &g.story.hero;
        // `$0E:$4514` steps Terry down 16 and left 16 into bed; `$4550`
        // takes him right 16 out of it, the ROM's own deltas.
        if g.story.bedroom_event_at(0x4514) && bedside.is_none() {
            bedside = Some((hero.x, hero.y));
        }
        if g.story.bedroom_event_at(0x4520) {
            // Terry steps left onto the mattress; he never leaves its row.
            assert_eq!(hero.y, 192);
            assert!(g.scripted_actor_frame(0).is_some());
            walked_to_bed |= (49..64).contains(&hero.x);
        }
        if !hero.hidden && !g.story.bedroom_event_at(0x4556) && g.story.pc > 0x4520 {
            if (0x4522..=0x4556).contains(&g.story.pc) {
                assert!(
                    g.rom_probe_walkable(hero.x + 8, hero.y + 8),
                    "Terry left the bedside floor at ({}, {})",
                    hero.x,
                    hero.y
                );
            }
            for bed_x in [48, 96] {
                assert!(
                    hero.x + 16 <= bed_x
                        || hero.x >= bed_x + 16
                        || hero.y + 16 <= 192
                        || hero.y >= 224,
                    "Terry overlapped a mattress at ({}, {}) during {:04x}",
                    hero.x,
                    hero.y,
                    g.story.pc
                );
            }
        }
        match (g.story.screen, g.story.pc) {
            (4, 0x453c) => {
                assert!(g.story.hero.hidden);
                assert_eq!(g.scripted_actor_frame(0), None);
                assert_eq!(g.story.actors[2].sprite, 0x50);
                assert_eq!(g.scripted_actor_frame(3), Some(0));
                sleeping = true;
            }
            (4, 0x453e) if g.story_waiting_for_direction() => {
                g.handle_key(13);
                g.tick_story();
                assert!(g.story_waiting_for_direction());
                assert_eq!(g.scripted_actor_frame(0), None);
                g.save_game();
                g = resume(&g);
                assert!(g.story_waiting_for_direction());
                HeldMovement::default().key_down(&mut g, DOWN);
            }
            (4, 0x4556) if !g.story.moving => {
                assert!(!g.story.hero.hidden);
                assert!(g.story.actors[2].hidden);
                let (x, y) = bedside.expect("Terry walked to the bed");
                assert_eq!((g.story.hero.x, g.story.hero.y), (x, y + 16));
                assert_eq!(g.story.hero.y, 192);
                waking = true;
            }
            _ => {}
        }
        if sleeping && waking && !g.story.active {
            break;
        }
    }
    assert!(dance_step_checked && walked_to_bed && sleeping && waking);

    walk_to(&mut g, 47, (9, 12));
    for _ in 0..200 {
        g.tick_walking(Some((1, 0)));
        g.tick_story();
        if g.story.screen == 5 && g.story.active {
            break;
        }
    }
    assert_eq!(g.story.screen, 5);
    for _ in 0..10_000 {
        if !g.story.pages.is_empty() {
            g.handle_key(13);
        }
        g.tick_story();
        assert!(g.story.error.is_none(), "{:?}", g.story.error);
        match g.story.pc {
            0x4990 if !repositioned => {
                assert_eq!(g.story.actors[2].x, 144);
                repositioned = true;
            }
            0x49a2 if g.story.moves.iter().any(|m| m.0 == 3) => {
                let sister = &g.story.actors[2];
                assert_eq!(sister.facing, 0);
                assert_eq!(sister.y, 192);
                assert_eq!(g.scripted_actor_frame(0), Some(0));
                carried_sideways = true;
            }
            0x4a9c => {
                assert_eq!(g.story.actors[2].x, 288);
                reached_wardrobe = true;
            }
            _ => {}
        }
        if !g.story.active {
            break;
        }
    }
    assert!(repositioned && carried_sideways && reached_wardrobe);
}

#[test]
fn cutscene_saves_restore_dialogue_motion_and_a_monsterless_party() {
    let (mut g, _dir) = new_game();
    g.start_new_game();
    let mut saw_dialogue = false;
    let mut saw_motion = false;
    for tick in 0..8000 {
        if tick % 71 == 0 || !saw_dialogue && !g.story.pages.is_empty() {
            saw_dialogue |= !g.story.pages.is_empty();
            saw_motion |= g.story.moving;
            let state = g.story.encode();
            let position = (g.player_x, g.player_y);
            g.save_game();
            g = resume(&g);
            assert_eq!(g.story.encode(), state);
            assert_eq!((g.player_x, g.player_y), position);
            assert!(g.party.is_empty());
        }
        if !g.story.pages.is_empty() {
            g.handle_key(13);
        }
        if g.story_waiting_for_direction() {
            g.handle_key(DOWN);
        }
        if !g.story.active {
            break;
        }
        g.tick_story();
    }
    assert!(saw_dialogue && saw_motion);
    assert!(!g.story.active);
    for key in [
        b'p' as i32,
        UP,
        DOWN,
        13,
        27,
        b'r' as i32,
        UP,
        DOWN,
        13,
        27,
        9,
        DOWN,
        13,
        UP,
        13,
        27,
    ] {
        g.handle_key(key);
    }
}
#[test]
fn original_yes_no_branches_and_text_pages_preserve_content() {
    let (mut g, _dir) = new_game();
    g.start_new_game();
    settle(&mut g);
    g.story_say(0x24);
    assert!(g.story.choice);
    while g.story.page + 1 < g.story.pages.len() {
        g.handle_key(13);
    }
    while !g.story.dialogue_ready() {
        g.tick_story();
    }
    g.handle_key(DOWN);
    g.handle_key(13);
    assert_eq!(g.story.get(0xc83c), 1);
    assert!(g.story.pages.is_empty());
    let text = "A very long named hero has arrived.\nThe second line.\u{c}Last page.";
    let pages = dialogue_pages(text);
    assert!(
        pages
            .iter()
            .all(|p| p.lines().count() <= 2 && p.lines().all(|l| l.chars().count() <= 18))
    );
    assert_eq!(
        pages.join(" ").split_whitespace().collect::<Vec<_>>(),
        text.split_whitespace().collect::<Vec<_>>()
    );
}

#[test]
#[ignore = "Requires SDL video; make check uses SDL_VIDEODRIVER=dummy"]
fn opening_assets_dialogue_and_empty_party_menus_render() {
    use dwm_port::{platform::Platform, render};
    let (mut g, _dir) = new_game();
    let mut platform = Platform::new().unwrap();
    fn capture(g: &mut Game, p: &mut Platform, name: &str) {
        render::draw(g, p);
        let pixels = p.pixels().unwrap();
        let colors: HashSet<_> = pixels.as_chunks::<4>().0.iter().collect();
        assert!(colors.len() >= 2, "{name} is blank");
        if let Ok(directory) = std::env::var("DWM_SCREENSHOT_DIR") {
            let directory = std::path::Path::new(&directory);
            std::fs::create_dir_all(directory).unwrap();
            let mut ppm = b"P6\n640 576\n255\n".to_vec();
            for pixel in pixels.as_chunks::<4>().0 {
                ppm.extend_from_slice(&pixel[..3]);
            }
            std::fs::write(directory.join(format!("opening-{name}.ppm")), ppm).unwrap();
        }
    }
    g.start_new_game();
    for _ in 0..10000 {
        g.tick_story();
        if !g.story.pages.is_empty() {
            break;
        }
    }
    capture(&mut g, &mut platform, "bedtime");
    let initial = platform.pixels().unwrap();
    assert_eq!(g.story.dialogue_visible(), 0);
    for _ in 0..32 {
        g.tick_story();
    }
    // The start overruns a VBlank, then a letter every other frame
    // (`C839`): "Milayou:Terry!", the free newline, then "W", as on the
    // cartridge (`tests/test_rom_story_timing.py`).
    assert_eq!(g.story.dialogue_visible(), 15);
    render::draw(&mut g, &mut platform);
    let animated = platform.pixels().unwrap();
    let fireplace_changed = (24 * 4..32 * 4).any(|y| {
        let start = (y * 640 + 72 * 4) * 4;
        initial[start..start + 16 * 4 * 4] != animated[start..start + 16 * 4 * 4]
    });
    assert!(fireplace_changed);
    g.save_game();
    g = resume(&g);
    assert_eq!(g.story.dialogue_visible(), 15);
    for _ in 0..10_000 {
        if g.story.bedroom_event_at(0x4556) && g.story.hero.x == 56 {
            break;
        }
        if !g.story.pages.is_empty() {
            g.handle_key(13);
        }
        if g.story_waiting_for_direction() {
            g.handle_key(DOWN);
        }
        g.tick_story();
    }
    assert!(g.story.bedroom_event_at(0x4556));
    assert_eq!(g.story.hero.x, 56);
    render::draw(&mut g, &mut platform);
    let bedside_step = platform.pixels().unwrap();
    g.story.pc = 0x4558;
    render::draw(&mut g, &mut platform);
    assert_eq!(platform.pixels().unwrap(), bedside_step);
    g.story.pc = 0x4556;
    settle(&mut g);
    walk_to(&mut g, 47, (10, 12));
    render::draw(&mut g, &mut platform);
    let wardrobe_room = platform.pixels().unwrap();
    g.story.frame += 32;
    render::draw(&mut g, &mut platform);
    assert_eq!(platform.pixels().unwrap(), wardrobe_room);
    walk_to(&mut g, 47, (9, 12));
    capture(&mut g, &mut platform, "wardrobe");
    walk_to(&mut g, 47, (18, 10));
    g.player_facing = (0, -1);
    g.handle_key(13);
    let mut distortion = None;
    let mut unlit = None;
    let mut lit = None;
    for _ in 0..10_000 {
        g.tick_story();
        match (g.rom_room, g.story.get(0xc905), g.story.get(0xc908)) {
            (Some(47), 2, 0) if g.story.get(0xc907) >= 16 && distortion.is_none() => {
                capture(&mut g, &mut platform, "greattree-departure");
                distortion = Some(platform.pixels().unwrap());
                g.save_game();
                let state = g.story.encode();
                g = resume(&g);
                assert_eq!(g.story.encode(), state);
            }
            (Some(8), 4, 3) if unlit.is_none() => {
                render::draw(&mut g, &mut platform);
                unlit = Some(platform.pixels().unwrap());
            }
            (Some(8), 6, 0) => {
                capture(&mut g, &mut platform, "greattree-illuminated");
                lit = Some(platform.pixels().unwrap());
                break;
            }
            _ => {}
        }
    }
    assert_ne!(distortion.unwrap(), unlit.as_ref().unwrap().as_slice());
    assert_ne!(lit.unwrap(), unlit.unwrap());
    settle(&mut g);
    walk_to(&mut g, 0, (14, 5));
    capture(&mut g, &mut platform, "king");
    for scene in [
        Scene::Party,
        Scene::FieldSkills,
        Scene::Storage,
        Scene::Inventory,
    ] {
        g.scene = scene;
        capture(&mut g, &mut platform, "no-monsters-menu");
    }
    opening_to_gate(&mut g);
    capture(&mut g, &mut platform, "beginning");
    g.start_battle(Some(1), false);
    capture(&mut g, &mut platform, "slime-battle");
    g.start_battle(Some(11), true);
    capture(&mut g, &mut platform, "hale-battle");
    let pixels = platform.pixels().unwrap();
    let sample =
        |x: usize, y: usize| &pixels[(y * 4 * 640 + x * 4) * 4..(y * 4 * 640 + x * 4) * 4 + 3];
    assert_eq!(
        sample(56, 48),
        &[255, 255, 213],
        "Empty portrait area must match the battle background (palette 7 colour 1, $6BFF)"
    );
    assert_eq!(
        sample(80, 72),
        &[8, 57, 255],
        "Hale's blue head uses palette index zero"
    );
    // Every selected early room state must have valid palettes and graphics.
    for room in ROM_ROOMS {
        for screen in room.screens {
            g.visit_rom_room(
                room.id,
                (screen.index % 4 * 10 + 5) as i32,
                (screen.index / 4 * 8 + 4) as i32,
            );
            g.story.set(screen.counter, screen.state);
            g.story.set(0xc850, 0);
            g.story.set(0xc856, 0);
            g.story.set(0xc89b, 0xd2);
            g.story.set(0xc89c, 0xd2);
            g.refresh_story_actors();
            render::draw(&mut g, &mut platform);
        }
    }
}
