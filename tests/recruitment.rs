//! The join score's item writers in bank `$52` and either-side items.
mod common;
use common::*;
use dwm_port::{data::*, game::*};

fn battle() -> (Game, TestDir) {
    let (mut g, dir) = new_game();
    g.enter_dungeon();
    g.start_battle(Some(2), false);
    // Resolve item effects at once instead of queueing the hero's turn.
    g.resolving_round = true;
    g.return_scene = Scene::Battle;
    g.scene = Scene::Battle;
    (g, dir)
}

#[test]
fn healing_an_opponent_raises_the_score_by_half_the_hp_restored() {
    let (mut g, _dir) = battle();
    let max = g.enemy().stats.hp;
    g.enemy_hp = 1;
    g.recruitment_score = 10;
    g.bag = vec![1];
    g.use_field_item(0, 4);
    let gained = g.enemy_hp - 1;
    assert!(gained > 0 && g.enemy_hp <= max, "{}", g.battle_message);
    assert_eq!(g.recruitment_score, 10 + gained as u16 / 2);
}

#[test]
fn an_antidote_on_a_poisoned_opponent_adds_100_and_other_cures_nothing() {
    let (mut g, _dir) = battle();
    g.recruitment_score = 10;
    g.enemy_ailments.set(Ailments::POISON);
    g.bag = vec![7, 8];
    g.use_field_item(0, 4);
    assert!(!g.enemy_ailments.has(Ailments::POISON));
    assert_eq!(g.recruitment_score, 110);
    g.return_scene = Scene::Battle;
    g.enemy_ailments.set(Ailments::PARALYZED);
    g.use_field_item(0, 4);
    assert!(!g.enemy_ailments.has(Ailments::PARALYZED));
    assert_eq!(g.recruitment_score, 110);
}

#[test]
fn meat_fed_to_your_own_monster_lowers_its_wildness() {
    let (mut g, _dir) = battle();
    g.party[0].wild = 50;
    g.recruitment_score = 10;
    g.bag = vec![20, 22];
    g.use_field_item(0, 0);
    assert_eq!(g.party[0].wild, 50 - SKILLS[175 + 20].party_min as u8);
    assert_eq!(
        g.recruitment_score, 10,
        "your own monster eating leaves the score"
    );
    g.return_scene = Scene::Battle;
    g.use_field_item(0, 0);
    assert_eq!(g.party[0].wild, 50 - SKILLS[175 + 20].party_min as u8 - 5);
}

#[test]
fn staff_hits_lower_the_score() {
    let (mut g, _dir) = battle();
    g.enemy_hp = 999;
    g.recruitment_score = 1000;
    g.bag = vec![37];
    let before = g.enemy_hp;
    g.use_field_item(0, 0);
    let dealt = (before - g.enemy_hp) as u16;
    let expected = if dealt == 0 { 998 } else { 1000 - dealt / 2 };
    assert_eq!(g.recruitment_score, expected, "{}", g.battle_message);
}

#[test]
fn the_battle_item_menu_asks_us_or_foe_for_either_side_items() {
    let (mut g, _dir) = battle();
    g.resolving_round = false;
    g.start_formation(&[2, 3]);
    g.scene = Scene::Battle;
    g.bag = vec![1];
    assert_eq!(g.battle_item_targets(1), vec![0, 4, 5]);
    assert_eq!(g.battle_item_targets(15), vec![0]);
    g.handle_key(b'i'.into());
    g.handle_key(13);
    // WHO: US, then the party alone.
    assert_eq!(g.item_side, Some(0));
    g.handle_key(13);
    assert!(g.in_target_menu);
    assert_eq!(g.target_choice, 0);
    g.handle_key(b's'.into());
    assert_eq!(g.target_choice, 0);
    // B goes back to WHO; FOE lists the opponents after the party.
    g.handle_key(27);
    assert_eq!(g.item_side, Some(0));
    g.handle_key(b's'.into());
    g.handle_key(13);
    assert_eq!(g.target_choice, 1);
    g.handle_key(b's'.into());
    assert_eq!(g.target_choice, 2);
    g.handle_key(b's'.into());
    assert_eq!(g.target_choice, 1);
}

#[test]
fn battle_items_page_by_four() {
    let (mut g, _dir) = battle();
    g.resolving_round = false;
    g.scene = Scene::Battle;
    g.bag = vec![1, 2, 5, 6, 7, 15];
    g.handle_key(b'i'.into());
    for _ in 0..4 {
        g.handle_key(b's'.into());
    }
    // Down wraps on the page; right turns it.
    assert_eq!(g.item_choice, 0);
    g.handle_key(dwm_port::input::RIGHT);
    assert_eq!(g.item_choice, 4);
    g.handle_key(b's'.into());
    g.handle_key(b's'.into());
    assert_eq!(g.item_choice, 4);
    g.handle_key(dwm_port::input::RIGHT);
    assert_eq!(g.item_choice, 0);
    // A turn keeps the row, or the shorter page's last.
    g.handle_key(b'w'.into());
    assert_eq!(g.item_choice, 3);
    g.handle_key(dwm_port::input::LEFT);
    assert_eq!(g.item_choice, 5);
    g.handle_key(dwm_port::input::RIGHT);
    assert_eq!(g.item_choice, 1);
}

#[test]
fn the_opponent_poison_finishes_off_is_the_one_that_may_join() {
    let (mut g, _dir) = battle();
    g.start_formation(&[2, 3]);
    // Slot 1 fell earlier; slot 0 is poisoned at 1 HP.
    g.select_opponent(1);
    g.enemy_hp = 0;
    g.select_opponent(0);
    g.enemy_hp = 1;
    g.enemy_ailments.set(Ailments::POISON);
    g.select_opponent(1);
    let poisoned = g.opponent(0).id;
    let mut text = String::new();
    g.finish_battle_round(&mut text);
    assert_eq!(g.current_opponent(), 0, "{text}");
    assert_eq!(g.enemy_id, poisoned);
}
