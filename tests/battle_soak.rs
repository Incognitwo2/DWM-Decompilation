//! Drive whole rounds with every special skill on both sides and check that
//! battle state stays in bounds and survives a save/load after every round.
mod common;
use common::*;
use dwm_port::{data::*, game::*, rng::Rng, skill_effects as fx};

fn specials() -> Vec<usize> {
    (0..218)
        .filter(|&id| fx::is_special(id) || matches!(id, 0x3d | 0x3f | 0xd6..=0xd8))
        .filter(|&id| !(0xa2..=0xaf).contains(&id))
        .collect()
}

fn check_bounds(g: &Game, context: &str) {
    for (i, m) in g.party.iter().enumerate() {
        // BazooCall's monster starts at 700 HP of 444 (`$51:$512D`).
        let max = if g.guest_index() == Some(i) {
            m.hp.max(m.stats.hp)
        } else {
            m.stats.hp
        };
        assert!(
            (0..=max).contains(&m.hp),
            "{context}: party {i} hp {}",
            m.hp
        );
        assert!(
            (0..=m.stats.mp).contains(&m.mp),
            "{context}: party {i} mp {}",
            m.mp
        );
        assert!(m.wards.states & !ST_ALL == 0, "{context}");
        assert!(usize::from(m.wards.cover) <= 3, "{context}");
    }
    for slot in 0..g.opponent_count() {
        let o = g.opponent(slot);
        assert!(o.hp >= 0 && o.id < ENEMIES.len(), "{context}: slot {slot}");
        assert!(o.mp >= 0, "{context}: slot {slot} mp {}", o.mp);
    }
}

fn round_trip(g: &Game, context: &str) {
    let text = g.encode_save();
    let mut loaded = Game::default();
    if let Err(e) = loaded.decode_save(&text) {
        panic!("{context}: {e}\n{text}");
    }
    assert_eq!(loaded.encode_save(), text, "{context}: save is not stable");
}

#[test]
fn every_special_survives_full_rounds_and_saves() {
    let mut rows: Vec<usize> = (0..ENEMIES.len())
        .filter(|&i| ENEMIES[i].stats.hp >= 60)
        .collect();
    rows.truncate(40);
    let (mut rounds, mut uses) = (0, 0);
    for (n, &id) in specials().iter().enumerate() {
        for seed in 0..4u32 {
            let (mut g, _dir) = new_game();
            g.rng = Rng::seeded(seed * 97 + n as u32);
            g.enter_dungeon();
            let foes = [rows[n % rows.len()], rows[(n + 7) % rows.len()]];
            g.start_formation(&foes);
            let mut party = g.party[0].clone();
            party.stats.hp = 300;
            party.stats.mp = 300;
            party.hp = 300;
            party.mp = 300;
            party.level = 30;
            party.learned_skills = [id, 255, 255, 255, 255, 255, 255, 255];
            g.party = vec![party.clone(), party];
            // Give each opponent the skill too.
            for round in 0..8 {
                if !g.in_battle() {
                    break;
                }
                let context = format!("{:#x} {} seed {seed} round {round}", id, SKILLS[id].name);
                g.scene = Scene::Battle;
                g.enemy_mp = ENEMIES[g.enemy_id].stats.mp;
                let target = if matches!(SKILLS[id].target_mode, 0x21 | 0x22 | 0x41) {
                    1
                } else {
                    0
                };
                for actor in 0..g.party.len() {
                    if !g.in_battle() || g.scene != Scene::Battle {
                        break;
                    }
                    g.active_index = actor;
                    let kind = if g.party[actor].mp >= SKILLS[id].mp_cost.min(300) && round % 2 == 0
                    {
                        ActionKind::Skill
                    } else {
                        ActionKind::Fight
                    };
                    g.submit_battle_action(PlannedAction {
                        kind,
                        id: if kind == ActionKind::Skill { id } else { 255 },
                        target,
                    });
                }
                rounds += 1;
                uses += usize::from(g.battle_message.contains(&upper(SKILLS[id].name)));
                check_bounds(&g, &context);
                if g.in_battle() {
                    round_trip(&g, &context);
                }
                dismiss(&mut g);
                // The opponents use it on the party between rounds.
                if g.in_battle() && g.party.iter().any(|m| m.hp > 0) {
                    let mut text = String::new();
                    g.resolving_round = true;
                    g.enemy_turn(&mut text, false, Some(Some(id)));
                    g.resolving_round = false;
                    check_bounds(&g, &format!("{context} (enemy)"));
                }
            }
        }
    }
    eprintln!("rounds {rounds}, skill uses {uses}");
    assert!(
        uses > specials().len() * 2,
        "{uses} uses in {rounds} rounds"
    );
}

#[test]
fn chance_specials_keep_state_in_bounds() {
    for id in 0xa2..=0xaf {
        for seed in 0..8 {
            let (mut g, _dir) = new_game();
            g.rng = Rng::seeded(seed);
            g.enter_dungeon();
            g.start_formation(&[2, 3]);
            g.party[0].hp = g.party[0].stats.hp / 2 + 1;
            g.resolving_round = true;
            let mut text = String::new();
            g.special_skill(id, fx::Who::Party(0), fx::Who::Enemy(0), &mut text);
            check_bounds(&g, &format!("{id:#x} party"));
            g.special_skill(id, fx::Who::Enemy(0), fx::Who::Party(0), &mut text);
            check_bounds(&g, &format!("{id:#x} enemy"));
            // The turn's announcement (`$58:$5806`) may be the whole message.
            text.push_str(&dwm_port::battle::announcement(id, "A", "", "B"));
            assert!(!text.is_empty(), "{id:#x} seed {seed}");
        }
    }
}
