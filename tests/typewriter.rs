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
        assert!(g.story.dialogue_ready(), "key {key}");
        assert!(!g.story.pages.is_empty(), "the page stays open");
    }
    // Two VBlanks per character otherwise (ROM0 `$07DB`).
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.story_say(0x680);
    let before = g.story.dialogue_visible();
    g.tick_story();
    g.tick_story();
    assert_eq!(g.story.dialogue_visible(), before + 1);
}
