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
    use dwm_port::message::plain;
    assert_eq!(BATTLE_TEXT[0x22], "\u{3}{0}\nattacks!");
    assert_eq!(plain(BATTLE_TEXT[0x82]), "{0} takes {1} damage pts!");
    assert_eq!(plain(BATTLE_TEXT_1[0x17]), "Not enough MP!");
    assert_eq!(plain(RESULT_TEXT[0x0d]), "{hero} receives {0} Exp pts!");
    assert_eq!(
        plain(battle::loose_result(0x97)),
        "{hero}'s side is wiped out!"
    );
    // `$FF` opens a turn without a line.
    assert!(battle::announcement(0xa3, "A", "B", "C").is_empty());
    assert_eq!(
        said(&battle::announcement(0x3c, "GOLEM", "", "SLIME")),
        "GOLEM CHARGES AT SLIME!"
    );
    assert_eq!(
        said(&battle::damage_line("SLIME", 0, true)),
        "MISSED SLIME! NO DAMAGE!"
    );
    assert_eq!(
        said(&battle::knockout_line("SLIME", true)),
        "SLIME COLLAPSES!"
    );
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
    let text = &said(&g.battle_message);
    let hero = upper(g.party[0].display_name());
    assert!(text.starts_with(&format!("{hero} ATTACKS!")), "{text}");
    assert!(text.says("DAMAGE PTS!"), "{text}");
    assert!(text.says("IS OUT OF HP AND FAINTS!"), "{text}");
    assert!(text.says("KNOCKS OUT SLIME!"), "{text}");
    // `$50:$6172`: a lone member gets `$23`, which ends with a full stop.
    assert!(text.says("RECEIVES 2 EXP PTS."), "{text}");
}

