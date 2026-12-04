//! The naming screen (`$04` menu 15, `$09:$6120`).
mod common;
use common::*;
use dwm_port::data::{ROM_FAMILY_NAMES, ROM_SPECIES_FAMILY};
use dwm_port::game::*;
use dwm_port::input::{DOWN, LEFT, RIGHT, UP};
use dwm_port::naming::{BACK, END, NameTarget, grid_letter};

fn screen(target: NameTarget) -> (Game, TestDir) {
    let (mut g, dir) = new_game();
    g.story.enabled = true;
    g.open_naming(target);
    g.tick_naming();
    (g, dir)
}

fn cursor(g: &Game) -> (u8, u8) {
    let n = g.naming.as_ref().unwrap();
    (n.row, n.column)
}

/// Ticks until the question's YES/NO box (or the refusal) is up.
fn ask(g: &mut Game) -> Vec<String> {
    for _ in 0..10 {
        g.tick_naming();
    }
    g.naming.as_ref().unwrap().text.clone().unwrap().0
}

#[test]
fn the_letter_page_follows_the_cartridge_window() {
    let letters: String = (0..85).filter_map(grid_letter).collect();
    assert_eq!(
        letters,
        "ABCDEFGHIJKLM0123NOPQRSTUVWXYZ4567abcdefghijklm89!?nopqrstuvwxyz',.;… "
    );
    assert_eq!((BACK, END), (3 * 17 + 13, 4 * 17 + 13));
}

#[test]
fn the_cursor_wraps_like_the_cartridge() {
    let (mut g, _dir) = screen(NameTarget::Hero);
    g.handle_key(LEFT);
    assert_eq!(cursor(&g), (0, 16));
    g.handle_key(RIGHT);
    assert_eq!(cursor(&g), (0, 0));
    // Up from the top wraps to the symbols; right past the arrow goes to END.
    g.handle_key(UP);
    assert_eq!(cursor(&g), (4, 0));
    for _ in 0..5 {
        g.handle_key(RIGHT);
    }
    assert_eq!(cursor(&g), (4, 5));
    g.handle_key(RIGHT);
    assert_eq!(cursor(&g), (4, 13));
    g.handle_key(LEFT);
    assert_eq!(cursor(&g), (4, 5));
    // Columns 6-12 have four rows; the digit column leads down to BACK.
    let n = g.naming.as_mut().unwrap();
    (n.row, n.column) = (3, 8);
    g.handle_key(DOWN);
    assert_eq!(cursor(&g), (0, 8));
    let n = g.naming.as_mut().unwrap();
    (n.row, n.column) = (2, 15);
    g.handle_key(DOWN);
    assert_eq!(cursor(&g), (3, 13));
    g.handle_key(RIGHT);
    assert_eq!(cursor(&g), (3, 0));
    g.handle_key(LEFT);
    assert_eq!(cursor(&g), (3, 13));
    g.handle_key(UP);
    g.handle_key(UP);
    assert_eq!(cursor(&g), (1, 13));
    // Start jumps to END.
    g.handle_key(9);
    assert_eq!(cursor(&g), (4, 13));
}

#[test]
fn the_heros_first_b_clears_the_default_and_yes_keeps_the_name() {
    let (mut g, _dir) = screen(NameTarget::Hero);
    assert_eq!(g.naming.as_ref().unwrap().text(), "Terry");
    g.handle_key(27);
    assert_eq!(g.naming.as_ref().unwrap().text(), "");
    for c in "Ab1".chars() {
        press_letter(&mut g, c);
    }
    // Later presses take one letter each.
    g.handle_key(27);
    assert_eq!(g.naming.as_ref().unwrap().text(), "Ab");
    press_letter(&mut g, '0');
    g.handle_key(9);
    g.handle_key(13);
    assert_eq!(ask(&mut g), ["Is Ab0 okay\nfor the name?"]);
    assert!(g.naming.as_ref().unwrap().asking);
    g.handle_key(13);
    for _ in 0..3 {
        g.tick_naming();
    }
    assert!(g.naming.is_none());
    assert_eq!(g.story.name, "Ab0");
}

#[test]
fn no_returns_to_the_grid_and_forbidden_names_are_refused() {
    let (mut g, _dir) = screen(NameTarget::Roster(0));
    type_name(&mut g, "AAAA");
    g.handle_key(13);
    assert_eq!(ask(&mut g), ["Please choose\nanother name."]);
    g.handle_key(13);
    g.tick_naming();
    g.tick_naming();
    let n = g.naming.as_ref().unwrap();
    assert_eq!((n.state, n.text()), (3, "AAAA".into()));
    // NO on the question goes back to the letters too.
    type_name(&mut g, "Ana");
    g.handle_key(9);
    g.handle_key(13);
    // "Want to name X as" / "Ana?": the box opens on the second page.
    assert_eq!(ask(&mut g).len(), 2);
    g.handle_key(13);
    g.tick_naming();
    assert!(g.naming.as_ref().unwrap().asking);
    g.handle_key(DOWN);
    g.handle_key(13);
    g.tick_naming();
    assert_eq!(g.naming.as_ref().unwrap().state, 3);
    assert_ne!(g.party[0].nickname, "Ana");
}

#[test]
fn an_empty_name_takes_a_family_name_and_duplicates_are_questioned() {
    let (mut g, _dir) = screen(NameTarget::Roster(0));
    g.party[0].female = true;
    g.naming.as_mut().unwrap().female = true;
    type_name(&mut g, "");
    g.handle_key(9);
    g.handle_key(13);
    let pages = ask(&mut g);
    let name = g.naming.as_ref().unwrap().text();
    // `$688E`: the family's second eight are the female names.
    let family = usize::from(ROM_SPECIES_FAMILY[g.party[0].species]);
    assert!(
        ROM_FAMILY_NAMES[family * 16 + 8..family * 16 + 16].contains(&name.as_str()),
        "{name}"
    );
    let kind = species(g.party[0].species).name;
    assert_eq!(
        pages,
        [
            "Want to name".to_string() + "\n" + kind + "♀ as",
            name.clone() + "?"
        ]
    );

    // A name another roster monster has asks `$45`.
    let (mut g, _dir) = screen(NameTarget::Roster(0));
    let other = g.party[0].clone();
    g.reserve.push(other);
    g.reserve[0].nickname = "Pal".into();
    type_name(&mut g, "Pal");
    g.handle_key(9);
    g.handle_key(13);
    assert_eq!(ask(&mut g)[0], "The same name\nalready exists.");
    g.handle_key(13);
    g.handle_key(13);
    g.tick_naming();
    g.handle_key(13);
    for _ in 0..3 {
        g.tick_naming();
    }
    assert_eq!(g.party[0].nickname, "Pal");
}

#[test]
fn symbol_names_survive_saves() {
    let (mut g, _dir) = screen(NameTarget::Roster(0));
    // Story saves need the hero in a cartridge room.
    g.visit_rom_room(4, 15, 3);
    type_name(&mut g, "J.… ");
    accept_name(&mut g);
    assert_eq!(g.party[0].nickname, "J.… ");
    g.save_game();
    assert_eq!(resume(&g).party[0].nickname, "J.… ");
    assert_eq!(dwm_port::save::escape_name("J.… "), "J%2E%E2%80%A6%20");
    assert_eq!(dwm_port::save::unescape_name("Bob"), Some("Bob".into()));
    assert_eq!(dwm_port::save::unescape_name("A%2F"), None);
}
