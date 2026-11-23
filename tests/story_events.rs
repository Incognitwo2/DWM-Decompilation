//! Event commands that were missing or miscounted, run through real scripts.
mod common;
use common::opening_route::settle;
use common::*;
use dwm_port::game::*;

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
