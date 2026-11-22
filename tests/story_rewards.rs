mod common;
use common::*;
use dwm_port::{data::*, game::*};

#[test]
fn story_gifts_use_enemy_records_and_wait_at_the_farm_after_loading() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.rom_room = Some(0);
    let party = g.party.clone();
    let count = g.reserve.len();
    assert!(g.give_story_monster(484));
    assert_eq!(g.party.len(), party.len());
    assert_eq!(g.party[0].species, party[0].species);
    let gift = &g.reserve[count];
    assert_eq!(gift.species, ENEMIES[484].species_id);
    assert_eq!(gift.level, ENEMIES[484].level);
    // `$14:$4158` rolls HP to (205 + byte % 52) / 256 of the row.
    let row = ENEMIES[484].stats.hp;
    assert!(
        gift.hp <= row && gift.hp >= row * 205 / 256,
        "{} of {row}",
        gift.hp
    );
    assert_eq!(gift.hp, gift.stats.hp);
    // `$14:$4413`: id `$1E4` is created with the fixed nickname "Dran".
    assert_eq!(gift.nickname, "Dran");
    assert!(g.caught_species[gift.species]);
    g.save_game();
    let loaded = resume(&g);
    assert_eq!(loaded.reserve[count].species, gift.species);
    assert_eq!(loaded.reserve[count].level, gift.level);
}

#[test]
fn gift_commands_preserve_full_rosters_and_reject_invalid_records() {
    let (mut g, _dir) = new_game();
    assert!(!g.give_story_monster(ENEMIES.len()));
    while g.party.len() + g.reserve.len() < 20 {
        g.reserve.push(PartyMonster::from_enemy(1));
    }
    assert!(!g.give_story_monster(484));
    assert_eq!(g.party.len() + g.reserve.len(), 20);
    assert!(g.reserve.iter().all(|m| m.species == ENEMIES[1].species_id));
}
