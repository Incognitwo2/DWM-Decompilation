mod common;
use common::*;
use dwm_port::{
    breeding::{self, phase},
    game::*,
};

fn parent(eid: usize, female: bool, level: i32) -> PartyMonster {
    let mut m = PartyMonster::from_enemy(eid);
    m.female = female;
    m.level = level;
    m
}
fn read(g: &mut Game) {
    while g.breed_page + 1 < g.breed_pages.len() {
        g.breeding_key(true, false, 0);
    }
}
fn text(g: &Game) -> String {
    g.breed_pages.join(" ").replace('\n', " ")
}
/// Moves the cursor to `index` in the current list and confirms.
fn pick(g: &mut Game, index: usize) {
    read(g);
    while g.breed_cursor != index {
        g.breeding_key(false, false, 1);
    }
    g.breeding_key(true, false, 0);
}
fn answer(g: &mut Game, yes: bool) {
    pick(g, usize::from(!yes));
}
fn shrine() -> (Game, TestDir) {
    let (mut g, dir) = new_game();
    let filler = g.party[0].clone();
    g.party = vec![parent(2, false, 20), parent(12, true, 15), filler];
    g.reserve.clear();
    g.open_breeding(Scene::Farm);
    (g, dir)
}

#[test]
fn shrine_lays_an_egg_and_hatches_it_for_a_fee() {
    let (mut g, _dir) = shrine();
    let (a, b) = (g.party[0].clone(), g.party[1].clone());
    assert!(text(&g).contains("What can I do for you?"));
    pick(&mut g, 0); // BREED
    assert!(text(&g).contains("pedigree"));
    pick(&mut g, 0);
    assert!(text(&g).contains("breed with"));
    pick(&mut g, 0); // the second entry is the mother once the father is hidden
    read(&mut g);
    assert_eq!(g.breed_phase, phase::RECORD);
    let result = g.breed_result.unwrap();
    let plus = breeding::offspring_plus(a.plus, b.plus, a.level, b.level);
    assert_eq!(
        g.breed_plus,
        breeding::resolve(a.species, b.species, plus).1
    );
    answer(&mut g, true);
    // The parents are gone and the egg waits at the farm.
    assert_eq!(g.party.len(), 1);
    let egg = g.reserve.last().unwrap().clone();
    assert!(egg.egg);
    assert_eq!(egg.display_name(), "Egg");
    assert_eq!((egg.species, egg.level, egg.wild), (result, 1, 0));
    assert_eq!(egg.parents, [a.species as u8, b.species as u8]);
    for i in 0..6 {
        assert_eq!(
            egg.stats.values()[i],
            breeding::inherited_stat(a.stats.values()[i], b.stats.values()[i], 0)
        );
    }
    for i in 0..4 {
        assert_eq!(
            egg.tendencies[i],
            breeding::inherited_tendency(a.tendencies[i], b.tendencies[i])
        );
    }
    assert_eq!(
        egg.max_level,
        (species(result).level_cap + 2 * egg.plus).clamp(2, 99)
    );
    assert!(g.caught_species[result]);
    read(&mut g);
    assert!(text(&g).contains("Costs"));
    // Decline: "Then I'll send the egg to the farm!"
    answer(&mut g, false);
    assert!(text(&g).contains("send the egg"));
    read(&mut g);
    g.breeding_key(true, false, 0);
    assert_eq!(g.breed_phase, phase::MENU);
    // Hatching it later needs (plus + 1) × 10 gold.
    g.set_gold(0);
    pick(&mut g, 1); // HATCH EGG
    assert!(text(&g).contains("Which egg"));
    pick(&mut g, 0);
    answer(&mut g, true);
    assert!(text(&g).contains("enough money"));
    assert!(g.reserve.last().unwrap().egg);
    g.breeding_key(true, false, 0);
    let fee = breeding::hatch_fee(egg.plus);
    g.set_gold(fee + 7);
    pick(&mut g, 1);
    pick(&mut g, 0);
    answer(&mut g, true);
    assert_eq!(g.gold(), 7);
    read(&mut g);
    assert!(text(&g).contains("Give it a name"));
    assert_eq!(g.breed_phase, phase::NAME);
    for key in *b"moony" {
        g.handle_key(key.into());
    }
    g.handle_key(8);
    g.handle_key(b'x'.into());
    g.breeding_key(true, false, 0);
    assert!(text(&g).contains("Take MOOX with you now?"));
    let born = g.reserve.last().unwrap();
    assert!(!born.egg);
    assert_eq!(born.nickname, "MOOX");
    assert!(born.learned_skills.iter().all(|&s| s == 255 || s < 218));
    // Keep it at the farm, then leave the shrine.
    answer(&mut g, false);
    assert!(text(&g).contains("to the farm"));
    g.breeding_key(true, false, 0);
    g.breeding_key(false, true, 0);
    assert_eq!(g.scene, Scene::Message);
    assert!(g.battle_message.contains("ultimate monsters"));
}

