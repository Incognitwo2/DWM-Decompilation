mod common;
use common::*;
use dwm_port::{data::*, game::*, input::*, platform::SoundDecoder};
fn close_text(g: &mut Game) {
    for _ in 0..100 {
        if g.story.pages.is_empty() {
            return;
        }
        open_text_window(g);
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
fn select_herbs(g: &mut Game, quantity: usize) {
    g.handle_key(13);
    close_text(g);
    g.handle_key(13);
    close_text(g);
    for _ in 1..quantity {
        g.handle_key(UP);
    }
    g.handle_key(13);
    close_text(g);
    after_text(g);
}
/// The script goes on two frames after a text ends (`$F0`), and its start
/// may leave a lag frame.
fn after_text(g: &mut Game) {
    for _ in 0..3 {
        g.tick_story();
    }
}
#[test]
fn original_shop_stock_quotes_buy_sell_and_insufficient_funds() {
    let (mut g, _dir) = merchant();
    g.set_gold(100);
    assert_eq!(g.shop_stock(), vec![1, 2, 7, 40, 19, 20, 29, 38]);
    select_herbs(&mut g, 2);
    assert_eq!(g.bag, vec![1, 1]);
    assert_eq!(g.gold(), 84);
    close_text(&mut g);
    // Cancel the list, sell one of the Herbs for the original 75% unit price.
    g.handle_key(27);
    g.handle_key(DOWN);
    g.handle_key(13);
    close_text(&mut g);
    assert_eq!(g.shop_unit_price(1), 6);
    g.handle_key(13);
    close_text(&mut g);
    g.handle_key(13);
    close_text(&mut g);
    after_text(&mut g);
    assert_eq!(g.bag, vec![1]);
    assert_eq!(g.gold(), 90);
    close_text(&mut g);
    g.handle_key(27);
    g.handle_key(UP);
    g.set_gold(0);
    select_herbs(&mut g, 1);
    assert_eq!(g.gold(), 0);
    assert_eq!(g.bag, vec![1]);
    assert_eq!(g.story.last_text, 0x687);
}
#[test]
fn shop_rejects_full_bags_and_gold_overflow_and_saves_pending_quotes() {
    let (mut g, _dir) = merchant();
    g.set_gold(100);
    g.bag = vec![1; 20];
    select_herbs(&mut g, 1);
    assert_eq!(g.gold(), 100);
    assert_eq!(g.bag.len(), 20);
    assert_eq!(g.story.last_text, 0x688);
    close_text(&mut g);
    g.handle_key(27);
    g.handle_key(27);
    g.handle_key(DOWN);
    g.handle_key(13);
    close_text(&mut g);
    g.set_gold(99999);
    g.handle_key(13);
    close_text(&mut g);
    g.handle_key(13);
    close_text(&mut g);
    after_text(&mut g);
    assert_eq!(g.story.last_text, 0x68e);
    assert_eq!(g.bag.len(), 20);
    assert_eq!(g.gold(), 99999);
    close_text(&mut g);
    g.handle_key(27);
    g.handle_key(27);
    g.handle_key(UP);
    g.bag.clear();
    g.set_gold(123);
    g.handle_key(13);
    close_text(&mut g);
    g.handle_key(13);
    close_text(&mut g);
    g.handle_key(UP);
    g.handle_key(13);
    assert_eq!(g.shop_phase(), 3);
    g.save_game();
    let mut loaded = resume(&g);
    assert_eq!(loaded.scene, Scene::Shop);
    assert_eq!(loaded.shop_quantity(), 2);
    assert_eq!(loaded.gold(), 123);
    close_text(&mut loaded);
    after_text(&mut loaded);
    assert_eq!(loaded.bag, vec![1, 1]);
    assert_eq!(loaded.gold(), 107);
}
#[test]
fn original_staff_resale_and_currency_cap() {
    let (mut g, _dir) = merchant();
    g.handle_key(DOWN);
    g.handle_key(13);
    assert_eq!(g.shop_unit_price(24), 300);
    assert_eq!(g.shop_unit_price(25), 150);
    assert_eq!(g.shop_unit_price(1), 6);
    assert_eq!(g.shop_unit_price(7), 8);
    g.set_gold(u32::MAX);
    assert_eq!(g.gold(), 99999);
}
#[test]
fn cutscene_waits_and_walking_use_the_original_frame_clocks() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.scene = Scene::Farm;
    for (command, fast, bank, count) in [(9u8, false, 0, 2), (0x4d, true, 2, 4)] {
        let bytes = ROM_SCRIPT_BANKS[bank];
        let pc = bytes
            .windows(4)
            .position(|p| p == [command, 255, count, 0])
            .unwrap();
        g.story.bank = 12 + bank;
        g.story.pc = 0x4000 + pc as u16;
        g.story.active = true;
        g.story.frame = 0;
        g.story.wait = 0;
        g.tick_story();
        assert_eq!(g.story.wait, u32::from(count));
        g.story.active = false;
        // `$41C8` reads `C8A4` before `$03C9` advances it: the wait set on
        // frame 0 drops on frames 8 and 16.
        for _ in 0..if fast {
            usize::from(count)
        } else {
            usize::from(count) * 8
        } {
            g.tick_story();
        }
        assert_eq!(g.story.wait, 0, "command {command:02x}");
    }
    g.story.frame = 0;
    g.story.hero.x = 0;
    g.story.hero.y = 0;
    g.story.moves = vec![(0, 16, 16)];
    g.story.moving = true;
    for _ in 0..8 {
        g.tick_story();
    }
    assert_eq!(
        (g.story.hero.x, g.story.hero.y),
        (6, 0),
        "X precedes Y at three pixels per four frames"
    );
}
#[test]
fn npc_spinning_and_patrol_turn_delays_match_the_authored_behavior() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.visit_rom_room(0, 5, 3);
    g.story.active = false;
    g.story.set(0xc850, 0);
    g.story.set(0xc856, 0);
    let facing = g.story.actors[0].facing;
    g.story.set(0xc8a6, 15);
    g.tick_story();
    assert_eq!(g.story.actors[0].facing, (facing + 1) % 4);
    g.story.actors[0].typ = 2;
    let origin = (g.story.actors[0].x, g.story.actors[0].y);
    g.story.set(0xc8a6, 0);
    for _ in 0..64 {
        g.tick_story();
    }
    assert_eq!(g.story.actors[0].x, origin.0 + 32);
    for _ in 0..32 {
        g.tick_story();
    }
    assert_eq!(g.story.actors[0].x, origin.0 + 32);
    for _ in 0..128 {
        g.tick_story();
    }
    assert_eq!(
        (g.story.actors[0].x, g.story.actors[0].y),
        (origin.0 - 32, origin.1)
    );
    g.save_game();
    let loaded = resume(&g);
    assert_eq!(loaded.story.encode(), g.story.encode());
}
#[test]
fn isolated_cartridge_music_and_effects_decode_to_stereo_audio() {
    for (asset, id) in [
        (ROM_MUSIC_GBS, 9),
        (ROM_MUSIC_GBS, 0x9d),
        (ROM_EFFECTS_GBS, 0x59),
        (ROM_EFFECTS_GBS, 0x60),
    ] {
        let mut decoder = SoundDecoder::new(asset).unwrap();
        decoder.start(id).unwrap();
        let mut samples = vec![0; 44100 * 2];
        decoder.samples(&mut samples).unwrap();
        assert!(
            samples.iter().any(|&v| v.unsigned_abs() > 100),
            "sound {id:02x} is silent"
        );
    }
}
#[test]
#[ignore = "Requires SDL audio/video; make check uses dummy drivers"]
fn shop_and_queued_audio_render_with_owned_native_resources() {
    use dwm_port::{
        platform::{NativeAudio, Platform},
        render,
    };
    let (mut g, _dir) = merchant();
    g.set_gold(100);
    let mut p = Platform::new().unwrap();
    let mut audio = NativeAudio::new(&p).unwrap();
    g.play_music(9);
    g.play_sound(0x59);
    audio.pump(&mut g).unwrap();
    assert!(g.audio_events.is_empty());
    for _ in 0..3 {
        render::draw(&mut g, &mut p);
        audio.pump(&mut g).unwrap();
    }
    g.handle_key(13);
    close_text(&mut g);
    render::draw(&mut g, &mut p);
    g.handle_key(13);
    close_text(&mut g);
    render::draw(&mut g, &mut p);
    g.handle_key(13);
    render::draw(&mut g, &mut p);
    close_text(&mut g);
    after_text(&mut g);
    audio.pump(&mut g).unwrap();
    g.story.pages.clear();
    g.scene = Scene::Farm;
    g.story.set(0xc856, 31);
    g.story.set(0xf300, 0);
    render::draw(&mut g, &mut p);
    assert!(
        p.pixels()
            .unwrap()
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| p[..3] == [255, 255, 255]),
        "The completed CGB fade covers the full framebuffer"
    );
    assert_eq!(g.gold(), 92);
    assert_eq!(g.bag, vec![1]);
}

