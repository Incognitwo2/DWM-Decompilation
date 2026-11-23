mod common;
use common::*;
use dwm_port::data::*;
#[test]
fn main_story_rooms_and_complete_field_sprite_sheets_are_available() {
    // Maps 0-95 plus the gate forest's rooms 97-100.
    assert_eq!(ROM_ROOMS.len(), 100);
    assert_eq!(ROM_NPC_SPRITES.len(), 96);
    assert_eq!(ROM_MONSTER_SPRITES.len(), 215);
    for room in ROM_ROOMS {
        assert!(ROM_SCRIPTS.iter().any(|s| s.map == room.id && s.id == 0));
        for screen in room.screens {
            assert_eq!(screen.layout.len(), 512);
        }
    }
    for sprite in ROM_NPC_SPRITES.iter().chain(ROM_MONSTER_SPRITES) {
        assert_eq!(sprite.frames.len(), sprite.indices.len());
        for (pixels, indices) in sprite.frames.iter().zip(sprite.indices) {
            assert_eq!(pixels.len(), sprite.width * sprite.height * 4);
            assert_eq!(indices.len(), sprite.width * sprite.height);
        }
    }
    let large = ROM_NPC_SPRITES.iter().find(|s| s.id == 0x36).unwrap();
    assert!(
        large.width > 32 && large.height > 32,
        "large authored sprites must not be cropped"
    );
    assert!(large.indices[0].iter().any(|&i| i != 255));
}
#[test]
fn authored_boss_animation_uses_all_its_frames_and_survives_save_load() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.visit_rom_room(78, 4, 6);
    g.story.active = false;
    g.story.set(0xc850, 0);
    g.story.set(0xc856, 0);
    assert_eq!(g.story.actors[1].sprite, 0x36);
    let mut frames = std::collections::HashSet::new();
    for _ in 0..80 {
        g.tick_actor_animations();
        frames.insert(g.scripted_actor_frame(2));
    }
    assert!(
        frames.len() >= 6,
        "all six authored frames should play: {frames:?}"
    );
    g.save_game();
    let mut loaded = resume(&g);
    for _ in 0..100 {
        g.tick_actor_animations();
        loaded.tick_actor_animations();
        assert_eq!(g.scripted_actor_frame(2), loaded.scripted_actor_frame(2));
    }
}
