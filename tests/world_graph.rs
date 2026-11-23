//! Every authored exit of every emitted room state against the `$0B:$4B43`
//! records: destinations exist, gate flags are known and spawns are open.
mod common;
use common::*;
use dwm_port::{data::*, game::*};

/// `$0B:$45A8`: screen origins come from ROM0 `$2DE7` (`index % 4 * 10`,
/// `index / 4 * 8`). Bit 7 of the screen byte adds eight pixels to Y, which
/// the port rounds to the next cell.
fn spawn(e: &RomExit) -> (i32, i32) {
    let index = i32::from(e.screen & 15);
    (
        index % 4 * 10 + i32::from(e.spawn_x),
        index / 4 * 8 + i32::from(e.spawn_y) + i32::from(e.screen & 128 != 0),
    )
}

#[test]
fn every_room_exit_leads_to_an_open_cell_of_an_existing_room() {
    let (mut links, mut doors, mut resumes) = (0, 0, 0);
    let mut solid = Vec::new();
    for room in ROM_ROOMS.iter() {
        for s in room.screens.iter() {
            for e in s.exits.iter() {
                let at = format!(
                    "room {} screen {} state {} ({},{})",
                    room.id, s.index, s.state, e.x, e.y
                );
                match e.gate {
                    1 => {
                        assert!(e.destination < GATE_FLOOR_CONFIGS.len(), "{at}");
                        doors += 1;
                    }
                    // `$80`: back to the gate floor the room was entered from.
                    0x80 => resumes += 1,
                    0 => {
                        let dest = ROM_ROOMS
                            .iter()
                            .find(|r| r.id == e.destination)
                            .unwrap_or_else(|| {
                                panic!("{at}: room {} is not emitted", e.destination)
                            });
                        let (x, y) = spawn(e);
                        assert!(
                            x < dest.width && y < dest.height,
                            "{at}: spawn ({x},{y}) outside room {}",
                            dest.id
                        );
                        let screen = dest
                            .screens
                            .iter()
                            .find(|d| d.index == (y / 8 * 4 + x / 10) as usize && d.state == 0)
                            .unwrap_or_else(|| {
                                panic!("{at}: room {} has no spawn screen", dest.id)
                            });
                        if !screen.collision[(y % 8 * 10 + x % 10) as usize] {
                            solid.push((room.id, dest.id, x, y));
                        }
                        links += 1;
                    }
                    g => panic!("{at}: unknown gate flag {g:#x}"),
                }
            }
        }
    }
    assert!(
        links > 600 && doors > 100 && resumes > 10,
        "{links} {doors} {resumes}"
    );
    solid.sort();
    solid.dedup();
    // Both are half-cell (bit 7) spawns into the Great Tree whose rounded cell
    // and the cell above are solid in the cell-sampled collision.
    assert_eq!(solid, [(25, 1, 11, 29), (26, 1, 14, 31)]);
}

#[test]
fn map_66s_loop_ends_in_map_96() {
    // Map `$60`'s screen list at `$0B:$7144` is the tail of map 66's.
    let room = ROM_ROOMS.iter().find(|r| r.id == 96).expect("map 96");
    assert_eq!((room.width, room.height), (10, 8));
    let screen = room.screens.iter().find(|s| s.state == 0).unwrap();
    assert!(screen.exits.iter().all(|e| e.destination == 66));
    assert_eq!(screen.npcs.len(), 2);
}

#[test]
fn map_96_loads_in_the_story_and_survives_a_save() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.visit_rom_room(96, 1, 2);
    for _ in 0..600 {
        g.tick_story();
    }
    assert_eq!(g.rom_room, Some(96));
    assert_eq!(g.scene, Scene::Farm);
    g.save_game();
    assert_eq!(resume(&g).rom_room, Some(96));
}
