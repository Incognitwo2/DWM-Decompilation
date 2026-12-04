mod common;
use common::*;
use dwm_port::{
    audio::AudioEvent,
    data::ROM_JINGLE_FRAMES,
    game::{Game, Scene},
    input::{DOWN, UP},
    intro::Shown,
    rng::Rng,
};

fn booted(dir: &TestDir) -> Game {
    let mut g = Game {
        save_path: dir.0.join("dwm-save.dat"),
        rng: Rng::seeded(1),
        ..Game::default()
    };
    g.boot_front_end();
    g
}
fn tick_until(g: &mut Game, limit: usize, done: impl Fn(&Game) -> bool) -> usize {
    for frame in 1..=limit {
        g.tick_story();
        if done(g) {
            return frame;
        }
    }
    panic!("condition not reached in {limit} frames");
}
fn to_menu(g: &mut Game) {
    tick_until(g, 2000, |g| matches!(g.front_end.shown, Shown::Intro(6, _)));
    g.handle_key(13);
    tick_until(g, 200, |g| {
        g.front_end.shown == Shown::Menu && g.story.get(0xc850) == 0
    });
    g.tick_story();
}

#[test]
fn the_intro_runs_to_the_title_and_its_music() {
    let dir = TestDir::new();
    let mut g = booted(&dir);
    assert_eq!(g.scene, Scene::Title);
    assert_eq!(g.front_end.shown, Shown::Intro(0, 0));
    // The license cannot be skipped.
    g.handle_key(13);
    assert_eq!(g.front_end.reloads, 0);
    let mut seen = vec![g.front_end.shown];
    let mut stars = 0;
    let mut frames = 0;
    while !matches!(g.front_end.shown, Shown::Intro(6, _)) {
        assert!(frames < 2000);
        g.audio_events.clear();
        g.tick_story();
        frames += 1;
        if seen.last() != Some(&g.front_end.shown) {
            seen.push(g.front_end.shown);
        }
        stars += g
            .audio_events
            .iter()
            .filter(|e| **e == AudioEvent::Sound(0x5d))
            .count();
    }
    let screens: Vec<_> = seen
        .iter()
        .map(|s| match s {
            Shown::Intro(0, logo) => (0, *logo),
            Shown::Intro(screen, _) => (*screen, 0),
            Shown::Menu => (9, 0),
        })
        .collect();
    assert_eq!(
        screens,
        [(0, 0), (0, 1), (0, 2), (1, 0), (4, 0), (5, 0), (6, 0)]
    );
    // Three passes and the closing pair each play `$5D` once.
    assert_eq!(stars, 4);
    assert!(g.audio_events.contains(&AudioEvent::Music(6)));
    // About 16½ seconds at the Game Boy's frame rate.
    assert!((900..1100).contains(&frames), "{frames}");
    // `$49B3` restarts the title music once it has ended.
    let length = usize::from(ROM_JINGLE_FRAMES[6]);
    assert!(length > 60 * 60);
    tick_until(&mut g, 30, |g| g.story.get(0xc850) == 0);
    g.audio_events.clear();
    tick_until(&mut g, length + 60, |g| {
        g.audio_events.contains(&AudioEvent::Music(6))
    });
}

#[test]
fn presses_skip_ahead_as_the_rom_does() {
    let dir = TestDir::new();
    let mut g = booted(&dir);
    tick_until(&mut g, 200, |g| {
        g.front_end.shown == Shown::Intro(0, 1) && g.story.get(0xc850) == 0
    });
    // Eidos skips to Enix, Enix to the title, the title to the menu.
    g.handle_key(13);
    tick_until(&mut g, 60, |g| g.front_end.shown == Shown::Intro(0, 2));
    g.handle_key(b'x' as i32);
    tick_until(&mut g, 60, |g| {
        matches!(g.front_end.shown, Shown::Intro(6, _))
    });
    g.handle_key(13);
    tick_until(&mut g, 60, |g| g.front_end.shown == Shown::Menu);
    assert!(g.audio_events.contains(&AudioEvent::Music(0x24)));
}

#[test]
fn new_game_starts_the_opening_without_a_save() {
    let dir = TestDir::new();
    let mut g = booted(&dir);
    to_menu(&mut g);
    assert!(g.front_end.save.is_none());
    // A single row: the cursor does not move.
    g.handle_key(DOWN);
    assert_eq!(g.front_end.choice, 0);
    g.handle_key(13);
    assert_eq!(g.front_end.cursor, 0xe9);
    tick_until(&mut g, 60, |g| g.scene != Scene::Title);
    assert_eq!(g.scene, Scene::Farm);
    assert!(g.story.enabled);
    assert_eq!(g.rom_room, Some(47));
}

#[test]
fn continue_shows_the_save_then_loads_it() {
    let (mut saved, dir) = new_game();
    saved.start_new_game();
    for _ in 0..3700 {
        saved.tick_story();
    }
    saved
        .party
        .push(dwm_port::game::PartyMonster::from_enemy(1));
    saved.save_game();
    let minutes = saved.story.get(0xcab7);
    assert!(minutes >= 1, "the play clock runs in the field");
    let before = std::fs::read_to_string(&saved.save_path).unwrap();

    let mut g = booted(&dir);
    to_menu(&mut g);
    let save = g.front_end.save.clone().expect("the menu reads the save");
    assert_eq!(save.name, "Terry");
    assert_eq!((save.hours, save.minutes), (0, minutes));
    assert_eq!(save.party.len(), 1);
    // CONTINUE, NEW GAME, VS MODE, BREEDING wrap.
    g.handle_key(UP);
    assert_eq!(g.front_end.choice, 3);
    g.handle_key(DOWN);
    assert_eq!(g.front_end.choice, 0);
    g.handle_key(13);
    assert!(g.front_end.summary);
    // B returns to the menu.
    g.handle_key(b'x' as i32);
    g.tick_story();
    assert!(!g.front_end.summary);
    assert_eq!(g.front_end.menu_state, 1);
    g.handle_key(13);
    g.handle_key(13);
    // Further presses do not restart the fade-out.
    g.handle_key(13);
    assert_eq!(g.front_end.reloads, 1);
    tick_until(&mut g, 60, |g| g.scene != Scene::Title);
    assert_eq!(g.scene, Scene::Farm);
    assert_eq!(g.party.len(), 1);
    assert_eq!(std::fs::read_to_string(&g.save_path).unwrap(), before);
}

