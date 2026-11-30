mod common;
use common::*;
use dwm_port::{battle, data::*, game::*, rng::Rng, skill_effects as fx};

fn battle_game() -> (Game, TestDir) {
    let (mut g, dir) = new_game();
    g.enter_dungeon();
    g.start_battle(Some(2), false);
    g.enemy_hp = 999;
    g.party[0].stats.hp = 999;
    g.party[0].hp = 999;
    g.party[0].stats.mp = 999;
    g.party[0].mp = 999;
    g.resolving_round = true;
    (g, dir)
}

fn tough_formation(g: &mut Game) {
    let rows: Vec<_> = ENEMIES
        .iter()
        .enumerate()
        .filter(|(_, r)| r.stats.hp >= 100)
        .map(|(i, _)| i)
        .take(3)
        .collect();
    g.start_formation(&rows);
}

#[test]
fn every_special_skill_resolves_for_both_sides() {
    for id in (0..218).filter(|&id| fx::is_special(id) || matches!(id, 0x3d | 0x3f | 0xd6..=0xd8)) {
        assert!(battle::battle_skill_supported(id), "{id:#x}");
        for seed in 0..12 {
            let (mut g, _dir) = battle_game();
            g.rng = Rng::seeded(seed);
            g.use_skill(id, 0, false);
            assert!(!g.battle_message.is_empty(), "{id:#x}");
            let (mut g, _dir) = battle_game();
            tough_formation(&mut g);
            g.enemy_mp = 999;
            g.rng = Rng::seeded(seed);
            let mut text = String::new();
            g.enemy_turn(&mut text, false, Some(Some(id)));
            assert!(!text.trim().is_empty(), "{id:#x}");
        }
    }
}

#[test]
fn self_states_persist_and_round_trip_through_saves() {
    let (mut g, _dir) = battle_game();
    for (id, state) in [
        (0x41, ST_CHARGE),
        (0x8c, ST_DODGE),
        (0x77, ST_SIDE_STEP),
        (0x1b, ST_TAKE_MAGIC),
    ] {
        g.use_skill(id, 0, false);
        assert!(g.party[0].wards.has(state), "{id:#x}");
    }
    g.resolving_round = false;
    g.enemy_wards.states = ST_EERIE | ST_MOUTH_SHUT;
    g.enemy_wards.cover = 2;
    g.enemy_hp = 5;
    g.scene = Scene::Battle;
    let text = g.encode_save();
    assert!(text.contains("STATES"), "{text}");
    let mut loaded = Game::default();
    loaded.decode_save(&text).unwrap();
    assert_eq!(loaded.enemy_wards, g.enemy_wards);
    assert_eq!(loaded.party[0].wards.states, g.party[0].wards.states);
    assert!(
        Game::default()
            .decode_save(&text.replace("STATES 40960 2", "STATES 40960 9"))
            .is_err()
    );
}

#[test]
fn ramming_scales_with_target_hp_and_recoils() {
    let (mut g, _dir) = battle_game();
    g.enemy_hp = 100;
    g.party[0].hp = 50;
    g.use_skill(0x3c, 0, false);
    let rank = species(g.enemy().species_id).resistances[14];
    let expected = dwm_port::combat_rules::resist_scale(81, rank, 0);
    assert_eq!(g.enemy_hp, (100 - expected).max(0), "{}", g.battle_message);
    assert_eq!(g.party[0].hp, 50 - 41);
}

#[test]
fn kamikaze_leaves_the_actor_at_one_hp_or_faints() {
    let (mut g, _dir) = battle_game();
    g.party[0].hp = 40;
    g.use_skill(0x3e, 0, false);
    assert_eq!(g.party[0].hp, 1);
    g.scene = Scene::Battle;
    g.enemy_hp = 999;
    g.use_skill(0x3e, 0, false);
    assert_eq!(g.party[0].hp, 0);
}