#[test]
fn cgb_fade_uses_five_level_steps_and_warps_only_after_fading() {
    use dwm_port::{
        effects::{fade_color, palette_index},
        platform::Color,
    };
    let c = fade_color(Color(0, 172, 255), 5, false);
    assert_eq!((c.0, c.1, c.2), (41, 172, 255));
    let c = fade_color(Color(0, 172, 255), 5, true);
    assert_eq!((c.0, c.1, c.2), (41, 213, 255));
    assert_eq!(
        (0..4).map(|c| palette_index(0xd2, c)).collect::<Vec<_>>(),
        vec![0, 1, 2, 3]
    );
    assert_eq!(
        (0..4).map(|c| palette_index(0, c)).collect::<Vec<_>>(),
        vec![1; 4]
    );
    assert_eq!(
        (0..4).map(|c| palette_index(255, c)).collect::<Vec<_>>(),
        vec![3; 4]
    );
    let (mut g, _dir) = merchant();
    g.scene = Scene::Farm;
    g.queue_rom_warp(4, 17, 13, 0);
    // Seven steps, each followed by the lag frame it causes.
    for _ in 0..13 {
        g.tick_story();
    }
    assert_eq!(g.rom_room, Some(2));
    assert_eq!(g.story.get(0xc856), 31);
    g.save_game();
    g = resume(&g);
    // The last step's lag frame, then the warp.
    g.tick_story();
    assert_eq!(g.rom_room, Some(2));
    g.tick_story();
    assert_eq!(g.rom_room, Some(4));
    for _ in 0..13 {
        g.tick_story();
    }
    assert_eq!(g.story.get(0xc850), 0);
    assert_eq!(g.story.get(0xc856), 0);
}
#[test]
fn authored_bazaar_vendor_reaches_the_native_shop_service() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    let room = ROM_ROOMS.iter().find(|r| r.id == 2).unwrap();
    let (screen, npc) = room
        .screens
        .iter()
        .filter(|s| s.state == 0)
        .find_map(|s| s.npcs.iter().find(|n| n.script == 4).map(|n| (s, n)))
        .unwrap();
    let (x, y) = (
        (screen.index % 4 * 10) as i32 + npc.x,
        (screen.index / 4 * 8) as i32 + npc.y,
    );
    g.visit_rom_room(2, x, y + 1);
    g.story.set(0xc850, 0);
    g.story.set(0xc856, 0);
    g.story.active = false;
    g.player_facing = (0, -1);
    g.handle_key(13);
    for _ in 0..3000 {
        if g.scene == Scene::Shop {
            break;
        }
        close_text(&mut g);
        g.tick_story();
    }
    assert_eq!(g.scene, Scene::Shop);
    assert_eq!(g.shop_phase(), 0);
    assert_eq!(g.shop_stock(), ROM_SHOP_STOCK[0]);
}

