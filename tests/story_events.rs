//! Event commands that were missing or miscounted, run through real scripts.
mod common;
use common::opening_route::settle;
use common::*;
use dwm_port::{breeding, game::*};

fn monster(species: usize, skills: &[usize]) -> PartyMonster {
    let mut m = PartyMonster::from_enemy(1);
    m.species = species;
    m.learned_skills = [255; 8];
    m.learned_skills[..skills.len()].copy_from_slice(skills);
    m
}

#[test]
fn attribute_patches_consume_their_pointer_and_finish_the_throne_room_scene() {
    // Map 4 script 0 on screen 6 alternates `$61`/`$24` patches; reading the
    // `$61` pointer as text used to stop the scene with the hero hidden.
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.visit_rom_room(4, 24, 12);
    settle(&mut g);
    assert_eq!(g.story.screen, 6);
    g.story.set(0xd9e2, 1);
    g.start_rom_script(0);
    settle(&mut g);
    assert!(g.story.error.is_none(), "{:?}", g.story.error);
    assert_eq!(g.story.get(0xd9e2), 0);
    assert!(!g.story.hero.hidden);
    assert!(g.story.memory.range(0xe200..0xe400).next().is_some());
    assert!(g.story.memory.range(0xe200..0xe400).all(|(_, &v)| v < 16));
}

#[test]
fn five_straight_rock_paper_scissors_wins_reveal_the_stairs() {
    // Map 7 scripts 3-5 are the three panels; `$2E` reads Goopi's fixed hand
    // for the round from `$04:$620D`. Some panel wins every round.
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.visit_rom_room(7, 5, 5);
    settle(&mut g);
    let mut picks = vec![];
    for round in 1..=5u8 {
        let winner = (3..=5).find(|&panel| {
            g.story.set(0xd9df, round);
            g.start_rom_script(panel);
            settle(&mut g);
            assert!(g.story.error.is_none(), "{:?}", g.story.error);
            g.story.get(0xd9df) == round + 1 || g.story.flag(0x0e)
        });
        picks.push(winner.expect("a winning panel"));
    }
    assert!(g.story.flag(0x0e), "{picks:?}");
    assert_eq!(g.story.get(0xd94c), 1);
    assert_eq!(g.story.get(0xd9df), 0);
    assert!(g.story.memory.range(0xe200..0xe400).next().is_some());
}

#[test]
fn a_fire_monster_can_be_handed_over_to_light_the_bonfire() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.visit_rom_room(2, 5, 5);
    settle(&mut g);
    g.party = vec![monster(0, &[]), monster(1, &[0x44])];
    g.story.set_flag(0x37, true);
    g.start_rom_script(22);
    settle(&mut g);
    assert!(g.story.error.is_none(), "{:?}", g.story.error);
    assert_eq!(g.party.len(), 1);
    assert_eq!(g.party[0].species, 0);
}

#[test]
fn a_finished_coliseum_run_pays_its_reward_and_draws_three_new_teams() {
    // Map 82 script 0 with `D9CD` = 3: `$5D` pays `D9D0`, then `$5C`
    // draws the next teams and reward; accepting warps back for a rerun.
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.visit_rom_room(0x52, 4, 4);
    g.story.set(0xd9cd, 3);
    g.story.set(0xd9cf, 1);
    g.story.set(0xd9d0, 0x15);
    g.bag.clear();
    g.party[0].level = 30;
    g.start_rom_script(0);
    let mut shown = String::new();
    for _ in 0..4000 {
        assert!(g.story.error.is_none(), "{:?}", g.story.error);
        if !g.story.pages.is_empty() {
            shown += &g.story.pages.join(" ");
            g.handle_key(13);
        }
        if g.scene != Scene::Farm || shown.contains("again") && g.story.pages.is_empty() {
            break;
        }
        g.tick_story();
    }
    assert!(shown.contains("reward"), "{shown}");
    assert_eq!(g.bag, vec![0x15]);
    assert_eq!(g.story.get(0xd9cf), 2);
    assert_eq!(g.story.get(0xd9cd), 0);
    assert_ne!(g.story.get(0xd9d0), 0);
    // Level 30 is the `$69` band: ids `$69`-`$7A`.
    let word = |at: u16| u16::from_le_bytes([g.story.get(at), g.story.get(at + 1)]);
    for at in [0xd9d1, 0xd9d3, 0xd9d5, 0xd9d9, 0xda03, 0xda07] {
        assert!((0x69..0x69 + 0x12).contains(&word(at)), "{at:04X}");
    }
}

#[test]
fn the_epilogue_sets_the_party_aside_and_event_45_brings_it_back() {
    // `$02:$5DC4` copies the party to `CAB9` before the throne room; map 0
    // script 0 restores it with `$45` (`$0C:$4520`) and then reads the
    // count (`$4524`).
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.visit_rom_room(4, 15, 3);
    g.party = vec![monster(3, &[]), monster(7, &[])];
    let reserve = g.reserve.len();
    g.stash_party();
    assert!(g.party.is_empty());
    assert_eq!(g.reserve.len(), reserve + 2);
    assert_eq!(g.story.get(0xcab9), 2);
    g.save_game();
    let mut g = resume(&g);
    g.story.active = true;
    g.story.bank = 0x0c;
    g.story.pc = 0x4520;
    g.run_story_word().unwrap();
    assert_eq!(
        g.party.iter().map(|m| m.species).collect::<Vec<_>>(),
        [3, 7]
    );
    assert_eq!(g.reserve.len(), reserve);
}

#[test]
fn the_starry_night_narration_blanks_the_field_until_event_63() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.story.active = true;
    g.story.bank = 0x0c;
    g.story.pc = 0x4d04;
    g.run_story_word().unwrap();
    assert_eq!(g.story.get(dwm_port::story::BG_BLANK), 1);
    g.story.pc = 0x4d1c;
    g.run_story_word().unwrap();
    assert_eq!(g.story.get(dwm_port::story::BG_BLANK), 0);
}

