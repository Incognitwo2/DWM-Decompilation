//! Headless story playthrough: one journey from a new game to the credits
//! through the real event scripts, checked at every chapter.
//!
//! At each checkpoint the run must have no event error, a party, a save that
//! resumes to the same story state, and no story flag cleared except those
//! the scripts clear on purpose. The flags each chapter sets are compared
//! with the recorded list below; set `DWM_PLAYTHROUGH_PRINT=1` to print the
//! lists after a deliberate change. Resource fixtures (gold) avoid grinding;
//! narrative flags come only from events.
mod common;
use common::*;
use dwm_port::game::*;

/// Flags each chapter sets and clears, from the run itself (the port runs
/// the ROM's scripts; a change here means a script took another branch).
const EXPECTED: &[(&str, &[u16], &[u16])] = &[
    (
        "opening and Hale",
        &[0x0, 0x1, 0x2, 0x5, 0x7, 0x8, 0x9, 0x10, 0x3a, 0x3b, 0x3d],
        &[],
    ),
    ("G", &[0x30, 0x3e, 0x59, 0x121], &[]),
    ("F", &[0x31, 0x44, 0x5a], &[]),
    ("E", &[0x32, 0x48], &[]),
    ("D", &[0x33, 0x68, 0x69], &[]),
    ("Anger", &[0x1d, 0x6f, 0x70, 0x77, 0x78], &[]),
    ("C", &[0x34, 0x7d, 0x89], &[]),
    ("B", &[0x35, 0x122], &[]),
    ("A", &[0x36, 0x94], &[]),
    ("S", &[0x37, 0x99, 0x9a], &[]),
    ("Reflection", &[0x25, 0xa9, 0xaa, 0xab], &[]),
    ("Starry Night", &[0xe4, 0xe5, 0x158], &[]),
    ("homecoming", &[0xe9], &[]),
    ("credits", &[0xea, 0xeb, 0xed, 0xee], &[]),
];

/// Whether some script clears `flag` with `$02` (`FF02 flag`).
fn cleared_by_a_script(flag: u16) -> bool {
    let [a, b] = flag.to_le_bytes();
    dwm_port::data::ROM_SCRIPT_BANKS
        .iter()
        .any(|bank| bank.windows(4).any(|w| w == [0x02, 0xff, a, b]))
}

fn until(g: &mut Game, target: Scene) {
    for _ in 0..40000 {
        assert!(g.story.error.is_none(), "{:?}", g.story.error);
        if g.scene == target {
            return;
        }
        if g.scene == Scene::Message || !g.story.pages.is_empty() {
            g.handle_key(13);
        }
        g.tick_story();
    }
    panic!(
        "stalled {:?} at {:02x}:{:04x}",
        g.scene, g.story.bank, g.story.pc
    );
}
fn idle(g: &mut Game) {
    for _ in 0..60000 {
        assert!(g.story.error.is_none(), "{:?}", g.story.error);
        answer_save_prompt(g);
        if g.scene == Scene::Message || !g.story.pages.is_empty() {
            g.handle_key(13);
        }
        g.tick_story();
        if g.scene == Scene::Farm
            && !g.story.active
            && g.story.pages.is_empty()
            && g.story.get(0xc850) == 0
            && !g.camera_scrolling()
        {
            return;
        }
    }
    panic!(
        "stalled {:?} {:02x}:{:04x}",
        g.scene, g.story.bank, g.story.pc
    );
}
fn win_scripted_team(g: &mut Game) {
    for slot in 0..g.opponent_count() {
        g.select_opponent(slot);
        g.enemy_hp = 0;
        let mut text = String::new();
        g.complete_win(&mut text);
        g.battle_message = text;
    }
}
fn win_three_matches(g: &mut Game) {
    for round in 0..3 {
        assert!(g.arena_battle());
        win_scripted_team(g);
        if round < 2 {
            until(g, Scene::Battle);
        }
    }
}
/// Whether a script names `flag` in `$00`–`$03`. The bytes after `$D99B`
/// also hold variables (`D9CE` arena class, `D9D1`– coliseum teams), whose
/// bits are not flags.
fn script_flag(flag: u16) -> bool {
    let [a, b] = flag.to_le_bytes();
    dwm_port::data::ROM_SCRIPT_BANKS
        .iter()
        .any(|bank| bank.windows(4).any(|w| w[0] <= 3 && w[1..] == [0xff, a, b]))
}
fn flags(g: &Game) -> Vec<u16> {
    (0..0x2c8)
        .filter(|&f| g.story.flag(f) && script_flag(f))
        .collect()
}

