mod common;
use common::*;
use dwm_port::{data::*, game::*, input::*};
fn settle(g: &mut Game) {
    for _ in 0..10000 {
        g.tick_story();
        if !g.story.pages.is_empty() {
            g.handle_key(13);
        }
        if !g.story.active
            && g.story.pages.is_empty()
            && g.story.get(0xc850) == 0
            && !g.camera_scrolling()
        {
            return;
        }
    }
    panic!("stalled gate event {:?}", g.story.error);
}
#[test]
fn every_gate_uses_its_floor_count_terrain_pool_and_authored_boss_entrance() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    for (gate, &base) in ROM_GATE_ENCOUNTER_BASES.iter().enumerate() {
        g.rom_room = Some(35);
        g.enter_gate(gate);
        assert_eq!(g.active_gate(), gate);
        assert_eq!(g.scene, Scene::Dungeon);
        assert_eq!(g.dungeon_depth, 1);
        assert_eq!(g.story.get(0xc939), 0);
        assert!(g.floor_terrain() < 16);
        let pool = g.gate_pool_index();
        assert_eq!(pool, usize::from(base));
        assert!(g.walkable(g.player_x, g.player_y));
        let config = *g.gate_config();
        g.dungeon_depth = config.last_floor as i32 - 1;
        g.advance_gate_floor();
        assert_eq!(g.rom_room, Some(config.boss_map_type));
        assert_eq!(
            (g.player_x, g.player_y),
            (config.boss_x as i32, config.boss_y as i32)
        );
        assert_eq!(g.scene, Scene::Farm);
        g.story.active = false;
        g.story.pages.clear();
    }
}
#[test]
fn a_second_portal_enters_its_own_gate_through_the_original_room_exit() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.visit_rom_room(36, 3, 2);
    g.story.active = false;
    g.story.set(0xc850, 0);
    g.story.set(0xc856, 0);
    let mut held = HeldMovement::default();
    held.key_down(&mut g, LEFT);
    for _ in 0..100 {
        g.tick_walking(held.direction());
        g.tick_story();
        if g.scene == Scene::Dungeon {
            break;
        }
    }
    assert_eq!(g.scene, Scene::Dungeon);
    assert_eq!(g.active_gate(), 1);
    assert_ne!(g.gate_pool().enemy_ids, ENCOUNTER_POOLS[0].enemy_ids);
    g.save_game();
    let loaded = resume(&g);
    assert_eq!(loaded.active_gate(), 1);
    assert_eq!(loaded.floor_terrain(), g.floor_terrain());
    assert_eq!(loaded.gate_pool_index(), g.gate_pool_index());
}
#[test]
fn dragon_boss_keeps_its_encounter_recruit_and_continuation() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.story.set(0xc935, 1);
    for flag in [1, 2, 7, 8, 9] {
        g.story.set_flag(flag, true);
    }
    g.story.name = "Terry".into();
    g.visit_rom_room(49, 8, 4);
    settle(&mut g);
    for _ in 0..2 {
        g.player_facing = (0, -1);
        g.interact();
        settle(&mut g);
    }
    assert!(
        g.story.flag(0xb6),
        "the princess's original carry dialogue must finish"
    );
    g.player_x = 4;
    g.player_y = 3;
    g.refresh_story_actors();
    g.reset_walking();
    g.player_facing = (0, -1);
    g.interact();
    for _ in 0..10000 {
        g.tick_story();
        if !g.story.pages.is_empty() {
            g.handle_key(13);
        }
        if g.scene == Scene::Battle {
            break;
        }
        if g.scene == Scene::Message && g.return_scene == Scene::Battle {
            g.handle_key(13);
        }
    }
    assert_eq!(g.scene, Scene::Battle);
    assert_eq!(g.enemy_id, 31);
    assert!(g.boss_encounter);
    g.enemy_hp = 0;
    let mut result = String::new();
    g.complete_win(&mut result);
    while g.pending_join.is_some() {
        g.answer_join(true);
    }
    assert!(
        g.party
            .iter()
            .chain(&g.reserve)
            .any(|m| m.species == ENEMIES[484].species_id)
    );
    assert!(
        !g.party
            .iter()
            .chain(&g.reserve)
            .any(|m| m.nickname == "Hale")
    );
    g.battle_message = result;
    dismiss(&mut g);
    settle(&mut g);
    assert!(g.story.error.is_none(), "{:?}", g.story.error);
    assert_eq!(g.rom_room, Some(0));
}
#[test]
fn nonstory_gate_progress_uses_extended_saves_without_starting_the_intro() {
    let (mut g, _dir) = new_game();
    g.rom_room = Some(4);
    g.enter_gate(2);
    assert!(!g.story.enabled);
    let text = g.encode_save();
    assert!(text.starts_with("DWM_NATIVE_SAVE_15\n"));
    g.save_game();
    let loaded = resume(&g);
    assert!(!loaded.story.enabled);
    assert_eq!(loaded.active_gate(), 2);
    assert_eq!(loaded.floor_terrain(), g.floor_terrain());
    assert_eq!(loaded.scene, Scene::Dungeon);
}
#[test]
fn special_rooms_open_their_chests_and_continue_the_dive() {
    use dwm_port::{gates::special_room, rng::RomRng};
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.rom_room = Some(35);
    let gate = (1..GATE_FLOOR_CONFIGS.len())
        .find(|&i| FLOOR_TYPE_SELECTION2[GATE_FLOOR_CONFIGS[i].floor_type2][0] != 0)
        .unwrap();
    g.enter_gate(gate);
    // Floor 3 (index 2) with C899 bit 4 set and a treasure room chosen.
    let config = *g.gate_config();
    let seed = (0..=u16::MAX)
        .find(|&s| {
            let mut r = RomRng { state: s };
            s >> 8 & 0x10 != 0
                && special_room(&mut r, config.floor_type2, config.floor_type3).kind == 0
        })
        .unwrap();
    let room = special_room(
        &mut RomRng { state: seed },
        config.floor_type2,
        config.floor_type3,
    );
    g.dungeon_depth = 2;
    g.set_rom_rng(RomRng { state: seed });
    g.advance_gate_floor();
    assert_eq!(g.rom_room, Some(room.map));
    assert_eq!((g.player_x, g.player_y), (room.x, room.y));
    assert_eq!(g.story.get(0xc969), 0);
    assert_eq!(g.story.get(0xc926), 0xff);
    let chests = room.chests.unwrap();
    assert_eq!(
        (0..8).map(|i| g.story.get(0xd9cf + i)).collect::<Vec<_>>(),
        chests.to_vec()
    );
    // Open the first chest spot through its authored script.
    let spot = ROM_ROOMS.iter().find(|r| r.id == room.map).unwrap().screens[0].spots[0];
    (g.player_x, g.player_y, g.player_facing) = (spot.x, spot.y + 1, (0, -1));
    let bag = g.bag.len();
    g.interact();
    let mut shown = String::new();
    for _ in 0..2000 {
        g.tick_story();
        if !g.story.pages.is_empty() {
            shown += &g.story.pages.join(" ");
            g.handle_key(13);
        }
        if !g.story.active && g.story.pages.is_empty() {
            break;
        }
    }
    assert!(
        shown.contains(ITEMS[usize::from(chests[0])].name),
        "{shown}"
    );
    assert_eq!(g.bag.len(), bag + 1, "{:?}", g.story.error);
    assert_eq!(g.story.get(0xd9cf), 0);
    assert_eq!(*g.bag.last().unwrap(), usize::from(chests[0]));
    g.save_game();
    let loaded = resume(&g);
    assert_eq!(loaded.rom_room, Some(room.map));
    // The room's $80 exit is a staircase to the next maze floor.
    let exit = ROM_ROOMS.iter().find(|r| r.id == room.map).unwrap().screens[0].exits[0];
    assert_eq!(exit.gate, 0x80);
    g.resume_gate_dive();
    assert_eq!(g.scene, Scene::Dungeon);
    assert_eq!(g.dungeon_depth, 4);
    assert!(g.walkable(g.player_x, g.player_y));
}