#[test]
fn boss_fight_commands_mark_da09_and_only_the_gate_boss_runs_the_join() {
    // $5A (`$04:$6D56`) and $5B (`$6D84`) write `DA09 = 3`; $05 writes 1.
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.visit_rom_room(65, 5, 5);
    settle(&mut g);
    let at = |op: u8| {
        dwm_port::data::ROM_SCRIPTS
            .iter()
            .find_map(|s| {
                let bank = dwm_port::data::ROM_SCRIPT_BANKS[s.bank - 12];
                (s.pc..0x7ffe)
                    .step_by(2)
                    .find(|&pc| {
                        let i = usize::from(pc - 0x4000);
                        bank.get(i..i + 2) == Some(&[op, 0xff][..])
                    })
                    .map(|pc| (s.bank, pc))
            })
            .unwrap()
    };
    for (op, da09) in [(0x5a, 3), (0x05, 1)] {
        let (bank, pc) = at(op);
        g.scene = Scene::Farm;
        g.story.active = true;
        g.story.bank = bank;
        g.story.pc = pc;
        g.run_story_word().unwrap();
        assert_eq!(g.story.get(0xda09), da09, "{op:02X}");
        assert_eq!(g.scripted_boss_fight(), da09 == 3);
        // Outside the gate boss room: boss rules, but no boss join.
        assert_eq!(g.boss_encounter, da09 == 3, "boss rules for {op:02X}");
        assert_eq!(g.story.get(dwm_port::story::GATE_BOSS_FIGHT), 0);
    }
}

#[test]
fn window_placement_commands_last_until_the_window_closes() {
    // Map 9 script 11 `$6238`: `$3C` then the receptionist's text.
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.story.active = true;
    g.story.bank = 0x0d;
    g.story.pc = 0x6238;
    g.run_story_word().unwrap();
    assert_eq!(g.story.get(0xd8d8), 1);
    g.run_story_word().unwrap();
    assert_eq!(g.story.forced_window_top(), Some(false));
    assert_eq!(g.story.get(0xd8d8), 0);
    g.story.pages.clear();
    g.story_say(0x1c8);
    assert_eq!(g.story.forced_window_top(), Some(false));
    g.story.pc = 0x5d82; // map 9 script 0: `$06`
    g.run_story_word().unwrap();
    assert_eq!(g.story.forced_window_top(), None);
}

/// Runs map 22's `$04 $A $720` (Medal Man, `$0D:$68CA`) to the end of the
/// script, returning every text shown.
fn visit_medal_man(g: &mut Game) -> Vec<String> {
    g.scene = Scene::Farm;
    g.story.active = true;
    g.story.bank = 0x0d;
    g.story.pc = 0x68ca;
    let mut shown = Vec::new();
    for _ in 0..40 {
        if !g.story.pages.is_empty() {
            shown.push(g.story.pages.join(" ").replace('\n', " "));
            g.story.pages.clear();
            continue;
        }
        if !g.story.active {
            return shown;
        }
        g.run_story_word().unwrap();
    }
    panic!("the Medal Man did not finish: {shown:?}");
}

#[test]
fn the_medal_man_keeps_the_medals_and_gives_eggs_at_each_total() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.story.name = "Terry".into();
    g.bag = vec![1; 1];
    g.bag.extend([0x1e; 14]);
    let shown = visit_medal_man(&mut g);
    assert_eq!(g.bag, vec![1]);
    assert_eq!((g.story.get(0xc903), g.story.get(0xd9e1)), (14, 1));
    assert!(g.story.flag(0x50) && !g.story.flag(0x51));
    let egg = g.reserve.last().unwrap();
    assert!(egg.egg && egg.species == 86, "ZapBird egg");
    assert!(shown[0].contains("take them for you"), "{shown:?}");
    assert!(shown[1].contains("total of 14 medals") && shown[1].contains("exceeded 13"));
    assert!(shown[2].contains("ZapBird"), "{shown:?}");
    assert_eq!(shown.len(), 3);

    // No medals: the next price, with C180/C1A0/C190 in the text's own order.
    let shown = visit_medal_man(&mut g);
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert!(
        shown[0].contains("total of 14 medal(s)")
            && shown[0].contains("1 Trumpeter egg")
            && shown[0].contains("exceed 18"),
        "{shown:?}"
    );
    assert_eq!(g.story.get(0xd9e1), 1);
}

#[test]
fn the_monster_namer_renames_the_picked_party_monster() {
    // Map 26 `$0D:$6CD4`: `$04 9 $780`, then `$04 $F` while `C8F4` != `$FF`.
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.story.name = "Terry".into();
    g.party = vec![PartyMonster::from_enemy(1), PartyMonster::from_enemy(2)];
    g.scene = Scene::Farm;
    g.story.active = true;
    g.story.bank = 0x0d;
    g.story.pc = 0x6cd4;
    let mut picked = false;
    for _ in 0..200 {
        if g.story.naming {
            for key in [8, 8, 8, 8, 8, 8, 8, 8, 98, 111, 98, 13] {
                g.story_input(key);
            }
            break;
        }
        if !g.story.pages.is_empty() {
            open_text_window(&mut g);
            g.story.set(0xf502, 200);
            g.story_input(13);
        } else if g.story.get(dwm_port::story::PICKER) != 0 {
            assert_eq!(g.picker_options().len(), 2);
            assert!(!picked, "the list opens once");
            picked = true;
            g.story_input(115);
            g.story_input(13);
        } else {
            g.run_story_word().unwrap();
        }
    }
    assert!(picked);
    assert_eq!(g.party[1].nickname, "BOB");
    assert!(g.party[0].nickname.is_empty());
    assert_ne!(g.story.name, "BOB");
    assert_eq!(g.story.get(dwm_port::story::RENAME_SLOT), 0);
}

#[test]
fn the_bonfire_keeper_will_not_take_an_only_monster() {
    // `$0C:$6305`: `CA8D` = 1 answers "you only have one monster" (`$4D9`).
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.visit_rom_room(2, 5, 5);
    settle(&mut g);
    g.party = vec![monster(1, &[0x44])];
    g.story.set_flag(0x37, true);
    g.start_rom_script(22);
    let mut texts = Vec::new();
    for _ in 0..4000 {
        assert!(g.story.error.is_none(), "{:?}", g.story.error);
        if !g.story.pages.is_empty() {
            texts.push(g.story.last_text);
            g.story.set(0xf502, 200);
            g.handle_key(13);
        } else if !g.story.active {
            break;
        }
        g.tick_story();
    }
    assert!(texts.contains(&0x4d9), "{texts:X?}");
    assert_eq!(g.party.len(), 1);
}

#[test]
fn the_growth_limit_npc_reports_each_party_member() {
    // Map 4 script 29 `$0C:$7021`: one `$5F` report per party member
    // (`CA8D`), then `$8CD`.
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.party = vec![monster(0, &[]), monster(1, &[])];
    g.scene = Scene::Farm;
    g.story.active = true;
    g.story.bank = 0x0c;
    g.story.pc = 0x7029;
    let mut texts = Vec::new();
    for _ in 0..40 {
        if !g.story.pages.is_empty() {
            texts.push(g.story.last_text);
            g.story.pages.clear();
        } else if !g.story.active {
            break;
        } else {
            g.run_story_word().unwrap();
        }
    }
    assert_eq!(
        texts.iter().filter(|&&t| t == 0x8c7 || t == 0x8d2).count(),
        2,
        "{texts:X?}"
    );
    assert_eq!(texts.last(), Some(&0x8cd));
}

