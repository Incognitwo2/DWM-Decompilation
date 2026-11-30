mod common;
use common::*;
use dwm_port::{combat_rules as rules, data::*, rng::Rng};

/// Opponents pick through the bank `$57` AI: only their own row skills or
/// Attack, and the group scripts' bonuses (`$4BCC`, `$4E36`, `$6C8C`) make
/// the row's group spell win.
#[test]
fn opponents_pick_row_skills_through_the_action_ai() {
    let eid = ENEMIES
        .iter()
        .position(|r| {
            r.stats.hp > 0
                && r.skills.iter().filter(|&&id| id < 218).count() >= 2
                && rules::ai_class(r.stats.intelligence as u16, true) > 0
                && r.skills
                    .iter()
                    .any(|&id| id < 218 && dwm_port::battle::battle_skill_supported(id))
        })
        .expect("a class 1/2 row with two skills");
    let (mut g, _dir) = new_game();
    // Three party monsters: `$5D8E` docks group spells 20 against a lone
    // opponent.
    let first = g.party[0].clone();
    g.party.push(first.clone());
    g.party.push(first);
    g.enter_dungeon();
    g.start_battle(Some(eid), false);
    g.rng = Rng::seeded(7);
    g.enemy_mp = 999;
    let input = g.opponent_ai_input();
    assert_eq!(input.slot, 4);
    assert_eq!(input.tactic, rules::TACTIC_NONE);
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..400 {
        let pick = g.choose_enemy_skill();
        if let Some(id) = pick {
            assert!(ENEMIES[eid].skills.contains(&id), "{id:#x} not in the row");
        }
        seen.insert(pick);
    }
    assert!(seen.iter().any(Option::is_some), "{seen:?}");
}

/// A skill-less class-0 opponent always attacks; the party under COMMAND keeps
/// its order; ordinary opponents never guard.
#[test]
fn class_zero_and_command_shortcuts() {
    let mut input = rules::AiInput {
        slot: 4,
        tactic: rules::TACTIC_NONE,
        class: 0,
        tendencies: [0, 0, 0xff, 0],
        skills: [0xff; 8],
        round: 1,
        side_flags: [0; 2],
        counts: [1, 1],
        stale: 0,
        battle_kind: 0,
        reentry: false,
        menu: false,
        group_bonus: [0; 3],
        slots: [rules::AiSlot {
            alive: true,
            hp: 10,
            max_hp: 10,
            ..Default::default()
        }; 8],
    };
    let mut n = 0u16;
    let mut word = || {
        n = n.wrapping_mul(25173).wrapping_add(13849);
        n
    };
    for _ in 0..50 {
        assert_eq!(
            rules::ai_action(&input, &|_| true, &mut word),
            Some(rules::AI_ATTACK)
        );
    }
    input.slot = 0;
    input.tactic = rules::TACTIC_COMMAND as u8;
    assert_eq!(rules::ai_action(&input, &|_| true, &mut word), None);
    // CAUTIOUS with support ranked first and no support skill guards.
    input.tactic = rules::TACTIC_CAUTIOUS;
    assert_eq!(
        rules::ai_action(&input, &|_| true, &mut word),
        Some(rules::AI_DEFENCE)
    );
    assert_eq!(rules::ai_class(19, false), 0);
    assert_eq!(rules::ai_class(179, false), 2);
    assert_eq!(rules::ai_class(256 + 10, true), 0);
}

/// `$53:$5640` runs before every handler, so Ramming and Kamikaze (record
/// byte 8 bit 7) are easily dodged like strikes.
#[test]
fn easy_dodge_stops_ramming_and_kamikaze() {
    use dwm_port::skill_effects::Who;
    for id in [0x3c, 0x3e] {
        let (mut g, _dir) = new_game();
        g.enter_dungeon();
        g.start_battle(Some(2), false);
        g.enemy_hp = 999;
        let hp = g.party[0].hp;
        g.party_round_flags[0] = rules::ROUND_EASY_DODGE;
        let mut text = String::new();
        g.special_skill(id, Who::Enemy(0), Who::Party(0), &mut text);
        assert_eq!(g.party[0].hp, hp, "{id:#x}: {text}");
        assert_eq!(g.enemy_hp, 999, "{id:#x}: no recoil or self-KO");
        assert!(!text.is_empty());
        // Without the bit the handler runs.
        g.party_round_flags[0] = 0;
        g.party[0].hp = g.party[0].stats.hp;
        let mut text = String::new();
        g.special_skill(id, Who::Enemy(0), Who::Party(0), &mut text);
        assert!(
            g.party[0].hp < g.party[0].stats.hp || g.enemy_hp < 999,
            "{id:#x}: {text}"
        );
    }
}
