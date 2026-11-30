mod common;
use common::*;
use dwm_port::game::Scene;

fn roll() -> (Vec<(u32, u8)>, u32, dwm_port::game::Game, TestDir) {
    let (mut g, dir) = new_game();
    g.story.enabled = true;
    g.scene = Scene::StoryCinema;
    g.story.set(0xf7b0, 3);
    let (mut pages, mut page) = (vec![(0, 0)], 0);
    for frame in 1..20000u32 {
        g.tick_story();
        if g.scene != Scene::StoryCinema {
            return (pages, frame, g, dir);
        }
        if g.story.get(0xf7b4) != page {
            page = g.story.get(0xf7b4);
            pages.push((frame, page));
        }
    }
    panic!("the staff roll never ended");
}

#[test]
fn staff_roll_holds_each_page_between_rom_fades() {
    let (pages, end, g, _dir) = roll();
    // `$5F:$4120`: pages 0–26, each held 300 frames, plus a speed-4 fade
    // out and a `$FC` fade in between pages.
    assert_eq!(
        pages.iter().map(|p| p.1).collect::<Vec<_>>(),
        (0..=26).collect::<Vec<_>>()
    );
    let gaps: std::collections::HashSet<u32> =
        pages.windows(2).skip(1).map(|w| w[1].0 - w[0].0).collect();
    assert_eq!(gaps.len(), 1, "every page lasts the same: {gaps:?}");
    let gap = *gaps.iter().next().unwrap();
    // 300 + the fade out (14) + three one-frame states + the fade in (7),
    // plus the lag frame after each of the 14 fade steps. The cartridge
    // takes 348-352 VBlanks (`tools/sm83.py`): its page loads overrun too.
    assert_eq!(gap, 338);
    // The first page starts faded in; the last holds 300, then fades out.
    assert_eq!(pages[1].0, 322);
    assert_eq!(end, 9110);
    assert_eq!(g.rom_room, Some(47));
}
