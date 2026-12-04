mod common;
use common::*;

/// `$50:$784D`: the command cursor shows while `D9FB` bit 4 is clear, the
/// counter rises once a frame, and a move clears it (`$50:$7817`).
#[test]
fn battle_cursor_blinks_and_restarts_on_a_move() {
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    g.start_battle(Some(5), false);
    g.tick_battle_cursor();
    let mut shown = vec![];
    for _ in 0..64 {
        shown.push(g.battle_cursor.shown());
        g.tick_battle_cursor();
    }
    for (frame, &on) in shown.iter().enumerate() {
        assert_eq!(on, frame % 32 < 16, "frame {frame}");
    }
    while g.battle_cursor.shown() {
        g.tick_battle_cursor();
    }
    g.menu_choice = 1;
    g.tick_battle_cursor();
    assert!(g.battle_cursor.shown(), "a move shows the cursor at once");
    assert_eq!(g.battle_cursor.frames, 0);
}

fn fight(g: &mut dwm_port::game::Game) {
    use dwm_port::game::{ActionKind, PlannedAction};
    g.planned_actions[0] = PlannedAction {
        kind: ActionKind::Fight,
        id: 255,
        target: 0,
    };
    g.resolve_battle_round();
}

/// `$56:$4574`: round text waits `$EC`'s frames at message speed 4 and
/// goes on by itself; a press only types the page out.
#[test]
fn round_text_runs_on_after_its_wait() {
    use dwm_port::{game::Scene, input::MESSAGE_WAIT_FRAMES};
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    g.start_battle(Some(1), false);
    g.party[0].hp = 999;
    g.party[0].stats.hp = 999;
    g.enemy_hp = 999;
    fight(&mut g);
    assert_eq!(g.scene, Scene::Message);
    assert!(g.message_runs_on());
    assert!(!g.message_page_typed());
    g.handle_key(13);
    assert!(g.message_page_typed(), "a press types the page out");
    g.handle_key(13);
    assert_eq!(g.message_page, 0, "a press does not cut the wait short");
    let mut frames = 0;
    while g.message_page == 0 && g.scene == Scene::Message {
        g.tick_story();
        frames += 1;
        assert!(frames < 400);
    }
    // The page's hit animation runs before the wait.
    assert!(frames >= MESSAGE_WAIT_FRAMES as usize, "{frames}");
    for _ in 0..4000 {
        if g.scene != Scene::Message {
            break;
        }
        g.tick_story();
    }
    assert_eq!(g.scene, Scene::Battle, "the round's text ends by itself");
}

/// The last opponent's hit still blinks; the round's lines run on, the
/// victory line waits for A (`$FA`). The status digits and the portrait
/// keep their old values until the hit lands (`$50` state 7, `D9ED` = 4).
#[test]
fn the_winning_blow_animates_before_the_victory_page_waits() {
    use dwm_port::{battle_anim::HitAnimation, game::Scene};
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    g.start_battle(Some(1), false);
    g.party[0].stats.attack = 999;
    g.party[0].stats.agility = 999;
    g.enemy_hp = 1;
    fight(&mut g);
    assert_ne!(g.return_scene, Scene::Battle);
    assert!(g.battle_text_up());
    assert!(
        g.battle_anim
            .queue
            .iter()
            .any(|hit| hit.kind == HitAnimation::Blink(0))
    );
    assert_eq!(g.opponent(0).hp, 0);
    assert_eq!(g.screen_state().unwrap().foes[0], 1, "still drawn");
    let mut blinked = false;
    let mut frames = 0;
    while g.message_runs_on() {
        g.tick_story();
        blinked |= g.battle_anim.hidden_slot() == Some(0);
        frames += 1;
        assert!(frames < 2000);
    }
    assert!(
        blinked,
        "the winning hit blinks: {frames} {:?} {:?} page {}",
        g.message_lines(),
        g.battle_closing,
        g.message_page
    );
    assert_eq!(g.screen_state().unwrap().foes[0], 0, "gone once it lands");
    let page = g.message_page;
    for _ in 0..200 {
        g.tick_story();
    }
    assert_eq!(
        (g.scene, g.message_page),
        (Scene::Message, page),
        "waits for A"
    );
}
