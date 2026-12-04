mod common;
use common::*;
use dwm_port::{audio::AudioEvent, cinema::Recording, data::*, game::*};

/// Starts mode `C88A`/`C88B` the way `$3E` does once its fade-out ends.
fn start_cinema(mode: u8, scene: u8) -> (Game, TestDir) {
    let (mut g, dir) = new_game();
    g.story.enabled = true;
    g.visit_rom_room(4, 15, 3);
    for _ in 0..40 {
        g.tick_story();
    }
    g.story.set(0xc88a, mode);
    g.story.set(0xc88b, scene);
    g.story.set(0xf310, 3);
    g.tick_story();
    assert_eq!(g.scene, Scene::StoryCinema);
    (g, dir)
}

/// Runs a recorded scene back to the field: (frame, request) for each sound
/// or music it started, and the frame its fade-out began.
fn play(g: &mut Game) -> (Vec<(u16, AudioEvent)>, u16, u32) {
    let (mut heard, mut fade, mut ticks) = (vec![], 0, 0);
    while g.scene == Scene::StoryCinema {
        g.audio_events.clear();
        let before = g.story.get(0xc850);
        g.tick_story();
        ticks += 1;
        assert!(ticks < 10000, "the cinema never ended");
        let frame = g.cinema_frame();
        for event in g.audio_events.drain(..) {
            if matches!(event, AudioEvent::Sound(_) | AudioEvent::Music(_)) {
                heard.push((frame - 1, event));
            }
        }
        if before == 0 && g.story.get(0xc850) == 4 {
            fade = frame - 1;
        }
    }
    (heard, fade, ticks)
}

#[test]
fn the_greattree_tremor_replays_its_rom_frames_and_resumes_the_event() {
    let (mut g, _dir) = start_cinema(3, 3);
    let recording = g.cinema_recording().unwrap();
    assert_eq!(recording.len(), 841);
    let (heard, fade, ticks) = play(&mut g);
    // `$02:$5F70`: 416 frames scrolling up, 121 still, then sound `$68`
    // with the 240-frame shake, 61 still and the speed-4 fade at 839.
    assert_eq!(heard, [(536, AudioEvent::Sound(0x68))]);
    assert_eq!(fade, 839);
    // A fade-out holds the routine (`$04FB`): its frames add to the 841.
    assert!(ticks > 841, "{ticks}");
    assert_eq!(g.scene, Scene::Farm);
    assert_eq!(g.rom_room, Some(4));
    assert_eq!(g.story.get(0xf7b0), 0);
    assert_eq!(g.story.get(0xc850), 0xfd);
}

#[test]
fn the_starry_night_victory_replays_its_rom_frames() {
    let (mut g, _dir) = start_cinema(3, 0);
    assert_eq!(g.cinema_recording().unwrap().len(), 3554);
    let (heard, fade, _) = play(&mut g);
    // Twelve `$5D` firework sounds, then music 2 at frame 2903.
    let sounds: Vec<_> = heard
        .iter()
        .filter(|e| e.1 == AudioEvent::Sound(0x5d))
        .collect();
    assert_eq!(sounds.len(), 12);
    assert_eq!(sounds[0].0, 821);
    assert!(heard.contains(&(2903, AudioEvent::Music(2))));
    assert_eq!(fade, 3310);
    assert_eq!(g.scene, Scene::Farm);
}

#[test]
fn the_starry_sky_ends_in_the_farm_without_the_party() {
    let (mut g, _dir) = start_cinema(3, 1);
    let (_, fade, _) = play(&mut g);
    assert_eq!(fade, 741);
    assert_eq!(g.rom_room, Some(4));
}

#[test]
fn a_cinema_saved_mid_scene_resumes_on_its_frame() {
    let (mut g, _dir) = start_cinema(3, 3);
    for _ in 0..300 {
        g.tick_story();
    }
    let frame = g.cinema_frame();
    g.save_game();
    let loaded = resume(&g);
    assert_eq!(loaded.scene, Scene::StoryCinema);
    assert_eq!(loaded.cinema_frame(), frame);
    let screen = |g: &Game| {
        dwm_port::render::recorded_cinema_screen(
            g.cinema_recording().unwrap(),
            usize::from(g.cinema_frame()),
        )
    };
    assert_eq!(screen(&loaded), screen(&g));
}

