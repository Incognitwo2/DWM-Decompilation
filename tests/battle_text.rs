mod common;
use common::*;
use dwm_port::{battle, data::*, game::*, rng::Rng};

fn battle_game() -> (Game, TestDir) {
    let (mut g, dir) = new_game();
    g.enter_dungeon();
    g.start_battle(Some(2), false);
    g.resolving_round = true;
    (g, dir)
}

#[test]
fn rom_tables_decode_the_battle_and_result_pages() {
    assert_eq!(BATTLE_TEXT[0x22], "{0} attacks!");
    assert_eq!(BATTLE_TEXT[0x82], "{0} takes {1} damage pts!");
    assert_eq!(BATTLE_TEXT_1[0x17], "Not enough MP!");
    assert_eq!(RESULT_TEXT[0x0d], "{hero} receives {0} Exp pts!");
    assert_eq!(battle::loose_result(0x97), "{hero}'s side is wiped out!");
    // `$FF` opens a turn without a line.
    assert!(battle::announcement(0xa3, "A", "B", "C").is_empty());
    assert_eq!(
        battle::announcement(0x3c, "GOLEM", "", "SLIME"),
        " GOLEM CHARGES AT SLIME!"
    );
    assert_eq!(
        battle::damage_line("SLIME", 0, true),
        " MISSED SLIME! NO DAMAGE!"
    );
    assert_eq!(battle::knockout_line("SLIME", true), " SLIME COLLAPSES!");
}

#[test]
fn a_fight_uses_the_rom_attack_damage_and_victory_lines() {
    let (mut g, _dir) = battle_game();
    g.party[0].stats.attack = 999;
    g.enemy_hp = 1;
    g.enemy_battle_defense = 0;
    g.rng = Rng::seeded(1);
    g.menu_choice = 0;
    g.choose_battle();
    let text = &g.battle_message;
    let hero = upper(g.party[0].display_name());
    assert!(text.starts_with(&format!("{hero} ATTACKS!")), "{text}");
    assert!(text.contains("DAMAGE PTS!"), "{text}");
    assert!(text.contains("IS OUT OF HP AND FAINTS!"), "{text}");
    assert!(text.contains("KNOCKS OUT SLIME!"), "{text}");
    assert!(text.contains("EXP PTS!"), "{text}");
}

#[test]
fn escape_and_skill_shortage_use_rom_lines() {
    let (mut g, _dir) = battle_game();
    g.menu_choice = 3;
    g.choose_battle();
    assert!(
        g.battle_message.contains("TRIES TO ESCAPE!"),
        "{}",
        g.battle_message
    );
    let (mut g, _dir) = battle_game();
    g.boss_encounter = true;
    g.menu_choice = 3;
    g.choose_battle();
    assert_eq!(g.battle_message, "CAN'T RUN FROM THIS BATTLE!");
    let (mut g, _dir) = battle_game();
    g.party[0].mp = 0;
    g.use_skill(skill("Blaze"), 0, false);
    assert!(
        g.battle_message.ends_with("BUT NOT ENOUGH MP!"),
        "{}",
        g.battle_message
    );
}