#[test]
fn reflection_sends_spells_back_to_the_caster() {
    let blaze = skill("Blaze");
    let (mut g, _dir) = battle_game();
    g.enemy_wards.states = ST_BOUNCE;
    g.enemy_hp = 999;
    g.use_skill(blaze, 0, false);
    assert_eq!(g.enemy_hp, 999, "{}", g.battle_message);
    assert!(g.party[0].hp < 999 && g.battle_message.contains("REFLECTED"));
    assert!(g.enemy_wards.has(ST_BOUNCE), "Bounce is permanent");
    g.enemy_wards.states = ST_MAGIC_BACK;
    g.scene = Scene::Battle;
    g.use_skill(blaze, 0, false);
    assert!(!g.enemy_wards.has(ST_MAGIC_BACK), "MagicBack is one-shot");
}

#[test]
fn suck_all_and_tail_wind_answer_breaths() {
    let fire = skill("FireAir");
    let (mut g, _dir) = battle_game();
    g.enemy_mp = 99;
    g.party[0].wards.states = ST_TAIL_WIND;
    let mut text = String::new();
    g.enemy_turn(&mut text, false, Some(Some(fire)));
    assert_eq!(g.party[0].hp, 999, "{text}");
    assert!(g.enemy_hp < 999 && !g.party[0].wards.has(ST_TAIL_WIND));
    g.party[0].wards.states = ST_SUCK_ALL;
    g.enemy_hp = 999;
    let mut text = String::new();
    g.enemy_turn(&mut text, false, Some(Some(fire)));
    assert!(text.contains("ABSORBS"), "{text}");
    assert_eq!((g.party[0].hp, g.enemy_hp), (999, 999));
}

#[test]
fn cover_redirects_enemy_strikes_to_the_protector() {
    let (mut g, _dir) = battle_game();
    if g.party.len() < 2 {
        g.party.push(g.party[0].clone());
    }
    g.party[1].stats.hp = 999;
    g.party[1].hp = 999;
    g.party[1].wards.cover = 1;
    let mut covered = 0;
    for seed in 0..40 {
        g.rng = Rng::seeded(seed);
        let mut text = String::new();
        g.enemy_turn(&mut text, false, Some(None));
        covered += usize::from(text.contains("PROTECTS"));
    }
    assert!(covered > 0);
    assert_eq!(g.party[1].hp, 999, "the covered ally is never struck");
}

#[test]
fn demagic_breaks_wards_and_surge_cures() {
    let (mut g, _dir) = battle_game();
    g.enemy_wards = Wards {
        barrier: true,
        magic_wall: true,
        iron: 0,
        states: ST_BOUNCE | ST_EERIE | ST_DODGE,
        ..Wards::default()
    };
    g.enemy_ailments = Ailments::from_legacy(5, 0);
    g.use_skill(0x80, 0, false);
    assert!(!g.enemy_wards.barrier && !g.enemy_wards.magic_wall);
    assert_eq!(
        g.enemy_wards.states, ST_DODGE,
        "Dodge survives the $DB08 & $3D mask"
    );
    assert_eq!(g.enemy_ailments.to_legacy().0, 0);
    g.scene = Scene::Battle;
    g.party[0].ailments = Ailments::from_legacy(3, 0);
    g.party[0].battle_defense = 1;
    g.use_skill(0x81, 0, false);
    assert_eq!(g.party[0].ailments.to_legacy().0, 0);
    assert_eq!(g.party[0].battle_defense, g.party[0].stats.defense);
}

#[test]
fn farewell_spends_all_mp_and_revives() {
    let (mut g, _dir) = battle_game();
    if g.party.len() < 2 {
        g.party.push(g.party[0].clone());
    }
    g.party[1].hp = 0;
    g.use_skill(0x32, 0, false);
    assert_eq!(g.party[0].mp, 0);
    assert_eq!(g.party[1].hp, g.party[1].stats.hp, "{}", g.battle_message);
}