/// Marks a Library page (`LIBRARY + species`) among the texts [`drive`] saw.
const LIBRARY: usize = 0x10000;
/// Marks a Travelers' Gates list page (`GATE_LIST + page`) the same way.
const GATE_LIST: usize = 0x20000;

/// Runs a script to its end, answering text with A and the native picker
/// (and Library and gate list pages) with `keys` in order; returns the
/// texts shown.
fn drive(g: &mut Game, bank: usize, pc: u16, keys: &[i32]) -> Vec<usize> {
    g.scene = Scene::Farm;
    g.story.active = true;
    g.story.bank = bank;
    g.story.pc = pc;
    let mut keys = keys.iter();
    let mut texts = Vec::new();
    for _ in 0..2000 {
        assert!(g.story.error.is_none(), "{:?}", g.story.error);
        if !g.story.pages.is_empty() {
            if texts.last() != Some(&g.story.last_text) || g.story.page == 0 {
                texts.push(g.story.last_text);
            }
            open_text_window(&mut *g);
            g.story.set(0xf502, 200);
            g.story_input(13);
        } else if g.story.get(dwm_port::story::PICKER) != 0
            || g.library_page().is_some()
            || g.gate_list_page().is_some()
        {
            if let Some(id) = g.library_page() {
                texts.push(LIBRARY + id);
            }
            if let Some(page) = g.gate_list_page() {
                texts.push(GATE_LIST + page);
            }
            let key = *keys.next().expect("picker keys run out");
            g.story_input(key);
        } else if !g.story.active {
            assert!(keys.next().is_none(), "unused picker keys: {texts:X?}");
            return texts;
        } else {
            g.run_story_word().unwrap();
        }
    }
    panic!("the script did not finish: {texts:X?}");
}

#[test]
fn the_vault_stores_and_returns_items_and_gold() {
    // Map 15 `$0D:$6478`: `$04 2 $6A0`.
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.visit_rom_room(15, 5, 5);
    settle(&mut g);
    g.bag = vec![1, 1, 2];
    g.set_gold(500);
    const A: i32 = 13;
    const B: i32 = 27;
    const DOWN: i32 = 115;
    const UP: i32 = 119;
    const LEFT: i32 = 97;
    let keys = [
        A, A, A, UP, A, // STORE, ITEMS, Herb, 2 of them
        B, B, // leave the list, then the ITEMS/GOLD window
        A, DOWN, A, LEFT, LEFT, UP, UP, UP, A, // STORE, GOLD, 300
        DOWN, A, A, A, A, // TAKE OUT, ITEMS, Herb, 1
        B, B, DOWN, DOWN, A, // back out and QUIT
    ];
    let texts = drive(&mut g, 0x0d, 0x6478, &keys);
    assert_eq!(g.vault_items(), vec![1]);
    let mut bag = g.bag.clone();
    bag.sort();
    assert_eq!(bag, vec![1, 2]);
    assert_eq!((g.gold(), g.vault_gold()), (200, 300));
    for id in [0x6a9, 0x6ad, 0x6b5, 0x6a2] {
        assert!(texts.contains(&id), "{id:X} in {texts:X?}");
    }
    // Saved with the story memory.
    g.save_game();
    let loaded = resume(&g);
    assert_eq!((loaded.vault_items(), loaded.vault_gold()), (vec![1], 300));
}

#[test]
fn the_egg_service_evaluates_and_blesses_an_egg() {
    // Map 12 `$0D:$6250`: `$04 7 $750`.
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    let mut egg = monster(0, &[]);
    egg.egg = true;
    egg.female = false;
    egg.plus = 2;
    egg.max_level = 45;
    g.reserve.push(egg);
    g.set_gold(300);
    const A: i32 = 13;
    const DOWN: i32 = 115;
    let keys = [A, A, DOWN, A, A, DOWN, DOWN, A];
    let texts = drive(&mut g, 0x0d, 0x6250, &keys);
    // Evaluation: 20 G, the report, then the gender ("A boy?!") and $765.
    for id in [0x755, 0x756, 0x763, 0x765] {
        assert!(texts.contains(&id), "{id:X} in {texts:X?}");
    }
    // Cap 45 says nothing about growth.
    assert!(
        !texts.iter().any(|t| (0x75d..=0x760).contains(t)),
        "{texts:X?}"
    );
    // Blessing: plus 2 costs 200 G and flips the gender.
    assert!(texts.contains(&0x768) && texts.contains(&0x76a) && texts.contains(&0x76b));
    assert_eq!(g.gold(), 300 - 20 - 200);
    assert!(g.reserve.last().unwrap().female);
    assert!(g.reserve.last().unwrap().egg);
}

#[test]
fn the_library_lists_owned_species_by_family_and_opens_their_pages() {
    // Map 18 `$0D:$6718`: `$04 8 $740`.
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    let families = dwm_port::data::ROM_SPECIES_FAMILIES;
    let owned: Vec<usize> = (0..families.len())
        .filter(|&id| families[id] == 1)
        .take(2)
        .collect();
    g.caught_species = [false; 221];
    for &id in &owned {
        g.caught_species[id] = true;
    }
    assert_eq!(g.library_species(1), owned);
    assert!(g.library_species(0).is_empty());
    const A: i32 = 13;
    const B: i32 = 27;
    const DOWN: i32 = 115;
    const LEFT: i32 = 97;
    let keys = [
        A, // an empty family: +4, "Anything else?", back to the families
        DOWN, A, DOWN, A, // the second owned species of family 1
        LEFT, LEFT, B, // turn back past the first, wrapping to the second
        A, A, // reopen it from the cursor the page left, close
        B, B, // leave the species, then the families
    ];
    let texts = drive(&mut g, 0x0d, 0x6718, &keys);
    let (p0, p1) = (LIBRARY + owned[0], LIBRARY + owned[1]);
    assert_eq!(
        texts,
        [0x740, 0x744, 0x741, 0x743, p1, p0, p1, p1, 0x741, 0x742],
        "{texts:X?}"
    );
    assert!(g.library_page().is_none());
}

#[test]
fn a_service_question_keeps_its_last_page_beside_the_list() {
    // `$740` spans two pages; the box keeps the one that asks.
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.scene = Scene::Farm;
    g.story.active = true;
    g.story.bank = 0x0d;
    g.story.pc = 0x6718;
    while g.story.get(dwm_port::story::PICKER) == 0 {
        assert!(g.story.error.is_none(), "{:?}", g.story.error);
        if g.story.pages.is_empty() {
            g.run_story_word().unwrap();
        } else {
            open_text_window(&mut g);
            g.story.set(0xf502, 200);
            g.story_input(13);
        }
    }
    assert_eq!(
        g.picker_prompt().as_deref(),
        Some("family are you\nlooking up?")
    );
}

