mod common;
use common::*;
use dwm_port::{game::*, input::*, message::MESSAGE_WAITS};

/// Opens OPTN's list from the field menu.
fn open_optn(g: &mut Game) {
    for key in [9, RIGHT, DOWN, 13] {
        g.handle_key(key);
    }
    assert!(g.field_options);
    assert_eq!(g.field_menu_choice, 0);
}

#[test]
fn text_spd_sets_the_message_wait_and_is_saved() {
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    assert_eq!(g.message_speed(), 4);
    assert_eq!(g.message_wait_frames(), Some(MESSAGE_WAITS[4]));
    open_optn(&mut g);
    g.handle_key(13);
    assert_eq!(g.optn, Optn::Speed(4));
    // B goes back to the list without a change.
    g.handle_key(27);
    assert_eq!(g.optn, Optn::List);
    assert!(g.field_options);
    g.handle_key(13);
    for _ in 0..3 {
        g.handle_key(LEFT);
    }
    g.handle_key(13);
    assert_eq!(g.message_speed(), 1);
    assert_eq!(g.message_wait_frames(), Some(12));
    assert_eq!(g.scene, Scene::Dungeon);
    // Speed 7 (shown as 8) waits for a button.
    open_optn(&mut g);
    g.handle_key(13);
    for _ in 0..9 {
        g.handle_key(RIGHT);
    }
    g.handle_key(13);
    assert_eq!(g.message_speed(), 7);
    assert_eq!(g.message_wait_frames(), None);
    g.autosave().unwrap();
    assert_eq!(resume(&g).message_speed(), 7);
}

#[test]
fn the_slowest_speed_holds_battle_text_for_a_button() {
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    g.set_message_speed(7);
    g.start_battle(Some(2), false);
    g.menu_choice = 0;
    g.choose_battle();
    assert_eq!(g.scene, Scene::Message);
    let page = g.message_page;
    for _ in 0..600 {
        g.tick_story();
    }
    assert_eq!(g.message_page, page);
    assert!(g.message_page_typed());
    g.handle_key(13);
    assert_ne!(
        (g.scene, g.message_page),
        (Scene::Message, page),
        "A moves the text on"
    );
}

fn party_of_three(g: &mut Game) {
    for name in ["Two", "Three"] {
        let mut m = g.party[0].clone();
        m.nickname = name.into();
        g.party.push(m);
    }
    g.party[0].nickname = "One".into();
}
fn names(g: &Game) -> Vec<String> {
    g.party
        .iter()
        .map(|m| m.display_name().to_string())
        .collect()
}

#[test]
fn ch_order_places_members_one_by_one() {
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    party_of_three(&mut g);
    open_optn(&mut g);
    g.handle_key(DOWN);
    g.handle_key(13);
    assert_eq!(
        g.optn,
        Optn::Order {
            placed: [0; 3],
            count: 0,
            cursor: 0
        }
    );
    // Two goes first; the rest keep their numbers, the cursor its row.
    g.handle_key(DOWN);
    g.handle_key(13);
    let Optn::Order { placed, count, .. } = g.optn else {
        panic!("{:?}", g.optn)
    };
    assert_eq!((placed[0], count), (1, 1));
    assert_eq!(g.ch_order_rest(placed, count), [0, 2]);
    // B takes Two back.
    g.handle_key(27);
    assert!(matches!(g.optn, Optn::Order { count: 0, .. }));
    g.handle_key(13);
    // The cursor stays on the second row: Three, then One.
    g.handle_key(13);
    g.handle_key(13);
    assert!(matches!(g.optn, Optn::Order { count: 3, .. }));
    assert_eq!(names(&g), ["One", "Two", "Three"]);
    // A stores the order and closes the menu.
    g.handle_key(13);
    assert_eq!(names(&g), ["Two", "Three", "One"]);
    assert_eq!(g.scene, Scene::Dungeon);
    assert_eq!(g.optn, Optn::List);
}

#[test]
fn ch_plan_walks_the_members_that_have_not_fainted() {
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    party_of_three(&mut g);
    g.party[1].hp = 0;
    open_optn(&mut g);
    g.handle_key(DOWN);
    g.handle_key(DOWN);
    g.handle_key(13);
    let start = g.party[0].tactic.min(3);
    assert_eq!(
        g.optn,
        Optn::Plan {
            member: 0,
            cursor: start
        }
    );
    // CHARGE for One; the fainted Two is passed over.
    while g.optn
        != (Optn::Plan {
            member: 0,
            cursor: 0,
        })
    {
        g.handle_key(UP);
    }
    g.handle_key(13);
    assert_eq!(g.party[0].tactic, 0);
    assert!(matches!(g.optn, Optn::Plan { member: 2, .. }));
    // B goes back to One; past the first, to the list.
    g.handle_key(27);
    assert!(matches!(g.optn, Optn::Plan { member: 0, .. }));
    g.handle_key(27);
    assert_eq!(g.optn, Optn::List);
    assert!(g.field_options);
    // After the last member the list comes back.
    g.handle_key(13);
    g.handle_key(13);
    g.handle_key(DOWN);
    g.handle_key(13);
    assert_eq!(g.party[2].tactic, (start + 1) % 4);
    assert_eq!(g.optn, Optn::List);
}
