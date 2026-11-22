use dwm_port::data::*;

#[test]
fn screen_letter_sheets_have_the_rom_tile_counts() {
    // `$2E:$0D` (bank `$07` menus) and `$2E:$0E` (the bank `$09` shop).
    assert_eq!(ROM_FIELD_MENU_LETTERS.len(), 23 * 16);
    assert_eq!(ROM_SHOP_LETTERS.len(), 48 * 16);
    // The shop's B at `$A4` (sheet tile `$24`): `@@@@@###` in the high plane.
    assert_eq!(ROM_SHOP_LETTERS[0x24 * 16 + 1], 0xf8);
}

#[test]
fn rom_window_streams_keep_their_rom_geometry() {
    let find = |bank: u8, address: u16| {
        ROM_WINDOWS
            .iter()
            .find(|w| w.bank == bank && w.address == address)
            .unwrap()
    };
    for w in ROM_WINDOWS {
        assert_eq!(w.tiles.len(), usize::from(w.width) * usize::from(w.height));
        assert_eq!(w.tiles[0], 0xfa, "top-left corner");
    }
    // `$07:$704D` field menu: 12×5 at the origin, I N F O from the sheet.
    let menu = find(7, 0x704d);
    assert_eq!(
        (menu.column, menu.row, menu.width, menu.height),
        (0, 0, 12, 5)
    );
    assert_eq!(&menu.tiles[14..18], &[0x05, 0x08, 0x03, 0x09]);
    // `$09:$6EFA` shop YES/NO: 6×5 at column 14, row 8.
    let yes_no = find(9, 0x6efa);
    assert_eq!(
        (yes_no.column, yes_no.row, yes_no.width, yes_no.height),
        (14, 8, 6, 5)
    );
    // `$09:$7044` sell box: the `$E5` slash between the two fields.
    assert_eq!(find(9, 0x7044).tiles[7 + 3], 0xe5);
}