#[test]
fn the_gate_list_shows_open_gates_and_cleared_bosses_over_two_pages() {
    // Bank `$0C` `$6699`: "list of Travelers' Gates?" (`$066`), `$04 13`, `$47E`.
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    for flag in [0, 0x30, 0x31, 0x32, 0x33, 0x34] {
        g.story.set_flag(flag, true);
    }
    // Villager's boss is shown once its flag (`$607E` entry 1) is set.
    g.story.set_flag(0x11, true);
    let gates = g.gate_list();
    assert_eq!(gates.len(), 11);
    assert_eq!(gates[0].0, "BEGINNING");
    assert_eq!(gates[1], ("VILLAGER", Some(28)));
    assert_eq!(gates[2], ("TALISMAN", None));
    assert_eq!(gates[10].0, "WISDOM");
    const A: i32 = 13;
    const LEFT: i32 = 97;
    const RIGHT: i32 = 100;
    let keys = [RIGHT, RIGHT, LEFT, A];
    let texts = drive(&mut g, 0x0c, 0x6699, &keys);
    let (p0, p1) = (GATE_LIST, GATE_LIST + 1);
    assert_eq!(texts, [0x66, p0, p1, p1, p0, 0x47e], "{texts:X?}");
    assert!(g.gate_list_page().is_none());
}

#[test]
fn a_music_slot_wait_passes_once_the_fanfare_frees_the_music_channels() {
    use dwm_port::data::ROM_MUSIC_SLOT_FRAMES;
    // Bank `$0C` `$4D22`: `$41 $3F` (the healing fanfare), then `$46`. The
    // fanfare plays on driver slots 0-1 only (`$1AE5` -> `$33CF`), so the
    // music slots 2-5 that `$46` (`$04:$67FD`) checks are free once it has
    // started; `$09 $18` at `$4D28` covers the fanfare itself.
    assert_eq!(ROM_MUSIC_SLOT_FRAMES[0x3f].0, 0);
    assert!(ROM_MUSIC_SLOT_FRAMES[0x3f].1 > 60);
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.scene = Scene::Farm;
    // The castle's looping music holds slots 2-5.
    g.play_music(9);
    g.tick_story();
    assert_eq!(ROM_MUSIC_SLOT_FRAMES[9].0, u16::MAX);
    assert!(g.music_slots_busy(false));
    g.story.active = true;
    g.story.bank = 0x0c;
    g.story.pc = 0x4d22;
    // `$41` only requests `$3F`; `$46` first sees music 9 and repeats.
    g.tick_story();
    assert_eq!(g.story.pc, 0x4d26);
    // VBlank starts the fanfare; the next check passes and `$09` begins.
    g.tick_story();
    assert_eq!(g.story.pc, 0x4d2c);
}

#[test]
fn the_second_jingle_wait_holds_until_music_47_ends() {
    // Bank `$0E` `$4DF2`: `$41 $47`, `$09 4`, then `$65` waits on the two
    // driver slots 0-1 `$47` plays in before `$4DFC` sets `C88A`. The
    // request starts in the second frame's VBlank and frees them after
    // `ROM_MUSIC_SLOT_FRAMES` driver steps.
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.scene = Scene::Farm;
    g.story.active = true;
    g.story.bank = 0x0e;
    g.story.pc = 0x4df2;
    g.story.set(0xc88a, 0);
    let jingle = u32::from(dwm_port::data::ROM_MUSIC_SLOT_FRAMES[0x47].1);
    assert!(jingle > 30, "{jingle}");
    let mut frames = 0;
    while g.story.get(0xc88a) != 4 {
        assert!(g.story.error.is_none(), "{:?}", g.story.error);
        g.tick_story();
        frames += 1;
        assert!(frames < 2000, "the wait never ended");
    }
    assert_eq!(frames, jingle + 2);
}

#[test]
fn npc_breeding_hands_back_to_the_speaker_facing_terry() {
    // Teto (map 6, actor 1): script 11 runs `$42 $134 1` and menu 5 with
    // base `$600`. After the egg scene at map 8, map script 0 sees `D951` =
    // `$F2` and runs `$44`: Teto faces Terry and says `$609`.
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.visit_rom_room(6, 5, 5);
    settle(&mut g);
    let mut own = g.party[0].clone();
    own.level = 20;
    g.party = vec![own.clone(), own];
    g.story.hero.facing = 1;
    g.story.set_flag(0x32, true);
    g.start_rom_script(11);
    for _ in 0..2000 {
        assert!(g.story.error.is_none(), "{:?}", g.story.error);
        if g.scene == Scene::Breeding {
            break;
        }
        if !g.story.pages.is_empty() {
            g.handle_key(13);
        }
        g.tick_story();
    }
    assert_eq!(g.scene, Scene::Breeding);
    assert_eq!((g.story.get(0xc902), g.story.get(0xc901)), (1, 1));
    assert_eq!((g.story.get(0xc8f0), g.story.get(0xc8f1)), (0x00, 0x06));
    // Offer, monster, sure, start, journal: every answer is "yes" on row 0.
    while g.scene == Scene::Breeding {
        while g.breed_page + 1 < g.breed_pages.len() {
            g.breeding_key(true, false, 0);
        }
        g.breed_cursor = 0;
        g.breeding_key(true, false, 0);
    }
    assert!(g.reserve.last().is_some_and(|m| m.egg));
    // The egg scene at map 8 (`D951` 4, then 5), then `$43` back to Teto.
    let mut rooms = vec![];
    let mut shown = String::new();
    for _ in 0..20000 {
        assert!(g.story.error.is_none(), "{:?}", g.story.error);
        if rooms.last() != Some(&g.rom_room) {
            rooms.push(g.rom_room);
        }
        if !g.story.pages.is_empty() {
            shown += &g.story.pages.join(" ");
            assert_eq!(g.rom_room, Some(6));
            assert_eq!(g.story.actor(1).map(|a| a.facing), Some(3));
            g.handle_key(13);
        }
        if g.rom_room == Some(6) && rooms.len() > 2 && !g.story.active && g.story.pages.is_empty() {
            break;
        }
        g.tick_story();
    }
    assert_eq!(rooms, [Some(6), Some(8), Some(6)]);
    assert_eq!((g.player_x, g.player_y), (5, 5));
    assert_eq!(g.story.hero.facing, 1);
    assert!(shown.contains("send the\negg to the farm"), "{shown:?}");
    assert!(!shown.contains("Come to me"), "{shown:?}");
    assert_eq!(g.story.get(0xd951), 0);
    assert!(!g.story.hero.hidden);
}

