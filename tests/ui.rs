mod common;
use common::*;
use dwm_port::{
    game::*,
    input::{DOWN, LEFT, RIGHT, UP},
};
#[test]
fn field_windows_dispatch_and_preserve_dungeon_saves() {
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    let position = (g.player_x, g.player_y);
    g.handle_key(9);
    assert_eq!(g.scene, Scene::FieldMenu);
    g.handle_key(13);
    assert_eq!(g.scene, Scene::Party);
    g.handle_key(b'x' as i32);
    assert_eq!(g.scene, Scene::Dungeon);
    g.handle_key(9);
    g.handle_key(RIGHT);
    g.handle_key(13);
    assert_eq!(g.scene, Scene::Inventory);
    g.handle_key(27);
    g.handle_key(9);
    g.handle_key(RIGHT);
    g.handle_key(DOWN);
    g.handle_key(13);
    assert!(g.field_options);
    // JOURNAL, the list's last entry.
    g.handle_key(UP);
    g.handle_key(13);
    assert_eq!(g.scene, Scene::Message);
    assert_eq!(g.return_scene, Scene::Dungeon);
    let loaded = resume(&g);
    assert_eq!(loaded.scene, Scene::Dungeon);
    assert_eq!((loaded.player_x, loaded.player_y), position);
    dismiss(&mut g);
    g.handle_key(27);
    assert_eq!(g.scene, Scene::FieldMenu);
    g.handle_key(27);
    assert_eq!(g.scene, Scene::Dungeon);
}
#[test]
fn the_field_save_command_reports_a_write_failure_and_can_retry() {
    let (mut g, dir) = new_game();
    g.enter_dungeon();
    let parent = dir.0.join("profiles");
    g.save_path = parent.join("checkpoint.dat");

    let select_save = |g: &mut Game| {
        for key in [9, RIGHT, DOWN, 13, UP, 13] {
            g.handle_key(key);
        }
        assert_eq!(g.scene, Scene::Message);
    };
    select_save(&mut g);
    assert!(g.battle_message.says("COULD NOT SAVE"));
    assert!(!g.save_path.exists());

    dismiss(&mut g);
    std::fs::create_dir(&parent).unwrap();
    select_save(&mut g);
    assert_eq!(said(&g.battle_message), "YOUR JOURNEY HAS BEEN SAVED.");
    assert_eq!(resume(&g).scene, Scene::Dungeon);
}

#[test]
fn battle_grid_navigation_matches_visible_command_positions() {
    let (mut g, _dir) = new_game();
    g.enter_dungeon();
    g.start_battle(Some(2), false);
    g.handle_key(RIGHT);
    assert_eq!(g.menu_choice, 2);
    g.handle_key(DOWN);
    assert_eq!(g.menu_choice, 3);
    g.handle_key(LEFT);
    assert_eq!(g.menu_choice, 1);
    g.handle_key(UP);
    assert_eq!(g.menu_choice, 0);
}
#[test]
fn rom_text_wraps_at_eighteen_cells_without_splitting_unicode() {
    let (mut g, _dir) = new_game();
    g.battle_message =
        "A LONG MESSAGE THAT SHOULD WRAP INTO THE ORIGINAL WINDOW WIDTH. 日本語の文章です。".into();
    let lines = g.message_lines();
    assert!(lines.iter().all(|line| line.chars().count() <= 18));
    assert!(lines.concat().says("日本語の文章です。"));
}