#[test]
fn mouth_shut_blocks_breaths() {
    let (mut g, _dir) = battle_game();
    g.party[0].wards.states = ST_MOUTH_SHUT;
    g.use_skill(skill("FireAir"), 0, false);
    assert!(
        g.battle_message.contains("MOUTH IS BOUND"),
        "{}",
        g.battle_message
    );
    assert_eq!(g.enemy_hp, 999);
}

#[test]
fn calls_summon_into_a_free_enemy_slot_once() {
    let (mut g, _dir) = battle_game();
    g.enemy_mp = 99;
    let mut joined = false;
    for seed in 0..20 {
        g.start_battle(Some(2), false);
        g.enemy_mp = 99;
        g.rng = Rng::seeded(seed);
        let mut text = String::new();
        g.enemy_turn(&mut text, false, Some(Some(0x84)));
        if text.contains("JOINED") {
            joined = true;
            assert_eq!(g.opponent_count(), 2);
            let mut again = String::new();
            g.select_opponent(0);
            g.enemy_mp = 99;
            g.enemy_turn(&mut again, false, Some(Some(0x84)));
            // `$52:$4C25`: a side that already called gets `$BB`.
            assert!(again.contains("NOTHING HAPPENS"), "{again}");
            break;
        }
    }
    assert!(joined);
    // `$4BEA`: an unheard prayer leaves the side free to call again.
    let mut retried = false;
    for seed in 0..60 {
        g.start_battle(Some(2), false);
        g.enemy_mp = 99;
        g.rng = Rng::seeded(seed);
        let mut text = String::new();
        g.enemy_turn(&mut text, false, Some(Some(0x84)));
        if !text.contains("ISN'T HEARD") {
            continue;
        }
        for again in 0..60 {
            g.enemy_mp = 99;
            g.rng = Rng::seeded(1000 + again);
            let mut text = String::new();
            g.enemy_turn(&mut text, false, Some(Some(0x84)));
            assert!(!text.contains("NOTHING HAPPENS"), "{text}");
            if text.contains("JOINED") {
                retried = true;
                break;
            }
        }
        break;
    }
    assert!(retried);
}

#[test]
fn enemy_run_ends_a_lone_battle_without_rewards() {
    let (mut g, _dir) = battle_game();
    let exp = g.party[0].experience;
    let mut text = String::new();
    g.enemy_turn(&mut text, false, Some(Some(0xdb)));
    assert!(text.contains("THE SLIME HAS FLED"), "{text}");
    assert_eq!(g.return_scene, Scene::Dungeon);
    assert_eq!(g.party[0].experience, exp);
}

#[test]
fn sleep_follows_the_rom_wake_roll_on_its_own_turn() {
    let sleep = skill("Sleep");
    let (mut g, _dir) = battle_game();
    let (mut woke, mut counted) = (false, false);
    for seed in 0..60 {
        g.rng = Rng::seeded(seed);
        g.enemy_ailments = Ailments::from_legacy(1, 3);
        let hp = g.party[0].hp;
        let mut text = String::new();
        g.enemy_turn(&mut text, false, Some(None));
        assert_eq!(
            g.party[0].hp, hp,
            "a sleeper loses its turn even when it wakes: {text}"
        );
        match g.enemy_ailments.to_legacy().0 {
            0 => woke |= text.contains("WAKES UP"),
            1 => counted |= g.enemy_ailments.to_legacy().1 == 2 && text.contains("IS SLEEPING!"),
            other => panic!("{other}"),
        }
    }
    assert!(woke && counted);
    // Counter 0 always wakes; the end of the round leaves sleep alone.
    g.enemy_ailments = Ailments::from_legacy(1, 0);
    let mut text = String::new();
    g.finish_battle_round(&mut text);
    assert_eq!(
        (
            g.enemy_ailments.to_legacy().0,
            g.enemy_ailments.to_legacy().1
        ),
        (1, 0)
    );
    g.enemy_turn(&mut text, false, Some(None));
    assert_eq!(g.enemy_ailments.to_legacy().0, 0);
    // A landed Sleep starts at counter 3, and an existing sleeper is refused.
    let target = ENEMIES
        .iter()
        .position(|r| r.stats.hp > 0 && species(r.species_id).resistances[7] == 0)
        .unwrap();
    g.start_battle(Some(target), false);
    g.rng = Rng::seeded(1);
    let mut text = String::new();
    while !g.affect_enemy(sleep, &mut text) {}
    assert_eq!(
        (
            g.enemy_ailments.to_legacy().0,
            g.enemy_ailments.to_legacy().1
        ),
        (1, 3)
    );
    assert!(!g.affect_enemy(sleep, &mut text));
    assert!(text.contains("ALREADY SLEEPING"));
}