#[test]
fn library_pages_carry_the_roms_parents_and_descriptions() {
    use dwm_port::data::{ROM_LIBRARY_PARENTS, ROM_LIBRARY_TEXT};
    // `$4D` group 0: DrakSlime breeds from a Slime-family and a
    // Dragon-family monster (icons `$10`/`$11`); Pizzaro from two species.
    assert_eq!(ROM_LIBRARY_PARENTS[0], [(1, "family"), (2, "family")]);
    assert_eq!(ROM_LIBRARY_PARENTS[206], [(0, "Durran"), (0, "Divinegon")]);
    assert_eq!(ROM_LIBRARY_TEXT[0], "Moves & jumps with\nits tail & wings");
    assert!(
        ROM_LIBRARY_TEXT
            .iter()
            .all(|t| t.lines().count() <= 3 && t.lines().all(|l| l.len() <= 18))
    );
}

fn shrine_pick(g: &mut Game, index: usize) {
    while g.breed_page + 1 < g.breed_pages.len() {
        g.breeding_key(true, false, 0);
    }
    for _ in 0..64 {
        if g.breed_cursor == index {
            return g.breeding_key(true, false, 0);
        }
        g.breeding_key(false, false, 1);
    }
    panic!(
        "no choice {index} in phase {}: {:?}",
        g.breed_phase, g.breed_pages
    );
}

/// Runs the field until a menu, the naming or the end of the scripts,
/// collecting text and the rooms passed through.
fn shrine_field(g: &mut Game, shown: &mut String, rooms: &mut Vec<Option<usize>>) {
    shrine_field_answering(g, shown, rooms, false)
}
fn shrine_field_answering(
    g: &mut Game,
    shown: &mut String,
    rooms: &mut Vec<Option<usize>>,
    no: bool,
) {
    for _ in 0..50_000 {
        assert!(g.story.error.is_none(), "{:?}", g.story.error);
        if rooms.last() != Some(&g.rom_room) {
            rooms.push(g.rom_room);
        }
        // Input waits for the fade-in the naming may open behind.
        if g.scene != Scene::Farm || g.story.naming && g.story.get(0xc850) == 0 {
            return;
        }
        if !g.story.pages.is_empty() {
            let text = g.story.pages.join(" ") + " | ";
            if !shown.ends_with(&text) {
                *shown += &text;
            }
            if g.story.choice {
                g.story.answer = usize::from(no);
            }
            g.handle_key(13);
        } else if !g.story.active && g.story.get(0xf310) == 0 && g.story.get(0xc850) == 0 {
            return;
        }
        g.tick_story();
    }
    panic!("the field never settled: {shown}");
}

#[test]
fn shrine_breeding_plays_the_altar_scenes_between_its_menus() {
    // Map 9 script 5 (`$0D:$60C6`) opens menu 6. Laying hops to map 8
    // (`D951` 0, then 1: "X & Y disappeared."), back to map 9 for the fee
    // (`$F0`: `$50`, `$6FF`, `$60`, `$3A`), to map 8 for the birth (`D951`
    // 2: "X was born."), and back again (`$F1`: naming, menu 11).
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.visit_rom_room(9, 15, 2); // below the breeder, actor 2 of screen 1
    settle(&mut g);
    let mut father = PartyMonster::from_enemy(2);
    father.level = 20;
    father.female = false;
    let mut mother = PartyMonster::from_enemy(12);
    mother.level = 15;
    mother.female = true;
    let filler = g.party[0].clone();
    g.party = vec![father.clone(), mother.clone(), filler];
    g.reserve.clear();
    g.set_gold(10_000);
    g.story.hero.facing = 2;
    g.story.set_flag(0x45, true);
    g.start_rom_script(5);
    let (mut shown, mut rooms) = (String::new(), vec![]);
    shrine_field(&mut g, &mut shown, &mut rooms);
    assert_eq!(g.scene, Scene::Breeding);
    shrine_pick(&mut g, 0); // BREED
    shrine_pick(&mut g, 0);
    shrine_pick(&mut g, 0);
    shrine_pick(&mut g, 0); // record it: yes
    assert_eq!(g.breed_phase, breeding::phase::LAID);
    assert!(g.reserve.last().is_some_and(|m| m.egg));
    g.breeding_key(true, false, 0);
    shrine_field(&mut g, &mut shown, &mut rooms);
    assert!(g.story.naming, "{shown}");
    let fee = breeding::hatch_fee(g.reserve[0].plus);
    assert_eq!(g.gold(), 10_000 - fee);
    assert!(!g.reserve[0].egg);
    let disappeared = format!(
        "{} & {}\ndisappeared",
        father.display_name(),
        mother.display_name()
    );
    assert!(shown.contains(&disappeared), "{shown}");
    let baby = species(g.reserve[0].species).name;
    assert!(shown.contains(&format!("baby {baby}!")), "{shown}");
    assert!(shown.contains(&format!("Costs {fee}G")), "{shown}");
    // `C190` adds the plus and the gender glyph (`$04:$6583`/`$6598`).
    let newborn = &g.reserve[0];
    let label = format!(
        "{baby}{}{}",
        if newborn.plus == 0 {
            String::new()
        } else {
            format!("+{}", newborn.plus)
        },
        if newborn.female { '♀' } else { '♂' }
    );
    assert!(shown.contains(&format!("{label} was\nborn.")), "{shown}");
    assert_eq!(rooms, [Some(9), Some(8), Some(9), Some(8), Some(9)]);
    assert_eq!(g.story.actor(2).map(|a| a.facing), Some(0));
    for key in *b"moo" {
        g.handle_key(key.into());
    }
    g.handle_key(13);
    shrine_field(&mut g, &mut shown, &mut rooms);
    assert_eq!(g.reserve[0].nickname, "MOO");
    assert!(shown.contains("Take MOO\nwith you now?"), "{shown}");
    assert_eq!(g.scene, Scene::Breeding);
    shrine_pick(&mut g, 0); // yes: the party has room
    assert_eq!(g.party.last().map(|m| m.nickname.as_str()), Some("MOO"));
    assert!(g.reserve.is_empty());
    shrine_field(&mut g, &mut shown, &mut rooms);
    assert!(shown.ends_with("Anything else? | "), "{shown}");
    assert_eq!(g.scene, Scene::Breeding);
    assert!(g.breed_pages.join(" ").contains("Anything else?"));
    g.breeding_key(false, true, 0); // QUIT
    shown.clear();
    shrine_field(&mut g, &mut shown, &mut rooms);
    assert_eq!(shown, "*:Create the\nultimate monsters! | ");
    assert_eq!(g.story.get(0xd951), 0);
    assert_eq!((g.player_x, g.player_y), (15, 2));
}