#[test]
fn shrine_checks_age_gender_and_the_party() {
    let (mut g, _dir) = shrine();
    g.party[1].level = 9;
    pick(&mut g, 0);
    pick(&mut g, 1);
    assert_eq!(g.breed_phase, phase::NOTICE);
    assert!(text(&g).contains("not old enough"));
    g.breeding_key(true, false, 0);
    assert_eq!(g.breed_phase, phase::PICK_FIRST);
    g.party[1].level = 10;
    g.party[1].female = false;
    pick(&mut g, 0);
    pick(&mut g, 0);
    assert!(text(&g).contains("same gender"));
    g.breeding_key(true, false, 0);
    assert_eq!(g.breed_phase, phase::PICK_SECOND);
    // With only the two parents travelling, the party would be empty.
    g.party[1].female = true;
    g.party.truncate(2);
    pick(&mut g, 0);
    assert!(text(&g).contains("no monsters left"));
    // A farm monster can be bred instead.
    g.breeding_key(true, false, 0);
    g.breeding_key(false, true, 0);
    g.reserve.push(parent(12, true, 30));
    pick(&mut g, 0);
    pick(&mut g, 1);
    read(&mut g);
    assert_eq!(g.breed_phase, phase::RECORD);
    answer(&mut g, true);
    assert_eq!(g.party.len(), 1);
    assert_eq!(g.reserve.len(), 1);
    assert!(g.reserve[0].egg);
}

#[test]
fn hatched_monster_joins_or_swaps_into_a_full_party() {
    let (mut g, _dir) = shrine();
    g.reserve.push(parent(12, true, 30));
    g.reserve.push(parent(2, false, 30));
    g.set_gold(10_000);
    pick(&mut g, 0);
    let farm = g.party.len();
    pick(&mut g, farm);
    pick(&mut g, farm);
    read(&mut g);
    answer(&mut g, true);
    answer(&mut g, true);
    read(&mut g);
    g.breeding_key(true, false, 0); // keep the species name
    // The party is full: "Send which one to the farm?"
    answer(&mut g, true);
    assert_eq!(g.breed_phase, phase::SEND_WHICH);
    let leaving = g.party[1].clone();
    pick(&mut g, 1);
    assert!(text(&g).contains("sent"));
    assert!(!g.party[1].egg);
    assert_eq!(g.party[1].level, 1);
    assert!(g.reserve.contains(&leaving));
}