#[test]
fn a_failed_new_game_returns_to_the_menu_and_can_retry() {
    let dir = TestDir::new();
    let mut g = booted(&dir);
    std::fs::create_dir(&g.save_path).unwrap();
    to_menu(&mut g);

    g.handle_key(13);
    tick_until(&mut g, 60, |g| g.front_end.save_error);
    assert_eq!(g.scene, Scene::Title);
    assert!(g.save_path.is_dir());

    std::fs::remove_dir(&g.save_path).unwrap();
    tick_until(&mut g, 60, |g| {
        g.front_end.menu_state == 1 && g.story.get(0xc850) == 0
    });
    g.handle_key(13);
    tick_until(&mut g, 60, |g| g.scene == Scene::Farm);
    assert!(g.save_path.is_file());
}

#[test]
fn new_game_waits_for_a_writable_save_path() {
    let dir = TestDir::new();
    let parent = dir.0.join("profiles");
    let mut g = booted(&dir);
    g.save_path = parent.join("dwm-save.dat");
    to_menu(&mut g);

    g.handle_key(13);
    tick_until(&mut g, 60, |g| {
        g.scene != Scene::Title || g.front_end.save_error
    });
    assert_eq!(g.scene, Scene::Title);
    assert!(g.front_end.save_error);
    assert!(!g.save_path.exists());

    std::fs::create_dir(&parent).unwrap();
    tick_until(&mut g, 60, |g| {
        g.front_end.menu_state == 1 && g.story.get(0xc850) == 0
    });
    g.handle_key(13);
    tick_until(&mut g, 60, |g| g.scene == Scene::Farm);
    assert!(g.save_path.is_file());
}

#[test]
fn the_title_reports_an_unreadable_existing_save() {
    let dir = TestDir::new();
    let mut g = booted(&dir);
    std::fs::write(&g.save_path, b"unreadable save fixture").unwrap();

    to_menu(&mut g);

    assert!(g.front_end.save.is_none());
    assert!(g.front_end.save_error);
    assert_eq!(
        std::fs::read(&g.save_path).unwrap(),
        b"unreadable save fixture"
    );
}

#[test]
fn a_save_created_while_the_title_is_open_is_preserved() {
    let dir = TestDir::new();
    let mut g = booted(&dir);
    to_menu(&mut g);
    assert!(g.front_end.save.is_none());

    let (other, _other_dir) = new_game();
    let saved = std::fs::read(other.save_path).unwrap();
    std::fs::write(&g.save_path, &saved).unwrap();
    g.handle_key(13);
    tick_until(&mut g, 60, |g| g.front_end.save.is_some());

    assert_eq!(g.scene, Scene::Title);
    assert!(std::fs::read(&g.save_path).unwrap() == saved);
}

#[test]
fn link_options_explain_that_no_partner_answers() {
    let (saved, dir) = new_game();
    saved.save_game();
    let mut g = booted(&dir);
    to_menu(&mut g);
    assert!(g.front_end.save.is_some());
    g.handle_key(DOWN);
    g.handle_key(DOWN);
    g.audio_events.clear();
    g.handle_key(13);
    assert!(g.audio_events.contains(&AudioEvent::Sound(0x59)));
    assert_eq!(g.front_end.notice, Some(0));
    g.handle_key(13);
    assert_eq!(g.front_end.notice, Some(1));
    g.handle_key(13);
    assert_eq!(g.front_end.notice, None);
    g.tick_story();
    assert_eq!(g.front_end.menu_state, 1);
    assert_eq!(g.scene, Scene::Title);
}

#[test]
fn the_play_clock_holds_at_99_59_59() {
    let (mut g, _dir) = new_game();
    for (at, value) in [(0xcab8, 99), (0xcab7, 59), (0xcab6, 59), (0xcab5, 59)] {
        g.story.set(at, value);
    }
    g.tick_play_clock();
    let clock: Vec<_> = (0xcab5..=0xcab8).map(|at| g.story.get(at)).collect();
    assert_eq!(clock, [0, 59, 59, 99]);
    g.story.set(0xcab8, 3);
    for _ in 0..60 {
        g.tick_play_clock();
    }
    assert_eq!(g.story.get(0xcab6), 0);
    assert_eq!(g.story.get(0xcab7), 0);
    assert_eq!(g.story.get(0xcab8), 4);
}

#[test]
fn battle_fades_hold_the_play_clock() {
    let (mut g, _dir) = new_game();
    g.start_new_game();
    g.scene = Scene::Battle;
    g.story.set(0xc850, 0xfc);
    let frames = g.story.get(0xcab5);
    g.tick_story();
    assert_eq!(
        g.story.get(0xcab5),
        frames,
        "`$50:$5E3E` returns while fading"
    );
    g.story.set(0xc850, 0);
    // The fade step ran past the next VBlank, which only steps the music.
    g.tick_story();
    assert_eq!(g.story.get(0xcab5), frames);
    g.tick_story();
    assert_eq!(g.story.get(0xcab5), frames.wrapping_add(1));
}
