//! Pulio's farm menu (`$04` menu 3, `$12:$442D`) run through his script.
mod common;
use common::opening_route::settle;
use common::*;
use dwm_port::farm::FarmWindow;
use dwm_port::game::*;

const A: i32 = 13;
const B: i32 = 27;
const DOWN: i32 = 115;
const RIGHT: i32 = 100;

fn monster(eid: usize, name: &str) -> PartyMonster {
    let mut m = PartyMonster::from_enemy(eid);
    m.nickname = name.into();
    m
}

fn names(list: &[PartyMonster]) -> Vec<&str> {
    list.iter().map(|m| m.nickname.as_str()).collect()
}

/// Map 4 `$0C:$6EE7`: text `$6C0`, `$04 3 $6C0`, text `$6C2`.
fn farm_game(party: &[&str], farm: &[&str]) -> (Game, TestDir) {
    let (mut g, dir) = new_game();
    g.story.enabled = true;
    g.visit_rom_room(4, 5, 5);
    settle(&mut g);
    g.party = party.iter().map(|n| monster(2, n)).collect();
    g.reserve = farm.iter().map(|n| monster(3, n)).collect();
    g.normalize_roster();
    (g, dir)
}

/// Runs Pulio's script, answering each input window with the next key.
fn visit(g: &mut Game, keys: &[i32]) -> Vec<usize> {
    g.scene = Scene::Farm;
    g.story.active = true;
    g.story.bank = 0x0c;
    g.story.pc = 0x6ee7;
    let mut keys = keys.iter();
    let mut texts = Vec::new();
    for _ in 0..5000 {
        assert!(g.story.error.is_none(), "{:?}", g.story.error);
        if !g.story.pages.is_empty() {
            if texts.last() != Some(&g.story.last_text) || g.story.page == 0 {
                texts.push(g.story.last_text);
            }
            open_text_window(&mut *g);
            g.story.set(0xf502, 200);
            g.story_input(13);
        } else if g
            .farm
            .as_ref()
            .is_some_and(|f| f.info.is_some() || f.active.is_some())
        {
            let key = *keys
                .next()
                .unwrap_or_else(|| panic!("keys ran out: {texts:X?} {:?}", g.farm));
            g.story_input(key);
        } else if !g.story.active {
            assert!(keys.next().is_none(), "unused keys: {texts:X?}");
            return texts;
        } else {
            g.run_story_word().unwrap();
        }
    }
    panic!("the script did not finish: {texts:X?}");
}

#[test]
fn drop_off_moves_a_party_member_to_the_farm() {
    let (mut g, _dir) = farm_game(&["A", "B"], &["C"]);
    // DROP OFF, the second member, OK; then close the menu.
    let texts = visit(&mut g, &[A, DOWN, A, DOWN, A, B]);
    assert_eq!(names(&g.party), ["A"]);
    assert_eq!(names(&g.reserve), ["C", "B"]);
    for id in [0x6c0, 0x6c3, 0x6c5, 0x6c6, 0x6c1, 0x6c2] {
        assert!(texts.contains(&id), "{id:X} in {texts:X?}");
    }
    // The dropped monster keeps its record.
    assert_eq!(g.reserve[1].slot, 1);
}

#[test]
fn the_last_party_member_can_only_be_replaced() {
    let (mut g, _dir) = farm_game(&["A"], &["C", "D"]);
    // DROP OFF: "not gonna have any monsters", YES, the second farm
    // monster, OK.
    let texts = visit(&mut g, &[A, A, DOWN, A, DOWN, A, B]);
    assert_eq!(names(&g.party), ["D"]);
    assert!(g.reserve.iter().any(|m| m.nickname == "A"));
    for id in [0x6c4, 0x6c7, 0x6c8, 0x6c9, 0x6ca] {
        assert!(texts.contains(&id), "{id:X} in {texts:X?}");
    }
}

#[test]
fn pick_up_joins_the_party_and_a_full_party_replaces() {
    let (mut g, _dir) = farm_game(&["A"], &["C", "D"]);
    // PICK UP, the first farm monster, OK.
    let texts = visit(&mut g, &[DOWN, A, A, DOWN, A, B]);
    assert_eq!(names(&g.party), ["A", "C"]);
    assert!(texts.contains(&0x6cf), "{texts:X?}");

    let (mut g, _dir) = farm_game(&["A", "B", "E"], &["C", "D"]);
    // PICK UP: full, YES, replace the second member with the farm's D.
    let texts = visit(&mut g, &[DOWN, A, A, DOWN, A, DOWN, A, DOWN, A, DOWN, A, B]);
    assert_eq!(names(&g.party), ["A", "D", "E"]);
    assert!(g.reserve.iter().any(|m| m.nickname == "B"));
    for id in [0x6cd, 0x6d0, 0x6d1, 0x6d2, 0x6d3, 0x6d4, 0x6d5] {
        assert!(texts.contains(&id), "{id:X} in {texts:X?}");
    }
}

