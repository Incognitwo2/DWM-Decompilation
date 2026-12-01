//! `$52:$7743`: a battle ends with music 2 and the victory or wipe-out
//! jingle.
mod common;
use common::*;
use dwm_port::audio::AudioEvent;
use dwm_port::game::{ActionKind, Game, PlannedAction, Scene};

/// Plays the round's pages, ticking every frame, and returns the audio.
fn play_pages(g: &mut Game) -> Vec<AudioEvent> {
    let mut events = vec![];
    for _ in 0..6000 {
        if g.scene != Scene::Message {
            break;
        }
        g.audio_events.clear();
        g.tick_story();
        // A press's own sound would replace the frame's jingle (one sound
        // request starts per frame), so the helper waits a frame then.
        let jingle = g
            .audio_events
            .iter()
            .any(|e| matches!(e, AudioEvent::Sound(0x69 | 0x4f)));
        if !jingle && !g.battle_anim.busy() {
            g.handle_key(13);
        }
        events.extend(g.audio_events.iter().copied());
    }
    events
}

fn jingle_after_music_2(events: &[AudioEvent], jingle: u8) -> bool {
    events
        .windows(2)
        .any(|w| w == [AudioEvent::Music(2), AudioEvent::Sound(jingle)])
}

#[test]
fn a_won_battle_plays_the_victory_jingle_on_its_line() {
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    g.start_battle(Some(1), false);
    g.party[0].stats.attack = 999;
    g.party[0].stats.agility = 999;
    g.enemy_hp = 1;
    g.planned_actions[0] = PlannedAction {
        kind: ActionKind::Fight,
        id: 255,
        target: 0,
    };
    g.resolve_battle_round();
    assert!(g.battle_anim.end_cue.is_some());
    let events = play_pages(&mut g);
    assert!(jingle_after_music_2(&events, 0x69), "{events:?}");
    assert!(!events.contains(&AudioEvent::Sound(0x4f)));
    // Closing the result pages brings the field's music back.
    let jingle = events.iter().position(|&e| e == AudioEvent::Sound(0x69));
    let field = events
        .iter()
        .rposition(|&e| matches!(e, AudioEvent::Music(id) if id != 2));
    assert!(field > jingle, "{events:?}");
}

#[test]
fn a_wiped_out_party_plays_the_wipe_out_jingle() {
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    g.start_battle(Some(1), false);
    for m in &mut g.party {
        m.hp = 1;
        m.stats.defense = 0;
        m.stats.agility = 0;
    }
    g.enemy_hp = 999;
    let mut events = vec![];
    for _ in 0..30 {
        g.planned_actions[0] = PlannedAction {
            kind: ActionKind::Fight,
            id: 255,
            target: 0,
        };
        g.resolve_battle_round();
        events.extend(play_pages(&mut g));
        if !g.in_battle() {
            break;
        }
    }
    assert!(jingle_after_music_2(&events, 0x4f), "{events:?}");
}