#[test]
fn escape_and_skill_shortage_use_rom_lines() {
    let (mut g, _dir) = battle_game();
    g.menu_choice = 3;
    g.choose_battle();
    assert!(
        g.battle_message.says("TRIES TO ESCAPE!"),
        "{}",
        g.battle_message
    );
    let (mut g, _dir) = battle_game();
    g.boss_encounter = true;
    g.menu_choice = 3;
    g.choose_battle();
    assert_eq!(said(&g.battle_message), "CAN'T RUN FROM THIS BATTLE!");
    let (mut g, _dir) = battle_game();
    g.party[0].mp = 0;
    g.use_skill(skill("Blaze"), 0, false);
    assert!(
        said(&g.battle_message).ends_with("BUT NOT ENOUGH MP!"),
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
    assert!(text.says("WANT TO TAKE"), "{text}");
    g.battle_message = text.trim().to_string();
    g.scene = Scene::Message;
    g.return_scene = Scene::Dungeon;
    to_last_page(&mut g);
    assert!(g.pending_join.is_some(), "paging is not an answer");
    g.handle_key(b'x'.into());
    assert!(
        g.battle_message.says("LOOKS SAD AND LEAVES"),
        "{}",
        g.battle_message
    );
    assert_eq!(g.party.len(), 1);
    dismiss(&mut g);
    assert_eq!(g.scene, Scene::Dungeon);

    let mut text = String::new();
    g.try_post_battle_join(eid, &mut text);
    assert!(g.answer_join(true).says("PLEASE NAME"));
    assert!(g.answer_join(true).says("WITH YOU ON YOUR QUEST"));
    assert!(g.answer_join(false).says("HEADS TO THE FARM"));
    assert_eq!((g.party.len(), g.reserve.len()), (1, 1));
}

/// Pages to the end of the current message, then presses `key`.
/// A naming screen it opens keeps its offered name.
fn answer(g: &mut Game, key: i32) {
    to_last_page(g);
    g.handle_key(key);
    if g.naming.is_some() {
        accept_name(g);
    }
}

fn open_join(g: &mut Game, eid: usize) {
    let mut text = String::new();
    g.try_post_battle_join(eid, &mut text);
    g.battle_message = text.trim().to_string();
    g.scene = Scene::Message;
    g.return_scene = Scene::Dungeon;
    g.message_page = 0;
    to_last_page(g);
}

fn tier0() -> usize {
    (0..ENEMIES.len())
        .find(|&i| ENEMIES[i].joinability as u8 == 0 && ENEMIES[i].stats.hp > 0)
        .unwrap()
}

#[test]
fn a_new_monster_is_named_with_up_to_four_letters() {
    let (mut g, _dir) = battle_game();
    open_join(&mut g, tier0());
    answer(&mut g, 13);
    assert!(g.battle_message.says("PLEASE NAME"), "{}", g.battle_message);
    // A opens the naming screen (`$09:$6120`), which holds four letters.
    g.handle_key(13);
    type_name(&mut g, "BOBBY");
    let n = g.naming.as_ref().unwrap();
    assert_eq!((n.text(), n.code()), ("BOBB".into(), dwm_port::naming::END));
    g.handle_key(8);
    press_letter(&mut g, 'O');
    accept_name(&mut g);
    assert!(
        g.battle_message.says("WANT TO TAKE BOBO WITH YOU"),
        "{}",
        g.battle_message
    );
    answer(&mut g, 13);
    assert_eq!(g.party[1].nickname, "BOBO");
    assert!(g.pending_join.is_none());
    g.resolving_round = false;
    g.save_game();
    assert_eq!(resume(&g).party[1].nickname, "BOBO");
}

#[test]
fn a_full_roster_releases_a_monster_first() {
    let (mut g, _dir) = battle_game();
    while g.reserve.len() < 19 {
        g.reserve.push(g.party[0].clone());
    }
    g.reserve[5].nickname = "GONE".into();
    open_join(&mut g, tier0());
    answer(&mut g, 13);
    assert!(
        said(&g.battle_message).starts_with("CANNOT TAKE ANY MORE MONSTERS"),
        "{}",
        g.battle_message
    );
    answer(&mut g, 13);
    assert!(g.battle_message.says("CHOOSE A MONSTER TO RELEASE"));
    // `$51:$624C`: the lone party member cannot be released.
    answer(&mut g, 13);
    assert!(
        g.battle_message.says("NO MONSTERS LEFT IN YOUR PARTY"),
        "{}",
        g.battle_message
    );
    assert_eq!(g.reserve.len(), 19);
    // B returns to the question, which leads back to the list.
    answer(&mut g, 27);
    assert!(said(&g.battle_message).starts_with("CANNOT TAKE"));
    answer(&mut g, 13);
    for _ in 0..6 {
        g.handle_key(dwm_port::input::DOWN);
    }
    answer(&mut g, 13);
    assert!(
        g.battle_message.says("RETURNS GONE TO THE WILD"),
        "{}",
        g.battle_message
    );
    assert!(g.battle_message.says("PLEASE NAME"));
    assert!(g.reserve.iter().all(|m| m.nickname != "GONE"));
    answer(&mut g, 13);
    answer(&mut g, 13);
    assert_eq!((g.party.len(), g.reserve.len()), (2, 18));
}

#[test]
fn a_full_party_swaps_a_member_to_the_farm() {
    let (mut g, _dir) = battle_game();
    g.party.push(g.party[0].clone());
    g.party.push(g.party[0].clone());
    g.party[1].nickname = "MID".into();
    open_join(&mut g, tier0());
    answer(&mut g, 13);
    answer(&mut g, 13);
    answer(&mut g, 13);
    assert!(
        g.battle_message.says("CHOOSE A MONSTER BACK TO FARM"),
        "{}",
        g.battle_message
    );
    // B asks the quest question again.
    answer(&mut g, 27);
    assert!(g.battle_message.says("WITH YOU ON YOUR QUEST"));
    answer(&mut g, 13);
    g.handle_key(dwm_port::input::DOWN);
    answer(&mut g, 13);
    assert!(
        g.battle_message.says("MID HEADS TO THE FARM"),
        "{}",
        g.battle_message
    );
    assert_eq!(g.party.len(), 3);
    assert_eq!(g.party[2].species, ENEMIES[tier0()].species_id);
    assert_eq!(g.reserve[0].nickname, "MID");
    assert!(g.pending_join.is_none());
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
        let text = said(&g.battle_message);
        assert!(!text.is_empty());
        match g.first_round {
            0 => {
                spotted = true;
                assert!(text.says("SPOTTED") || text.says("OFF-GUARD"), "{text}");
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
            2 if text.says("SUDDENLY") || text.says("SURPRISE") || text.says("AMBUSH") => {
                ambushed = true;
                // The ambush round already ran with the opponents alone.
                assert!(g.last_round_order.iter().all(|&a| a >= 4), "{text}");
            }
            _ => {
                plain = true;
                assert!(said(&text).starts_with("LOOK OUT!"), "{text}");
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
        said(&g.battle_message),
        format!("TERRY USES HERB! {name}'S WOUND HEALS!")
    );
    g.return_scene = Scene::Battle;
    let slot = g.bag.iter().position(|&i| i == 7).unwrap();
    g.use_field_item(slot, 0);
    assert_eq!(
        said(&g.battle_message),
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
        g.party[0].stats.intelligence = 20;
        g.rng = Rng::seeded(seed);
        let name = upper(g.party[0].display_name());
        let Some(text) = g.turn_start(Who::Party(0), &name, Who::Enemy(0)) else {
            continue;
        };
        if !text.says("ATTACKS!") {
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

    // `$53:$49DC`: below 20 INT the fainted target is kept and nobody is hit.
    for seed in 0..300 {
        g.start_formation(&[2, 3, 4]);
        for slot in 0..3 {
            g.select_opponent(slot);
            g.enemy_hp = 999;
        }
        g.select_opponent(0);
        g.enemy_hp = 0;
        g.party[0].ailments = Ailments(Ailments::CONFUSED);
        g.party[0].stats.intelligence = 19;
        g.rng = Rng::seeded(seed);
        let name = upper(g.party[0].display_name());
        let _ = g.turn_start(Who::Party(0), &name, Who::Enemy(0));
        for slot in 1..3 {
            assert_eq!(g.opponent(slot).hp, 999);
        }
    }
}

#[test]
fn a_pending_join_and_first_strike_survive_saves() {
    let (mut g, _dir) = battle_game();
    g.resolving_round = false;
    open_join(&mut g, tier0());
    answer(&mut g, 13);
    g.pending_join.as_mut().unwrap().monster.nickname = "A".into();
    g.party[0].nickname = "LEAD".into();
    g.save_game();
    let mut loaded = resume(&g);
    assert_eq!(loaded.scene, Scene::Message);
    assert!(
        loaded.battle_message.says("PLEASE NAME"),
        "{}",
        loaded.battle_message
    );
    assert_eq!(loaded.party[0].nickname, "LEAD");
    let join = loaded.pending_join.as_ref().unwrap();
    assert_eq!(
        (join.stage, join.monster.nickname.as_str()),
        (JoinStage::Name, "A")
    );
    assert_eq!(
        join.monster.stats,
        g.pending_join.as_ref().unwrap().monster.stats
    );
    // The naming screen opens on the saved name.
    loaded.handle_key(13);
    loaded.tick_naming();
    press_letter(&mut loaded, 'B');
    accept_name(&mut loaded);
    answer(&mut loaded, 13);
    assert_eq!(loaded.party[1].nickname, "AB");

    // A first strike not yet used is kept in a mid-battle save.
    let (mut g, _dir) = battle_game();
    g.resolving_round = false;
    g.first_round = 0;
    g.scene = Scene::Battle;
    g.save_game();
    assert_eq!(resume(&g).first_round, 0);
    let text = g.encode_save();
    let older = text.replace("OPENING 0\n", "");
    let mut plain = Game::default();
    plain.decode_save(&older).unwrap();
    assert_eq!(plain.first_round, 2);
}

#[test]
fn farm_monsters_level_up_silently_without_new_skills() {
    let (g, _dir) = battle_game();
    let mut farm = g.party[0].clone();
    farm.learned_skills = [255; 8];
    farm.level = 1;
    farm.experience = 0;
    let mut party = farm.clone();
    farm.grant_farm_experience(5000);
    assert!(farm.level > 5);
    assert_eq!(farm.learned_skills, [255; 8], "`$51:$5B31` learns nothing");
    assert!(farm.hp <= farm.stats.hp);
    let text = party.grant_experience(5000);
    assert_eq!(party.level, farm.level);
    assert_eq!(party.stats, farm.stats);
    assert!(
        text.says("INCREASES TO LV") || text.says("increases to LV"),
        "{text}"
    );
}

#[test]
fn feeding_a_gang_uses_the_gang_lines() {
    let (mut g, _dir) = battle_game();
    g.resolving_round = false;
    g.start_formation(&[2, 2]);
    // A weak monster cannot knock the opponents out before they eat.
    g.party[0].stats.attack = 0;
    // Nor can the opponents wipe the party out before the third treat.
    g.party[0].hp = 999;
    g.party[0].stats.hp = 999;
    g.scene = Scene::Battle;
    g.bag = vec![19, 22];
    g.return_scene = Scene::Battle;
    g.use_field_item(0, 4);
    let text = said(&g.battle_message);
    assert!(text.says("GIVES BEEFJERKY TO THE"), "{text}");
    assert!(
        text.says("GANG EATS THE TREAT! THEY START TO LIKE TERRY!"),
        "{text}"
    );
    g.scene = Scene::Battle;
    g.return_scene = Scene::Battle;
    g.use_field_item(0, 4);
    assert!(
        g.battle_message
            .says("GANG NIBBLES THE TREAT! THEY FROWN AT TERRY!"),
        "{}",
        g.battle_message
    );
    g.start_formation(&[2, 3]);
    g.scene = Scene::Battle;
    g.bag = vec![19];
    g.return_scene = Scene::Battle;
    g.use_field_item(0, 4);
    assert!(
        g.battle_message.says("TO THE MONSTERS!"),
        "{}",
        g.battle_message
    );
    assert!(
        g.battle_message.says("THE MONSTERS START EATING"),
        "{}",
        g.battle_message
    );
}

#[test]
fn staffs_strike_through_the_spell_ladder() {
    let (mut g, _dir) = battle_game();
    g.resolving_round = false;
    g.party[0].hp = 999;
    g.party[0].stats.hp = 999;
    g.start_formation(&[2, 2, 2]);
    for slot in 0..3 {
        g.select_opponent(slot);
        g.enemy_hp = 999;
    }
    g.select_opponent(0);
    g.scene = Scene::Battle;
    g.return_scene = Scene::Battle;
    g.bag = vec![24, 37, 26];
    // The monster sleeps, so the hero's staffs are the party's only hits.
    g.party[0].ailments = Ailments::from_legacy(1, 99);
    // Once woken it attacks under COMMAND, never the third opponent.
    g.party[0].tactic = dwm_port::combat_rules::TACTIC_COMMAND as u8;
    g.use_field_item(0, 0);
    let text = said(&g.battle_message);
    assert!(
        text.says("USES BOLTSTAFF! THE BOLT BURSTS OUT OF THE STAFF!"),
        "{text}"
    );
    // The hero's item turn comes first (key `$0200`); turns end with a space.
    let staff = &text[said(&text).find("USES BOLTSTAFF").unwrap()..];
    let staff = &staff[..staff.find(" ATTACKS!").unwrap_or(staff.len())];
    assert_eq!(staff.matches("TAKES").count(), 3, "{text}");
    let hurt: Vec<i32> = (0..3)
        .map(|slot| {
            g.select_opponent(slot);
            999 - g.enemy_hp
        })
        .collect();
    // Dracky's Bolt resistance scales the 35..50 roll through `$6756`.
    let rank = species(ENEMIES[2].species_id).resistances[4].min(3);
    let ladder = [(35, 50), (29, 42), (17, 25), (0, 0)][rank as usize];
    assert!(
        hurt.iter().all(|&d| (ladder.0..=ladder.1).contains(&d)),
        "{hurt:?} rank {rank}"
    );

    let bag = g.bag.clone();
    let fire = bag.iter().position(|&i| i == 37).unwrap();
    g.select_opponent(1);
    let before: Vec<i32> = (0..3).map(|s| g.opponent(s).hp).collect();
    g.scene = Scene::Battle;
    g.return_scene = Scene::Battle;
    g.use_field_item(fire, 1);
    let after: Vec<i32> = (0..3).map(|s| g.opponent(s).hp).collect();
    // Slot 0 may also take the monster's own attack in the hero's round.
    assert!(
        after[1] < before[1],
        "FireStaff strikes the chosen opponent"
    );
    assert_eq!(before[2], after[2]);

    let mist = g.bag.iter().position(|&i| i == 26).unwrap();
    g.scene = Scene::Battle;
    g.return_scene = Scene::Battle;
    g.use_field_item(mist, 0);
    let text = said(&g.battle_message);
    assert!(text.says("A MYSTERIOUS MIST COVERS EVERYTHING"), "{text}");
    assert!(
        text.says("SPELLS ARE ALL SUSPENDED") || text.says("HAS NO EFFECT ON"),
        "{text}"
    );
}

#[test]
fn a_planned_staff_keeps_its_opponent_across_saves() {
    let (mut g, _dir) = battle_game();
    g.resolving_round = false;
    g.party.push(g.party[0].clone());
    g.start_formation(&[2, 2, 2]);
    g.scene = Scene::Battle;
    g.active_index = 1;
    g.round_acted = 1;
    g.planned_actions[0] = PlannedAction {
        kind: ActionKind::Item,
        id: 37,
        target: 2,
    };
    g.bag = vec![37];
    let text = g.encode_save();
    let mut loaded = Game::default();
    loaded.decode_save(&text).unwrap();
    assert_eq!(loaded.planned_actions[0].target, 2);
}

#[test]
fn books_move_one_tendency_each() {
    use dwm_port::combat_rules::*;
    let (mut g, _dir) = new_game();
    g.scene = Scene::Inventory;
    for (book, index, raise) in [
        (31, TENDENCY_PHYSICAL, true),
        (32, TENDENCY_PHYSICAL, false),
        (33, TENDENCY_SUPPORT, true),
        (34, TENDENCY_SUPPORT, false),
        (35, TENDENCY_STATUS, true),
        (36, TENDENCY_STATUS, false),
    ] {
        for start in [0u8, 0x40, 0x80, 0xc0, 0xff] {
            g.party[0].tendencies = [0x55; 4];
            g.party[0].tendencies[index] = start;
            g.bag = vec![book];
            g.return_scene = Scene::Farm;
            g.use_field_item(0, 0);
            let expected = if raise {
                start.saturating_add(128)
            } else {
                start.saturating_sub(128)
            };
            assert_eq!(
                g.party[0].tendencies[index], expected,
                "book {book} from {start}"
            );
            let others = (0..4).filter(|&i| i != index);
            assert!(others.map(|i| g.party[0].tendencies[i]).all(|v| v == 0x55));
        }
    }
}

#[test]
fn easy_dodge_blocks_strikes_and_a_counter_knockout_still_lands() {
    use dwm_port::combat_rules::*;
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    g.start_battle(Some(2), false);
    g.resolving_round = true;
    g.enemy_hp = 999;
    g.party[0].hp = 500;
    g.party[0].stats.hp = 500;
    g.party_round_flags = [ROUND_EASY_DODGE, 0, 0];
    for seed in 0..50 {
        g.rng = Rng::seeded(seed);
        let hit = g.enemy_physical_hit(0, 0x3a);
        assert!(hit.dodged && hit.damage == 0);
    }
    // `$2F76`: a helpless target cannot dodge.
    g.party[0].ailments = Ailments(Ailments::ASLEEP);
    g.rng = Rng::seeded(1);
    assert!(!g.enemy_physical_hit(0, 0x3a).dodged);
    g.party[0].ailments = Ailments::default();
    let mut text = String::new();
    g.party[0].hp = 500;
    g.enemy_turn(&mut text, false, Some(Some(0x3a)));
    assert!(text.says("EASILY DODGES"), "{text}");
    assert_eq!(g.party[0].hp, 500);

    // `$52:$7D22`: a counter that fells the attacker shows `$E4`; the strike lands.
    g.party_round_flags = [0; 3];
    g.party[0].wards.guard = 4;
    let mut seen = false;
    for seed in 0..200 {
        g.enemy_hp = 1;
        g.party[0].hp = 500;
        g.rng = Rng::seeded(seed);
        let mut text = String::new();
        g.enemy_turn(&mut text, false, Some(Some(0x3a)));
        if g.enemy_hp == 0 && text.says("IS KNOCKED OUT") {
            let text = said(&text);
            let after = &text[said(&text).find("IS KNOCKED OUT").unwrap()..];
            assert!(
                after.says("DAMAGE PTS") || after.says("NO DAMAGE"),
                "{text}"
            );
            seen = true;
            break;
        }
    }
    assert!(seen);
}

#[test]
fn mega_magic_pays_its_record_cost_before_reading_mp() {
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    g.start_battle(Some(2), false);
    g.resolving_round = true;
    let id = skill("MegaMagic");
    g.party[0].level = 1;
    g.party[0].mp = 1;
    g.enemy_hp = 999;
    g.rng = Rng::seeded(3);
    g.use_skill(id, 0, false);
    // 1 MP pays the record cost, so the sum is 2 × level alone.
    assert!(999 - g.enemy_hp <= 2, "{}", g.battle_message);
    assert_eq!(g.party[0].mp, 0);
}

#[test]
fn party_multi_hits_spread_across_a_formation() {
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    g.resolving_round = true;
    let quad = skill("QuadHits");
    let mut spread = false;
    for seed in 0..40 {
        g.start_formation(&[2, 3, 4]);
        for slot in 0..3 {
            g.select_opponent(slot);
            g.enemy_hp = 999;
        }
        g.select_opponent(0);
        g.party[0].mp = 99;
        g.party[0].stats.attack = 200;
        g.rng = Rng::seeded(seed);
        g.scene = Scene::Battle;
        g.use_skill(quad, 0, false);
        let hurt = (0..3).filter(|&s| g.opponent(s).hp < 999).count();
        spread |= hurt > 1;
    }
    assert!(spread);

    // BiAttack moves to another living opponent once its target falls.
    let bi = skill("BiAttack");
    let mut moved = false;
    for seed in 0..80 {
        g.start_formation(&[2, 3, 4]);
        for slot in 0..3 {
            g.select_opponent(slot);
            g.enemy_hp = 999;
        }
        g.select_opponent(0);
        g.enemy_hp = 1;
        g.party[0].mp = 99;
        g.rng = Rng::seeded(seed);
        g.scene = Scene::Battle;
        g.use_skill(bi, 0, false);
        if g.opponent(0).hp == 0 && (1..3).any(|s| g.opponent(s).hp < 999) {
            moved = true;
            break;
        }
    }
    assert!(moved);
}

#[test]
fn wild_monsters_ignore_orders_and_wildness_is_kept() {
    use dwm_port::combat_rules::*;
    // `$14:$4237`: a recruit's WLD is level × 5 − cleared classes × 10.
    let (mut g, _dir) = battle_game();
    g.recruitment_score = 0x400;
    let eid = (0..ENEMIES.len())
        .find(|&i| {
            ENEMIES[i].joinability as u8 == 0 && ENEMIES[i].level >= 5 && ENEMIES[i].stats.hp > 0
        })
        .unwrap();
    g.story.set(0xcab4, 1);
    open_join(&mut g, eid);
    let join = g.pending_join.as_ref().expect("a tier-0 monster joins");
    assert_eq!(
        i32::from(join.monster.wild),
        (join.monster.level * 5 - 10).clamp(0, 255)
    );
    assert!(join.monster.wild > 0);

    // `$7A5D`: WLD `$F0` and up always ignores the order; `$7F5F` picks the
    // own action from the tendencies.
    for (tendencies, expect) in [
        ([0xff, 0, 0, 0], "ATTACKS"),
        ([0, 0xff, 0, 0], "DEFENDS"),
        ([0, 0, 0, 0], "DAYDREAMING"),
    ] {
        let (mut g, _dir) = battle_game();
        g.resolving_round = false;
        g.party[0].wild = 0xf0;
        g.party[0].tendencies = tendencies;
        g.party[0].mp = 99;
        g.enemy_hp = 999;
        g.scene = Scene::Battle;
        g.submit_battle_action(PlannedAction {
            kind: ActionKind::Skill,
            id: skill("Blaze"),
            target: 0,
        });
        assert!(
            g.battle_message.says("IS NOT LISTENING TO YOU"),
            "{}",
            g.battle_message
        );
        assert!(g.battle_message.says(expect), "{}", g.battle_message);
        assert!(!g.battle_message.says("BLAZE"), "{}", g.battle_message);
    }

    // `$6F13`: the menu leaves `$DD72` = `$81` (`$50:$48BB`/`$4EB2`), so
    // under CHARGE, MIXED or CAUTIOUS a disobedient monster also takes
    // `$7F5F`'s action with `$B4`; only the obedience roll differs.
    let (mut g, _dir) = battle_game();
    g.resolving_round = false;
    g.party[0].wild = 0xf0;
    g.party[0].tendencies = [0; 4];
    g.party[0].hp = 999;
    g.party[0].stats.hp = 999;
    g.enemy_hp = 999;
    g.scene = Scene::Battle;
    g.planned_actions[0] = PlannedAction {
        kind: ActionKind::Tactic,
        id: 0,
        target: 0,
    };
    g.resolve_battle_round();
    assert!(
        g.battle_message.says("IS NOT LISTENING TO YOU"),
        "{}",
        g.battle_message
    );
    assert!(g.battle_message.says("DAYDREAMING"), "{}", g.battle_message);

    // A tame monster always obeys, and WLD survives a save.
    let (mut g, _dir) = battle_game();
    g.resolving_round = false;
    g.party[0].wild = 0x14;
    g.party[0].tendencies = [0; 4];
    g.scene = Scene::Battle;
    for seed in 0..20 {
        g.rng = Rng::seeded(seed);
        assert!(!disobeys(0x14, [0; 4], TACTIC_COMMAND, g.rng.byte()));
    }
    g.party[0].wild = 77;
    g.save_game();
    let text = g.encode_save();
    assert!(text.contains("WILD 77"), "{text}");
    let mut loaded = Game::default();
    loaded.decode_save(&text).unwrap();
    assert_eq!(loaded.party[0].wild, 77);
    let old = text.replace("WILD 77", "");
    let mut loaded = Game::default();
    loaded.decode_save(&old).unwrap();
    assert_eq!(loaded.party[0].wild, 0);
}

#[test]
#[ignore = "Requires SDL video; make check uses the dummy driver"]
fn closing_pages_stay_on_the_battle_screen() {
    use dwm_port::{platform::Platform, render};
    let (mut g, _dir) = battle_game();
    g.enemy_hp = 0;
    let mut text = String::new();
    g.complete_win(&mut text);
    assert_eq!(g.scene, Scene::Message);
    assert_ne!(g.return_scene, Scene::Battle);
    let mut p = Platform::new().unwrap();
    render::draw(&mut g, &mut p);
    let closing = p.pixels().unwrap();
    // The same pages drawn over the battle, as before the last foe fell.
    let field = g.return_scene;
    g.return_scene = Scene::Battle;
    render::draw(&mut g, &mut p);
    let battle = p.pixels().unwrap();
    g.return_scene = field;
    assert_eq!(
        &closing[..640 * 384 * 4],
        &battle[..640 * 384 * 4],
        "the field must not show until the closing pages are read"
    );
}

#[test]
fn mixed_groups_of_three_get_a_second_encounter_line() {
    use dwm_port::message::{HOLD_STATE, message_pages};
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    // Three enemy rows of different species.
    let mut rows: Vec<usize> = vec![];
    for (id, enemy) in ENEMIES.iter().enumerate().skip(1) {
        if rows
            .iter()
            .all(|&r| ENEMIES[r].species_id != enemy.species_id)
        {
            rows.push(id);
        }
        if rows.len() == 3 {
            break;
        }
    }
    let name = |row: usize| species(ENEMIES[row].species_id).name.to_uppercase();
    let (x, y, z) = (rows[0], rows[1], rows[2]);
    // `$50:$69C4`/`$6A26` on the cartridge (tools/battle_rng_trace.py):
    // class 3 prints `$01` then `$00`, class 4 `$00` then `$01`, class 5
    // `$02` then `$00`, the second line after a 5-frame hold.
    for (group, first, second) in [
        (
            [x, x, y],
            format!("GANG OF {}", name(x)),
            format!("{} MONSTER", name(y)),
        ),
        (
            [x, y, y],
            format!("{} MONSTER", name(x)),
            format!("GANG OF {}", name(y)),
        ),
        (
            [x, y, z],
            format!("{} AND {}", name(x), name(y)),
            format!("{} MONSTER", name(z)),
        ),
    ] {
        g.start_formation(&group);
        let text = g.encounter_lines();
        let pages = message_pages(&text);
        let at = text.find(HOLD_STATE).expect("a held second line");
        assert!(said(&text[..at]).contains(&first), "{text:?}");
        assert!(said(&text[at..]).contains(&second), "{text:?}");
        assert!(pages.iter().any(|p| p.hold == Some(HOLD_STATE)));
    }
    // Groups of one kind, or of two, get one line.
    for group in [&[x][..], &[x, y], &[x, x, x]] {
        g.start_formation(group);
        assert!(!g.encounter_lines().contains(HOLD_STATE));
    }
}

#[test]
fn a_surprise_line_replaces_the_last_encounter_line() {
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    let (mut spotted, mut ambushed) = (false, false);
    for seed in 0..20000 {
        g.start_formation(&[1]);
        g.party[0].hp = g.party[0].stats.hp;
        g.rng = Rng::seeded(seed);
        g.open_encounter(true);
        let text = said(&g.battle_message);
        // `$5FAE` prints it the frame after the line starts, and `$05B6`
        // restarts the window (tools/battle_rng_trace.py).
        if text.contains("SPOTTED") || text.contains("OFF-GUARD") {
            spotted = true;
            assert!(!text.contains("LOOK OUT"), "{text}");
        }
        if text.contains("SUDDENLY") || text.contains("SURPRISE") || text.contains("AMBUSH") {
            ambushed = true;
            assert!(!text.contains("LOOK OUT"), "{text}");
        }
        if spotted && ambushed {
            break;
        }
    }
    assert!(spotted && ambushed);
}