#[test]
fn the_farm_grid_turns_pages_of_four() {
    let farm = ["C", "D", "E", "F", "G", "H"];
    let (mut g, _dir) = farm_game(&["A"], &farm);
    // PICK UP, next page, its second monster (H), OK.
    visit(&mut g, &[DOWN, A, RIGHT, DOWN, A, DOWN, A, B]);
    assert_eq!(names(&g.party), ["A", "H"]);
}

#[test]
fn separate_returns_a_farm_monster_to_the_wild() {
    let (mut g, _dir) = farm_game(&["A"], &["C", "D"]);
    // SEPARATE, MONSTER, D, OK.
    let texts = visit(&mut g, &[DOWN, DOWN, DOWN, A, A, DOWN, A, DOWN, A, B]);
    assert_eq!(names(&g.reserve), ["C"]);
    for id in [0x6da, 0x6dc, 0x6dd, 0x6de] {
        assert!(texts.contains(&id), "{id:X} in {texts:X?}");
    }
}

#[test]
fn check_shows_the_counts_and_opens_info_pages() {
    let (mut g, _dir) = farm_game(&["A"], &["C", "D"]);
    // CHECK, MONSTER (party included), the first, INFO, browse, back.
    g.farm = None;
    let mut saw_counts = false;
    let mut saw_info = false;
    g.scene = Scene::Farm;
    g.story.active = true;
    g.story.bank = 0x0c;
    g.story.pc = 0x6ee7;
    let mut keys = [DOWN, DOWN, A, A, A, DOWN, B, B, B, B].into_iter();
    for _ in 0..3000 {
        if !g.story.pages.is_empty() {
            open_text_window(&mut g);
            g.story.set(0xf502, 200);
            g.story_input(13);
            continue;
        }
        if let Some(f) = &g.farm {
            saw_counts |= f.windows.contains(&FarmWindow::Counts);
            if let Some((list, i)) = &f.info {
                assert_eq!(list.len(), 3);
                saw_info |= *i == 1;
            }
            if f.info.is_some() || f.active.is_some() {
                g.story_input(keys.next().expect("keys ran out"));
                continue;
            }
        }
        if !g.story.active {
            break;
        }
        g.run_story_word().unwrap();
    }
    assert!(saw_counts && saw_info);
    assert_eq!(g.farm_counts(), [2, 0, 0, 0]);
}

#[test]
fn sleep_swaps_the_farm_with_the_sleeping_box_and_saves() {
    let (mut g, _dir) = farm_game(&["A"], &["C", "D"]);
    let texts = visit(&mut g, &[DOWN, DOWN, DOWN, DOWN, A, A, B]);
    assert!(
        texts.contains(&0x6e2) && texts.contains(&0x6e3),
        "{texts:X?}"
    );
    assert!(g.reserve.is_empty());
    assert_eq!(names(&g.sleeping), ["C", "D"]);
    // The menu saved with no script running, and the box survives a load.
    let loaded = resume(&g);
    assert_eq!(names(&loaded.sleeping), ["C", "D"]);
    assert!(loaded.reserve.is_empty());
    assert_eq!(names(&loaded.party), ["A"]);

    // A new farm monster trades places with the sleepers.
    g.reserve.push(monster(4, "E"));
    g.normalize_roster();
    let texts = visit(&mut g, &[DOWN, DOWN, DOWN, DOWN, A, A, B]);
    assert!(texts.contains(&0x6e4), "{texts:X?}");
    assert_eq!(names(&g.reserve), ["C", "D"]);
    assert_eq!(names(&g.sleeping), ["E"]);
    // And waking them all leaves the box empty.
    let (mut g, _dir) = farm_game(&["A"], &[]);
    g.sleeping = vec![monster(3, "Z")];
    g.normalize_roster();
    let texts = visit(&mut g, &[DOWN, DOWN, DOWN, DOWN, A, A, B]);
    assert!(
        texts.contains(&0x6e5) && texts.contains(&0x6e6),
        "{texts:X?}"
    );
    assert_eq!(names(&g.reserve), ["Z"]);
    assert!(g.sleeping.is_empty());
}

#[test]
fn roster_records_survive_saves_and_old_saves_number_them_in_order() {
    let (mut g, _dir) = farm_game(&["A", "B"], &["C"]);
    // Dropping A keeps its record 0 while the farm lists by record.
    visit(&mut g, &[A, A, DOWN, A, B]);
    assert_eq!(names(&g.reserve), ["C", "A"]);
    g.save_game();
    let loaded = resume(&g);
    let slots: Vec<u8> = loaded
        .party
        .iter()
        .chain(&loaded.reserve)
        .map(|m| m.slot)
        .collect();
    assert_eq!(slots, [1, 2, 0]);
    // A save without the trailer numbers the roster party first.
    let text = g.encode_save();
    let old: String = text
        .lines()
        .filter(|l| !l.starts_with("SLOTS"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut old_game = Game::default();
    old_game.decode_save(&old).unwrap();
    let slots: Vec<u8> = old_game
        .party
        .iter()
        .chain(&old_game.reserve)
        .map(|m| m.slot)
        .collect();
    assert_eq!(slots, [0, 1, 2]);
}