/// Checkpoint bookkeeping.
struct Journal {
    seen: Vec<u16>,
    chapters: Vec<(&'static str, Vec<u16>, Vec<u16>)>,
    /// Monsters owned (party + farm, by name) and the bag at each checkpoint.
    holdings: Vec<(Vec<String>, Vec<usize>)>,
}
impl Journal {
    fn check(&mut self, g: &mut Game, chapter: &'static str) {
        assert!(g.story.error.is_none(), "{chapter}: {:?}", g.story.error);
        // `$02:$5DC4` sets the party aside for the epilogue (`CAB9`); event
        // `$45` brings it back.
        assert!(
            !g.party.is_empty() || g.story.get(0xcab9) != 0 && !g.reserve.is_empty(),
            "{chapter}: empty party"
        );
        g.save_game();
        let loaded = resume(g);
        assert_eq!(loaded.story.encode(), g.story.encode(), "{chapter}: save");
        assert_eq!(loaded.party, g.party, "{chapter}: party after load");
        assert_eq!(loaded.bag, g.bag, "{chapter}: bag after load");
        *g = loaded;
        let now = flags(g);
        let added: Vec<u16> = now
            .iter()
            .copied()
            .filter(|f| !self.seen.contains(f))
            .collect();
        let cleared: Vec<u16> = self
            .seen
            .iter()
            .copied()
            .filter(|f| !now.contains(f))
            .collect();
        self.seen = now;
        self.chapters.push((chapter, added, cleared));
        let mut names: Vec<String> = g
            .party
            .iter()
            .chain(&g.reserve)
            .map(|m| m.display_name().to_string())
            .collect();
        names.sort();
        self.holdings.push((names, g.bag.clone()));
    }
}

#[test]
fn a_new_game_plays_through_every_chapter_to_the_credits() {
    let (mut g, _dir) = opening_route::through_hale();
    let mut j = Journal {
        seen: Vec::new(),
        chapters: Vec::new(),
        holdings: Vec::new(),
    };
    j.check(&mut g, "opening and Hale");
    for class in 0..8u8 {
        g.set_gold(99999);
        g.visit_rom_room(6, 13, 5);
        idle(&mut g);
        g.player_facing = (0, -1);
        g.interact();
        until(&mut g, Scene::Arena);
        assert_eq!(g.story.get(0xf780), class);
        g.handle_key(13);
        g.handle_key(13);
        until(&mut g, Scene::Battle);
        win_three_matches(&mut g);
        idle(&mut g);
        assert!(g.story.flag(0x30 + u16::from(class)), "class {class} won");
        j.check(
            &mut g,
            ["G", "F", "E", "D", "C", "B", "A", "S"][usize::from(class)],
        );
        if class == 3 {
            // The King's Anger request: gate 10, floor by floor, then the
            // egg guardian and Rex.
            assert!(g.story.flag(0x69));
            g.enter_gate(10);
            while g.dungeon_depth < g.gate_config().last_floor as i32 {
                g.encounter_counter = 100000;
                g.advance_gate_floor();
            }
            idle(&mut g);
            g.start_rom_script(1);
            until(&mut g, Scene::Battle);
            win_scripted_team(&mut g);
            idle(&mut g);
            g.start_rom_script(8);
            idle(&mut g);
            g.start_rom_script(8);
            until(&mut g, Scene::Battle);
            win_scripted_team(&mut g);
            idle(&mut g);
            assert!(g.story.flag(0x1d));
            j.check(&mut g, "Anger");
        }
    }
    assert!(g.story.flag(0x9a), "Reflection invitation after S class");
    g.enter_gate(21);
    while g.dungeon_depth < g.gate_config().last_floor as i32 {
        g.encounter_counter = 100000;
        g.advance_gate_floor();
    }
    for _ in 0..3 {
        until(&mut g, Scene::Battle);
        win_scripted_team(&mut g);
    }
    idle(&mut g);
    assert!(g.story.flag(0x25));
    j.check(&mut g, "Reflection");
    g.visit_rom_room(6, 13, 5);
    idle(&mut g);
    g.player_facing = (0, -1);
    g.interact();
    until(&mut g, Scene::Battle);
    assert_eq!(g.story.get(0xd9ce), 8);
    win_three_matches(&mut g);
    idle(&mut g);
    assert!(g.story.flag(0xe4) && g.story.flag(0xe5));
    j.check(&mut g, "Starry Night");
    g.visit_rom_room(4, 24, 6);
    idle(&mut g);
    g.player_facing = (0, -1);
    g.interact();
    for _ in 0..40000 {
        if !g.story.pages.is_empty() {
            g.handle_key(13);
        }
        g.tick_story();
        assert!(g.story.error.is_none(), "{:?}", g.story.error);
        if g.rom_room == Some(47) && g.story.flag(0xe9) && !g.story.active {
            break;
        }
    }
    assert!(g.story.flag(0xe9));
    j.check(&mut g, "homecoming");
    g.visit_rom_room(47, 18, 10);
    idle(&mut g);
    g.player_facing = (0, -1);
    g.interact();
    idle(&mut g);
    assert!(g.story.flag(0xea));
    g.visit_rom_room(47, 4, 12);
    idle(&mut g);
    g.visit_rom_room(47, 2, 12);
    idle(&mut g);
    g.move_rom_field(0, -1);
    idle(&mut g);
    assert!(g.story.flag(0xee));
    j.check(&mut g, "credits");

    if std::env::var_os("DWM_PLAYTHROUGH_PRINT").is_some() {
        for (chapter, added, cleared) in &j.chapters {
            println!("(\"{chapter}\", &{added:x?}, &{cleared:x?}),");
        }
        println!("{:?}", j.holdings);
    }
    for (chapter, added, cleared) in &j.chapters {
        assert!(!added.is_empty(), "{chapter} set no flag");
        for &flag in cleared {
            assert!(cleared_by_a_script(flag), "{chapter} lost flag {flag:#x}");
        }
    }
    let got: Vec<_> = j
        .chapters
        .iter()
        .map(|(c, a, d)| (*c, a.as_slice(), d.as_slice()))
        .collect();
    assert_eq!(got, EXPECTED);
    // Hale joins after the first gate, BattleRex after Anger and Durran
    // after Reflection; the opening's two Herbs stay in the bag (no class
    // prize is an item).
    let owned = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    let expected: Vec<Vec<String>> = (0..14)
        .map(|i| match i {
            0..=4 => owned(&["Hale", "Slib"]),
            5..=9 => owned(&["BattleRex", "Hale", "Slib"]),
            _ => owned(&["BattleRex", "Durran", "Hale", "Slib"]),
        })
        .collect();
    let got: Vec<_> = j.holdings.iter().map(|h| h.0.clone()).collect();
    assert_eq!(got, expected);
    assert!(j.holdings.iter().all(|h| h.1 == [1, 1]));
}
