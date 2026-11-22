mod common;
use common::*;
use dwm_port::{game::*, input::*};

fn close_text(g: &mut Game) {
    for _ in 0..100 {
        if g.story.pages.is_empty() {
            return;
        }
        g.handle_key(13);
    }
    panic!("text stalled");
}
fn merchant() -> (Game, TestDir) {
    let (mut g, dir) = new_game();
    g.story.enabled = true;
    g.visit_rom_room(2, 5, 4);
    g.story.active = false;
    g.story.set(0xc850, 0);
    g.story.set(0xc856, 0);
    g.story.pages.clear();
    g.open_shop(0x680);
    (g, dir)
}

#[test]
fn the_list_pages_by_four_and_up_down_stay_on_the_page() {
    let (mut g, _dir) = merchant();
    assert_eq!(g.shop_stock().len(), 8);
    g.handle_key(13); // BUY
    close_text(&mut g);
    assert_eq!(g.shop_cursor(), 0);
    g.handle_key(UP);
    assert_eq!(g.shop_cursor(), 3, "up wraps within the first page");
    g.handle_key(RIGHT);
    assert_eq!(g.shop_cursor(), 7, "the row is kept on the next page");
    g.handle_key(DOWN);
    assert_eq!(g.shop_cursor(), 4);
    g.handle_key(LEFT);
    assert_eq!(g.shop_cursor(), 0);
    g.handle_key(LEFT);
    assert_eq!(g.shop_cursor(), 4, "pages wrap");
}

#[test]
fn quantities_are_entered_digit_by_digit_up_to_the_limit() {
    let (mut g, _dir) = merchant();
    g.handle_key(13);
    close_text(&mut g);
    g.handle_key(13);
    close_text(&mut g);
    assert_eq!((g.shop_quantity(), g.shop_digit()), (1, 1));
    // Units: 1 → 0 rolls to 9 rather than a zero total.
    g.handle_key(DOWN);
    assert_eq!(g.shop_quantity(), 9);
    g.handle_key(UP);
    assert_eq!(g.shop_quantity(), 0, "9 + 1 wraps the digit");
    // Tens: 0 → 10 → 20, then 30 is capped at 20.
    g.handle_key(LEFT);
    assert_eq!(g.shop_digit(), 0);
    g.handle_key(UP);
    assert_eq!(g.shop_quantity(), 10);
    g.handle_key(UP);
    g.handle_key(UP);
    assert_eq!(g.shop_quantity(), 20);
    // A zero total cannot be confirmed.
    g.handle_key(DOWN);
    g.handle_key(DOWN);
    assert_eq!(g.shop_quantity(), 0);
    g.handle_key(13);
    assert_eq!(g.shop_phase(), 2);
}
