mod common;
use common::*;
use dwm_port::{
    battle::{available_skills, battle_skill_supported},
    combat_rules as rules,
    data::*,
    game::*,
    input::{DOWN, RIGHT},
    rng::Rng,
};
use std::collections::VecDeque;

#[test]
fn maze_reachability_over_one_thousand_seeds() {
    let mut g = Game {
        scene: Scene::Dungeon,
        ..Game::default()
    };
    for seed in 0..1000 {
        g.rng = Rng::seeded(seed);
        g.build_dungeon_floor();
        let mut seen = [[false; 40]; 32];
        let mut pending = VecDeque::from([(g.player_x, g.player_y)]);
        seen[g.player_y as usize][g.player_x as usize] = true;
        while let Some((x, y)) = pending.pop_front() {
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (x + dx, y + dy);
                if !g.walkable(nx, ny) || seen[ny as usize][nx as usize] {
                    continue;
                }
                seen[ny as usize][nx as usize] = true;
                pending.push_back((nx, ny));
            }
        }
        assert!(
            seen[g.stairs_y as usize][g.stairs_x as usize],
            "seed {seed}"
        );
        for (y, row) in seen.iter().enumerate() {
            for (x, &reached) in row.iter().enumerate() {
                assert!(
                    !g.walkable(x as i32, y as i32) || reached,
                    "disconnected path at seed {seed}"
                );
            }
        }
        for item in &g.floor_items {
            assert!(seen[item.y as usize][item.x as usize]);
            assert!((1..ITEMS.len()).contains(&item.item));
        }
    }
}
#[test]
fn saves_preserve_floor_battle_and_roster_without_clobbering_on_failure() {
    let (mut g, _dir) = new_game();
    g.party.push(g.party[0].clone());
    g.active_index = 1;
    g.enter_dungeon();
    g.encounter_counter = 321;
    g.party[1].ailments = Ailments::from_legacy(3, 0);
    g.save_game();
    let mut loaded = resume(&g);
    assert_eq!(loaded.dungeon_map, g.dungeon_map);
    assert_eq!((loaded.stairs_x, loaded.stairs_y), (g.stairs_x, g.stairs_y));
    assert_eq!(loaded.party, g.party);
    assert_eq!(loaded.active_index, 1);
    loaded.start_battle(Some(11), true);
    loaded.enemy_hp = 1;
    loaded.enemy_ailments = Ailments::from_legacy(1, 2);
    loaded.round_acted = 1;
    loaded.save_game();
    let mut resumed = resume(&loaded);
    assert_eq!(resumed.scene, Scene::Battle);
    assert!(resumed.boss_encounter);
    assert_eq!(resumed.enemy_hp, 1);
    assert_eq!(resumed.round_acted, 1);
    let title = Game {
        save_path: g.save_path.clone(),
        ..Game::default()
    };
    title.save_game();
    assert!(resumed.load_game());
    let before = resumed.encode_save();
    assert!(resumed.decode_save("DWM_NATIVE_SAVE_5\n").is_err());
    assert_eq!(resumed.encode_save(), before);
    let text = "DWM_NATIVE_SAVE_4\n1 1 1 2\n1\n8 1 0 30 0 0 0 50 30 0 10 6 5 1 255 255 255 255 255 255 255 255\n";
    resumed.decode_save(text).unwrap();
    assert_eq!(resumed.scene, Scene::Dungeon);
    assert!(resumed.walkable(resumed.player_x, resumed.player_y));
}
#[test]
fn every_legacy_format_remains_readable() {
    let (mut g, _dir) = new_game();
    for version in 1..=8 {
        let mut text = format!(
            "DWM_NATIVE_SAVE_{version}\n1 1 1 2\n1{}
",
            if version >= 8 { " 1" } else { "" }
        );
        if version == 1 {
            text.push_str("8 1 0 30 30 0 10 6 5 1\n");
        } else {
            text.push_str("8 1 0 30 0 ");
            if version >= 4 {
                text.push_str("0 0 50 ");
            }
            text.push_str("30 0 10 6 5 1");
            for _ in 0..if version == 2 { 4 } else { 8 } {
                text.push_str(" 255");
            }
            text.push('\n');
        }
        if version >= 5 {
            text.push_str("0 0 321 8 1\n");
            if version >= 6 {
                text.push_str("10 8\n");
            }
            text.push_str("##########\n#.......S#\n#........#\n#........#\n#........#\n#........#\n#........#\n##########\n2 0 0 0 0 0 0 0 0\n0 0 0 0 0\n");
            if version >= 7 {
                text.push_str("0\n0\n");
            }
        }
        g.decode_save(&text)
            .unwrap_or_else(|e| panic!("version {version}: {e}"));
        assert_eq!(g.scene, Scene::Dungeon);
        assert!(g.reserve.is_empty());
        if version >= 5 {
            assert_eq!(g.encounter_counter, 321);
            assert_eq!(g.dungeon_map.len(), 8);
        }
    }
    g.enter_dungeon();
    g.start_battle(Some(2), false);
    g.party[0].stats.defense = 100;
    g.party[0].stats.agility = 80;
    g.party[0].defense_stage = 1;
    g.party[0].agility_stage = -1;
    g.party[0].battle_defense = 225;
    g.party[0].battle_agility = 130;
    let current = g.encode_save();
    // Legacy status 8 (accuracy) has no ailment bit; patch it into the
    // enemy line's status column and the first party state line.
    let mut lines: Vec<String> = current.lines().map(String::from).collect();
    let at = lines
        .iter()
        .position(|l| l.starts_with("2 0 ") && l.split(' ').count() == 9)
        .unwrap();
    let mut enemy: Vec<_> = lines[at].split(' ').map(String::from).collect();
    enemy[4] = "8".into();
    lines[at] = enemy.join(" ");
    let mut party: Vec<_> = lines[at + 1].split(' ').map(String::from).collect();
    party[0] = "8".into();
    lines[at + 1] = party.join(" ");
    for version in 9..=11 {
        let removed = match version {
            9 => 6,
            10 => 4,
            _ => 1,
        };
        let text = format!(
            "DWM_NATIVE_SAVE_{version}\n{}\n",
            lines[1..lines.len() - removed].join("\n")
        );
        let mut loaded = Game::default();
        loaded.decode_save(&text).unwrap();
        assert_eq!(loaded.party[0].accuracy_marks, 1);
        assert_eq!(loaded.party[0].ailments.to_legacy().0, 0);
        assert_eq!(loaded.enemy_accuracy_marks, 1);
        assert_eq!(
            loaded.party[0].defense(),
            if version == 9 { 150 } else { 225 }
        );
        assert_eq!(
            loaded.party[0].agility(),
            if version == 9 { 40 } else { 130 }
        );
    }
}
#[test]
fn invalid_save_fields_are_rejected_transactionally() {
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    g.start_battle(Some(2), false);
    let valid = g.encode_save();
    let bad = [
        valid.replacen("DWM_NATIVE_SAVE_12", "DWM_NATIVE_SAVE_999", 1),
        valid.replacen("40 32", "999999 32", 1),
        valid[..valid.len() / 2].to_string(),
        valid.replacen("8 1 0", "999 1 0", 1),
    ];
    for text in bad {
        let before = g.encode_save();
        assert!(g.decode_save(&text).is_err());
        assert_eq!(g.encode_save(), before);
    }
}
#[test]
fn target_bias_skips_dead_slots() {
    use dwm_port::combat_rules::enemy_target;
    use dwm_port::rng::{Rng, RomRng};
    let all = [(true, 10, 10); 3];
    let mut rng = Rng::default();
    let mut count = |class: u8, slots: [(bool, u16, u16); 3]| {
        let mut counts = [0; 3];
        for state in 0..=u16::MAX {
            rng.set_rom(RomRng { state });
            counts[enemy_target(class, slots, || rng.byte()).unwrap()] += 1;
        }
        counts
    };
    // Every `$C899:$C89A` start state once: the first `$C899` below `$80`
    // takes slot 0, else a second one at `$AA`+ takes the last slot.
    assert_eq!(count(1, all), [32768, 19559, 13209]);
    // One roll: `$AA`+ (86 of 256 high bytes) takes the second living slot.
    let middle_down = [(true, 10, 10), (false, 0, 0), (true, 10, 10)];
    assert_eq!(count(1, middle_down), [65536 - 86 * 256, 0, 86 * 256]);
    // Class 0 (`$642C`): `C899 % 3` (86, 85 and 85 of 256 high bytes).
    assert_eq!(count(0, all), [86 * 256, 85 * 256, 85 * 256]);
    // Class 2 sorts the weakest (HP/2 + DEF/2) to the front of the bias and
    // the strongest to the back: the list becomes slots 2, 0, 1.
    let sorted = count(2, [(true, 100, 100), (true, 900, 900), (true, 2, 2)]);
    assert_eq!(sorted, [19559, 13209, 32768]);
    assert_eq!(
        enemy_target(1, [(false, 0, 0), (false, 0, 0), (true, 1, 1)], || 0),
        Some(2)
    );
    assert_eq!(enemy_target(2, [(false, 0, 0); 3], || 0), None);
}
#[test]
fn field_recovery_targets_and_pagination_preserve_encounter_state() {
    let (mut g, _dir) = new_game();
    g.party.push(g.party[0].clone());
    let heal = skill("Heal");
    let antidote = skill("Antidote");
    g.party[0].learned_skills = [heal, antidote, 255, 255, 255, 255, 255, 255];
    g.party[0].mp = 50;
    g.party[0].stats.mp = 50;
    g.enter_dungeon();
    g.encounter_counter = 333;
    g.handle_key(b'h'.into());
    assert_eq!(g.scene, Scene::FieldSkills);
    g.handle_key(13);
    assert!(g.in_target_menu);
    g.handle_key(DOWN);
    g.party[1].hp = 1;
    g.handle_key(13);
    assert!(g.party[1].hp > 1);
    assert_eq!(g.party[0].mp, 50 - SKILLS[heal].mp_cost);
    dismiss(&mut g);
    assert_eq!(g.encounter_counter, 333);
    g.party[0].mp = 0;
    let before = g.party[1].hp;
    g.cast_field_skill(heal, 1);
    assert_eq!(g.party[1].hp, before);
    g.party[0].mp = 50;
    g.party[1].ailments = Ailments::from_legacy(3, 0);
    g.cast_field_skill(antidote, 1);
    assert_eq!(g.party[1].ailments.to_legacy().0, 0);
    g.battle_message = "X".repeat(300);
    g.scene = Scene::Message;
    g.return_scene = Scene::Dungeon;
    let mut presses = 0;
    while g.scene == Scene::Message {
        g.handle_key(13);
        presses += 1;
        assert!(presses < 40);
    }
    // 17 lines make nine two-line pages; a press types each page out and
    // the next moves on.
    assert_eq!(presses, 18);
    assert_eq!(g.encounter_counter, 333);
    g.battle_message = "日本語の文字列 ".repeat(30);
    assert!(!g.message_lines().is_empty());
}
#[test]
fn field_inventory_pickups_caps_and_warp() {
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    g.bag = vec![1, 5, 7, 13, 29];
    g.party[0].hp = 1;
    g.return_scene = Scene::Dungeon;
    g.use_field_item(0, 0);
    assert!(g.party[0].hp > 1);
    assert_eq!(g.bag[0], 5);
    g.party[0].stats.mp = 50;
    g.party[0].mp = 0;
    g.use_field_item(0, 0);
    assert!((20..=30).contains(&g.party[0].mp));
    g.party[0].ailments = Ailments::from_legacy(3, 0);
    g.use_field_item(0, 0);
    assert_eq!(g.party[0].ailments.to_legacy().0, 0);
    g.party[0].stats.hp = 999;
    g.use_field_item(0, 0);
    assert_eq!(g.bag[0], 13);
    g.scene = Scene::Dungeon;
    g.save_game();
    let loaded = resume(&g);
    assert_eq!(loaded.bag, g.bag);
    assert_eq!(loaded.floor_items, g.floor_items);
    g.return_scene = Scene::Dungeon;
    g.use_field_item(1, 0);
    assert_eq!(g.return_scene, Scene::Farm);
    assert_eq!(g.bag.len(), 1);
    g.scene = Scene::Dungeon;
    g.build_dungeon_floor();
    let (dx, dy) = [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|&(dx, dy)| g.walkable(g.player_x + dx, g.player_y + dy))
        .unwrap();
    let (x, y) = (g.player_x + dx, g.player_y + dy);
    g.floor_items = vec![GroundItem { x, y, item: 1 }];
    g.bag = vec![1; 20];
    g.encounter_counter = 6000;
    g.move_player(dx, dy);
    assert_eq!(g.floor_items.len(), 1);
    dismiss(&mut g);
    g.bag.pop();
    g.move_player(-dx, -dy);
    g.encounter_counter = 5000;
    g.move_player(dx, dy);
    assert!(g.floor_items.is_empty());
    assert_eq!(g.bag.len(), 20);
    assert_eq!(g.encounter_counter, 5000);
}
#[test]
fn battle_inventory_turns_and_ineligible_items() {
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    g.start_battle(Some(11), true);
    g.enemy_ailments = Ailments::from_legacy(2, 3);
    g.party[0].hp = 1;
    g.bag = vec![1, 13];
    g.handle_key(b'i'.into());
    assert_eq!(g.scene, Scene::Inventory);
    g.save_game();
    assert_eq!(resume(&g).scene, Scene::Battle);
    g.use_field_item(0, 0);
    assert!(g.party[0].hp > 1);
    assert_eq!(g.bag, vec![13]);
    assert_eq!(
        (
            g.enemy_ailments.to_legacy().0,
            g.enemy_ailments.to_legacy().1
        ),
        (0, 0),
        "the stun is spent"
    );
    dismiss(&mut g);
    g.return_scene = Scene::Battle;
    g.enemy_ailments = Ailments::from_legacy(2, 1);
    g.use_field_item(0, 0);
    assert_eq!(g.bag, vec![13]);
    assert_eq!(
        (
            g.enemy_ailments.to_legacy().0,
            g.enemy_ailments.to_legacy().1
        ),
        (2, 1),
        "no round passed"
    );
}
#[test]
fn farm_storage_full_roster_and_boss_join() {
    let (mut g, _dir) = new_game();
    let mut result = String::new();
    for _ in 0..19 {
        assert!(g.recruit_monster(2, &mut result));
    }
    assert_eq!((g.party.len(), g.reserve.len()), (3, 17));
    assert!(!g.recruit_monster(2, &mut result));
    g.handle_key(b'r'.into());
    g.handle_key(13);
    assert_eq!((g.party.len(), g.reserve.len()), (2, 18));
    g.storage_choice = g.party.len();
    g.handle_key(13);
    assert_eq!((g.party.len(), g.reserve.len()), (3, 17));
    g.reserve[0].plus = 7;
    g.storage_choice = g.party.len();
    g.handle_key(13);
    assert_eq!(g.party[g.active_index].plus, 7);
    g.save_game();
    assert_eq!(resume(&g).reserve, g.reserve);
    g.reserve.clear();
    g.enter_dungeon();
    g.start_battle(Some(11), true);
    g.complete_win(&mut result);
    // Declining the quest sends the newcomer to the farm (results `$16`).
    assert!(g.pending_join.is_some(), "{result}");
    assert!(g.answer_join(true).says("PLEASE NAME"));
    assert!(g.answer_join(true).says("WITH YOU ON YOUR QUEST"));
    assert!(g.answer_join(false).says("HEADS TO THE FARM"));
    assert_eq!(g.reserve[0].species, ENEMIES[12].species_id);
    assert_eq!(g.return_scene, Scene::Farm);
}
#[test]
fn recruitment_history_and_creation_stats() {
    let (mut g, _dir) = new_game();
    assert!(g.caught_species[g.party[0].species]);
    g.enter_dungeon();
    g.start_battle(Some(2), false);
    let mut result = String::new();
    g.try_post_battle_join(2, &mut result);
    assert_eq!(g.party.len(), 1);
    g.start_battle(Some(3), false);
    g.recruitment_score = 2000;
    g.rng = Rng::seeded(1);
    g.enemy_hp = 0;
    g.complete_win(&mut result);
    assert!(result.says("GOT UP AND IS LOOKING AT US"), "{result}");
    assert_eq!(g.party.len(), 1, "the monster waits for an answer");
    assert!(g.answer_join(true).says("PLEASE NAME"));
    assert!(g.answer_join(true).says("WITH YOU ON YOUR QUEST"));
    assert!(g.answer_join(true).is_empty());
    assert_eq!(g.party.len(), 2);
    g.party.pop();
    g.scene = Scene::Dungeon;
    g.recruitment_score = 321;
    g.save_game();
    let mut loaded = resume(&g);
    assert!(loaded.caught_species[ENEMIES[3].species_id]);
    assert_eq!(loaded.recruitment_score, 321);
    loaded.start_battle(Some(3), false);
    assert_eq!(loaded.recruitment_score, 10);
    loaded.menu_choice = 2;
    // `$50:$4FE9`: an empty bag shuts ITEM with page 0 `$F3`.
    loaded.bag.clear();
    loaded.choose_battle();
    assert_eq!(loaded.scene, Scene::Message);
    loaded.scene = Scene::Battle;
    loaded.bag = vec![1];
    loaded.choose_battle();
    assert_eq!(loaded.scene, Scene::Inventory);
    let (mut reduced, mut variable) = (false, false);
    for seed in 0..200 {
        let mut g = Game {
            rng: Rng::seeded(seed),
            ..Game::default()
        };
        assert!(g.recruit_monster(12, &mut result));
        let m = &g.party[0];
        let base = ENEMIES[12];
        assert_eq!(m.stats.agility, base.stats.agility);
        assert!(m.stats.hp <= base.stats.hp && m.stats.hp >= base.stats.hp * 205 / 256);
        for i in [1, 2, 3, 5] {
            assert!(m.stats.values()[i] <= base.stats.values()[i]);
        }
        assert_eq!((m.hp, m.mp), (m.stats.hp, m.stats.mp));
        assert!(
            (species(m.species).level_cap - 2..=species(m.species).level_cap + 2)
                .contains(&m.max_level)
        );
        reduced |= m.stats.hp < base.stats.hp;
        variable |= m.max_level != species(m.species).level_cap;
    }
    assert!(reduced && variable);
}
#[test]
fn feeding_uses_enemy_power_and_survives_save() {
    let (mut g, _dir) = new_game();
    g.party[0].stats.hp = 999;
    g.party[0].hp = 999;
    g.enter_dungeon();
    g.start_battle(Some(2), false);
    // A weak monster cannot knock the opponents out before they eat.
    g.party[0].stats.attack = 0;
    g.bag = vec![23, 19];
    g.handle_key(b'i'.into());
    g.handle_key(13);
    // `$31`: WHO starts on FOE; meat goes to the opponents without the
    // list (`$50:$5244`).
    assert_eq!(g.item_side, Some(1));
    g.handle_key(13);
    assert_eq!(g.recruitment_score, 410);
    assert_eq!(g.bag, vec![19]);
    assert!(!g.in_target_menu);
    let loaded = resume(&g);
    assert_eq!(loaded.scene, Scene::Battle);
    assert_eq!(loaded.recruitment_score, 410);
    // `$52:$5589`: a sleeping opponent still eats.
    g.enemy_ailments = Ailments::from_legacy(1, 0);
    g.return_scene = Scene::Battle;
    g.bag = vec![19, 19];
    g.use_field_item(0, 4);
    assert!(g.recruitment_score > 410, "{}", g.battle_message);
    g.enemy_ailments = Ailments::from_legacy(0, 0);
    g.recruitment_score = 1599;
    g.use_field_item(0, 4);
    assert_eq!(g.recruitment_score, 1600);
    g.bag = vec![22];
    g.return_scene = Scene::Battle;
    g.use_field_item(0, 4);
    assert_eq!(g.recruitment_score, 1024);
    // `$03:$7015`: outside battle, meat lowers the monster's WLD by its power.
    g.bag = vec![19, 23];
    g.party[0].wild = 30;
    g.return_scene = Scene::Farm;
    g.use_field_item(0, 0);
    assert_eq!(g.party[0].wild, 25);
    g.return_scene = Scene::Farm;
    g.use_field_item(g.bag.iter().position(|&i| i == 23).unwrap(), 0);
    assert_eq!(g.party[0].wild, 0);
}
#[test]
fn battle_stats_and_accuracy_are_independent_persistent_effects() {
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    g.start_battle(Some(11), true);
    let m = &mut g.party[0];
    m.stats.defense = 100;
    m.stats.agility = 80;
    m.battle_defense = 100;
    m.battle_agility = 80;
    m.ailments = Ailments::from_legacy(3, 0);
    m.stats.hp = 999;
    m.hp = 999;
    let attack = m.stats.attack;
    let mut result = String::new();
    assert!(g.affect_party(0, skill("Upper"), &mut result));
    assert_eq!(g.party[0].defense(), 150);
    assert_eq!(g.party[0].stats.attack, attack);
    assert!(g.affect_party(0, skill("Speed"), &mut result));
    assert_eq!(g.party[0].agility(), 120);
    assert_eq!(g.party[0].ailments.to_legacy().0, 3);
    for _ in 0..100 {
        if g.party[0].accuracy_marks == 3 {
            break;
        }
        g.affect_party(0, skill("Surround"), &mut result);
        g.affect_party(0, skill("SandStorm"), &mut result);
    }
    assert_eq!(g.party[0].accuracy_marks, 3);
    g.enemy_ailments = Ailments::from_legacy(1, 9);
    for _ in 0..5 {
        g.enemy_turn(&mut result, true, None);
    }
    assert_eq!(g.party[0].defense(), 150);
    assert_eq!(g.party[0].agility(), 120);
    assert_eq!(g.party[0].accuracy_marks, 3);
    assert_eq!(g.party[0].ailments.to_legacy().0, 3);
    g.enemy_accuracy_marks = 2;
    g.save_game();
    let mut loaded = resume(&g);
    assert_eq!(loaded.party[0].defense(), 150);
    assert_eq!(loaded.party[0].agility(), 120);
    assert_eq!(loaded.party[0].accuracy_marks, 3);
    assert_eq!(loaded.enemy_accuracy_marks, 2);
    loaded.start_battle(Some(2), false);
    assert_eq!(loaded.party[0].defense(), 100);
    assert_eq!(loaded.party[0].accuracy_marks, 0);
    assert_eq!(loaded.enemy_accuracy_marks, 0);
    assert_eq!(rules::defense_up(420, 830, true), 999);
    assert_eq!(rules::defense_down(100, 40), 0);
    assert_eq!(rules::agility_down(100, 40), 1);
}
#[test]
fn queued_rounds_resume_and_order_by_agility() {
    let (mut g, _dir) = new_game();
    g.party.push(g.party[0].clone());
    for m in &mut g.party {
        m.stats.hp = 999;
        m.hp = 999;
        m.stats.attack = 1;
    }
    g.party[0].stats.agility = 1;
    g.party[1].stats.agility = 511;
    g.enter_dungeon();
    g.start_battle(Some(2), false);
    g.enemy_battle_agility = 100;
    g.enemy_ailments = Ailments::from_legacy(2, 5);
    let hp = g.enemy_hp;
    g.choose_battle();
    assert_eq!(g.enemy_hp, hp);
    assert_eq!(g.active_index, 1);
    assert_eq!(g.round_acted, 1);
    let mut resumed = resume(&g);
    assert_eq!(resumed.planned_actions[0].kind, ActionKind::Fight);
    resumed.choose_battle();
    assert_eq!(resumed.last_round_order, vec![1, 4, 0]);
    assert_eq!(
        (
            resumed.enemy_ailments.to_legacy().0,
            resumed.enemy_ailments.to_legacy().1
        ),
        (0, 0)
    );
    assert_eq!(resumed.round_acted, 0);
    assert_eq!(resumed.planned_actions[0].kind, ActionKind::None);
    dismiss(&mut resumed);
    resumed.party[1].ailments = Ailments::from_legacy(2, 3);
    resumed.use_skill(skill("Heal"), 0, false);
    resumed.use_skill(skill("Heal"), 0, false);
    assert_eq!(
        resumed.party[1].ailments.to_legacy().0,
        0,
        "the skipped turn spends the stun"
    );
    // `$DB05` bit 1 (LureDance) shows `$14` (`$53:$45AE`).
    assert!(
        resumed.battle_message.says("CAN'T RESIST DANCING"),
        "{}",
        resumed.battle_message
    );
}
#[test]
fn the_hero_item_takes_its_own_turn_before_the_monsters() {
    let (mut g, _dir) = new_game();
    g.party.push(g.party[0].clone());
    for m in &mut g.party {
        m.stats.hp = 999;
        m.hp = 1;
        m.tactic = dwm_port::combat_rules::TACTIC_COMMAND as u8;
    }
    g.enter_dungeon();
    g.start_battle(Some(2), false);
    g.first_round = 2;
    g.enemy_ailments = Ailments::from_legacy(1, 5);
    g.enemy_hp = g.enemy().stats.hp;
    g.party[0].stats.attack = 1;
    g.party[1].stats.attack = 1;
    g.bag = vec![1, 2];
    g.return_scene = Scene::Battle;
    g.use_field_item(0, 1);
    // `$50:$5697`: both monsters were ordered too (COMMAND attacks). The
    // hero's item (`$DB77`) keys at `$0200` (`$58:$5599`), above any
    // agility key, so it acts first.
    assert_eq!(g.bag, vec![2]);
    assert!(g.party[1].hp > 1);
    let party: Vec<usize> = g
        .last_round_order
        .iter()
        .copied()
        .filter(|&a| a < 4)
        .collect();
    assert_eq!(party.len(), 3, "{:?}", g.last_round_order);
    assert_eq!(party[0], 3, "{:?}", g.last_round_order);
    assert_eq!(g.hero_action.kind, ActionKind::None);
}
#[test]
fn victory_and_defeat_cancel_pending_actions() {
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    g.start_battle(Some(2), false);
    g.rng = Rng::seeded(7);
    g.enemy_battle_agility = 511;
    g.party[0].battle_agility = 1;
    g.party[0].hp = 1;
    g.party[0].ailments = Ailments::from_legacy(1, 0);
    let hp = g.enemy_hp;
    g.choose_battle();
    assert_eq!(g.last_round_order, vec![4]);
    assert_eq!(g.enemy_hp, hp);
    assert_eq!(g.return_scene, Scene::Farm);
    dismiss(&mut g);
    g.party.push(g.party[0].clone());
    g.enter_dungeon();
    g.start_battle(Some(2), false);
    g.party[0].battle_agility = 511;
    g.party[0].stats.attack = 999;
    g.party[1].battle_agility = 1;
    g.enemy_battle_agility = 1;
    g.enemy_ailments = Ailments::from_legacy(1, 5);
    g.enemy_hp = 1;
    g.choose_battle();
    g.choose_battle();
    assert_eq!(g.enemy_hp, 0);
    assert_eq!(g.last_round_order, vec![0]);
    assert_eq!(g.return_scene, Scene::Dungeon);
}
#[test]
fn poison_wipe_retreats_and_resets_boss_run() {
    let (mut g, _dir) = new_game();
    g.party.push(g.party[0].clone());
    g.enter_dungeon();
    g.dungeon_depth = 3;
    g.start_battle(Some(11), true);
    for m in &mut g.party {
        m.hp = 1;
        m.ailments = Ailments::from_legacy(3, 0);
    }
    g.enemy_ailments = Ailments::from_legacy(1, 0);
    let mut result = String::new();
    g.finish_battle_round(&mut result);
    assert_eq!(g.scene, Scene::Farm);
    assert_eq!(g.dungeon_depth, 1);
    assert!(g.party.iter().all(|m| m.hp == 1));
}
#[test]
fn physical_multi_hit_actions_charge_once_and_stop_early() {
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    g.party[0].stats.attack = 100;
    g.party[0].stats.hp = 999;
    g.party[0].hp = 999;
    g.party[0].mp = 999;
    g.resolving_round = true;
    for (id, passes) in [(0x50, 2), (0x51, 4)] {
        g.start_battle(Some(11), true);
        g.enemy_hp = 999;
        g.enemy_battle_defense = 999;
        g.enemy_ailments = Ailments::from_legacy(1, 0);
        g.party[0].mp = 999;
        g.use_skill(id, 0, false);
        // One `$82` (takes) or `$B6` (misses) line per pass.
        let lines =
            |t: &str| said(t).matches(" DAMAGE PTS").count() + said(t).matches("MISSES!").count();
        assert_eq!(lines(&g.battle_message), passes, "{}", g.battle_message);
        assert_eq!(g.party[0].mp, 999 - SKILLS[id].mp_cost);
    }
    g.start_battle(Some(11), true);
    g.enemy_hp = 1;
    g.enemy_battle_defense = 0;
    g.enemy_ailments = Ailments::from_legacy(1, 0);
    g.use_skill(0x51, 0, false);
    assert_eq!(said(&g.battle_message).matches(" DAMAGE PTS").count(), 1);
    assert_eq!(g.enemy_hp, 0);
    g.resolving_round = false;
    for id in [0x50, 0x51] {
        let (mut g, _dir) = new_game();
        g.party.push(g.party[0].clone());
        g.enter_dungeon();
        g.start_battle(Some(2), false);
        g.enemy_mp = 999;
        for m in &mut g.party {
            m.hp = 1;
            m.ailments = Ailments::from_legacy(1, 0);
            m.battle_defense = 0;
        }
        let mut result = String::new();
        g.enemy_turn(&mut result, false, Some(Some(id)));
        // `$83`/`$B7` per pass, then the wipe-out line (`$41:$50E4`).
        assert_eq!(said(&result).matches("DAMAGE").count(), 2, "{result}");
        assert!(result.says("WIPED OUT"), "{result}");
    }
    assert!(battle_skill_supported(skill("SquallHit")));
    assert!(battle_skill_supported(skill("PsycheUp")));
    assert!(battle_skill_supported(skill("Transform")));
    assert!(
        !battle_skill_supported(skill("Daze")),
        "internal actions stay out of menus"
    );
}
#[test]
fn critical_hits_bypass_defense_and_evil_slash_targets_helpless_foes() {
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    g.start_battle(Some(2), false);
    g.enemy_battle_defense = 999;
    g.enemy_ailments = Ailments::from_legacy(1, 0);
    g.party[0].stats.attack = 200;
    g.rng = Rng::seeded(158);
    let mut criticals = 0;
    for _ in 0..4096 {
        let hit = g.party_physical_hit(0, 0x3a);
        if hit.critical {
            criticals += 1;
            assert!((190..=210).contains(&hit.damage));
        } else {
            assert!(hit.damage <= 1);
        }
    }
    assert!((3..=90).contains(&criticals));
    for _ in 0..100 {
        let hit = g.party_physical_hit(0, 0x40);
        assert!(hit.critical && hit.damage >= 190);
    }
}
#[test]
fn physical_ailment_immunity_and_boss_protection_preserve_damage() {
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    g.party[0].stats.attack = 40;
    g.party[0].stats.hp = 999;
    g.party[0].hp = 999;
    g.party[0].stats.defense = 0;
    g.party[0].mp = 999;
    for id in [0x67, 0x68, 0x69] {
        let resistance = match id {
            0x67 => 18,
            0x68 => 7,
            _ => 19,
        };
        let eid = ENEMIES
            .iter()
            .position(|r| r.stats.hp > 0 && species(r.species_id).resistances[resistance] == 3)
            .unwrap();
        g.start_battle(Some(eid), false);
        g.enemy_hp = 999;
        g.enemy_battle_defense = 0;
        g.enemy_ailments = Ailments::from_legacy(1, 0);
        g.rng = Rng::seeded(72);
        g.resolving_round = true;
        g.use_skill(id, 0, false);
        assert!(g.enemy_hp < 999);
        assert_eq!(g.enemy_ailments.to_legacy().0, 1);
        g.resolving_round = false;
    }
    g.start_battle(Some(11), true);
    g.enemy_hp = 999;
    g.enemy_battle_defense = 0;
    g.enemy_ailments = Ailments::from_legacy(1, 0);
    g.resolving_round = true;
    g.use_skill(0x69, 0, false);
    assert!(g.enemy_hp < 999);
    assert!(
        !g.enemy_ailments.has(Ailments::PARALYZED),
        "`$53:$51AA` vetoes Paralyze's follow-up on a boss: {}",
        g.battle_message
    );
    g.resolving_round = false;
    for id in [0x67, 0x68, 0x69] {
        g.start_battle(Some(2), false);
        g.party[0].ailments = Ailments::from_legacy(1, 0);
        g.party[0].hp = 999;
        g.enemy_mp = 999;
        g.rng = Rng::seeded(72);
        let mut result = String::new();
        g.enemy_turn(&mut result, false, Some(Some(id)));
        assert!(g.party[0].hp < 999);
    }
}
#[test]
fn learned_skills_breeding_and_growth_survive_migration() {
    let (mut g, _dir) = new_game();
    g.party[0].level = 20;
    g.party[0].stats = Stats {
        hp: 150,
        mp: 150,
        attack: 150,
        defense: 150,
        agility: 150,
        intelligence: 150,
    };
    g.party[0].hp = 150;
    g.party[0].mp = 150;
    g.party[0].learned_skills = [43, 255, 255, 255, 255, 255, 255, 255];
    g.recruit_monster(12, &mut String::new());
    g.party[1].level = 20;
    g.party[1].learned_skills[0] = skill("Antidote");
    g.party[0].female = false;
    g.party[1].female = true;
    // A third member stays, so breeding does not empty the party (`$6F6`).
    g.party.push(g.party[0].clone());
    g.set_gold(1000);
    g.handle_key(b'b'.into());
    assert_eq!(g.scene, Scene::Breeding);
    let read = |g: &mut dwm_port::game::Game| {
        while g.breed_page + 1 < g.breed_pages.len() {
            g.handle_key(13);
        }
    };
    g.handle_key(13); // BREED
    g.handle_key(13); // first parent
    g.handle_key(13); // second parent
    read(&mut g);
    assert_eq!(g.breed_phase, dwm_port::breeding::phase::RECORD);
    let expected = g.breed_result.unwrap();
    let plus = g.breed_plus;
    g.handle_key(13); // record the event: the egg goes to the farm
    read(&mut g);
    assert!(g.reserve.last().unwrap().egg);
    g.handle_key(13); // hatch now
    read(&mut g);
    g.handle_key(13); // keep the species name
    g.handle_key(13); // take it along
    assert_eq!(g.party.len(), 2);
    let child = &g.party[1];
    assert!(!child.egg);
    assert_eq!(child.species, expected);
    assert_eq!(child.plus, plus);
    assert_eq!(child.level, 1);
    assert!(child.learned_skills.contains(&43));
    // Antidote needs level 5 (`$06:$50E0`): it waits as a candidate.
    assert!(!child.learned_skills.contains(&skill("Antidote")));
    assert!(
        child
            .skill_candidates
            .unwrap()
            .contains(&(skill("Antidote") as u8))
    );
    assert!(g.caught_species[expected]);
    assert_eq!(resume(&g).party, g.party);
    let m = &mut g.party[1];
    let initial = m.stats;
    m.max_level = 99;
    let message = m.grant_experience(1_000_000);
    assert!(m.level > 1);
    assert!(!message.is_empty());
    assert!(m.stats.hp >= initial.hp);
    assert!(m.stats.agility <= 511);
    assert!(available_skills(m).iter().all(|&id| id < 218));
}
#[test]
fn keyboard_gate_to_boss_to_farm_loop() {
    let (mut g, _dir) = new_game();
    for _ in 0..6 {
        g.handle_key(RIGHT);
    }
    assert_eq!((g.player_x, g.player_y), (7, 5));
    g.handle_key(13);
    assert_eq!(g.scene, Scene::Dungeon);
    while g.dungeon_depth < GATE_FLOOR_CONFIGS[0].last_floor as i32 {
        g.player_x = g.stairs_x;
        g.player_y = g.stairs_y;
        g.handle_key(13);
    }
    // The boss opens with its encounter line (`$00`), never a surprise.
    assert_eq!(g.scene, Scene::Message);
    assert!(g.battle_message.says("LOOK OUT!"), "{}", g.battle_message);
    dismiss(&mut g);
    assert_eq!(g.scene, Scene::Battle);
    assert!(g.boss_encounter);
    g.party[0].stats.attack = 999;
    g.party[0].battle_agility = 511;
    g.enemy_hp = 1;
    g.enemy_ailments = Ailments::from_legacy(1, 5);
    g.enemy_battle_agility = 1;
    // FIGHT, then COMMAND (the default tactic) attacks.
    g.handle_key(13);
    g.handle_key(13);
    assert_eq!(g.return_scene, Scene::Farm);
    assert_eq!(g.dungeon_depth, 1);
    // Enter answers yes to both join questions on the way out.
    dismiss(&mut g);
    assert_eq!(g.party.len(), 2);
    assert_eq!(g.scene, Scene::Farm);
    assert!(g.walkable(g.player_x, g.player_y));
}