#[test]
fn the_recordings_start_with_the_setups_screens() {
    // Mode 3 setups scroll to `SCY` = `$70` with LCDC 3 (BG and OBJ, map
    // `$9800`); the save prompt shows LCDC 1, its tiles from `$8800`.
    for data in [ROM_CINEMA_VICTORY, ROM_CINEMA_STARRY, ROM_CINEMA_TREMOR] {
        assert_eq!(Recording(data).start(), (0, 0x70, 3));
    }
    let prompt = Recording(ROM_CINEMA_SAVE_PROMPT);
    assert_eq!(prompt.start(), (0, 0, 1));
    assert_eq!(prompt.len(), 2);
    assert!(prompt.frames().nth(1).unwrap().writes.len() > 3 * 40);
}

fn save_prompt() -> (Game, TestDir) {
    let (mut g, dir) = start_cinema(4, 1);
    assert_eq!(g.story.get(0xf7b0), 5);
    assert!(g.audio_events.contains(&AudioEvent::Music(0x31)));
    for _ in 0..200 {
        g.tick_story();
    }
    // State 2 (`$41F6`) waits for a button.
    assert_eq!(g.story.get(0xc0d8), 2);
    assert!(g.story.pages.is_empty());
    assert_eq!(g.cinema_frame(), 0);
    g.handle_key(13);
    g.tick_story();
    assert_eq!(g.story.get(0xc0d8), 3);
    assert_eq!(g.cinema_frame(), 2);
    assert!(g.story.choice);
    assert!(g.story.pages[0].says("record"), "{:?}", g.story.pages);
    (g, dir)
}

fn finish(g: &mut Game, key: i32) -> String {
    g.story.set(0xf502, 200);
    g.handle_key(key);
    g.audio_events.clear();
    g.tick_story();
    assert_eq!(g.story.get(0xc0d8), 4);
    g.story.pages.join(" ")
}

#[test]
fn the_save_prompt_saves_on_yes_and_the_save_loads_into_the_field() {
    let (mut g, _dir) = save_prompt();
    let text = finish(&mut g, 13);
    assert!(text.starts_with("Saved!"), "{text}");
    assert!(g.audio_events.contains(&AudioEvent::Sound(0x59)));
    // State 4 waits forever: the cartridge asks for the power to go off.
    for _ in 0..600 {
        if !g.story.pages.is_empty() {
            g.story.set(0xf502, 200);
            g.handle_key(13);
        }
        g.tick_story();
    }
    assert_eq!(g.scene, Scene::StoryCinema);
    let loaded = resume(&g);
    assert_eq!(loaded.scene, Scene::Farm);
    assert_eq!(loaded.rom_room, Some(4));
    assert!(!loaded.story.active);
    assert_eq!(loaded.story.get(0xf7b0), 0);
}

#[test]
fn the_save_prompt_thanks_on_no() {
    let (mut g, _dir) = save_prompt();
    let before = std::fs::read(&g.save_path).unwrap();
    g.save_game();
    assert!(std::fs::read(&g.save_path).unwrap() == before);

    let text = finish(&mut g, 120);
    assert!(text.starts_with("Thank you!"), "{text}");
    assert!(!g.audio_events.contains(&AudioEvent::Sound(0x59)));
    g.save_game();
    assert!(std::fs::read(&g.save_path).unwrap() == before);
}

#[test]
fn the_save_prompt_reports_a_write_failure_and_can_retry() {
    let (mut g, dir) = save_prompt();
    g.save_path = dir.0.join("blocked-save");
    std::fs::create_dir(&g.save_path).unwrap();

    g.story.set(0xf502, 200);
    g.handle_key(13);
    g.tick_story();
    assert_eq!(g.story.get(0xc0d8), 5);
    assert!(g.story.pages[0].starts_with("Could not save."));

    std::fs::remove_dir(&g.save_path).unwrap();
    g.story.set(0xf502, 200);
    g.handle_key(13);
    g.tick_story();
    assert_eq!(g.story.get(0xc0d8), 2);
    g.handle_key(13);
    g.tick_story();
    assert_eq!(g.story.get(0xc0d8), 3);

    assert!(finish(&mut g, 13).starts_with("Saved!"));
    assert_eq!(resume(&g).scene, Scene::Farm);
}