#[test]
fn shrine_eggs_can_wait_and_hatch_later_into_a_full_party() {
    // Declining `$6FF` sends the egg to the farm (`$701`) and reopens menu
    // 6; HATCH EGG then pays in the menu (`$704`, `$70E` when short) and
    // hops to the birth scene. A full party asks which one goes (`$709`).
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.visit_rom_room(9, 15, 2);
    settle(&mut g);
    let mut father = PartyMonster::from_enemy(2);
    father.level = 20;
    let mut mother = PartyMonster::from_enemy(12);
    mother.level = 15;
    mother.female = true;
    let filler = g.party[0].clone();
    g.party = vec![father, mother, filler.clone()];
    g.reserve.clear();
    g.set_gold(0);
    g.story.set_flag(0x45, true);
    g.start_rom_script(5);
    let (mut shown, mut rooms) = (String::new(), vec![]);
    shrine_field(&mut g, &mut shown, &mut rooms);
    for i in [0, 0, 0, 0] {
        shrine_pick(&mut g, i);
    }
    g.breeding_key(true, false, 0);
    shrine_field_answering(&mut g, &mut shown, &mut rooms, true);
    assert!(
        shown.contains("Then I'll send\nthe egg to the farm!"),
        "{shown}"
    );
    assert_eq!(g.scene, Scene::Breeding);
    assert!(g.reserve[0].egg);
    // Two travellers again, so the newborn has to swap in.
    g.party.push(filler.clone());
    g.party.push(filler);
    let fee = breeding::hatch_fee(g.reserve[0].plus);
    shrine_pick(&mut g, 1); // HATCH EGG
    shrine_pick(&mut g, 0); // the only egg
    shrine_pick(&mut g, 0);
    assert!(g.breed_pages.join(" ").contains("enough money"));
    g.breeding_key(true, false, 0);
    g.set_gold(fee);
    shrine_pick(&mut g, 1);
    shrine_pick(&mut g, 0); // the only egg
    shrine_pick(&mut g, 0);
    assert_eq!(g.breed_phase, breeding::phase::BORN);
    assert_eq!(g.gold(), 0);
    g.breeding_key(true, false, 0);
    shown.clear();
    rooms.clear();
    shrine_field(&mut g, &mut shown, &mut rooms);
    assert!(g.story.naming);
    assert_eq!(rooms, [Some(9), Some(8), Some(9)]);
    g.handle_key(13); // keep the species name
    shrine_field(&mut g, &mut shown, &mut rooms);
    let newborn = g.reserve[0].clone();
    assert!(!newborn.egg);
    shrine_pick(&mut g, 0); // take it along
    assert_eq!(g.breed_phase, breeding::phase::SEND_WHICH);
    let leaving = g.party[0].clone();
    shrine_pick(&mut g, 0);
    assert_eq!(g.party[0], newborn);
    assert!(g.reserve.contains(&leaving));
    g.breeding_key(true, false, 0); // "I sent X to the farm!"
    shown.clear();
    shrine_field(&mut g, &mut shown, &mut rooms);
    assert!(!shown.contains("I'll send"), "{shown}");
    assert!(shown.contains("Anything else?"), "{shown}");
    assert_eq!(g.scene, Scene::Breeding);
}

#[test]
fn script_texts_share_one_window_that_opens_and_closes_over_frames() {
    use dwm_port::text_window::{WINDOW_STATE, WindowRows};
    // Map 61 script 3 (`$0E:$68D4`): text `$531`, the choice `$540`, `$15`
    // on the answer, text `$542`, `$06`, then the warp `$3B`.
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.visit_rom_room(61, 5, 5);
    g.story.set(0xc850, 0);
    g.story.set(0xc856, 0);
    g.story.active = false;
    g.story.pages.clear();
    g.start_rom_script(3);
    g.tick_story();
    assert_eq!(g.story.last_text, 0x531);
    // `$06:$67B5`: one state a frame; the page waits for state 11.
    let mut rows = vec![];
    while !g.text_window_ready() {
        assert!(g.text_window_open());
        rows.push(g.text_window_rows());
        g.handle_key(13);
        g.tick_story();
        assert_eq!(g.story.last_text, 0x531);
    }
    assert_eq!(rows.len(), 10);
    // State 1 saves the rows underneath and runs past the next VBlank, so
    // the window shows state 2's middle row for two frames (2-5), then
    // rows 1-3 (6-8), then the borders (9-10).
    assert_eq!(&rows[..5], [WindowRows::Middle; 5]);
    assert_eq!(&rows[5..8], [WindowRows::Inner; 3]);
    assert_eq!(&rows[8..], [WindowRows::Full; 2]);
    assert_eq!(g.story.dialogue_visible(), 0, "nothing typed while opening");
    // The choice and the answer's text print into the same window: `$15`
    // chains to the next word (`$55F5`) in the same frame.
    let mut states = vec![];
    while g.story.last_text != 0x542 {
        if !g.story.pages.is_empty() {
            g.story.set(0xf502, 200);
            g.story_input(13);
        }
        g.tick_story();
        states.push(g.story.get(WINDOW_STATE));
    }
    assert!(states.iter().all(|&s| s == 11), "{states:?}");
    // `$06` closes it over nine frames while the warp waits.
    while !g.story.pages.is_empty() {
        g.story.set(0xf502, 200);
        g.story_input(13);
    }
    // The routine takes the text's `$F0` on the next frame and the script
    // goes on after it (the text's start left one lag frame here). The
    // frame that runs `$06` takes the window to state 13, as the
    // cartridge's opening shows (`tests/test_rom_story_timing.py`).
    let before = g.story.pc;
    let mut waited = 0;
    while g.story.get(WINDOW_STATE) == 11 {
        assert_eq!(g.story.pc, before, "the script waits for the text's end");
        g.tick_story();
        waited += 1;
    }
    assert_eq!(waited, 4);
    let warp = g.story.pc;
    let mut closing = vec![];
    while g.text_window_open() {
        closing.push(g.text_window_rows());
        assert_eq!(g.story.pc, warp, "the script waits for the window");
        g.tick_story();
    }
    assert_eq!(closing.len(), 8);
    assert_eq!(&closing[..2], [WindowRows::Inner; 2]);
    assert_eq!(&closing[2..6], [WindowRows::Middle; 4]);
}

