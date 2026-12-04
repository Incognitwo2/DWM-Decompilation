mod common;
use common::*;
use dwm_port::{
    game::*,
    platform::{Color, Platform},
    render,
};
#[test]
#[ignore = "Requires SDL video; make check runs it with SDL_VIDEODRIVER=dummy"]
fn all_screens_render_and_native_resources_can_be_recreated() {
    let (mut g, _dir) = new_game();
    g.party.push(g.party[0].clone());
    g.party[0].learned_skills[0] = skill("Heal");
    g.bag = vec![1, 5, 7, 13, 19, 23];
    g.reserve.push(g.party[0].clone());
    g.enter_dungeon();
    let mut platform = Platform::new().unwrap();
    assert!(Platform::new().is_err());
    let mut images = vec![];
    // Legacy saves can contain compact maps. Rendering near the far edge must
    // clamp to their actual bounds rather than indexing a 40×32 floor.
    let floor = g.dungeon_map.clone();
    g.dungeon_map = vec![vec![b'.'; 10]; 8];
    g.player_x = 8;
    g.player_y = 6;
    render::draw(&mut g, &mut platform);
    g.dungeon_map = floor;
    for scene in [
        Scene::Title,
        Scene::Farm,
        Scene::Dungeon,
        Scene::MapOverview,
        Scene::Party,
        Scene::Storage,
        Scene::Inventory,
        Scene::FieldSkills,
        Scene::Breeding,
        Scene::Message,
        Scene::GameOver,
    ] {
        g.scene = scene;
        g.player_x = 1;
        g.player_y = 5;
        g.return_scene = Scene::Dungeon;
        g.battle_message="A MESSAGE THAT SPANS MULTIPLE LINES SO THE PAGINATED BATTLE RESULTS ARE ALSO RENDERED.".into();
        render::draw(&mut g, &mut platform);
        let pixels = platform.pixels().unwrap();
        let colors: std::collections::HashSet<_> = pixels.as_chunks::<4>().0.iter().collect();
        assert!(colors.len() >= 2, "{scene:?} rendered a blank screen");
        images.push(pixels);
    }
    g.start_battle(Some(11), true);
    for species in dwm_port::data::PORTRAIT_SPECIES {
        let Some(enemy) = dwm_port::data::ENEMIES
            .iter()
            .find(|row| row.species_id == species && row.stats.hp > 0)
        else {
            continue;
        };
        g.start_battle(Some(enemy.id), false);
        render::draw(&mut g, &mut platform);
    }
    g.start_battle(Some(11), true);
    render::draw(&mut g, &mut platform);
    images.push(platform.pixels().unwrap());
    g.in_skill_menu = true;
    render::draw(&mut g, &mut platform);
    images.push(platform.pixels().unwrap());
    g.in_target_menu = true;
    render::draw(&mut g, &mut platform);
    images.push(platform.pixels().unwrap());
    g.scene = Scene::Inventory;
    render::draw(&mut g, &mut platform);
    g.scene = Scene::FieldSkills;
    render::draw(&mut g, &mut platform);
    g.scene = Scene::Breeding;
    g.breed_phase = 2;
    g.breed_parent_a = Some(0);
    g.breed_parent_b = Some(1);
    g.breed_result = Some(8);
    render::draw(&mut g, &mut platform);
    assert!(
        images.windows(2).all(|pair| pair[0] != pair[1]),
        "Distinct screens unexpectedly have identical framebuffers"
    );
    if let Ok(directory) = std::env::var("DWM_SCREENSHOT_DIR") {
        let directory = std::path::Path::new(&directory);
        std::fs::create_dir_all(directory).unwrap();
        for (name, index) in [
            ("title", 0),
            ("farm", 1),
            ("dungeon", 2),
            ("party", 4),
            ("inventory", 6),
            ("message", 9),
            ("battle", 11),
            ("skills", 12),
            ("targets", 13),
        ] {
            let mut ppm = b"P6\n640 576\n255\n".to_vec();
            for pixel in images[index].as_chunks::<4>().0 {
                ppm.extend_from_slice(&pixel[..3]);
            }
            std::fs::write(directory.join(format!("{name}.ppm")), ppm).unwrap();
        }
    }
    // Render every decoded early-room screen, including its original NPC cast.
    for room in dwm_port::data::ROM_ROOMS {
        for screen in room.screens {
            g.visit_rom_room(
                room.id,
                (screen.index % 4) as i32 * 10 + 5,
                (screen.index / 4) as i32 * 8 + 4,
            );
            render::draw(&mut g, &mut platform);
            if let Ok(directory) = std::env::var("DWM_SCREENSHOT_DIR") {
                let mut ppm = b"P6\n640 576\n255\n".to_vec();
                for pixel in platform.pixels().unwrap().as_chunks::<4>().0 {
                    ppm.extend_from_slice(&pixel[..3]);
                }
                std::fs::write(
                    std::path::Path::new(&directory)
                        .join(format!("rom-room-{}-{}.ppm", room.id, screen.index)),
                    ppm,
                )
                .unwrap();
            }
        }
    }
    g.start_sandbox_game();
    g.enter_dungeon();
    render::draw(&mut g, &mut platform);
    if let Ok(directory) = std::env::var("DWM_SCREENSHOT_DIR") {
        let mut ppm = b"P6\n640 576\n255\n".to_vec();
        for pixel in platform.pixels().unwrap().as_chunks::<4>().0 {
            ppm.extend_from_slice(&pixel[..3]);
        }
        std::fs::write(
            std::path::Path::new(&directory).join("rom-dungeon.ppm"),
            ppm,
        )
        .unwrap();
    }
    g.open_field_menu();
    for options in [false, true] {
        g.field_options = options;
        render::draw(&mut g, &mut platform);
        if let Ok(directory) = std::env::var("DWM_SCREENSHOT_DIR") {
            let mut ppm = b"P6\n640 576\n255\n".to_vec();
            for pixel in platform.pixels().unwrap().as_chunks::<4>().0 {
                ppm.extend_from_slice(&pixel[..3]);
            }
            std::fs::write(
                std::path::Path::new(&directory).join(if options {
                    "options.ppm"
                } else {
                    "field-menu.ppm"
                }),
                ppm,
            )
            .unwrap();
        }
    }
    platform.fill(0, 0, 160, 144, Color(255, 255, 255));
    let empty = platform.pixels().unwrap();
    platform.text(5, 15, "DRAGON WARRIOR MONSTERS 0123456789", Color(0, 0, 0));
    let text = platform.pixels().unwrap();
    assert!(
        empty.iter().zip(text).filter(|(a, b)| **a != *b).count() > 100,
        "FreeType glyphs were not drawn"
    );
    platform.fill(0, 0, 160, 144, Color(255, 255, 255));
    platform.text(5, 15, "A?B", Color(0, 0, 0));
    let replacement_text = platform.pixels().unwrap();
    platform.fill(0, 0, 160, 144, Color(255, 255, 255));
    platform.text(5, 15, "A😀B", Color(0, 0, 0));
    assert!(platform.pixels().unwrap() == replacement_text);
    assert_eq!(platform.text_width("A😀B"), platform.text_width("A?B"));
    drop(platform);
    let mut recreated = Platform::new().unwrap();
    while recreated.poll_event().is_some() {}
    render::draw(&mut g, &mut recreated);
}
