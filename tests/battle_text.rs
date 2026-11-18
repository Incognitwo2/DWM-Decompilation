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

#[test]
fn the_join_prompt_waits_for_yes_or_no() {
    let (mut g, _dir) = battle_game();
    let mut text = String::new();
    // Tier 0 joins without a roll.
    let eid = (0..ENEMIES.len())
        .find(|&i| ENEMIES[i].joinability as u8 == 0 && ENEMIES[i].stats.hp > 0)
        .unwrap();
    g.try_post_battle_join(eid, &mut text);
    assert!(text.contains("WANT TO TAKE"), "{text}");
    g.battle_message = text.trim().to_string();
    g.scene = Scene::Message;
    g.return_scene = Scene::Dungeon;
    g.sync_message_page();
    while (g.message_page + 1) * 3 < g.message_lines().len() {
        g.handle_key(13);
    }
    assert!(g.pending_join.is_some(), "paging is not an answer");
    g.handle_key(b'x'.into());
    assert!(
        g.battle_message.contains("LOOKS SAD AND LEAVES"),
        "{}",
        g.battle_message
    );
    assert_eq!(g.party.len(), 1);
    dismiss(&mut g);
    assert_eq!(g.scene, Scene::Dungeon);

    let mut text = String::new();
    g.try_post_battle_join(eid, &mut text);
    assert!(g.answer_join(true).contains("WITH YOU ON YOUR QUEST"));
    assert!(g.answer_join(false).contains("HEADS TO THE FARM"));
    assert_eq!((g.party.len(), g.reserve.len()), (1, 1));
}

#[test]
fn experience_follows_the_rom_split() {
    use dwm_port::combat_rules::{experience_share, farm_experience};
    assert_eq!(experience_share(100, 1), 99);
    assert_eq!(experience_share(100, 2), 50);
    assert_eq!(experience_share(100, 3), 34);
    assert_eq!(farm_experience(100), 6);
    let (mut g, _dir) = battle_game();
    g.party.push(g.party[0].clone());
    g.party[1].hp = 0;
    let reserve = g.party[0].clone();
    g.reserve.push(reserve);
    let before = (
        g.party[0].experience,
        g.party[1].experience,
        g.reserve[0].experience,
    );
    g.enemy_hp = 0;
    let mut text = String::new();
    g.complete_win(&mut text);
    let total = ENEMIES[2].experience as i64;
    assert_eq!(g.party[0].experience - before.0, total - 1, "{text}");
    assert_eq!(
        g.party[1].experience, before.1,
        "a fainted member gets nothing"
    );
    assert_eq!(g.reserve[0].experience - before.2, total / 16);
}

#[test]
fn encounters_open_with_the_rom_line_and_surprise_rolls() {
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    let (mut spotted, mut ambushed, mut plain) = (false, false, false);
    for seed in 0..4000 {
        g.party[0].hp = g.party[0].stats.hp;
        g.rng = Rng::seeded(seed);
        g.start_gate_encounter();
        let text = g.battle_message.clone();
        assert!(!text.is_empty());
        match g.first_round {
            0 => {
                spotted = true;
                assert!(
                    text.contains("SPOTTED") || text.contains("OFF-GUARD"),
                    "{text}"
                );
                // The party's opening round runs without the opponents.
                g.scene = Scene::Battle;
                g.enemy_hp = 999;
                let hp = g.party[0].hp;
                g.submit_battle_action(PlannedAction {
                    kind: ActionKind::Fight,
                    id: 255,
                    target: 0,
                });
                assert_eq!(g.last_round_order, vec![0], "{}", g.battle_message);
                assert_eq!(g.party[0].hp, hp);
                assert_eq!(g.first_round, 2);
            }
            2 if text.contains("SUDDENLY")
                || text.contains("SURPRISE")
                || text.contains("AMBUSH") =>
            {
                ambushed = true;
                // The ambush round already ran with the opponents alone.
                assert!(g.last_round_order.iter().all(|&a| a >= 4), "{text}");
            }
            _ => {
                plain = true;
                assert!(text.starts_with("LOOK OUT!"), "{text}");
            }
        }
        if spotted && ambushed && plain {
            break;
        }
    }
    assert!(spotted && ambushed && plain);
}

#[test]
fn battle_items_use_the_hero_announcement_and_spell_lines() {
    let (mut g, _dir) = battle_game();
    g.return_scene = Scene::Battle;
    g.bag = vec![1, 7];
    g.party[0].hp = 1;
    g.use_field_item(0, 0);
    let name = upper(g.party[0].display_name());
    assert_eq!(
        g.battle_message,
        format!("TERRY USES HERB! {name}'S WOUND HEALS!")
    );
    g.return_scene = Scene::Battle;
    let slot = g.bag.iter().position(|&i| i == 7).unwrap();
    g.use_field_item(slot, 0);
    assert_eq!(
        g.battle_message,
        "TERRY USES ANTIDOTE! BUT NOTHING HAPPENS!"
    );
}

#[test]
fn confused_strikes_on_a_fainted_target_pick_a_random_living_one() {
    use dwm_port::skill_effects::Who;
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    let mut hit = [false; 3];
    for seed in 0..3000 {
        g.start_formation(&[2, 3, 4]);
        for slot in 0..3 {
            g.select_opponent(slot);
            g.enemy_hp = 999;
        }
        g.select_opponent(0);
        g.enemy_hp = 0;
        g.party[0].ailments = Ailments(Ailments::CONFUSED);
        g.party[0].stats.attack = 300;
        g.rng = Rng::seeded(seed);
        let name = upper(g.party[0].display_name());
        let Some(text) = g.turn_start(Who::Party(0), &name, Who::Enemy(0)) else {
            continue;
        };
        if !text.contains("ATTACKS!") {
            continue;
        }
        for (slot, seen) in hit.iter_mut().enumerate() {
            g.select_opponent(slot);
            if slot > 0 && g.enemy_hp < 999 {
                *seen = true;
            }
        }
        g.select_opponent(0);
        assert_eq!(g.enemy_hp, 0, "the fainted target is never struck: {text}");
    }
    assert!(hit[1] && hit[2], "{hit:?}");
}
