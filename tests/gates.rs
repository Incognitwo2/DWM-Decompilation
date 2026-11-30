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
        for seed in 0..40 {
            let (mut g, dir) = new_game();
            // New games share a start state; vary it per try.
            g.rng = dwm_port::rng::Rng::seeded(seed);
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

/// A gate whose authored maze room is entered directly (`$16:$5ED8`).
fn authored_gate_room(room: usize) -> (Game, TestDir) {
    let (mut g, dir) = new_game();
    g.rom_room = Some(4);
    g.enter_gate(1);
    g.story.set(0xc969, 0);
    g.story.set(0xc968, room as u8);
    g.visit_rom_room(room, 15, 11);
    (g, dir)
}

/// A step between two open cells of one screen that are not exits.
fn open_step(g: &Game) -> (i32, i32, i32, i32) {
    let r = ROM_ROOMS.iter().find(|r| Some(r.id) == g.rom_room).unwrap();
    for y in 0..r.height {
        for x in 0..r.width - 1 {
            let exit = |x: i32, y: i32| {
                g.rom_screen(x, y)
                    .is_some_and(|s| s.exits.iter().any(|e| (e.x, e.y) == (x % 10, y % 8)))
            };
            if x % 10 != 9 && g.rom_walkable(x, y) && g.rom_walkable(x + 1, y) && !exit(x + 1, y) {
                return (x, y, 1, 0);
            }
        }
    }
    panic!("no open step");
}

#[test]
fn authored_maze_rooms_drain_the_encounter_counter_unless_repelled() {
    let (mut g, _dir) = authored_gate_room(0x57);
    assert!(g.authored_gate_room());
    let (x, y, dx, dy) = open_step(&g);
    // `$16:$6F34`: $64 times the pool's modifier / 64.
    let code = g.gate_pool().rate_code;
    let drain = 0x64 * i32::from(ENCOUNTER_RATE_MODIFIERS[code]) / 64;
    (g.player_x, g.player_y) = (x, y);
    g.encounter_counter = drain + 7;
    g.move_rom_field(dx, dy);
    assert_eq!(g.encounter_counter, 7);
    assert_eq!(g.scene, Scene::Farm);
    // Repellent (`C93E` bit 1) skips the check.
    g.story.set(0xc93e, 2);
    g.encounter_counter = 0;
    g.move_rom_field(-dx, -dy);
    assert_eq!(g.scene, Scene::Farm);
    assert_eq!(g.encounter_counter, 0);
    g.story.set(0xc93e, 0);
    g.move_rom_field(dx, dy);
    // `$13:$7366` wipes the room first; the battle follows its jingle.
    assert!(g.encounter_wipe.is_some());
    assert_eq!(g.scene, Scene::Farm);
    while g.encounter_wipe.is_some() {
        g.tick_story();
    }
    assert_ne!(g.scene, Scene::Farm);
    assert_eq!(g.gate_field_scene(), Scene::Farm);
    // A battle saved here reloads into the room, not a maze floor.
    g.save_game();
    let loaded = resume(&g);
    assert_eq!(loaded.scene, Scene::Battle);
    assert_eq!(loaded.rom_room, Some(0x57));
    assert_eq!((loaded.player_x, loaded.player_y), (g.player_x, g.player_y));
    // Loading a map clears StepGuard and Repellent (`$01:$4234`).
    g.story.set(0xc93e, 3);
    g.visit_rom_room(0x58, 1, 2);
    assert_eq!(g.story.get(0xc93e), 0);
}

#[test]
fn conveyor_rooms_use_the_lower_drain_and_farm_rooms_none() {
    let (mut g, _dir) = authored_gate_room(0x54);
    let (x, y, dx, dy) = open_step(&g);
    let code = g.gate_pool().rate_code;
    let drain = 0x50 * i32::from(ENCOUNTER_RATE_MODIFIERS[code]) / 64;
    (g.player_x, g.player_y) = (x, y);
    g.encounter_counter = 1000;
    g.move_rom_field(dx, dy);
    if (g.player_x, g.player_y) == (x + dx, y + dy) {
        assert_eq!(g.encounter_counter, 1000 - drain);
    }
    g.visit_rom_room(4, 17, 13);
    assert!(!g.authored_gate_room());
}

#[test]
fn damage_floors_hurt_the_party_unless_step_guarded() {
    let (mut g, _dir) = new_game();
    g.rom_room = Some(4);
    g.enter_gate(1);
    // Terrain 3 takes 5 HP per step ($01:$5E7D).
    g.story.set(0xc968, 3);
    assert_eq!(FLOOR_DAMAGE[3], 5);
    let hp: Vec<i32> = g.party.iter().map(|m| m.hp).collect();
    g.story.set(0xc93e, 1);
    assert!(!g.damage_floor_step(0x0e));
    assert_eq!(g.party.iter().map(|m| m.hp).collect::<Vec<_>>(), hp);
    g.story.set(0xc93e, 0);
    assert!(!g.damage_floor_step(0x0d));
    for m in &mut g.party {
        m.hp = m.hp.max(6);
    }
    let hp: Vec<i32> = g.party.iter().map(|m| m.hp).collect();
    assert!(!g.damage_floor_step(0x0e));
    for (m, before) in g.party.iter().zip(&hp) {
        assert_eq!(m.hp, before - 5);
    }
    // A member it fells is named ($0218); terrains without damage are safe.
    g.party.push(g.party[0].clone());
    g.party[0].hp = 3;
    assert!(g.damage_floor_step(0x0e));
    assert_eq!(g.party[0].hp, 0);
    let name = upper(g.party[0].display_name());
    assert_eq!(g.battle_message, format!("{name} faints."));
    assert_eq!(g.return_scene, Scene::Dungeon);
    dismiss(&mut g);
    g.story.set(0xc968, 0);
    assert!(!g.damage_floor_step(0x0e));
    // With no one standing the dive ends ($021A).
    g.story.set(0xc968, 6);
    for m in &mut g.party {
        m.hp = m.hp.min(4);
    }
    assert!(g.damage_floor_step(0x0e));
    assert!(
        g.battle_message.ends_with("WIPED OUT!"),
        "{}",
        g.battle_message
    );
    assert_eq!(g.return_scene, Scene::Farm);
    assert!(g.party.iter().all(|m| m.hp == 1));
}

#[test]
fn a_mimic_battle_rolls_the_wild_surprise_rounds() {
    // Seeds whose first native word gives `C899 & $1F = $1F` (first strike)
    // or `C89A & $1F = $1F` (ambush) both reach `$50:$5D29`.
    let mut kinds = std::collections::BTreeSet::new();
    for seed in 0..400 {
        let (mut g, _dir) = new_game();
        g.rom_room = Some(4);
        g.enter_gate(1);
        g.story.set(0xd793, 8);
        g.story.set(0xd794, 0xff);
        g.story.set(0xd795, g.player_x as u8);
        g.story.set(0xd796, g.player_y as u8);
        g.story.set(0xd797, 0xff);
        g.floor_items.clear();
        let (dx, dy) = [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .find(|&(dx, dy)| g.walkable(g.player_x + dx, g.player_y + dy))
            .unwrap();
        g.player_x += dx;
        g.player_y += dy;
        g.rng = dwm_port::rng::Rng::seeded(seed);
        g.move_player(-dx, -dy);
        assert_eq!(g.enemy_id, MIMIC_ENEMIES[0]);
        assert!(g.battle_message.starts_with(&MIMIC_TEXT.replace('\n', " ")));
        let text = g.battle_message.to_uppercase();
        kinds.insert(
            if text.contains("SUDDENLY") || text.contains("SURPRISE ATTACK") {
                "ambush"
            } else if g.first_round == 0 {
                "first strike"
            } else {
                "plain"
            },
        );
    }
    assert_eq!(kinds, ["ambush", "first strike", "plain"].into());
}

#[test]
fn conveyor_belts_carry_terry_until_the_belt_ends() {
    let (mut g, _dir) = authored_gate_room(0x54);
    let r = ROM_ROOMS.iter().find(|r| r.id == 0x54).unwrap();
    // A belt cell whose next cell along the belt is open.
    let (x, y, d) = (0..r.height)
        .flat_map(|y| (0..r.width).map(move |x| (x, y)))
        .find_map(|(x, y)| {
            let d = g.conveyor_at(x, y)?;
            (g.rom_walkable(x, y) && g.rom_walkable(x + d.0, y + d.1)).then_some((x, y, d))
        })
        .expect("room $54 has a belt");
    (g.player_x, g.player_y) = (x, y);
    g.reset_walking();
    g.encounter_counter = 30000;
    // 16 frames at 1 px per frame carry Terry one cell without input.
    for _ in 0..16 {
        g.tick_walking(None);
    }
    assert_eq!((g.player_x, g.player_y), (x + d.0, y + d.1));
    // Off a gate room the same tiles do nothing.
    g.story.set(0xc969, 1);
    assert_eq!(g.conveyor_at(x, y), None);
}

#[test]
fn the_coliseum_fights_its_three_teams_in_turn() {
    use dwm_port::{gates::special_room, rng::RomRng};
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.rom_room = Some(35);
    let gate = (1..GATE_FLOOR_CONFIGS.len())
        .find(|&i| FLOOR_TYPE_SELECTION2[GATE_FLOOR_CONFIGS[i].floor_type2][5] != 0)
        .expect("a gate with coliseum rooms");
    g.enter_gate(gate);
    let config = *g.gate_config();
    let seed = (0..=u16::MAX)
        .find(|&s| {
            s >> 8 & 0x10 != 0
                && special_room(
                    &mut RomRng { state: s },
                    config.floor_type2,
                    config.floor_type3,
                )
                .kind
                    == 5
        })
        .unwrap();
    g.dungeon_depth = 2;
    g.set_rom_rng(RomRng { state: seed });
    g.advance_gate_floor();
    assert_eq!(g.rom_room, Some(0x52));
    assert_eq!(g.story.get(0xd9cd), 0);
    let word =
        |g: &Game, at: u16| usize::from(g.story.get(at)) | usize::from(g.story.get(at + 1)) << 8;
    let second = [word(&g, 0xd9d1), word(&g, 0xd9d3), word(&g, 0xd9d5)];
    // Script 0 announces the first match and op $20 starts it.
    let mut shown = String::new();
    for _ in 0..4000 {
        g.tick_story();
        if !g.story.pages.is_empty() {
            shown += &g.story.pages.join(" ");
            g.handle_key(13);
        }
        if g.scene != Scene::Farm {
            break;
        }
    }
    assert!(shown.contains("coliseum"), "{shown}");
    assert_ne!(g.scene, Scene::Farm, "{:?}", g.story.error);
    assert_eq!(g.opponent_count(), 3);
    let first = [word(&g, 0xda03), word(&g, 0xda05), word(&g, 0xda07)];
    assert_eq!((0..3).map(|i| g.opponent(i).id).collect::<Vec<_>>(), first);
    // A win moves to the second match and reloads the room.
    for i in 0..3 {
        g.set_who_hp(dwm_port::skill_effects::Who::Enemy(i), 0);
    }
    let mut text = String::new();
    g.complete_win(&mut text);
    assert_eq!(g.story.get(0xd9cd), 1);
    assert_eq!(
        [word(&g, 0xda03), word(&g, 0xda05), word(&g, 0xda07)],
        second
    );
    let species = ENEMIES[second[0]].species_id + 0x10;
    assert_eq!(
        (g.story.get(0xd7ca), g.story.get(0xd7cb)),
        (species as u8, 1)
    );
    assert_eq!(g.rom_room, Some(0x52));
    assert_eq!(g.return_scene, Scene::Farm);
    for _ in 0..2000 {
        if g.scene != Scene::Message {
            break;
        }
        g.tick_story();
        g.handle_key(13);
    }
    assert_eq!(g.scene, Scene::Farm, "{}", g.battle_message);
    let mut shown = String::new();
    for _ in 0..4000 {
        g.tick_story();
        if !g.story.pages.is_empty() {
            shown += &g.story.pages.join(" ");
            g.handle_key(13);
        }
        if g.scene != Scene::Farm {
            break;
        }
    }
    assert!(shown.contains("second"), "{shown}");
    assert_eq!(g.opponent(0).id, second[0]);
    // Two more ends of battle finish the run (`D9CD` = 3).
    g.coliseum_battle_end(true);
    g.coliseum_battle_end(true);
    assert_eq!(g.story.get(0xd9cd), 3);
    assert_eq!(g.story.get(0xd7cb), 0);
}

#[test]
fn the_forest_leads_through_rooms_97_to_100_to_the_stairs() {
    let (mut g, _dir) = authored_gate_room(0x53);
    assert!(ROM_ROOMS.iter().any(|r| r.id == 100));
    // Walk onto an exit cell from inside the screen.
    let take = |g: &mut Game, x: i32, y: i32| {
        let (dx, dy) = if y == 0 {
            (0, -1)
        } else if y == 7 {
            (0, 1)
        } else if x == 0 {
            (-1, 0)
        } else {
            (1, 0)
        };
        (g.player_x, g.player_y) = (x - dx, y - dy);
        g.encounter_counter = 30000;
        g.move_rom_field(dx, dy);
    };
    // `$53` (1, 0) → 97, (1, 0) → 98; 98's (8, 0) returns to 97, and the
    // (9, 3) exit leads back out to the entrance.
    take(&mut g, 1, 0);
    assert_eq!((g.rom_room, g.player_x, g.player_y), (Some(97), 1, 7));
    assert_eq!(g.story.get(0xc968), 97);
    assert!(g.authored_gate_room());
    take(&mut g, 1, 0);
    assert_eq!(g.rom_room, Some(98));
    take(&mut g, 9, 3);
    assert_eq!(g.rom_room, Some(0x53));
    // `$53` (8, 0) → 99, (4, 0) → 100, whose (4, 4) stairs continue the dive.
    take(&mut g, 8, 0);
    assert_eq!(g.rom_room, Some(99));
    take(&mut g, 4, 0);
    assert_eq!((g.rom_room, g.player_x, g.player_y), (Some(100), 4, 7));
    let depth = g.dungeon_depth;
    (g.player_x, g.player_y) = (4, 5);
    g.move_rom_field(0, -1);
    assert_eq!(g.scene, Scene::Dungeon);
    assert_eq!(g.dungeon_depth, depth + 1);
}

#[test]
fn the_forest_rooms_load_in_the_story_without_scripts() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.rom_room = Some(35);
    g.enter_gate(1);
    g.story.set(0xc969, 0);
    g.visit_rom_room(0x53, 4, 6);
    settle(&mut g);
    (g.player_x, g.player_y) = (1, 1);
    g.story.hero.x = 16;
    g.story.hero.y = 16;
    g.encounter_counter = 30000;
    g.move_rom_field(0, -1);
    settle(&mut g);
    assert_eq!(g.rom_room, Some(97), "{:?}", g.story.error);
    assert_eq!((g.player_x, g.player_y), (1, 7));
    assert!(g.story.error.is_none(), "{:?}", g.story.error);
}

#[test]
fn gate_bosses_are_the_fights_their_rooms_start_and_join_through_the_swap_table() {
    use dwm_port::gates::join_swap;
    for b in GATE_BOSS_ENCOUNTERS.iter() {
        assert_eq!(join_swap(b.fight_eid), b.join_eid);
    }
    // Map 71 fights Hargon and Sidoh, so the later gates' bosses are
    // Baramos ($CF) onward, not the next $4897 row.
    assert_eq!(GATE_BOSS_ENCOUNTERS[23].fight_eid, 0xcb);
    assert_eq!(GATE_BOSS_ENCOUNTERS[24].fight_eid, 0xcf);
    assert_eq!(GATE_BOSS_ENCOUNTERS[30].fight_eid, 0xdb);
    // Gate 17's boss waits behind one of map 64's doors (map 65).
    assert_eq!(GATE_BOSS_ENCOUNTERS[17].fight_eid, 0x99);
    assert_eq!(join_swap(0xcd), 0xce);
    // Gate 16's $5B formation: the Servant ($95) is the one that joins.
    let (mut g, _dir) = new_game();
    g.story.set(0xc935, 16);
    g.start_formation(&[0x97, 0x95, 0x98]);
    assert_eq!(g.boss_join_eid(), 0x96);
    g.start_formation(&[0xcd]);
    assert_eq!(g.boss_join_eid(), 0xce);
}

#[test]
fn every_gate_but_the_last_has_a_travelers_gate_door_in_some_room_state() {
    // $0B:$4B43 screen-state exits with gate flag 1. Gates 8, 14, 28 and 29
    // open in later states (maps 24, 7 and 2); gate 31 is entered by script.
    let mut doors: Vec<Vec<(usize, u8)>> = vec![Vec::new(); GATE_FLOOR_CONFIGS.len()];
    for room in ROM_ROOMS.iter() {
        for s in room.screens.iter() {
            for e in s.exits.iter().filter(|e| e.gate == 1) {
                doors[e.destination].push((room.id, s.state));
            }
        }
    }
    for (gate, d) in doors.iter().enumerate() {
        assert_eq!(d.is_empty(), gate == 31, "gate {gate}: {d:?}");
    }
    assert!(doors[8].iter().all(|&(m, st)| m == 24 && st >= 1));
    assert!(doors[28].iter().all(|&(m, st)| m == 2 && st >= 5));
    assert!(doors[29].iter().all(|&(m, st)| m == 7 && st >= 4));
}

#[test]
fn only_the_gates_own_boss_fight_joins_after_a_scripted_boss_win() {
    use dwm_port::story::GATE_BOSS_FIGHT;
    for (gate, eid, flagged) in [(23u8, 0xcd, false), (0, 0x0b, true)] {
        let (mut g, _dir) = new_game();
        g.story.enabled = true;
        g.story.set(0xc935, gate);
        g.start_battle(Some(eid), true);
        g.story.services = true;
        g.story.set(GATE_BOSS_FIGHT, u8::from(flagged));
        let mut result = String::new();
        g.complete_win(&mut result);
        assert_eq!(
            g.pending_join.is_some(),
            flagged,
            "gate {gate} fight {eid:#x}"
        );
        assert!(!g.boss_encounter);
        assert_eq!(g.story.get(GATE_BOSS_FIGHT), 0);
    }
}

#[test]
fn map_loads_pick_music_as_01_432d_does() {
    let (mut g, _dir) = new_game();
    g.enter_gate(1);
    let config = GATE_FLOOR_CONFIGS[1];
    // An ordinary maze floor plays the gate theme.
    assert_eq!(g.story.get(0xc8b5), 0x34);
    // The floor before the boss plays the boss map's own entry.
    g.dungeon_depth = config.last_floor as i32 - 1;
    g.select_gate_floor();
    assert_eq!(g.story.get(0xc8b5), ROM_ROOM_MUSIC[config.boss_map_type]);
    // Gate rooms from $50 up (but the coliseum and $5D-$60) keep the gate
    // music; others play their table entry.
    g.dungeon_depth = 2;
    g.select_gate_floor();
    assert_eq!(g.rom_map_music(false, 0x53), 0x34);
    assert_eq!(g.rom_map_music(false, 0x61), 0x34);
    assert_eq!(g.rom_map_music(false, 0x52), ROM_ROOM_MUSIC[0x52]);
    assert_eq!(g.rom_map_music(false, 0x5d), ROM_ROOM_MUSIC[0x5d]);
    assert_eq!(g.rom_map_music(false, 4), ROM_ROOM_MUSIC[4]);
}

#[test]
fn a_gate_encounter_leaves_the_camera_on_the_hero_screen() {
    // The encounter's opening message returns to the battle; tracking the
    // field there read the town hero at (0, 0) and scrolled the view away.
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.rom_room = Some(35);
    g.enter_gate(0);
    let dirs = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    let (mut d, mut frames) = (0, 0);
    while g.scene == Scene::Dungeon {
        let before = (g.player_x, g.player_y);
        for _ in 0..16 {
            g.tick_walking(Some(dirs[d]));
            g.tick_story();
            frames += 1;
        }
        if (g.player_x, g.player_y) == before {
            d = (d + 1) % 4;
        }
        assert!(frames < 20_000, "no encounter");
    }
    let camera = g.camera_position();
    for _ in 0..200 {
        g.tick_story();
        assert!(!g.camera_scrolling(), "{:?}", g.scene);
    }
    assert_eq!(g.camera_position(), camera);
    let (hx, hy) = (g.player_x * 16, g.player_y * 16);
    assert!((camera.0..camera.0 + 160).contains(&hx) && (camera.1..camera.1 + 128).contains(&hy));
}

#[test]
fn a_walking_encounter_wipes_the_field_under_the_jingle_before_the_battle() {
    let (mut g, _dir) = authored_gate_room(0x57);
    let (x, y, dx, dy) = open_step(&g);
    (g.player_x, g.player_y) = (x, y);
    g.encounter_counter = 0;
    g.audio_events.clear();
    g.move_rom_field(dx, dy);
    // `$13:$7370`: jingle `$4D` in authored room `$57`; the battle music
    // and screen wait.
    assert_eq!(g.audio_events, [dwm_port::audio::AudioEvent::Music(0x4d)]);
    let jingle = u32::from(ROM_JINGLE_FRAMES[0x4d]);
    let mut frames = 0;
    while g.encounter_wipe.is_some() {
        assert_eq!(g.scene, Scene::Farm);
        g.handle_key(13);
        g.tick_story();
        frames += 1;
    }
    assert_eq!(frames, jingle + 1);
    assert!(matches!(g.scene, Scene::Message | Scene::Battle));
    assert!(
        g.audio_events
            .contains(&dwm_port::audio::AudioEvent::Music(0x27))
    );
}

#[test]
fn story_battles_fade_through_white_on_the_way_in_and_out() {
    let (mut g, _dir) = authored_gate_room(0x57);
    g.story.enabled = true;
    let (x, y, dx, dy) = open_step(&g);
    (g.player_x, g.player_y) = (x, y);
    g.encounter_counter = 0;
    g.move_rom_field(dx, dy);
    // `$13:$7402` fades the wiped screen to white; `$51:$4033` fades the
    // battle in from it.
    let mut white = false;
    while g.encounter_wipe.is_some() {
        g.tick_story();
        white |= g.story.get(0xc856) == 31;
    }
    assert!(white);
    assert_ne!(g.scene, Scene::Farm);
    assert_eq!(g.story.get(0xc850), 0xfc);
    while g.story.get(0xc850) != 0 {
        g.tick_story();
    }
    // The last battle message: `$50:$6418` fades to white, then field
    // mode fades the room in (`$01:$404E`).
    g.battle_message = "THE BATTLE IS OVER.".into();
    g.message_page = 0;
    g.scene = Scene::Message;
    g.return_scene = Scene::Farm;
    g.handle_key(13);
    assert_eq!(g.scene, Scene::Message);
    assert_eq!(g.story.get(0xc850), 4);
    let mut frames = 0;
    while g.scene == Scene::Message {
        g.handle_key(13);
        g.tick_story();
        frames += 1;
        assert!(frames < 100);
    }
    assert_eq!(g.scene, Scene::Farm);
    assert_eq!(g.story.get(0xc850), 0xfc);
    assert!(g.story.get(0xc856) > 20);
    assert_eq!(g.story.get(dwm_port::story::BATTLE_SCREEN), 0);
}

#[test]
fn a_gate_npc_talks_through_the_field_window() {
    use dwm_port::text_window::WindowRows;
    let (mut g, _dir) = gate_npc_floor();
    let npc = g.gate_npc().unwrap();
    let (x, y) = (npc.x >> 4, npc.y >> 4);
    let (dx, dy) = [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .into_iter()
        .find(|&(dx, dy)| g.walkable(x + dx, y + dy))
        .unwrap();
    (g.player_x, g.player_y, g.player_facing) = (x + dx, y + dy, (-dx, -dy));
    g.interact();
    assert!(g.gate_script_running());
    // A maze floor is field mode too: the first text opens the five-row
    // window over states 0-10 (`$06:$67B5`) before it prints.
    let mut rows = vec![];
    for _ in 0..40 {
        g.tick_walking(None);
        g.tick_story();
        assert_eq!(g.scene, Scene::Dungeon);
        rows.push(g.text_window_rows());
        if g.text_window_ready() && !g.story.pages.is_empty() {
            break;
        }
    }
    assert!(g.text_window_open());
    assert!(rows.contains(&WindowRows::Middle));
    assert!(rows.contains(&WindowRows::Inner));
    assert_eq!(rows.last(), Some(&WindowRows::Full));
    assert!(rows.len() >= 10, "{rows:?}");
}
