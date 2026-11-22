use dwm_port::data::*;

#[test]
fn screen_letter_sheets_have_the_rom_tile_counts() {
    // `$2E:$0D` (bank `$07` menus) and `$2E:$0E` (the bank `$09` shop).
    assert_eq!(ROM_FIELD_MENU_LETTERS.len(), 23 * 16);
    assert_eq!(ROM_SHOP_LETTERS.len(), 48 * 16);
    // The shop's B at `$A4` (sheet tile `$24`): `@@@@@###` in the high plane.
    assert_eq!(ROM_SHOP_LETTERS[0x24 * 16 + 1], 0xf8);
}
