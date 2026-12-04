//! The battle command menu's SKIL rules (`$50:$4A65`), checked against the
//! cartridge's own menu code.
mod common;
use common::*;
use dwm_port::battle_menu::{SkillChoice, field_only_skill, menu_skill_cost};
use dwm_port::combat_rules::massacre_slot;
use dwm_port::data::*;

fn skill_game(foes: &[usize]) -> (dwm_port::game::Game, TestDir) {
    let (mut g, dir) = new_game();
    g.enter_dungeon();
    g.start_formation(foes);
    g.party[0].mp = 99;
    (g, dir)
}

#[test]
fn field_skills_and_short_mp_are_refused_in_the_menu() {
    let (mut g, _dir) = skill_game(&[1]);
    for id in [0x37, 0x38, 0x7e] {
        assert!(field_only_skill(id));
        let SkillChoice::Refused(text) = g.battle_skill_choice(id) else {
            panic!("{id:#x}");
        };
        assert!(said(&text).contains("CANNOT BE USED"), "{text}");
    }
    // `$54` entry 0 with `DB4E` = 4 (emulator): Farewell costs 1.
    assert_eq!(menu_skill_cost(0x32), 1);
    assert_eq!(menu_skill_cost(0x30), 10);
    g.party[0].mp = 9;
    let SkillChoice::Refused(text) = g.battle_skill_choice(0x30) else {
        panic!();
    };
    assert_eq!(said(&text), "NOT ENOUGH MP!");
}

#[test]
fn group_skills_and_partner_skills_take_their_side() {
    let (mut g, _dir) = skill_game(&[1, 2]);
    let k = g.active_index;
    assert_eq!(g.battle_skill_choice(0x24), SkillChoice::Order(k));
    assert_eq!(g.battle_skill_choice(0x14), SkillChoice::Order(0));
    assert_eq!(g.battle_skill_choice(0x39), SkillChoice::Order(k));
    // Alone, Farewell and Vivify are refused with page 0 `$FB`.
    g.party.truncate(1);
    for id in [0x32, 0x30] {
        let SkillChoice::Refused(text) = g.battle_skill_choice(id) else {
            panic!("{id:#x}");
        };
        assert!(said(&text).contains("THIS SKILL IN THIS"), "{text}");
    }
    // A single foe standing is aimed at without the list.
    g.start_formation(&[1]);
    assert_eq!(g.battle_skill_choice(0x3a), SkillChoice::Order(0));
}

#[test]
fn massacre_reads_the_generator_like_the_cartridge() {
    // `$58:$6379`: C899 & 7 first, then C89A & 7.
    assert_eq!(massacre_slot(0x0500, |s| s == 5), 5);
    assert_eq!(massacre_slot(0x0006, |s| s == 6), 6);
    // Neither standing: (C89A & 7 | C899) & 7.
    assert_eq!(massacre_slot(0x0102, |s| s == 3), 3);
    let _ = SKILLS.len();
}

#[test]
fn the_order_menu_remembers_each_monsters_last_order_and_skill() {
    let (mut g, _dir) = skill_game(&[1]);
    g.party[0].learned_skills = [0x0c, 0x30, 255, 255, 255, 255, 255, 255];
    g.active_index = 0;
    // `$51:$43B3` loads `$80`: ATK.
    g.choose_tactic(3);
    assert_eq!(g.tactic_menu.map(|m| m.cursor), Some(0));
    g.choose_order(1);
    assert!(g.in_skill_menu);
    assert_eq!(g.skill_choice, 0);
    // Choosing the second skill (refused for lack of a partner) keeps it.
    g.party.truncate(1);
    let _ = g.battle_skill_choice(0x30);
    assert_eq!(g.story.get(0xc1cd), 0x11);
    g.in_skill_menu = false;
    g.choose_tactic(3);
    assert_eq!(g.tactic_menu.map(|m| m.cursor), Some(1));
    g.choose_order(1);
    assert_eq!(g.skill_choice, 1);
}