#[test]
fn exploring_every_screen_of_a_floor_sets_the_exploration_code() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.rom_room = Some(35);
    g.enter_gate(1);
    assert_eq!(g.story.get(0xc969), 1);
    let used: Vec<i32> = (0..16)
        .filter(|&i| g.story.get(0xc940 + i as u16) & 0xf0 != 0xf0)
        .collect();
    assert!(used.iter().any(|&i| g.story.get(0xc950 + i as u16) == 1));
    g.story.set(0xc92d, 0);
    for &i in &used[1..] {
        g.mark_screen_explored(i % 4 * 10 + 3, i / 4 * 8 + 3);
    }
    g.mark_screen_explored(used[0] % 4 * 10, used[0] / 4 * 8);
    g.note_floor_exploration();
    let want = match used.len() {
        16 => 5,
        2 => 6,
        _ => 0,
    };
    assert_eq!(g.story.get(0xc92d), want, "{} screens", used.len());
}

#[test]
fn an_empty_floor_object_is_a_mimic_battle() {
    let mut found = None;
    for gate in 1..GATE_FLOOR_CONFIGS.len() {
        for _ in 0..40 {
            let (mut g, dir) = new_game();
            g.story.enabled = true;
            g.rom_room = Some(35);
            g.story.set(0xcab4, 2);
            g.enter_gate(gate);
            let mimic = g.floor_objects().into_iter().find(|r| r[1] == 0xff);
            if let Some(r) = mimic {
                found = Some((g, dir, r));
                break;
            }
        }
        if found.is_some() {
            break;
        }
    }
    let (mut g, _dir, r) = found.expect("no floor rolled a Mimic object");
    let (x, y) = (i32::from(r[2]), i32::from(r[3]));
    let (dx, dy) = [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|&(dx, dy)| g.walkable(x + dx, y + dy))
        .unwrap();
    g.player_x = x + dx;
    g.player_y = y + dy;
    g.move_player(-dx, -dy);
    assert_eq!((g.player_x, g.player_y), (x, y));
    assert_eq!(g.enemy_id, MIMIC_ENEMIES[2]);
    assert_eq!(g.scene, Scene::Message);
    assert_eq!(g.return_scene, Scene::Battle);
    assert!(g.battle_message.starts_with(&MIMIC_TEXT.replace('\n', " ")));
    let at = g
        .floor_objects()
        .iter()
        .position(|o| o[2..] == r[2..])
        .unwrap();
    assert_ne!(g.floor_objects()[at][0] & 0x80, 0);
}

