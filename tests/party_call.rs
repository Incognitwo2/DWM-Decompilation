//! A party Call (`$52:$4BD0`) brings its monster into battle slot 3, where it
//! stays until the battle ends or a dispel (`$53:$61E3`) sends it away.
mod common;
use common::*;
use dwm_port::{
    data::*,
    game::*,
    rng::Rng,
    skill_effects::Who::{Enemy, Party},
};

fn battle_game() -> (Game, TestDir) {
    let (mut g, dir) = new_game();
    g.enter_dungeon();
    g.start_battle(Some(2), false);
    g.party.truncate(1);
    g.enemy_hp = 999;
    let m = &mut g.party[0];
    (m.stats.hp, m.hp, m.stats.mp, m.mp) = (999, 999, 999, 999);
    (g, dir)
}

/// Calls until the prayer is heard (`$4BEA`: below `$C0`).
fn call(g: &mut Game, id: usize) -> String {
    for seed in 0..64 {
        g.rng = Rng::seeded(seed);
        g.party[0].wards.states &= !ST_CALLED;
        let mut text = String::new();
        g.special_skill(id, Party(0), Enemy(0), &mut text);
        if g.called_guest {
            return text;
        }
        assert!(text.says("THE PRAYER ISN'T HEARD"), "{text}");
    }
    panic!("no call succeeded");
}

#[test]
fn the_called_monster_joins_slot_3_with_its_fixed_stats() {
    let (mut g, _dir) = battle_game();
    let text = call(&mut g, 0x84);
    assert_eq!(said(&text), "WOW! TATSU JOINED THE BATTLE!");
    assert_eq!(g.guest_index(), Some(1));
    assert_eq!(g.members(), 1);
    let guest = &g.party[1];
    assert_eq!(species(guest.species).name, "Tatsu");
    assert_eq!((guest.hp, guest.stats.hp, guest.mp), (200, 200, 100));
    assert_eq!(guest.tendencies, [0xfa; 4], "`$DC44`");
    assert_eq!(&guest.learned_skills[..3], &ENEMIES[344].skills[..3]);
    // A side calls once (`$DB00` bit 2): `$BB`.
    let mut again = String::new();
    g.special_skill(0x85, Party(0), Enemy(0), &mut again);
    assert_eq!(said(&again), "BUT NOTHING HAPPENS!");
    assert_eq!(g.party.len(), 2);
}

#[test]
fn bazoo_starts_above_its_maximum_hp() {
    let (mut g, _dir) = battle_game();
    call(&mut g, 0x87);
    let guest = &g.party[1];
    assert_eq!((guest.hp, guest.stats.hp), (700, 444), "`$51:$512D`");
}

#[test]
fn the_called_monster_takes_no_orders_and_acts_from_the_next_round() {
    let (mut g, _dir) = battle_game();
    g.resolving_round = true;
    call(&mut g, 0x86);
    g.resolving_round = false;
    // It joined after the keys: the menus pass it by.
    assert_ne!(g.round_acted & 0b10, 0);
    let samsi = g.party[1].clone();
    for round in 0..6 {
        g.scene = Scene::Battle;
        g.enemy_hp = 999;
        g.party[0].hp = 999;
        g.active_index = 0;
        g.submit_battle_action(PlannedAction {
            kind: ActionKind::Fight,
            id: 255,
            target: 0,
        });
        assert!(g.called_guest, "round {round}: {}", g.battle_message);
        assert!(
            g.last_round_order.contains(&1),
            "round {round}: {:?}",
            g.last_round_order
        );
        assert_eq!(g.active_index, 0);
        assert_eq!(g.round_acted, 0b10);
    }
    // Opponents never pick slot 3 as a single target.
    assert_eq!(g.party[1].hp, samsi.hp, "{}", g.battle_message);
}

#[test]
fn the_called_monster_is_never_saved_and_leaves_with_the_battle() {
    let (mut g, _dir) = battle_game();
    call(&mut g, 0x84);
    g.enemy_hp = g.enemy().stats.hp;
    g.party[0].hp = g.party[0].stats.hp.min(999);
    let saved = g.encode_save();
    let mut loaded = Game::default();
    loaded.decode_save(&saved).unwrap();
    assert_eq!(loaded.party.len(), 1);
    assert!(!loaded.called_guest);
    g.save_game();
    assert_eq!(resume(&g).party.len(), 1);
    let level = g.party[0].level;
    g.enemy_hp = 0;
    let mut text = String::new();
    g.complete_win(&mut text);
    assert!(!g.called_guest);
    assert_eq!(g.party.len(), 1, "{text}");
    assert!(g.party[0].level >= level);
}

#[test]
fn an_opponents_demagic_sends_the_called_monster_away() {
    let (mut g, _dir) = battle_game();
    call(&mut g, 0x84);
    let member = g.party[0].display_name().to_ascii_uppercase();
    let mut text = String::new();
    g.special_skill(0x80, Enemy(0), Party(0), &mut text);
    assert_eq!(
        said(&text),
        format!("THE SPELL ON {member} IS BROKEN! TATSU DISAPPEARS!")
    );
    assert!(!g.called_guest);
    assert_eq!(g.party.len(), 1);
}

#[test]
fn thickfog_sweeps_both_sides_and_the_casters_own_call() {
    let (mut g, _dir) = battle_game();
    call(&mut g, 0x84);
    g.party[1].wards.barrier = true;
    let mut text = String::new();
    g.special_skill(0x83, Party(0), Enemy(0), &mut text);
    let member = g.party[0].display_name().to_ascii_uppercase();
    let foe = species(g.enemy().species_id).name.to_ascii_uppercase();
    assert_eq!(
        said(&text),
        format!("THE SPELL ON {foe} IS BROKEN! THE SPELL ON {member} IS BROKEN! TATSU DISAPPEARS!")
    );
    assert!(!g.called_guest);
}

#[test]
fn demagic_spares_the_slots_before_its_target() {
    let (mut g, _dir) = battle_game();
    let rows: Vec<_> = (0..ENEMIES.len())
        .filter(|&i| ENEMIES[i].stats.hp >= 100)
        .take(3)
        .collect();
    g.start_formation(&rows);
    for slot in 0..3 {
        g.select_opponent(slot);
        g.enemy_hp = 999;
        g.enemy_wards.barrier = true;
        g.enemy_battle_defense = 1;
    }
    let mut text = String::new();
    g.special_skill(0x80, Party(0), Enemy(1), &mut text);
    assert_eq!(said(&text).matches("IS BROKEN!").count(), 2, "{text}");
    let barriers: Vec<bool> = (0..3).map(|s| g.opponent(s).wards.barrier).collect();
    assert_eq!(barriers, [true, false, false]);
    // `$647C`/`$64BA`: DEF goes back to base too.
    assert_eq!(g.opponent(0).battle_defense, 1);
    assert_eq!(g.opponent(2).battle_defense, ENEMIES[rows[2]].stats.defense);
}