#[test]
fn physical_hits_can_wake_sleepers_and_snap_confusion() {
    let (mut g, _dir) = battle_game();
    g.party[0].stats.attack = 200;
    g.enemy_battle_defense = 0;
    let (mut woke, mut slept_on) = (0, 0);
    for seed in 0..200 {
        g.rng = Rng::seeded(seed);
        g.enemy_hp = 999;
        g.enemy_ailments = Ailments::from_legacy(1, 3);
        let mut text = String::new();
        g.who_strike(
            dwm_port::skill_effects::Who::Party(0),
            dwm_port::skill_effects::Who::Enemy(0),
            0x3a,
            &mut text,
        );
        if g.enemy_hp < 999 {
            if g.enemy_ailments.to_legacy().0 == 0 {
                woke += 1;
                assert!(text.contains("WAKES UP"), "{text}");
            } else {
                slept_on += 1;
            }
        }
    }
    // Enemy targets wake below $40: roughly a quarter of landed hits.
    assert!(woke > 20 && slept_on > woke, "{woke} / {slept_on}");
}

#[test]
fn ailments_last_until_cured_and_poison_uses_the_rom_formula() {
    let (mut g, _dir) = battle_game();
    g.resolving_round = false;
    if g.party.len() < 2 {
        g.party.push(g.party[0].clone());
    }
    // Confusion and curse never wear off at the round end.
    g.enemy_ailments = Ailments::from_legacy(4, 0);
    g.party[0].ailments = Ailments::from_legacy(9, 0);
    g.party[0].stats.hp = 999;
    g.party[1].ailments = Ailments::from_legacy(3, 1);
    g.party[1].stats.hp = 600;
    g.party[1].hp = 600;
    for _ in 0..5 {
        let mut text = String::new();
        g.finish_battle_round(&mut text);
    }
    assert_eq!(
        (
            g.enemy_ailments.to_legacy().0,
            g.party[0].ailments.to_legacy().0
        ),
        (4, 9)
    );
    // PoisonAir: max HP/6 = 100 caps to 30..=40 a round.
    let lost = 600 - g.party[1].hp;
    assert!((150..=200).contains(&lost), "{lost}");
    assert_eq!(
        (
            g.party[1].ailments.to_legacy().0,
            g.party[1].ailments.to_legacy().1
        ),
        (3, 1)
    );
    // Ordinary poison on a small monster: max HP/16, at least 1.
    g.enemy_ailments = Ailments::from_legacy(3, 0);
    g.enemy_hp = 50;
    let max = g.enemy().stats.hp;
    let mut text = String::new();
    g.finish_battle_round(&mut text);
    let share = (max / 16).max(1);
    let lost = 50 - g.enemy_hp;
    if share < 10 {
        assert_eq!(lost, share.min(50));
    } else {
        assert!((10..=15).contains(&lost), "{lost}");
    }
    // A landed Paralyze never counts down; a party all paralyzed loses.
    g.party[0].ailments = Ailments::from_legacy(2, 0);
    g.party[1].ailments = Ailments::from_legacy(2, 0);
    g.party[1].hp = 600;
    let mut text = String::new();
    g.finish_battle_round(&mut text);
    assert!(text.contains("WIPED OUT"), "{text}");
    assert!(!g.in_battle());
}

