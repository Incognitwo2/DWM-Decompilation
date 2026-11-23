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
    // Orders first, so each test starts from the per-monster menu.
    for m in &mut g.party {
        m.tactic = TACTIC_COMMAND as u8;
    }
    g.enter_dungeon();
    g.start_battle(Some(2), false);
    (g, dir)
}

#[test]
fn new_monsters_charge_and_old_saves_keep_command() {
    // `$14:$401D` clears the record: tactic bits 0, CHARGE.
    assert_eq!(PartyMonster::default().tactic, 0);
    let (g, _dir) = new_game();
    assert!(g.party.iter().all(|m| m.tactic == 0 && m.last_plan == 0));
    let text = g.encode_save();
    assert!(text.contains("TACTICS"), "{text}");
    assert!(resume(&g).party.iter().all(|m| m.tactic == 0));
    // A save from before tactics has no trailer and keeps the orders.
    let old: String = text
        .lines()
        .filter(|l| !l.starts_with("TACTICS"))
        .map(|l| format!("{l}\n"))
        .collect();
    let mut loaded = Game::default();
    loaded.decode_save(&old).unwrap();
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
    // The list opens on the new monster's CHARGE.
    assert_eq!(g.tactic_menu.map(|m| m.cursor), Some(0));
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

#[test]
fn escape_follows_the_rom_round_bars() {
    use dwm_port::combat_rules::{escape_holds, escape_succeeds};
    // Round 0 (a surprise opening) and 4+ always get away.
    assert!(escape_succeeds(0, 0xff, false, 1, 99));
    assert!(escape_succeeds(4, 0xff, false, 1, 99));
    for (round, bar) in [(1, 0x40), (2, 0x80), (3, 0xc0)] {
        assert!(escape_succeeds(round, bar - 1, false, 1, 99));
        assert!(!escape_succeeds(round, bar, false, 1, 99));
        // Held opponents or a level lead of more than 4 still let it work.
        assert!(escape_succeeds(round, 0xff, true, 1, 99));
        assert!(escape_succeeds(round, 0xff, false, 10, 5));
        assert!(!escape_succeeds(round, 0xff, false, 9, 5));
    }
    assert!(escape_holds([0x10, 0, 0, 0, 0, 0, 0, 0]));
    assert!(escape_holds([0, 0, 0, 0x01, 0, 0, 0, 0]));
    assert!(escape_holds([0, 0, 0, 0, 0, 0x40, 0, 0]));
    assert!(!escape_holds([0x2f, 0xff, 0xff, 0xc0, 0xff, 0x3f, 0, 0]));
}

#[test]
fn scripted_fights_cannot_be_fled() {
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    g.start_battle(Some(2), false);
    g.story.set(0xda09, 1);
    g.menu_choice = 3;
    g.choose_battle();
    g.resolving_round = true;
    g.menu_choice = 3;
    g.choose_battle();
    assert_eq!(g.return_scene, Scene::Battle);
    assert_eq!(
        g.battle_message,
        dwm_port::battle::rom_text(0xf5, "", "", "")
    );
}

#[test]
fn rounds_count_and_survive_saves() {
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    g.start_battle(Some(2), false);
    assert_eq!(g.battle_round, 0);
    g.party[0].hp = 999;
    g.party[0].stats.hp = 999;
    g.party[0].stats.attack = 1;
    g.first_round = 2;
    g.submit_battle_action(PlannedAction {
        kind: ActionKind::Fight,
        id: 255,
        target: 0,
    });
    assert_eq!(g.battle_round, 1);
    assert!(g.in_battle());
    {
        let text = g.encode_save();
        assert!(text.contains("ROUND 1"), "{text}");
        let mut loaded = Game::default();
        loaded.decode_save(&text).unwrap();
        assert_eq!(loaded.battle_round, 1);
    }
}

#[test]
fn opponents_keep_the_target_fixed_with_their_action() {
    let (mut g, _dir) = two_monster_battle();
    g.party[1].nickname = "Second".into();
    for m in &mut g.party {
        m.hp = 999;
        m.stats.hp = 999;
    }
    let hp = g.party[1].hp;
    // `$DCED`: the planned target is struck even when a reroll would differ.
    for _ in 0..20 {
        g.planned_enemy_target = Some(1);
        g.enemy_turn(&mut String::new(), false, Some(Some(0x3a)));
        assert_eq!(g.party[0].hp, 999);
    }
    assert!(g.party[1].hp < hp);
    assert_eq!(g.planned_enemy_target, None);
    // `$53:$47B2`: a fainted target is replaced by a living one.
    g.party[1].hp = 0;
    g.planned_enemy_target = Some(1);
    let mut text = String::new();
    g.enemy_turn(&mut text, false, Some(Some(0x3a)));
    assert_eq!(g.party[1].hp, 0);
    assert!(
        text.contains(&g.party[0].display_name().to_uppercase()),
        "{text}"
    );
}
