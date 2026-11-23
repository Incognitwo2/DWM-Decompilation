mod common;
use common::*;
use dwm_port::{
    combat_rules::{TACTIC_CAUTIOUS, TACTIC_COMMAND},
    game::*,
    input::DOWN,
};

fn two_monster_battle() -> (Game, TestDir) {
    let (mut g, dir) = new_game();
    let mut second = g.party[0].clone();
    second.nickname = "Second".into();
    g.party.push(second);
    g.enter_dungeon();
    g.start_battle(Some(2), false);
    (g, dir)
}

#[test]
fn monsters_default_to_command_and_old_saves_keep_it() {
    let (g, _dir) = two_monster_battle();
    assert!(
        g.party
            .iter()
            .all(|m| m.tactic == TACTIC_COMMAND as u8 && m.last_plan == 0)
    );
    let text = g.encode_save();
    assert!(
        !text.contains("TACTICS"),
        "neutral rosters keep their bytes"
    );
    let loaded = resume(&g);
    assert!(
        loaded
            .party
            .iter()
            .all(|m| m.tactic == TACTIC_COMMAND as u8)
    );
}

#[test]
fn fight_opens_scope_then_tactic_list() {
    let (mut g, _dir) = two_monster_battle();
    g.handle_key(13);
    assert_eq!(
        g.tactic_menu,
        Some(TacticMenu {
            each: None,
            cursor: 0
        })
    );
    g.handle_key(13);
    // The list opens on the active monster's tactic (COMMAND).
    assert_eq!(
        g.tactic_menu,
        Some(TacticMenu {
            each: Some(false),
            cursor: 3
        })
    );
    // B steps back to the scope window, then closes it.
    g.handle_key(b'x'.into());
    assert_eq!(g.tactic_menu.map(|m| m.each), Some(None));
    g.handle_key(b'x'.into());
    assert_eq!(g.tactic_menu, None);
}

#[test]
fn single_monster_skips_the_scope_window() {
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    g.start_battle(Some(2), false);
    g.handle_key(13);
    assert_eq!(g.tactic_menu.and_then(|m| m.each), Some(true));
}

#[test]
fn every_monster_tactic_resolves_the_round_and_persists() {
    let (mut g, _dir) = two_monster_battle();
    g.handle_key(13); // FIGHT
    g.handle_key(13); // every monster
    // COMMAND -> CHARGE -> MIXED -> CAUTIOUS.
    for _ in 0..3 {
        g.handle_key(DOWN);
    }
    g.handle_key(13);
    assert_eq!(g.tactic_menu, None);
    assert!(g.party.iter().all(|m| m.tactic == TACTIC_CAUTIOUS));
    assert!(g.party.iter().all(|m| m.last_plan == TACTIC_CAUTIOUS));
    assert!(!g.resolving_round);
    assert_eq!(g.round_acted, 0, "the round was played");
    assert!(
        g.last_round_order.iter().any(|&a| a < 4),
        "{:?}",
        g.last_round_order
    );
    let text = g.encode_save();
    assert!(text.contains("TACTICS 2 2 2 2"), "{text}");
    let loaded = resume(&g);
    assert!(loaded.party.iter().all(|m| m.tactic == TACTIC_CAUTIOUS));
}

#[test]
fn each_mode_sets_only_the_active_monster() {
    let (mut g, _dir) = two_monster_battle();
    g.handle_key(13);
    g.handle_key(DOWN); // EACH
    g.handle_key(13);
    g.handle_key(DOWN); // COMMAND -> CHARGE
    g.handle_key(13);
    assert_eq!(g.party[0].tactic, 0);
    assert_eq!(g.party[1].tactic, TACTIC_COMMAND as u8);
    assert_eq!(g.active_index, 1);
    assert_eq!(g.planned_actions[0].kind, ActionKind::Tactic);
    // The queued tactic survives a save in the middle of the orders.
    let loaded = resume(&g);
    assert_eq!(loaded.planned_actions[0].kind, ActionKind::Tactic);
    assert_eq!(loaded.party[0].tactic, 0);
    // COMMAND keeps the old FIGHT: the second monster attacks.
    g.handle_key(13);
    g.handle_key(13); // EACH remembered
    g.handle_key(13);
    assert_eq!(g.party[1].tactic, TACTIC_COMMAND as u8);
    assert_eq!(g.party[1].last_plan, 0);
    assert_eq!(g.round_acted, 0, "the round was played");
}

#[test]
fn party_ai_picks_an_action_for_an_automatic_monster() {
    let (mut g, _dir) = two_monster_battle();
    g.party[0].tactic = 0;
    for _ in 0..50 {
        let action = g.choose_party_tactic_action(0);
        assert!(
            matches!(action.kind, ActionKind::Fight | ActionKind::Skill),
            "{action:?}"
        );
    }
}