#[test]
fn poison_air_upgrades_poison_and_poison_gas_refuses_it() {
    let (mut g, _dir) = battle_game();
    let target = ENEMIES
        .iter()
        .position(|r| {
            r.stats.hp > 0 && species(r.species_id).resistances[skill_status("PoisonGas")] == 0
        })
        .unwrap();
    g.start_battle(Some(target), false);
    g.enemy_ailments = Ailments::from_legacy(3, 0);
    let mut text = String::new();
    assert!(!g.affect_enemy(skill("PoisonGas"), &mut text));
    assert!(text.is_empty(), "`$548D` refuses silently: {text}");
    g.rng = Rng::seeded(3);
    let air = skill("PoisonAir");
    let rank = species(g.enemy().species_id).resistances[SKILLS[air].status_id as usize - 1];
    if rank < 3 {
        while !g.affect_enemy(air, &mut text) {}
        assert_eq!(
            (
                g.enemy_ailments.to_legacy().0,
                g.enemy_ailments.to_legacy().1
            ),
            (3, 1)
        );
        assert!(!g.affect_enemy(air, &mut text));
    }
}

fn skill_status(name: &str) -> usize {
    SKILLS[skill(name)].status_id as usize - 1
}

#[test]
fn stuns_skip_the_next_turn_even_across_the_round_end() {
    let (mut g, _dir) = battle_game();
    g.resolving_round = false;
    // Stunned after acting: the round end keeps the stun for the next turn.
    g.enemy_ailments = Ailments::from_legacy(2, 1);
    let mut text = String::new();
    g.finish_battle_round(&mut text);
    assert_eq!(
        (
            g.enemy_ailments.to_legacy().0,
            g.enemy_ailments.to_legacy().1
        ),
        (2, 1)
    );
    let hp = g.party[0].hp;
    let mut text = String::new();
    g.enemy_turn(&mut text, false, Some(None));
    assert!(text.contains("CAN'T RESIST DANCING!"), "{text}");
    assert_eq!(g.party[0].hp, hp);
    assert_eq!(
        g.enemy_ailments.to_legacy().0,
        0,
        "the skipped turn spends the stun"
    );
    // Paralysis (no counter) survives the skipped turn; StopSpell never ages.
    g.enemy_ailments = Ailments::from_legacy(2, 0);
    g.enemy_turn(&mut text, false, Some(None));
    assert_eq!(g.enemy_ailments.to_legacy().0, 2);
    g.party[0].ailments = Ailments::from_legacy(5, 0);
    for _ in 0..4 {
        g.finish_battle_round(&mut text);
    }
    assert_eq!(g.party[0].ailments.to_legacy().0, 5);
}