#[test]
fn the_ally_list_passes_over_fainted_members_unless_reviving() {
    let (mut g, _dir) = skill_game(&[1]);
    while g.party.len() < 3 {
        let m = g.party[0].clone();
        g.party.push(m);
    }
    g.party[1].hp = 0;
    g.active_index = 0;
    g.party[0].learned_skills = [0x0c, 0x30, 255, 255, 255, 255, 255, 255];
    g.skill_choice = 0;
    assert!(!g.ally_list_shows(1));
    assert_eq!(g.ally_list_step(0, false), 2);
    assert_eq!(g.ally_list_step(2, true), 0);
    g.skill_choice = 1; // Vivify
    assert!(g.ally_list_shows(1));
    assert_eq!(g.ally_list_step(0, false), 1);
}

#[test]
fn escaping_trains_tendencies_like_the_cartridge() {
    use dwm_port::combat_rules::escape_training;
    // `$50:$590C` on the emulator (level, evasion → physical, evasion).
    for (level, evasion, physical, after) in [
        (5, 0x80, 0x7c, 0x76),
        (15, 0x97, 0x7a, 0x8d),
        (25, 0x02, 0x7e, 0x00),
        (40, 0xff, 0x7e, 0xfc),
    ] {
        let t = escape_training([0x80, 0x80, 0x80, evasion], level);
        assert_eq!(t, [physical, 0x80, 0x80, after], "level {level}");
    }
}

#[test]
fn opponents_sharing_a_species_are_numbered_in_battle_lines() {
    // `$50:$7D2E` on the emulator: enemy rows 1 and 2 are both Slimes.
    let (mut g, _dir) = skill_game(&[1, 1, 2]);
    let names: Vec<String> = (0..3).map(|s| g.opponent_name(s)).collect();
    assert_eq!(names, ["Slime1", "Slime2", "Slime3"]);
    g.start_formation(&[1, 2, 3]);
    let names: Vec<String> = (0..3).map(|s| g.opponent_name(s)).collect();
    assert_eq!(names[..2], ["Slime1", "Slime2"]);
    assert!(!names[2].ends_with(char::is_numeric));
    g.start_formation(&[1]);
    assert_eq!(g.opponent_name(0), "Slime");
}

#[test]
fn group_lines_name_one_species_without_its_number_and_mixes_a_gang() {
    let (mut g, _dir) = skill_game(&[1, 1]);
    assert_eq!(g.opponents_group_name(), "Slime");
    g.start_formation(&[1, 3]);
    assert_eq!(g.opponents_group_name(), "a gang");
    g.select_opponent(1);
    g.enemy_hp = 0;
    assert_eq!(g.opponents_group_name(), "Slime");
}

#[test]
fn firestaff_asks_which_opponent_when_several_stand() {
    use dwm_port::game::Scene;
    let (mut g, _dir) = skill_game(&[1, 3]);
    g.bag = vec![37];
    g.return_scene = Scene::Battle;
    g.scene = Scene::Inventory;
    g.item_choice = 0;
    g.handle_key(13);
    assert!(g.in_target_menu);
    assert_eq!(g.battle_item_targets(37), vec![4, 5]);
}

#[test]
fn travelling_experience_stops_short_of_leaving_the_level_limit() {
    // `$50:$689E` on the emulator: a level-10 Slime with limit 20 keeps
    // 33,999 of a huge total (`EXPERIENCE` row 10, level 20: 34,000).
    use dwm_port::game::PartyMonster;
    let mut m = PartyMonster::from_enemy(1);
    m.max_level = 20;
    let curve = dwm_port::game::species(m.species).exp_curve;
    m.grant_experience(5_000_000);
    assert_eq!(m.level, 20);
    assert_eq!(m.experience, dwm_port::data::EXPERIENCE[curve][20] - 1);
}

#[test]
fn the_status_icon_shows_the_first_ailment_in_the_cartridge_order() {
    use dwm_port::battle_menu::status_icon;
    use dwm_port::game::Ailments;
    assert_eq!(status_icon(false, Ailments::NONE), 0);
    assert_eq!(status_icon(true, Ailments(Ailments::PARALYZED)), 7);
    let both = Ailments(Ailments::POISON | Ailments::ASLEEP);
    assert_eq!(status_icon(false, both), 3);
    assert_eq!(status_icon(false, Ailments(Ailments::POISON)), 1);
    assert_eq!(
        status_icon(false, Ailments(Ailments::CURSED | Ailments::CONFUSED)),
        5
    );
}