#[test]
fn mixed_menu_and_gameplay_input_preserves_state_invariants() {
    let keys = [
        13,
        27,
        32,
        b'w'.into(),
        b'a'.into(),
        b's'.into(),
        b'd'.into(),
        b'p'.into(),
        b'i'.into(),
        b'h'.into(),
        b'r'.into(),
        b'b'.into(),
        b'm'.into(),
        b'x'.into(),
        b'z'.into(),
    ];
    for seed in 0..16 {
        let (mut g, _dir) = new_game();
        let mut input = Rng::seeded(seed);
        g.rng = Rng::seeded(seed);
        let mut result = String::new();
        for _ in 0..4 {
            g.recruit_monster(12, &mut result);
        }
        g.bag = vec![1, 5, 7, 12, 13, 19, 23, 29];
        for m in &mut g.party {
            m.stats.mp = 90;
            m.mp = 90;
            m.learned_skills = [
                skill("Heal"),
                skill("Antidote"),
                skill("Upper"),
                skill("BiAttack"),
                255,
                255,
                255,
                255,
            ];
        }
        g.enter_dungeon();
        g.encounter_counter = 0;
        for _ in 0..500 {
            g.handle_key(keys[input.index(keys.len())]);
            assert!((1..=3).contains(&g.party.len()));
            assert!(g.party.len() + g.reserve.len() <= 20);
            assert!(g.active_index < g.party.len());
            assert!(g.bag.len() <= 20);
            for m in g.party.iter().chain(&g.reserve) {
                assert!((0..=m.stats.hp).contains(&m.hp));
                assert!((0..=m.stats.mp).contains(&m.mp));
                assert!(m.species < SPECIES.len());
            }
            if matches!(g.scene, Scene::Farm | Scene::Dungeon) {
                assert!(
                    g.walkable(g.player_x, g.player_y),
                    "invalid arrival at seed {seed}: {:?} {},{}",
                    g.scene,
                    g.player_x,
                    g.player_y
                );
            }
            if g.scene == Scene::Storage {
                assert!(g.storage_choice < g.party.len() + g.reserve.len());
            }
            if g.scene == Scene::Inventory && !g.bag.is_empty() {
                assert!(g.item_choice < g.bag.len());
            }
        }
    }
}
#[test]
fn battle_hits_blink_foes_and_shake_party_before_text_advances() {
    use dwm_port::battle_anim::HitAnimation;
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    g.start_battle(Some(2), false);
    // Survive the round and land the attack without defeating the foe.
    g.party[0].hp = 999;
    g.party[0].stats.hp = 999;
    g.party[0].stats.attack = 40;
    for slot in 0..g.opponent_count() {
        g.select_opponent(slot);
        g.enemy_hp = 999;
    }
    let mut kinds = vec![];
    for _ in 0..20 {
        g.planned_actions[0] = PlannedAction {
            kind: ActionKind::Fight,
            id: 0,
            target: 0,
        };
        g.resolve_battle_round();
        kinds.extend(g.battle_anim.queue.iter().map(|hit| hit.kind));
        if kinds.contains(&HitAnimation::Blink(0)) {
            break;
        }
        dismiss_with_ticks(&mut g);
    }
    assert!(kinds.contains(&HitAnimation::Blink(0)), "{kinds:?}");
    assert_eq!(g.scene, Scene::Message);
    // The blink starts once its damage line has typed (`$52:$7C76`).
    let mut typing = 0;
    while !g.battle_anim.busy() {
        assert_eq!(g.scene, Scene::Message);
        g.tick_story();
        typing += 1;
        assert!(typing < 200);
    }
    let (message, page) = (g.battle_message.clone(), g.message_page);
    g.handle_key(13);
    assert_eq!(
        (g.scene, g.battle_message.clone(), g.message_page),
        (Scene::Message, message, page)
    );
    // The hit sound's run, then five (blink) or four (shake) phase steps,
    // each on the fifth call (`$5F:$4B1B`).
    let expected = match g.battle_anim.active {
        Some(HitAnimation::Shake) => 25,
        _ => 30,
    };
    let (mut frames, mut sounds) = (0, vec![]);
    while g.battle_anim.busy() && frames < 40 {
        g.audio_events.clear();
        g.tick_story();
        frames += 1;
        sounds.extend(g.audio_events.iter().filter_map(|e| match e {
            dwm_port::audio::AudioEvent::Sound(id) => Some((frames, *id)),
            _ => None,
        }));
    }
    assert_eq!(frames, expected);
    // `$52:$7C8C`: the hit sound plays on the animation's first run.
    assert_eq!(sounds, [(5, 0x6c)]);
    dismiss_with_ticks(&mut g);
    assert_eq!(g.scene, Scene::Battle);
    assert!(g.battle_anim.queue.is_empty() && !g.battle_anim.busy());
}
#[test]
fn items_the_hero_throws_at_an_opponent_play_their_effect() {
    use dwm_port::battle_anim::{HitAnimation, effect_recording};
    // `$5F:$5630` with the hero (`$10`) and skill `item + $AF`: thrown meat
    // and staffs start `$56ED[skill]`, an item on the party starts nothing.
    for (item, target, effect) in [(19, 4, true), (24, 0, true), (1, 0, false)] {
        let (mut g, _dir) = new_game();
        g.enter_dungeon();
        g.start_battle(Some(2), false);
        g.party[0].hp = 999;
        g.party[0].stats.hp = 999;
        // No surprise round: both sides act.
        g.first_round = 2;
        g.bag = vec![item];
        g.return_scene = Scene::Battle;
        g.use_field_item(0, target);
        assert!(g.last_round_order.contains(&3), "item {item}: no hero turn");
        let effects: Vec<_> = g
            .battle_anim
            .queue
            .iter()
            .filter_map(|hit| match hit.kind {
                HitAnimation::Effect(recording) => Some(recording),
                _ => None,
            })
            .collect();
        let count = g.opponent_count();
        let expected = effect_recording(0xaf + item, false, false, count, 0, 0).unwrap();
        assert_eq!(effects.contains(&expected), effect, "{item}: {effects:?}");
    }
}
fn dismiss_with_ticks(g: &mut Game) {
    for _ in 0..2000 {
        if g.scene != Scene::Message {
            return;
        }
        g.tick_story();
        // Round text runs on by itself; a press on the menu would fight.
        if g.scene != Scene::Message {
            return;
        }
        g.handle_key(13);
    }
    panic!("Message did not finish");
}