#[test]
fn record_flags_pick_walking_and_frozen_npc_animations() {
    use dwm_port::story::ACTOR_FLAGS;
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    // Map 7 `$0D:$4F52`: `$0D 1 5 1` sets Goopi walking for the game.
    g.visit_rom_room(7, 5, 5);
    g.story.set(0xc850, 0);
    g.story.active = true;
    g.story.bank = 0x0d;
    g.story.pc = 0x4f52;
    g.run_story_word().unwrap();
    assert_eq!(g.story.get(ACTOR_FLAGS + 1), 1);
    let goopi = g.story.actors[0].clone();
    let (_, mode) = g.actor_animation(1, &goopi);
    assert!((3..6).contains(&mode), "walking set, got {mode}");
    // Map 2 `$0C:$5FF9` (script 7): `$0D 2 5 $80` freezes actor 2
    // (`$06:$4AAB`). Stand on the screen whose NPC runs script 7.
    let room = dwm_port::data::ROM_ROOMS
        .iter()
        .find(|r| r.id == 2)
        .unwrap();
    let screen = room
        .screens
        .iter()
        .find(|s| s.state == 0 && s.npcs.iter().any(|n| n.script == 7))
        .unwrap();
    let (x, y) = (
        (screen.index % 4 * 10) as i32 + 1,
        (screen.index / 4 * 8) as i32 + 1,
    );
    g.visit_rom_room(2, x, y);
    assert!(g.story.actors.len() >= 2);
    g.story.set(0xc850, 0);
    g.story.active = true;
    g.story.bank = 0x0c;
    g.story.pc = 0x5ff9;
    g.run_story_word().unwrap();
    assert_eq!(g.story.get(ACTOR_FLAGS + 2), 0x80);
    // A walking actor steps through frames; bit 7 holds the current one.
    let slot = 0xf520 + 2 * 8;
    let frames = |g: &mut Game, flags: u8| {
        g.story.set(ACTOR_FLAGS + 2, flags);
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..120 {
            g.tick_actor_animations();
            seen.insert(g.story.get(slot + 4));
        }
        seen.len()
    };
    assert!(frames(&mut g, 1) > 1);
    assert_eq!(frames(&mut g, 0x81), 1);
}

#[test]
fn every_wave_warp_takes_the_wave_transition_and_ends_the_script() {
    use dwm_port::audio::AudioEvent;
    use dwm_port::text_window::WINDOW_FLAGS;
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    // Map 48 `$0E:$4F04`: `$3B 0 $E8 $58` returns Terry to map 0.
    g.visit_rom_room(48, 5, 5);
    g.story.set(0xc850, 0);
    g.story.active = true;
    g.story.bank = 0x0e;
    g.story.pc = 0x4f04;
    g.story.set(WINDOW_FLAGS, 1);
    g.story.set(0xd8d7, 0x18);
    g.audio_events.clear();
    g.run_story_word().unwrap();
    // `$65AB` sets `C8EB` bit 5 for `$06:$6BDC`: no palette fade, the
    // window is dropped and the movers stop.
    assert_eq!(g.story.get(0xc905), 1);
    assert_eq!(g.story.get(0xc850), 0);
    assert_eq!(g.story.get(WINDOW_FLAGS) & 1, 0);
    assert_eq!(g.story.get(0xd8d7), 0);
    assert!(g.audio_events.contains(&AudioEvent::Music(2)));
    assert!(g.audio_events.contains(&AudioEvent::Sound(0x52)));
    for _ in 0..2000 {
        g.tick_story();
        if g.rom_room == Some(0) && g.story.get(0xc905) == 0 {
            break;
        }
    }
    assert_eq!(g.rom_room, Some(0));
    assert_eq!((g.player_x, g.player_y), (0xe8 / 16, 0x58 / 16));
}

/// Runs a `$1C` word and the `$19` after it, then ticks until the queue
/// drains; returns the frames taken.
fn run_queued_code(g: &mut Game, bank: u8, pc: u16) -> usize {
    g.story.set(0xc850, 0);
    g.story.active = true;
    g.story.bank = bank.into();
    g.story.pc = pc;
    // The words run here, not as the room's started script.
    g.story.set(dwm_port::story::SCRIPT_STARTING, 0);
    g.run_story_word().unwrap();
    g.run_story_word().unwrap();
    let at = g.story.pc;
    for frame in 0..600 {
        if !g.story.moving {
            return frame;
        }
        g.tick_story();
        // `$19` chains on in the frame its pass clears `D8D7` bit 4.
        if g.story.pc != at {
            return frame + 1;
        }
    }
    panic!("the queued code never ended");
}

#[test]
fn terry_and_npc_queue_codes_follow_their_rom_handlers() {
    use dwm_port::data::{ROM_STORY_ANIMATIONS, ROM_STORY_HOPS};
    let table = |code: u8| {
        ROM_STORY_ANIMATIONS
            .iter()
            .find(|(c, _)| *c == code)
            .unwrap()
            .1
    };
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    // Map 4 `$0C:$69DB`: Terry's code 7 (`$04:$4931`) adds the `$494C`
    // table to Y and steps 2 px left on every update, the last included.
    g.visit_rom_room(4, 5, 5);
    let (x, y) = (g.story.hero.x, g.story.hero.y);
    run_queued_code(&mut g, 0x0c, 0x69db);
    let steps = table(7);
    let dy: i32 = steps.iter().map(|&d| i32::from(d)).sum();
    assert_eq!(g.story.hero.x, x - 2 * (steps.len() as i32 + 1));
    assert_eq!(g.story.hero.y, y + dy);
    // Map 47 `$0E:$46E6`: Terry's `$1A` (`$55A9`) turns with its counter.
    g.visit_rom_room(47, 5, 12);
    g.story.hero.facing = 2;
    run_queued_code(&mut g, 0x0e, 0x46e6);
    assert_eq!(g.story.hero.facing, ((table(0x1a).len() + 1) >> 2) & 3);
    // Map 2 `$0C:$606B`: NPC 3's `$17` (`$50C6`) is the `$18` hop mirrored,
    // 2 px left per step, at the height `$13` stored in `D8E3`.
    let room = dwm_port::data::ROM_ROOMS
        .iter()
        .find(|r| r.id == 2)
        .unwrap();
    let screen = room
        .screens
        .iter()
        .find(|s| s.state == 0 && s.npcs.iter().any(|n| n.script == 7))
        .unwrap();
    let (sx, sy) = (
        (screen.index % 4 * 10) as i32 + 1,
        (screen.index / 4 * 8) as i32 + 1,
    );
    g.visit_rom_room(2, sx, sy);
    assert!(g.story.actors.len() >= 3);
    g.story.set(0xd8e3, 4);
    let (x, y) = (g.story.actors[2].x, g.story.actors[2].y);
    run_queued_code(&mut g, 0x0c, 0x606b);
    let hop = ROM_STORY_HOPS[3];
    let dy: i32 = hop.iter().map(|&d| i32::from(d)).sum();
    assert_eq!(g.story.actors[2].x, x - 2 * hop.len() as i32);
    assert_eq!(g.story.actors[2].y, y - dy);
}