#[test]
fn curse_rolls_the_rom_outcomes_on_its_own_turn() {
    let (mut g, _dir) = battle_game();
    let (mut seen, mut quiet) = ([false; 4], 0);
    // `$4CCB`: a zero MP drain is silent and the turn goes on, so it reads
    // like a quiet curse.
    seen[2] = g.enemy().stats.mp / 6 == 0;
    for seed in 0..400 {
        g.rng = Rng::seeded(seed);
        g.enemy_ailments = Ailments::from_legacy(9, 0);
        g.enemy_hp = g.enemy().stats.hp;
        g.enemy_mp = g.enemy().stats.mp;
        g.party[0].hp = 999;
        let mut text = String::new();
        g.enemy_turn(&mut text, false, Some(None));
        if text.contains("A CURSE IS CAST") && text.contains("CAN'T MOVE!") {
            seen[0] = true;
        } else if text.contains(" HP!") {
            seen[1] = true;
            assert_eq!(
                g.enemy_hp,
                g.enemy().stats.hp - g.enemy().stats.hp / 6,
                "{text}"
            );
            // `$D9EE` = 5: the monster still attacks after the HP curse.
            assert!(text.contains("ATTACKS"), "{text}");
        } else if g.enemy_ailments.has(Ailments::CONFUSED) {
            assert!(
                g.enemy_ailments.has(Ailments::CURSED),
                "a curse that confuses stays"
            );
            seen[3] = true;
        } else if text.contains(" MP!") {
            seen[2] = true;
            assert!(text.contains("ATTACKS"), "{text}");
        } else {
            quiet += 1;
            assert_eq!(g.enemy_ailments, Ailments(Ailments::CURSED), "{text}");
        }
    }
    // $C899 < $40 fires a quarter of the time; $C89A splits it four ways.
    assert!(seen.iter().all(|&s| s), "{seen:?}");
    assert!((240..=360).contains(&quiet), "{quiet}");
    // With the party lead fainted, the HP curse does nothing ($4CE5 quirk).
    if g.party.len() < 2 {
        g.party.push(g.party[0].clone());
    }
    let max = g.enemy().stats.hp;
    for seed in 0..400 {
        g.party[0].hp = 0;
        g.party[1].hp = 999;
        g.rng = Rng::seeded(seed);
        g.enemy_ailments = Ailments::from_legacy(9, 0);
        g.enemy_hp = max;
        let mut text = String::new();
        g.enemy_turn(&mut text, false, Some(None));
        assert!(!text.contains("HP FROM"), "{text}");
    }
}

#[test]
fn ailments_stack_like_the_rom_bits_and_survive_saves() {
    let (mut g, _dir) = battle_game();
    let target = ENEMIES
        .iter()
        .position(|r| {
            let res = species(r.species_id).resistances;
            r.stats.hp > 0
                && ["Sleep", "PoisonGas", "Curse"]
                    .iter()
                    .all(|n| res[SKILLS[skill(n)].status_id as usize - 1] == 0)
        })
        .unwrap();
    g.start_battle(Some(target), false);
    g.enemy_hp = 999.min(g.enemy().stats.hp);
    for name in ["PoisonGas", "Curse", "Sleep"] {
        g.rng = Rng::seeded(5);
        let mut text = String::new();
        while !g.affect_enemy(skill(name), &mut text) {}
    }
    let all = Ailments::POISON | Ailments::CURSED | Ailments::ASLEEP | Ailments::SLEEP_COUNTER;
    assert_eq!(
        g.enemy_ailments,
        Ailments(all),
        "each skill adds its own bit"
    );
    // Poison keeps hurting a sleeper.
    let hp = g.enemy_hp;
    let mut text = String::new();
    g.finish_battle_round(&mut text);
    assert!(g.enemy_hp < hp && g.enemy_ailments.asleep(), "{text}");
    // The full set round-trips; the legacy columns keep the visible one.
    g.resolving_round = false;
    g.scene = Scene::Battle;
    let saved = g.encode_save();
    assert!(saved.contains(&format!("AILMENTS {all}")), "{saved}");
    let mut loaded = Game::default();
    loaded.decode_save(&saved).unwrap();
    assert_eq!(loaded.enemy_ailments, Ailments(all));
    let legacy = saved
        .lines()
        .filter(|l| !l.starts_with("AILMENTS"))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    let mut old = Game::default();
    old.decode_save(&legacy).unwrap();
    assert_eq!(
        old.enemy_ailments,
        Ailments::from_legacy(1, 3),
        "sleep shows first"
    );
}

