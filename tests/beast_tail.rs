mod common;
use common::*;
use dwm_port::{battle::BEAST_TAIL, data::*, game::*, message::MESSAGE_WAITS};

fn battle_with_tail(formation: &[usize]) -> (Game, TestDir) {
    let (mut g, dir) = new_game();
    g.party[0].stats.hp = 999;
    g.party[0].hp = 999;
    g.enter_dungeon();
    g.start_formation(formation);
    g.scene = Scene::Battle;
    g.return_scene = Scene::Battle;
    g.bag = vec![BEAST_TAIL];
    (g, dir)
}

#[test]
fn the_beast_tail_names_each_standing_species_once() {
    let (mut g, _dir) = battle_with_tail(&[2, 2, 3]);
    let slime = ENEMIES[2].species_id;
    let dracky = ENEMIES[3].species_id;
    g.caught_species[slime] = true;
    g.caught_species[dracky] = false;
    let text = g.beast_tail_text();
    let name = |id: usize| species(id).name.to_uppercase();
    let hero = g.hero_text("{HERO}").to_uppercase();
    assert_eq!(
        said(&text),
        format!(
            "{hero} TAKES OUT THE BEASTTAIL! POINTS THE BEASTTAIL AT THE ENEMY! {} HAS BEEN YOUR PAL BEFORE! {} HASN'T BEEN YOUR PAL YET!",
            name(slime),
            name(dracky)
        )
    );
    // A fallen opponent is passed over.
    g.select_opponent(2);
    g.enemy_hp = 0;
    assert!(!g.beast_tail_text().says("HASN'T"));
}

#[test]
fn the_beast_tail_is_the_heros_turn_and_is_kept() {
    let (mut g, _dir) = battle_with_tail(&[2]);
    // The item is the hero's turn: the round runs at once.
    g.use_field_item(0, 0);
    assert_eq!(g.scene, Scene::Message);
    assert_eq!(g.last_round_order.first(), Some(&3));
    assert!(
        g.battle_message.says("TAKES OUT THE BEASTTAIL"),
        "{}",
        g.battle_message
    );
    assert!(
        !g.battle_message.says("NOTHING HAPPENS"),
        "{}",
        g.battle_message
    );
    assert_eq!(g.bag, [BEAST_TAIL]);
}

#[test]
fn the_holds_follow_the_message_speed() {
    let (mut g, _dir) = battle_with_tail(&[2]);
    g.battle_message = g.beast_tail_text();
    g.scene = Scene::Message;
    g.sync_message_page();
    // The first page: `$EC` (32 at speed 4), then `$20` + 10 × 4.
    let first = MESSAGE_WAITS[4] + 0x20 + 40;
    g.set_message_speed(4);
    assert_eq!(g.message_hold_frames(), 0x20 + 40);
    g.set_message_speed(0);
    assert_eq!(g.message_hold_frames(), 0x20);
    g.set_message_speed(7);
    assert_eq!(g.message_hold_frames(), 0);
    g.set_message_speed(4);
    let mut frames = 0;
    while g.message_page == 0 {
        g.tick_message();
        frames += 1;
        assert!(frames < 1000);
    }
    let letters: usize = said(dwm_port::data::BEAST_TAIL_TEXT[0]).len();
    assert!(frames as u16 >= first, "{frames}");
    assert!((frames as u16) < first + 2 * letters as u16 + 8, "{frames}");
    // "Points the BeastTail at the" pauses (`$FC $10`) and clears for
    // "enemy!", which takes the short hold: 10 × (4 + 1).
    let pages = g.message_pages();
    use dwm_port::message::{HOLD_LONG, HOLD_SHORT};
    assert_eq!(pages[0].hold, Some(HOLD_LONG));
    assert!(pages[1].pause && pages[1].hold.is_none());
    assert_eq!(pages[2].hold, Some(HOLD_SHORT));
    g.message_page = 2;
    g.sync_message_page();
    assert_eq!(g.message_hold_frames(), 50);
}
