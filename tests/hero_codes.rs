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
