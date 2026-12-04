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
/// Text checks that read a message as a player does: its line breaks and
/// window codes as spaces, case aside (the cartridge's text is mixed case).
pub trait Says {
    fn says(&self, phrase: &str) -> bool;
}
impl<T: AsRef<str> + ?Sized> Says for T {
    fn says(&self, phrase: &str) -> bool {
        let words = |t: &str| dwm_port::message::plain(t).to_uppercase();
        words(self.as_ref()).contains(&words(phrase))
    }
}
/// A message's words in capitals, for exact comparisons.
pub fn said(text: &str) -> String {
    dwm_port::message::plain(text).to_uppercase()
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
/// Confirms messages until one closes, ticking a frame after each press
/// like the main loop, so round text runs on after its waits (`$EC`) and the
/// battle's closing fade (`$50:$6418`) can run.
pub fn dismiss(g: &mut Game) {
    for _ in 0..20_000 {
        if g.scene != Scene::Message {
            return;
        }
        if g.naming.is_some() {
            accept_name(g);
            continue;
        }
        g.handle_key(13);
        if g.scene == Scene::Message || g.story.get(dwm_port::story::BATTLE_SCREEN) == 2 {
            g.tick_story();
        }
        for _ in 0..64 {
            if g.story.get(dwm_port::story::BATTLE_SCREEN) != 2 {
                break;
            }
            g.tick_story();
        }
    }
    panic!("Message did not finish");
}

/// Pages to the end of the current message and lets the last page type
/// out, so the next press answers it.
pub fn to_last_page(g: &mut Game) {
    g.sync_message_page();
    for _ in 0..1000 {
        while !g.message_page_typed() {
            g.tick_message();
        }
        if g.message_last_page() {
            return;
        }
        g.handle_key(13);
    }
    panic!("the message did not reach its last page");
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
        *g = resume(g);
    } else if g.story.pages.is_empty() && g.story.get(0xc850) == 0 {
        g.handle_key(13);
    }
    true
}

/// The key that moves the naming screen (`$09:$6120`) towards keeping its
/// name: Start jumps to END, A presses it, turns the question's pages and
/// answers YES. `None` once the screen is closed or done.
#[allow(dead_code)]
pub fn naming_key(g: &Game) -> Option<i32> {
    let n = g.naming.as_ref().filter(|n| !n.done)?;
    Some(if n.text.is_some() || n.asking {
        13
    } else if n.state == 3 && n.code() != dwm_port::naming::END {
        9
    } else {
        13
    })
}

/// Types `name` on the naming screen's letter grid (after clearing it).
#[allow(dead_code)]
pub fn type_name(g: &mut Game, name: &str) {
    g.tick_naming();
    let entry = g.naming.as_ref().expect("name entry should be open");
    assert_eq!(entry.state, 3, "name entry should be ready for typing");
    for _ in 0..entry.name.len() {
        g.handle_key(8);
    }
    assert!(
        g.naming.as_ref().unwrap().name.is_empty(),
        "backspace should clear the name"
    );
    for letter in name.chars() {
        press_letter(g, letter);
    }
}

/// Puts the naming screen's cursor on `letter` and presses A.
#[allow(dead_code)]
pub fn press_letter(g: &mut Game, letter: char) {
    let code = (0..85)
        .find(|&c| dwm_port::naming::grid_letter(c) == Some(letter))
        .unwrap_or_else(|| panic!("{letter:?} is not on the grid"));
    let n = g.naming.as_mut().unwrap();
    (n.row, n.column) = (code / 17, code % 17);
    g.handle_key(13);
}

/// Runs the naming screen to its end, keeping its name.
#[allow(dead_code)]
pub fn accept_name(g: &mut Game) {
    for _ in 0..100 {
        match naming_key(g) {
            Some(key) => g.handle_key(key),
            None => return,
        }
        g.tick_story();
    }
    panic!("the naming screen did not finish: {:?}", g.naming);
}