#[test]
fn turn_start_follows_the_rom_order_and_cures_use_their_masks() {
    let (mut g, _dir) = battle_game();
    let me = fx::Who::Enemy(0);
    // Paralysis is checked before sleep: the sleep counter is untouched.
    g.enemy_ailments = Ailments(Ailments::PARALYZED | Ailments::ASLEEP | Ailments::SLEEP_COUNTER);
    let text = g.turn_start(me, "FOE", fx::Who::Party(0)).unwrap();
    assert!(text.contains("PARALYZED"), "{text}");
    assert_eq!(g.enemy_ailments.sleep_counter(), 3);
    // Any skipped turn spends the stun bits too.
    g.enemy_ailments = Ailments(Ailments::ASLEEP | Ailments::stun(2));
    g.turn_start(me, "FOE", fx::Who::Party(0)).unwrap();
    assert!(!g.enemy_ailments.has(Ailments::STUNS));
    // NumbOff (`& $33`) lifts sleep and paralysis but leaves poison, curse
    // and confusion.
    g.party[0].ailments = Ailments(
        Ailments::ASLEEP
            | Ailments::SLEEP_COUNTER
            | Ailments::PARALYZED
            | Ailments::POISON
            | Ailments::CURSED
            | Ailments::CONFUSED,
    );
    g.party[0].mp = 99;
    g.use_skill(skill("NumbOff"), 0, false);
    assert_eq!(
        g.party[0].ailments,
        Ailments(Ailments::POISON | Ailments::CURSED | Ailments::CONFUSED),
        "{}",
        g.battle_message
    );
    // A waking hit clears sleep and confusion together (`& $63`).
    g.enemy_ailments = Ailments(Ailments::ASLEEP | Ailments::CONFUSED | Ailments::POISON);
    g.party[0].stats.attack = 300;
    g.enemy_battle_defense = 0;
    let mut woke = false;
    for seed in 0..200 {
        g.rng = Rng::seeded(seed);
        g.enemy_hp = 999;
        let mut text = String::new();
        g.struck(me, 0x3a, &mut text);
        if !g.enemy_ailments.asleep() {
            woke = true;
            assert_eq!(g.enemy_ailments, Ailments(Ailments::POISON));
            break;
        }
    }
    assert!(woke);
}

#[test]
fn confused_monsters_take_the_rom_confused_actions() {
    let me = fx::Who::Enemy(0);
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..300 {
        let (mut g, _dir) = battle_game();
        g.rng = Rng::seeded(seed);
        g.enemy_ailments = Ailments(Ailments::CONFUSED);
        let text = g
            .turn_start(me, "FOE", fx::Who::Party(0))
            .expect("confusion replaces the planned action");
        assert!(text.starts_with("FOE IS CONFUSED!"), "{text}");
        // Announcements from `$58:$5806`, results `$82`/`$B6`.
        for (needle, tag) in [
            ("ATTACKS WILDLY! BUT IT HITS ITSELF!", "self"),
            ("MISS", "miss"),
            ("BUT STUMBLES AND FALLS!", "trip"),
            ("IS PARALYZED!", "paralyzed"),
            ("TRIES TO ESCAPE!", "run"),
            ("IS SCARED!", "scared"),
            ("STARTS DANCING!", "dance"),
            ("DAMAGE PTS!", "strike"),
        ] {
            if text.contains(needle) {
                seen.insert(tag);
                break;
            }
        }
        if text.contains("STUMBLES") {
            assert!(g.enemy_ailments.has(Ailments::stun(2)));
        }
        if text.contains("IS PARALYZED") {
            assert!(g.enemy_ailments.has(Ailments::PARALYZED));
        }
        assert!(
            g.enemy_ailments.has(Ailments::CONFUSED)
                || text.contains("RETURNS TO NORMAL!")
                || text.contains("TRIES TO ESCAPE!"),
            "confusion only ends by a waking hit: {text}"
        );
    }
    for tag in [
        "self",
        "miss",
        "trip",
        "paralyzed",
        "run",
        "scared",
        "dance",
        "strike",
    ] {
        assert!(seen.contains(tag), "{tag} missing from {seen:?}");
    }
    // The party never runs, dances or paralyzes itself.
    for seed in 0..300 {
        let (mut g, _dir) = battle_game();
        g.rng = Rng::seeded(seed);
        g.party[0].ailments = Ailments(Ailments::CONFUSED);
        let text = g
            .turn_start(fx::Who::Party(0), "ALLY", fx::Who::Enemy(0))
            .unwrap();
        assert!(
            !text.contains("ESCAPE") && !text.contains("DANCING") && !text.contains("PARALYZED"),
            "{text}"
        );
    }
}

