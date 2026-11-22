mod common;
use common::*;

#[test]
fn hero_code_six_holds_terry_for_sixty_three_frames() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.story.set(0xf000, 6);
    g.story.set(0xf020, 0);
    let mut held = 0;
    for _ in 0..100 {
        g.tick_story();
        if g.story.get(0xf000) == 6 {
            held += 1;
        }
    }
    // `$04:$48E2` increments first and ends at `$40`.
    assert_eq!(held, 0x3f);
    assert_eq!(g.story.get(0xf000), 0);
}

fn with_npc(code: u8) -> (dwm_port::game::Game, TestDir) {
    let (mut g, dir) = new_game();
    g.story.enabled = true;
    g.story.actors = vec![dwm_port::story::Actor {
        x: 100,
        y: 100,
        ..Default::default()
    }];
    g.story.set(0xf001, code);
    g.story.set(0xf021, 0);
    (g, dir)
}

fn run(g: &mut dwm_port::game::Game, code: u8) -> usize {
    let mut frames = 0;
    while g.story.get(0xf001) == code && frames < 400 {
        g.tick_story();
        frames += 1;
    }
    frames
}

#[test]
fn npc_blink_codes_end_shown_or_hidden() {
    // `$04:$498C`: code 8 blinks for 254 updates and ends on the 255th,
    // leaving the NPC visible.
    let (mut g, _dir) = with_npc(8);
    g.tick_story();
    assert!(g.story.actors[0].hidden, "tick 1 & 15 != 0 hides it");
    assert_eq!(run(&mut g, 8) + 1, 0xff);
    assert!(!g.story.actors[0].hidden);
    // `$4B27`: code $0D is the reverse and ends hidden.
    let (mut g, _dir) = with_npc(0x0d);
    run(&mut g, 0x0d);
    assert!(g.story.actors[0].hidden);
}

#[test]
fn npc_hop_codes_follow_the_rom_tables() {
    // `$04:$54C8`: height 1 is 8 steps up 20 pixels, 2 pixels right each.
    let (mut g, _dir) = with_npc(0x18);
    g.story.set(0xd8e3, 1);
    run(&mut g, 0x18);
    assert_eq!((g.story.actors[0].x, g.story.actors[0].y), (116, 80));
    // `$5546`: 39 table steps plus the terminating update, 2 pixels left each.
    let (mut g, _dir) = with_npc(0x19);
    run(&mut g, 0x19);
    assert_eq!(g.story.actors[0].x, 100 - 2 * 40);
    assert_eq!(g.story.actors[0].y, 108);
}
