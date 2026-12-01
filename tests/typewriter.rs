mod common;
use common::*;
use dwm_port::input::*;

#[test]
fn any_button_but_start_finishes_the_page() {
    for key in [13, 27, UP, b'x' as i32] {
        let (mut g, _dir) = new_game();
        g.story.enabled = true;
        g.story_say(0x680);
        assert!(!g.story.dialogue_ready());
        g.handle_key(key);
        // `$07D6` sets `C826` bit 7 as the frame's letter is typed; the
        // rest of the page prints in the next pass of the main loop.
        assert!(!g.story.dialogue_ready(), "key {key}");
        for _ in 0..3 {
            g.tick_story();
        }
        assert!(g.story.dialogue_ready(), "key {key}");
        assert!(!g.story.pages.is_empty(), "the page stays open");
    }
    // Otherwise a letter once `C839` reaches 2 (ROM0 `$07DB`). The text's
    // start (`$05B6`) runs past a VBlank and makes the first count, so the
    // first letter comes on the third frame, then one every other frame.
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.story_say(0x680);
    let before = g.story.dialogue_visible();
    let mut shown = vec![];
    for _ in 0..7 {
        g.tick_story();
        shown.push(g.story.dialogue_visible() - before);
    }
    assert_eq!(shown, [0, 0, 1, 1, 2, 2, 3]);
}