#[test]
fn eggs_stay_at_the_farm_and_breeding_state_survives_saves() {
    let (mut g, _dir) = shrine();
    pick(&mut g, 0);
    pick(&mut g, 0);
    pick(&mut g, 0);
    read(&mut g);
    answer(&mut g, true);
    // Storage refuses to move the egg into the party.
    g.scene = Scene::Storage;
    g.storage_choice = g.party.len();
    g.handle_key(13);
    assert!(g.reserve.iter().any(|m| m.egg));
    assert!(g.party.iter().all(|m| !m.egg));
    g.save_game();
    let loaded = resume(&g);
    assert_eq!(loaded.reserve, g.reserve);
    let egg = loaded.reserve.iter().find(|m| m.egg).unwrap();
    assert!(egg.resistances.is_some() && egg.skill_candidates.is_some());
    // A save without the breeding trailer loads species defaults.
    let text = g.encode_save();
    let old: String = text
        .lines()
        .filter(|l| !l.starts_with("BREED"))
        .map(|l| format!("{l}\n"))
        .collect();
    let mut legacy = Game::default();
    legacy.decode_save(&old).unwrap();
    let m = legacy.reserve.last().unwrap();
    assert!(!m.egg && m.resistances.is_none() && m.skill_candidates.is_none());
    assert_eq!(m.parents, [255; 2]);
    assert_eq!(m.resistance(3), species(m.species).resistances[3]);
    // An egg in the travelling party is rejected.
    let mut bad = Game::default();
    let mut tampered = g.clone();
    tampered.party[0].egg = true;
    assert!(bad.decode_save(&tampered.encode_save()).is_err());
}

#[test]
fn learner_upgrades_in_place_and_uses_candidates() {
    let blaze = skill("Blaze");
    let blazemore = skill("Blazemore");
    let mut m = PartyMonster {
        level: 13,
        stats: dwm_port::data::Stats {
            hp: 200,
            mp: 200,
            attack: 200,
            defense: 200,
            agility: 200,
            intelligence: 200,
        },
        learned_skills: [blaze, 255, 255, 255, 255, 255, 255, 255],
        skill_candidates: Some([255; 25]),
        ..PartyMonster::default()
    };
    m.learn_eligible_skills();
    assert!(m.learned_skills.contains(&blazemore));
    assert!(!m.learned_skills.contains(&blaze));
    let heal = skill("Heal");
    let mut candidates = [255; 25];
    candidates[4] = heal as u8;
    m.skill_candidates = Some(candidates);
    m.learn_eligible_skills();
    // Heal is learned from the list, then upgraded to HealMore in place.
    assert!(
        m.learned_skills.contains(&skill("HealMore")),
        "{:?}",
        m.learned_skills
    );
    assert!(!m.learned_skills.contains(&heal));
    assert!(!m.skill_candidates.unwrap().contains(&(heal as u8)));
}

#[test]
fn battles_use_inherited_resistance_ranks() {
    let (mut g, _dir) = new_game();
    let sleep = skill("Sleep");
    let status = dwm_port::data::SKILLS[sleep].status_id as usize - 1;
    g.start_battle(Some(2), false);
    // Rank 0 in the species row lets Sleep land at least sometimes.
    g.party[0].resistances = Some([0; 27]);
    let landed = (0..64).any(|_| {
        g.party[0].ailments = Ailments::NONE;
        g.affect_party(0, sleep, &mut String::new())
    });
    assert!(landed);
    // An inherited rank 3 blocks it every time.
    let mut ranks = [0; 27];
    ranks[status] = 3;
    g.party[0].resistances = Some(ranks);
    for _ in 0..64 {
        g.party[0].ailments = Ailments::NONE;
        assert!(!g.affect_party(0, sleep, &mut String::new()));
    }
}