#[test]
fn an_all_paralyzed_party_loses_right_after_the_action() {
    let (mut g, _dir) = battle_game();
    g.resolving_round = false;
    g.party.truncate(1);
    g.party[0].stats.agility = 511;
    g.enemy_battle_agility = 1;
    g.party[0].ailments = Ailments(Ailments::PARALYZED);
    g.party[0].hp = 500;
    g.scene = Scene::Battle;
    g.submit_battle_action(PlannedAction {
        kind: ActionKind::Fight,
        id: 255,
        target: 0,
    });
    assert!(
        g.battle_message.contains("TERRY'S SIDE IS WIPED OUT"),
        "{}",
        g.battle_message
    );
    assert!(
        !g.battle_message.contains("ENEMY TARGETS"),
        "the opponent never acts: {}",
        g.battle_message
    );
    assert!(!g.in_battle());
}

#[test]
fn ailment_messages_come_from_the_rom_table() {
    let text = |id: u8, name: &str| battle::rom_text(id, name, "", "");
    // Sleep: `$BD` on a sleeper, `$BC` on a failed roll (`$52:$4235`).
    let sleep = skill("Sleep");
    let immune = ENEMIES
        .iter()
        .position(|r| {
            r.stats.hp > 0 && species(r.species_id).resistances[skill_status("Sleep")] == 3
        })
        .unwrap();
    let (mut g, _dir) = battle_game();
    g.start_battle(Some(immune), false);
    let name = upper(species(g.enemy().species_id).name);
    let mut out = String::new();
    assert!(!g.affect_enemy(sleep, &mut out));
    assert_eq!(out.trim(), text(0xbc, &name));
    g.enemy_ailments = Ailments(Ailments::ASLEEP);
    let mut out = String::new();
    assert!(!g.affect_enemy(sleep, &mut out));
    assert_eq!(out.trim(), text(0xbd, &name));

    // LegSweep never reaches a flier: `$C1` (`$52:$4B5C`).
    let flier = ENEMIES
        .iter()
        .position(|r| r.stats.hp > 0 && species(r.species_id).can_fly)
        .unwrap();
    g.start_battle(Some(flier), false);
    let name = upper(species(g.enemy().species_id).name);
    let mut out = String::new();
    assert!(!g.affect_enemy(skill("LegSweep"), &mut out));
    assert_eq!(out.trim(), text(0xc1, &name));

    // A boss is shielded from Beat (`$B8`) and Sacrifice (`$53:$67AD`).
    g.start_battle(Some(11), true);
    let name = upper(species(g.enemy().species_id).name);
    let mut out = String::new();
    assert!(!g.affect_enemy(skill("Beat"), &mut out));
    assert_eq!(out.trim(), text(0xb8, &name));
    let hp = g.enemy_hp;
    let mut out = String::new();
    g.special_skill(
        skill("Sacrifice"),
        fx::Who::Party(0),
        fx::Who::Enemy(0),
        &mut out,
    );
    assert_eq!(g.enemy_hp, hp, "{out}");
    assert!(out.contains(&text(0xb8, &name)), "{out}");
    assert_eq!(g.party[0].hp, 0, "the caster still falls: {out}");

    // Cures name their ailment (`$9C`) or say nothing happens (`$BB`).
    let (mut g, _dir) = battle_game();
    let ally = upper(g.party[0].display_name());
    g.party[0].ailments = Ailments(Ailments::POISON);
    g.use_skill(skill("Antidote"), 0, false);
    assert!(
        g.battle_message.contains(&text(0x9c, &ally)),
        "{}",
        g.battle_message
    );
    g.scene = Scene::Battle;
    g.use_skill(skill("Antidote"), 0, false);
    assert!(
        g.battle_message.contains(&text(0xbb, &ally)),
        "{}",
        g.battle_message
    );
}
