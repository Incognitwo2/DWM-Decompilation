#![allow(dead_code)]
use dwm_port::{
    data::SKILLS,
    game::{Game, Scene},
    rng::Rng,
};
use std::{
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
static NEXT: AtomicU64 = AtomicU64::new(0);
pub struct TestDir(pub PathBuf);
impl TestDir {
    pub fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "dwm-rust-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&dir).unwrap();
        Self(dir)
    }
}
impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
pub fn new_game() -> (Game, TestDir) {
    let dir = TestDir::new();
    let mut game = Game {
        save_path: dir.0.join("dwm-save.dat"),
        rng: Rng::seeded(1),
        ..Game::default()
    };
    game.start_sandbox_game();
    game.rom_room = None;
    game.player_x = 1;
    game.player_y = 5;
    game.save_game();
    (game, dir)
}
pub fn resume(game: &Game) -> Game {
    let mut loaded = Game {
        save_path: game.save_path.clone(),
        ..Game::default()
    };
    assert!(loaded.load_game());
    loaded
}
pub fn skill(name: &str) -> usize {
    SKILLS.iter().position(|s| s.name == name).unwrap()
}
/// Confirms messages until one closes, ticking frames like the main loop
/// so the battle's closing fade (`$50:$6418`) can run.
pub fn dismiss(g: &mut Game) {
    for _ in 0..200 {
        if g.scene != Scene::Message {
            return;
        }
        g.handle_key(13);
        for _ in 0..64 {
            if g.story.get(dwm_port::story::BATTLE_SCREEN) != 2 {
                break;
            }
            g.tick_story();
        }
    }
    panic!("Message did not finish");
}

/// Steps the field text window (`$06:$67B5`) until a page can print, as the
/// frames between a script text and its window would.
pub fn open_text_window(g: &mut Game) {
    for _ in 0..16 {
        if g.text_window_ready() {
            return;
        }
        g.tick_text_window();
    }
    panic!("the text window did not open");
}

pub mod opening_route;
/// The save prompt after the first staff roll (`$5F:$4095`) halts like the
/// cartridge: press a button, answer YES, then turn the power off and load
/// the save. Returns whether the prompt was showing.
pub fn answer_save_prompt(g: &mut Game) -> bool {
    if g.scene != Scene::StoryCinema || g.story.get(0xf7b0) != 5 {
        return false;
    }
    if g.story.get(0xc0d8) == 4 && g.story.pages.is_empty() {
        g.save_game();
        *g = resume(g);
    } else if g.story.pages.is_empty() && g.story.get(0xc850) == 0 {
        g.handle_key(13);
    }
    true
}