#[test]
fn npc_breeding_lays_an_egg_with_their_monster() {
    let (mut g, _dir) = new_game();
    let filler = g.party[0].clone();
    g.party = vec![parent(2, false, 9), filler];
    g.reserve.clear();
    g.set_gold(0);
    // Menu 5 with the script's base `$600` and enemy id `$134`.
    g.open_npc_breeding(0x134, 0x600);
    let partner = g.breed_partner.clone().unwrap();
    assert!(text(&g).contains("breed with my"));
    answer(&mut g, true);
    assert_eq!(g.breed_phase, phase::NPC_PICK);
    pick(&mut g, 0);
    assert!(text(&g).contains("low level"));
    read(&mut g);
    g.breeding_key(true, false, 0);
    assert_eq!(g.breed_phase, phase::NPC_PICK);
    g.party[0].level = 20;
    let own = g.party[0].clone();
    pick(&mut g, 0);
    answer(&mut g, true); // this monster
    answer(&mut g, true); // start the ceremony
    answer(&mut g, false); // the journal answer does not stop it
    // `$608` here; `$609` waits for event `$44` back on the field.
    assert!(text(&g).contains("breeding ceremony"));
    assert!(!text(&g).contains("send the egg"));
    read(&mut g);
    g.breeding_key(true, false, 0);
    assert_eq!(g.scene, Scene::Farm);
    // `$0A:$4AD3`: off to the egg scene at map 8.
    assert_eq!(g.story.get(0xd951), 4);
    assert_eq!(g.party.len(), 1);
    let egg = g.reserve.last().unwrap();
    assert!(egg.egg);
    assert_eq!(egg.parents, [own.species as u8, partner.species as u8]);
    // The NPC's master is one foreign ancestor: +2% per stat.
    for i in 0..6 {
        assert_eq!(
            egg.stats.values()[i],
            breeding::inherited_stat(own.stats.values()[i], partner.stats.values()[i], 1)
        );
    }
    assert!(g.breed_partner.is_none());
}

#[test]
fn created_identities_follow_the_rom_tables() {
    let mut m = PartyMonster::from_enemy(484);
    Game::apply_created_identity(484, &mut m);
    assert_eq!(m.nickname, "Dran");
    let mut m = PartyMonster::from_enemy(0x15e);
    Game::apply_created_identity(0x15e, &mut m);
    assert!(m.egg && m.nickname.is_empty());
    let mut m = PartyMonster::from_enemy(2);
    Game::apply_created_identity(2, &mut m);
    assert!(!m.egg && m.nickname.is_empty());
}

#[test]
fn offspring_tendencies_wrap_like_the_rom_and_survive_hatching_and_saves() {
    let (mut g, _dir) = shrine();
    // `$16:$41FF` drops the sum's carry: two neutral parents give `$00`,
    // 200 + 100 gives 22, and sums below 256 halve normally.
    g.party[0].tendencies = [0x80, 0x80, 0xc8, 0x10];
    g.party[1].tendencies = [0x80, 0x7f, 0x64, 0x20];
    let expected = [0x00, 0x7f, 0x16, 0x18];
    pick(&mut g, 0); // BREED
    pick(&mut g, 0);
    pick(&mut g, 0);
    read(&mut g);
    answer(&mut g, true);
    let egg = g.reserve.last().unwrap().clone();
    assert!(egg.egg);
    assert_eq!(egg.tendencies, expected);
    // `$16:$474A` writes the name, skills, WLD and egg flag, never the
    // tendency bytes.
    g.set_gold(breeding::hatch_fee(egg.plus));
    read(&mut g);
    answer(&mut g, true);
    read(&mut g);
    assert_eq!(g.breed_phase, phase::NAME);
    for key in *b"tend" {
        g.handle_key(key.into());
    }
    g.breeding_key(true, false, 0);
    let born = g.reserve.last().unwrap().clone();
    assert!(!born.egg);
    assert_eq!(born.tendencies, expected);
    g.save_game();
    let loaded = resume(&g);
    assert_eq!(loaded.reserve.last().unwrap().tendencies, expected);
}

#[test]
fn the_newborn_is_named_with_its_plus_and_gender_glyph() {
    // `$04:$6583`/`$6598`: "+N" only when the plus is not 0, then `$A7`
    // (male) or `$A8` (female).
    let mut m = parent(2, false, 1);
    m.plus = 0;
    let name = species(m.species).name.as_bytes();
    assert_eq!(breeding::newborn_label(&m), [name, &[0xa7]].concat());
    m.plus = 12;
    m.female = true;
    assert_eq!(
        breeding::newborn_label(&m),
        [name, b"+12", &[0xa8]].concat()
    );
}