fn gate_npc_floor() -> (Game, TestDir) {
    let (mut g, dir) = new_game();
    g.story.enabled = true;
    g.rom_room = Some(35);
    g.enter_gate(1);
    // Floor 1's keep rule drops the NPC (C92D = 0), so place kind 0 (the
    // GreatTree-rival master, map $70 script 1) beside Terry.
    let (px, py) = (g.player_x, g.player_y);
    let (x, y) = [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .map(|(dx, dy)| (px + dx, py + dy))
        .find(|&(x, y)| g.walkable(x, y) && x / 10 == px / 10 && y / 8 == py / 8)
        .unwrap();
    let [x0, x1] = ((x * 16 + 8) as u16).to_le_bytes();
    let [y0, y1] = ((y * 16 + 8) as u16).to_le_bytes();
    for (at, v) in [
        (0xc926, (py / 8 * 4 + px / 10) as u8),
        (0xc92b, 0),
        (0xc927, x0),
        (0xc928, x1),
        (0xc929, y0),
        (0xc92a, y1),
    ] {
        g.story.set(at, v);
    }
    g.spawn_gate_npc();
    assert!(g.gate_npc().is_some());
    (g, dir)
}

/// Faces the NPC from a free neighbouring cell and talks until a battle opens.
fn challenge_master(g: &mut Game) -> String {
    let npc = g.gate_npc().unwrap();
    let (x, y) = (npc.x >> 4, npc.y >> 4);
    let (dx, dy) = [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|&(dx, dy)| g.walkable(x + dx, y + dy))
        .unwrap();
    (g.player_x, g.player_y, g.player_facing) = (x + dx, y + dy, (-dx, -dy));
    g.interact();
    assert!(g.gate_script_running());
    run_gate_script(g, |g| g.scene == Scene::Battle)
}

fn run_gate_script(g: &mut Game, done: impl Fn(&Game) -> bool) -> String {
    let mut shown = String::new();
    for _ in 0..20000 {
        if done(g) {
            return shown;
        }
        if !g.story.pages.is_empty() {
            shown += &g.story.pages.join(" ");
            shown.push(' ');
            g.story.pages.clear();
        } else if g.scene == Scene::Message {
            g.handle_key(13);
        }
        g.tick_walking(None);
        g.tick_story();
    }
    panic!("gate script stalled: {:?} {shown}", g.story.error);
}

#[test]
fn wandering_masters_fight_and_settle_by_their_scripts() {
    let (mut g, _dir) = gate_npc_floor();
    let level_sum: i32 = g.party.iter().map(|m| m.level).sum();
    let base = MASTER_TEAM_BASES[((level_sum + 1) / 20).min(7) as usize];
    let intro = challenge_master(&mut g);
    assert!(intro.contains("mercy"), "{intro}");
    assert_eq!(g.opponent_count(), 3);
    for i in 0..3 {
        assert!((base..base + 16).contains(&g.opponent(i).id));
    }
    assert_eq!(g.story.get(0xda09), 2);
    let bag = g.bag.len();
    for i in 0..3 {
        g.select_opponent(i);
        g.enemy_hp = 0;
        let mut result = String::new();
        g.complete_win(&mut result);
        g.battle_message = result;
    }
    assert!(g.party.len() == 1, "a master win offers no join");
    let after = run_gate_script(&mut g, |g| !g.story.active && g.scene == Scene::Dungeon);
    assert!(
        after.contains("training") && after.contains("WarpWing"),
        "{after}"
    );
    // Script 1 gives a WarpWing ($2A) and then event $54's random item.
    assert_eq!(g.bag.len(), bag + 2);
    assert!(
        after.contains(ITEMS[*g.bag.last().unwrap()].name),
        "{after}"
    );
    assert!(g.gate_npc().is_none(), "the master vanishes");

    // A loss is no game over: the script takes a bag item and a tenth of the gold.
    let (mut g, _dir) = gate_npc_floor();
    g.set_gold(1000);
    g.bag.push(1);
    let depth = g.dungeon_depth;
    challenge_master(&mut g);
    g.save_game();
    let mut g = resume(&g);
    assert!(g.master_battle(), "a saved master battle keeps its script");
    for m in &mut g.party {
        m.ailments.set(Ailments::PARALYZED);
    }
    let mut result = String::new();
    assert!(g.paralysis_defeat(&mut result));
    g.battle_message = result;
    assert_eq!(g.story.get(0xdb55), 1);
    let after = run_gate_script(&mut g, |g| !g.story.active && g.scene == Scene::Dungeon);
    assert!(after.contains("taken away"), "{after}");
    assert_eq!(g.gold(), 900);
    assert!(g.bag.is_empty() || g.bag.len() == 1 && g.bag[0] == 0x1d);
    assert_eq!(g.dungeon_depth, depth);
    assert!(g.party[0].hp > 0);
}
