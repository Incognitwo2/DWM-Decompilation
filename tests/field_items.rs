mod common;
use common::*;
use dwm_port::{data::ITEMS, game::*};

fn field() -> (Game, TestDir) {
    let (mut g, dir) = new_game();
    g.return_scene = Scene::Farm;
    (g, dir)
}

#[test]
fn a_useless_item_is_kept_and_says_nothing_happens() {
    let (mut g, _dir) = field();
    g.party[0].hp = g.party[0].stats.hp;
    g.bag = vec![1];
    g.use_field_item(0, 0);
    assert_eq!(g.bag, vec![1]);
    assert!(g.battle_message.contains("USES 1 HERB ON"));
    assert!(g.battle_message.contains("BUT NOTHING HAPPENS."));
    // Battle-only items are "used as a tool".
    g.bag = vec![24];
    g.use_field_item(0, 0);
    assert!(g.battle_message.contains("AS A TOOL"));
    assert_eq!(g.bag, vec![24]);
    g.party[0].hp = 1;
    g.bag = vec![1];
    g.use_field_item(0, 0);
    assert!(g.bag.is_empty());
    assert!(g.party[0].hp >= 31.min(g.party[0].stats.hp));
    assert!(g.battle_message.contains("WOUND HEALS."));
}

#[test]
fn bad_meat_poisons_and_seeds_stop_at_the_cap() {
    let (mut g, _dir) = field();
    g.party[0].wild = 30;
    g.bag = vec![22];
    g.use_field_item(0, 0);
    assert_eq!(g.party[0].wild, 30 - ITEMS[22].power as u8);
    assert!(g.party[0].ailments.poisoned());
    assert!(g.battle_message.contains("IS POISONED"));
    // INTseed: +3, but only 1 short of 255.
    g.party[0].stats.intelligence = 254;
    g.bag = vec![18, 18];
    g.use_field_item(0, 0);
    assert_eq!(g.party[0].stats.intelligence, 255);
    assert!(g.battle_message.contains("GOES UP BY 1!"));
    g.use_field_item(0, 0);
    assert_eq!(g.bag, vec![18]);
    assert!(g.battle_message.contains("NOTHING HAPPENS"));
}

#[test]
fn floor_items_need_a_maze_and_the_bookmark_refuses_one() {
    let (mut g, _dir) = field();
    g.story.set(0xc969, 0);
    g.bag = vec![42, 40];
    g.use_field_item(0, 0);
    assert_eq!(g.bag, vec![42, 40]);
    g.story.set(0xc969, 1);
    g.use_field_item(0, 0);
    assert!(g.battle_message.contains("ENTIRE MAP"));
    assert!((0..16).all(|i| g.story.get(0xc950 + i) == 1));
    g.return_scene = Scene::Farm;
    g.use_field_item(0, 0);
    assert_eq!(g.story.get(0xc93e) & 2, 2);
    assert!(g.bag.is_empty());
    g.bag = vec![43];
    g.return_scene = Scene::Farm;
    g.use_field_item(0, 0);
    assert_eq!(g.bag, vec![43]);
    g.story.set(0xc969, 0);
    g.story.set(0xc968, 0x53);
    g.use_field_item(0, 0);
    assert!(g.battle_message.contains("RECORDED IN THE JOURNAL"));
    assert!(g.bag.is_empty());
}