#[test]
fn original_teleport_blink_and_watabou_entry_arc_keep_their_full_motion() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.visit_rom_room(48, 1, 3);
    g.story.active = false;
    g.story.set(0xc850, 0);
    g.story.set(0xc856, 0);
    g.story.set(0xc8a6, 0);
    g.story.actors[1].x = 160;
    g.story.actors[1].y = 0;
    g.story.set(0xf002, 0x15);
    g.story.set(0xf022, 25);
    g.story.set(0xf042, 2);
    g.story.moving = true;
    for _ in 0..56 {
        g.tick_story();
    }
    assert_eq!((g.story.actors[1].x, g.story.actors[1].y), (48, 48));
    assert!(!g.story.moving);
    g.story.set(0xf002, 0x14);
    g.story.set(0xf022, 0);
    g.story.set(0xc8a6, 0);
    g.story.moving = true;
    for _ in 0..508 {
        g.tick_story();
    }
    assert!(g.story.moving);
    assert_eq!(g.story.get(0xf022), 254);
    g.save_game();
    g = resume(&g);
    for _ in 0..2 {
        g.tick_story();
    }
    assert!(!g.story.moving);
    assert!(!g.story.actors[1].hidden);
}

#[test]
fn cancelling_the_original_yes_no_quote_does_not_spend_money() {
    let (mut g, _dir) = merchant();
    g.set_gold(100);
    g.handle_key(13);
    close_text(&mut g);
    g.handle_key(13);
    close_text(&mut g);
    g.handle_key(13);
    while g.story.page + 1 < g.story.pages.len() {
        g.handle_key(13);
    }
    while !g.story.dialogue_ready() {
        g.tick_story();
    }
    g.handle_key(27);
    g.tick_story();
    assert_eq!(g.shop_phase(), 2);
    assert_eq!(g.gold(), 100);
    assert!(g.bag.is_empty());
}

