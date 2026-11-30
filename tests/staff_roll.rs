mod common;
use common::*;
use dwm_port::cinema::STAFF_ROLL_PAGE_LAGS;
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
    // Page k starts when it is drawn; the drawing runs past the next
    // `STAFF_ROLL_PAGE_LAGS[k - 1]` VBlanks (`tests/test_rom_staff_roll.py`).
    let gaps: std::collections::HashSet<u32> = pages
        .windows(2)
        .skip(1)
        .map(|w| w[1].0 - w[0].0 - u32::from(STAFF_ROLL_PAGE_LAGS[usize::from(w[0].1) - 1]))
        .collect();
    assert_eq!(gaps.len(), 1, "every page lasts the same: {gaps:?}");
    let gap = *gaps.iter().next().unwrap();
    // The 300-frame hold, the speed-4 fade out (21 VBlanks with its lag
    // frames), the drawing frame and the `$FC` fade in (14).
    assert_eq!(gap, 300 + 21 + 1 + 14);
    // The first page starts faded in; the last holds 300, then fades out.
    assert_eq!(pages[1].0, 321);
    assert_eq!(end, 9425);
    assert_eq!(g.rom_room, Some(47));
}
