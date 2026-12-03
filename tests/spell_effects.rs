//! Battle spell effects: the sprites the cartridge's own effect routines
//! draw, recorded by `tools/effect_recorder.py`.
mod common;
use common::*;
use dwm_port::battle_anim::{HitAnimation, effect_recording};
use dwm_port::game::{ActionKind, Game, PlannedAction, Scene};

fn cast_on(g: &mut Game, name: &str, foes: &[usize], target: usize) {
    g.enter_dungeon();
    g.start_formation(foes);
    let id = skill(name);
    let m = &mut g.party[0];
    m.hp = 999;
    m.stats.hp = 999;
    m.mp = 999;
    m.stats.mp = 999;
    m.learned_skills = [id, 255, 255, 255, 255, 255, 255, 255];
    for slot in 0..g.opponent_count() {
        g.select_opponent(slot);
        g.enemy_hp = 999;
    }
    g.planned_actions[0] = PlannedAction {
        kind: ActionKind::Skill,
        id,
        target,
    };
    g.resolve_battle_round();
    assert_eq!(g.scene, Scene::Message);
}

/// Ticks (confirming pages that are done) until the effect starts.
fn until_effect(g: &mut Game) {
    for _ in 0..4000 {
        g.tick_story();
        if g.battle_anim.effect.is_some() {
            return;
        }
        if !g.battle_animation_pending() && g.scene == Scene::Message {
            g.handle_key(13);
        }
    }
    panic!("no effect started");
}

#[test]
fn effects_follow_the_casters_and_targets_tables() {
    let blaze = skill("Blaze");
    // `$56ED`: a party Blaze lands on an opponent; where depends on the
    // opponent count and the target.
    let one = effect_recording(blaze, false, false, 1, 0, 0).unwrap();
    let left = effect_recording(blaze, false, false, 3, 0, 0).unwrap();
    let right = effect_recording(blaze, false, false, 3, 0, 2).unwrap();
    assert!(one != left && left != right);
    // Opponents' spells on the party draw nothing (`$5630` sends `$FF`),
    // and neither does a party heal.
    assert_eq!(effect_recording(blaze, true, true, 1, 0, 0), None);
    assert_eq!(effect_recording(skill("Heal"), false, true, 1, 0, 0), None);
    // `$57D5`: an opponent's Heal on its own side, and RobMagic on the party.
    assert!(effect_recording(skill("Heal"), true, false, 2, 0, 1).is_some());
    assert!(effect_recording(skill("RobMagic"), true, true, 1, 0, 0).is_some());
}

#[test]
fn blaze_plays_its_fireball_on_the_target_beside_the_blink() {
    let (mut g, _dir) = new_game();
    cast_on(&mut g, "Blaze", &[1, 2, 3], 1);
    until_effect(&mut g);
    let effect = g.battle_anim.effect.unwrap();
    assert_eq!(
        Some(effect.recording as u16),
        effect_recording(skill("Blaze"), false, false, 3, 0, 1)
    );
    // The load frame shows nothing; the fireball then sits over the middle
    // portrait (columns 7-12, pixels 56-103).
    assert!(effect.sprites().is_empty());
    let mut frames = 0;
    let mut blink_at = None;
    let mut xs = vec![];
    while let Some(effect) = g.battle_anim.effect {
        xs.extend(effect.sprites().chunks(4).map(|e| i32::from(e[1]) - 8));
        g.tick_story();
        frames += 1;
        if blink_at.is_none() && g.battle_anim.active == Some(HitAnimation::Blink(1)) {
            blink_at = Some(frames);
        }
    }
    // The recording's 40 frames (`DA80` = 1 through `DD62` = 0), and the
    // blink two frames after the effect starts, as in the cartridge's round.
    assert_eq!(frames, 40);
    assert_eq!(blink_at, Some(2));
    assert!(!xs.is_empty());
    assert!(xs.iter().all(|x| (48..112).contains(x)), "{xs:?}");
}

#[test]
fn effects_do_not_hold_the_text() {
    let (mut g, _dir) = new_game();
    cast_on(&mut g, "Blaze", &[1], 0);
    until_effect(&mut g);
    // Only the hit animation holds the page (`$53:$536E` waits for the load).
    while g.battle_animation_pending() {
        g.tick_story();
    }
    assert!(g.battle_anim.effect.is_some());
    let page = (g.battle_message.clone(), g.message_page, g.scene);
    g.handle_key(13);
    assert_ne!((g.battle_message.clone(), g.message_page, g.scene), page);
}

#[test]
fn group_spells_start_their_effect_at_the_first_opponent_standing() {
    // `$5F:$52F0` runs for every opponent Bang hits; only the first (in slot
    // order, skipping the fallen) starts the effect.
    for (fallen, first) in [(None, 0), (Some(0), 1)] {
        let (mut g, _dir) = new_game();
        g.enter_dungeon();
        g.start_formation(&[1, 2, 3]);
        if let Some(slot) = fallen {
            g.select_opponent(slot);
            g.enemy_hp = 0;
        }
        let id = skill("Bang");
        let m = &mut g.party[0];
        m.hp = 999;
        m.stats.hp = 999;
        m.mp = 999;
        m.stats.mp = 999;
        m.learned_skills = [id, 255, 255, 255, 255, 255, 255, 255];
        for slot in 0..3 {
            if Some(slot) != fallen {
                g.select_opponent(slot);
                g.enemy_hp = 999;
            }
        }
        g.planned_actions[0] = PlannedAction {
            kind: ActionKind::Skill,
            id,
            target: 2,
        };
        g.resolve_battle_round();
        until_effect(&mut g);
        let effect = g.battle_anim.effect.unwrap();
        assert_eq!(
            Some(effect.recording as u16),
            effect_recording(id, false, false, 3, 0, first)
        );
    }
}