#[test]
fn defeat_returns_to_the_original_castle_recovery_event() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    for flag in [1, 2, 7, 8] {
        g.story.set_flag(flag, true);
    }
    g.story.set(0xd92b, 1);
    g.visit_rom_room(35, 7, 6);
    g.story.active = false;
    g.story.set(0xc850, 0);
    g.story.set(0xc856, 0);
    g.reserve.push(g.party[0].clone());
    g.reserve[0].hp = 1;
    g.reserve[0].mp = 0;
    g.reserve[0].ailments = Ailments::from_legacy(3, 0);
    g.set_gold(99999);
    g.bag = vec![1, 19, 30, 38, 39, 41, 43, 1];
    g.enter_dungeon();
    g.start_battle(Some(11), true);
    for m in &mut g.party {
        m.hp = 0;
        m.mp = 0;
        m.ailments = Ailments::from_legacy(3, 0);
    }
    g.story.services = true;
    let mut message = String::new();
    g.finish_battle_round(&mut message);
    assert_eq!(g.rom_room, Some(0));
    assert_eq!((g.player_x, g.player_y), (14, 5));
    assert_eq!(g.gold(), 49999);
    assert_eq!(g.bag, vec![30, 38, 39, 41, 43]);
    assert_eq!(g.story.get(0xd92b), 8);
    assert!(!g.story.services);
    assert!(!g.boss_encounter);
    assert_eq!(g.dungeon_depth, 1);
    g.battle_message = message;
    g.save_game();
    let mut g = resume(&g);
    let mut recovery_text = false;
    for _ in 0..5000 {
        recovery_text |= g.story.last_text == 0x4e;
        g.tick_story();
        if g.scene == Scene::Message || !g.story.pages.is_empty() {
            g.handle_key(13);
        }
        if !g.story.active && g.story.pages.is_empty() && g.story.get(0xc850) == 0 {
            break;
        }
    }
    assert!(g.story.error.is_none(), "{:?}", g.story.error);
    assert!(recovery_text, "the King's recovery dialogue must run");
    assert_eq!(g.gold(), 49999, "loading must not apply the loss twice");
    assert!(
        g.party
            .iter()
            .chain(&g.reserve)
            .all(|m| { m.hp == m.stats.hp && m.mp == m.stats.mp && m.ailments.to_legacy().0 == 0 })
    );
    assert_eq!(g.bag, vec![30, 38, 39, 41, 43, 1]); // original consolation Herb
    assert_eq!(g.scene, Scene::Farm);
}