#[test]
fn a_saved_return_point_warps_back_and_ends_the_script() {
    use dwm_port::text_window::WINDOW_FLAGS;
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    // Map 9 `$0D:$5D78`: `$4E` (`$04:$68D7`) keeps `C968`, Terry's pixel
    // centre and facing at `C8FB`-`C901`.
    g.visit_rom_room(9, 6, 4);
    g.story.hero.facing = 1;
    g.story.set(0xc850, 0);
    g.story.active = true;
    g.story.bank = 0x0d;
    g.story.pc = 0x5d78;
    g.run_story_word().unwrap();
    let saved: Vec<u8> = (0xc8fb..=0xc901).map(|a| g.story.get(a)).collect();
    assert_eq!(saved, [9, 0, 6 * 16 + 8, 0, 4 * 16 + 8, 0, 1]);
    // Map 8 `$0D:$591C`: `$43` (`$6723`) is `$0F` to that point.
    g.visit_rom_room(8, 5, 5);
    g.story.set(0xc850, 0);
    g.story.active = true;
    g.story.bank = 0x0d;
    g.story.pc = 0x591c;
    g.story.set(WINDOW_FLAGS, 1);
    g.run_story_word().unwrap();
    assert_eq!(g.story.get(WINDOW_FLAGS) & 1, 0);
    assert_eq!(g.story.get(0xd8d7), 0);
    assert_eq!(g.story.get(0xc850), 3);
    for _ in 0..300 {
        g.tick_story();
        if g.rom_room == Some(9) {
            break;
        }
    }
    assert_eq!(g.rom_room, Some(9));
    assert_eq!((g.player_x, g.player_y), (6, 4));
}

#[test]
fn a_direction_wait_takes_a_press_from_its_own_frame_only() {
    use dwm_port::input::DOWN;
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.visit_rom_room(47, 5, 12);
    let start = |g: &mut Game| {
        g.story.set(0xc850, 0);
        g.story.active = true;
        g.story.bank = 0x0e;
        g.story.pc = 0x453e;
    };
    // `$04:$68A1` reads `C846`, this frame's new presses (ROM0 `$1383`): a
    // press read before the runner reaches `$4C` lets it through at once.
    start(&mut g);
    g.story_input(DOWN);
    g.run_story_word().unwrap();
    assert_eq!(g.story.pc, 0x4540);
    assert!(!g.story_waiting_for_direction());
    // A press from an earlier frame does not; the word repeats each frame.
    start(&mut g);
    g.story_input(DOWN);
    g.tick_story();
    start(&mut g);
    g.run_story_word().unwrap();
    assert_eq!(g.story.pc, 0x453e);
    assert!(g.story_waiting_for_direction());
    // The confirm button is not a direction.
    g.story_input(13);
    g.run_story_word().unwrap();
    assert_eq!(g.story.pc, 0x453e);
    g.story_input(DOWN);
    g.run_story_word().unwrap();
    assert_eq!(g.story.pc, 0x4540);
}

#[test]
fn the_spirit_birth_starts_from_cleared_scratch() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.visit_rom_room(8, 5, 5);
    // A shop list or an earlier birth leaves bytes in `C0D8`-`C0FF`.
    for at in 0xc0d8..=0xc100 {
        g.story.set(at, 0x5a);
    }
    // Map 8 `$0D:$5A3C`: `$5E` (`$04:$6F89`).
    g.story.set(0xc850, 0);
    g.story.active = true;
    g.story.bank = 0x0d;
    g.story.pc = 0x5a3c;
    g.run_story_word().unwrap();
    assert_eq!(g.story.get(0xd951), 7);
    assert!((0xc0d8..0xc100).all(|at| g.story.get(at) == 0));
    assert_eq!(g.story.get(0xc100), 0x5a);
}

#[test]
fn the_epilogue_ends_on_the_title_menu() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.visit_rom_room(83, 5, 5);
    // `$0F:$6C02`: `C88A` = 0, `C88B` = 1, `C88E` = 1, then `$26` fades out;
    // the main loop (ROM0 `$02E2`) then starts the title menu.
    g.story.set(0xc850, 0);
    g.story.active = true;
    g.story.bank = 0x0f;
    g.story.pc = 0x6c02;
    for _ in 0..600 {
        g.tick_story();
        if g.scene == Scene::Title {
            break;
        }
    }
    assert_eq!(g.scene, Scene::Title);
    assert!(g.front_end.menu);
    assert_eq!(g.story.get(0xc88e), 0);
}

#[test]
fn event_50_restores_terrys_saved_facing_and_turns_the_breeder() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    let room = dwm_port::data::ROM_ROOMS
        .iter()
        .find(|r| r.id == 9)
        .unwrap();
    let screen = room
        .screens
        .iter()
        .find(|s| s.state == 0 && s.npcs.len() >= 2)
        .unwrap();
    g.visit_rom_room(
        9,
        (screen.index % 4 * 10) as i32 + 1,
        (screen.index / 4 * 8) as i32 + 1,
    );
    assert!(g.story.actors.len() >= 2);
    // `$4E` left facing 1 (left) in `C901`; Terry has since turned.
    g.story.set(0xc901, 1);
    g.story.hero.facing = 0;
    // Map 9 `$0D:$5D52`: `$50` (`$04:$6957`).
    g.story.set(0xc850, 0);
    g.story.active = true;
    g.story.bank = 0x0d;
    g.story.pc = 0x5d52;
    g.run_story_word().unwrap();
    assert_eq!(g.story.hero.facing, 1);
    assert_eq!(g.story.actors[1].facing, 3);
}

#[test]
fn the_wardrobe_swap_only_acts_on_the_bedroom_screens() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    let run = |g: &mut Game| {
        g.story.set(0xc850, 0);
        g.story.active = true;
        g.story.bank = 0x0e;
        // Map 47 `$0E:$4B52`: `$17` (`$04:$5BDB`).
        g.story.pc = 0x4b52;
        g.run_story_word().unwrap();
    };
    g.visit_rom_room(47, 3, 12);
    assert!(matches!(g.story.screen, 4 | 5));
    run(&mut g);
    assert_eq!(g.story.get(0xfff0), 1);
    run(&mut g);
    assert_eq!(g.story.get(0xfff0), 0);
    // Another screen of the house: no swap.
    g.visit_rom_room(47, 3, 4);
    assert!(!matches!(g.story.screen, 4 | 5));
    run(&mut g);
    assert_eq!(g.story.get(0xfff0), 0);
}