#[test]
fn bedroom_blocking_moves_walk_instead_of_teleporting_and_wait_for_each_axis() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.visit_rom_room(47, 3, 12);
    g.story.set(0xc850, 0);
    g.story.set(0xc856, 0);
    g.story.bank = 14;
    g.story.pc = 0x44ee;
    g.story.active = true;
    // The script is placed mid-way, not started on arrival.
    g.story.set(dwm_port::story::SCRIPT_STARTING, 0);
    let start = (g.story.actors[0].x, g.story.actors[0].y);
    g.tick_story();
    assert_eq!((g.story.actors[0].x, g.story.actors[0].y), start);
    assert!(g.story.moving);
    let mut previous = start;
    for _ in 0..44 {
        g.tick_story();
        let now = (g.story.actors[0].x, g.story.actors[0].y);
        assert!((now.0 - previous.0).abs() + (now.1 - previous.1).abs() <= 1);
        assert_eq!(now.1, start.1, "the following Y command must wait for X");
        previous = now;
    }
    assert_eq!(g.story.actors[0].x, start.0 + 32);
    for _ in 0..24 {
        g.tick_story();
    }
    assert_eq!(g.story.actors[0].y, start.1 + 16);
}

#[test]
fn actors_walk_concurrently_with_another_actors_jump() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.visit_rom_room(47, 3, 12);
    g.story.active = false;
    g.story.set(0xc850, 0);
    g.story.set(0xc856, 0);
    let x = g.story.actors[0].x;
    g.story.set(0xf000, 1);
    g.story.set(0xf020, 0);
    g.story.moves = vec![(1, x + 32, g.story.actors[0].y)];
    g.story.moving = true;
    for _ in 0..8 {
        g.tick_story();
    }
    assert_eq!(
        g.story.actors[0].x,
        x + 6,
        "a jumping hero must not freeze another actor"
    );
}

#[test]
fn greattree_arrival_hall_cycles_its_lighting_like_the_rom() {
    // $01:$6220 via the per-map table at $01:$6118 (map 8 only).
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.visit_rom_room(8, 5, 4);
    g.story.active = false;
    while g.story.get(0xc850) != 0 {
        g.tick_story();
    }
    let register = |g: &Game| g.story.get(0xc89b);
    let counter = |g: &Game| u16::from_le_bytes([g.story.get(0xc8a6), g.story.get(0xc8a7)]);
    let mut seen = Vec::new();
    for _ in 0..512 {
        g.tick_story();
        let expected =
            [0xd2, 0xd2, 0xd2, 0xd1, 0xc1, 0xc1, 0xc1, 0xd1][usize::from(counter(&g) >> 5) & 7];
        assert_eq!(register(&g), expected, "mode 0 at counter {}", counter(&g));
        if seen.last() != Some(&register(&g)) {
            seen.push(register(&g));
        }
    }
    assert!(seen.contains(&0xc1) && seen.contains(&0xd2), "{seen:x?}");

    g.story.set(0xd9cb, 1);
    let mut fast = std::collections::BTreeSet::new();
    for _ in 0..400 {
        g.tick_story();
        fast.insert(register(&g));
    }
    assert_eq!(
        fast.into_iter().collect::<Vec<_>>(),
        vec![0xc1, 0xd1, 0xd2, 0xe6, 0xe7]
    );

    g.story.set(0xd9cb, 2);
    let held = register(&g);
    for _ in 0..300 {
        g.tick_story();
        assert_eq!(register(&g), held, "mode 2 stops the cycle");
    }

    g.story.set(0xd9cb, 0);
    for _ in 0..200 {
        g.tick_story();
    }
    g.visit_rom_room(9, 15, 0);
    assert_eq!(
        register(&g),
        0xd2,
        "map initialisation restores the palette"
    );
    for _ in 0..300 {
        g.tick_story();
        assert_eq!(register(&g), 0xd2, "only map 8 cycles");
    }
}
