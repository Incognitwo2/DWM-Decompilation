mod common;
use common::*;
use dwm_port::{game::*, recovery};

fn party() -> (Game, TestDir) {
    let (mut g, dir) = new_game();
    g.party.push(g.party[0].clone());
    g.party[0].mp = 200;
    g.party[0].stats.mp = 200;
    (g, dir)
}

#[test]
fn a_cast_that_does_nothing_costs_no_mp() {
    let (mut g, _dir) = party();
    let heal = skill("Heal");
    g.party[1].hp = g.party[1].stats.hp;
    g.cast_field_skill(heal, 1);
    assert_eq!(g.party[0].mp, 200);
    assert!(g.battle_message.contains("CASTS HEAL!"));
    assert!(g.battle_message.contains("BUT NOTHING HAPPENS!"));
    // Not enough MP.
    g.party[1].hp = 1;
    g.party[0].mp = 1;
    g.cast_field_skill(heal, 1);
    assert!(g.battle_message.contains("BUT NOT ENOUGH MP!"));
    assert_eq!(g.party[1].hp, 1);
    // A fallen target cannot be healed, only revived.
    g.party[0].mp = 200;
    g.party[1].hp = 0;
    g.cast_field_skill(heal, 1);
    assert_eq!((g.party[1].hp, g.party[0].mp), (0, 200));
    g.party[1].hp = 5;
    g.cast_field_skill(skill("Revive"), 1);
    assert!(g.battle_message.contains("NOTHING HAPPENS"));
    // Heal rolls 30..=40, capped at the maximum.
    g.party[1].stats.hp = 500;
    g.party[1].hp = 1;
    g.cast_field_skill(heal, 1);
    assert!((31..=41).contains(&g.party[1].hp), "{}", g.party[1].hp);
    assert!(g.battle_message.contains("WOUND HEALS"));
    assert_eq!(g.party[0].mp, 200 - dwm_port::data::SKILLS[heal].mp_cost);
}

#[test]
fn vivify_can_fail_and_revive_always_works() {
    let (mut g, _dir) = party();
    let vivify = skill("Vivify");
    let (mut revived, mut failed) = (0, 0);
    for _ in 0..64 {
        g.party[0].mp = 200;
        g.party[1].hp = 0;
        g.party[1].ailments = Ailments(Ailments::CURSED);
        g.cast_field_skill(vivify, 1);
        // MP is spent either way.
        assert_eq!(g.party[0].mp, 190);
        if g.party[1].hp == 0 {
            failed += 1;
            assert!(g.battle_message.contains("DOES NOT REVIVE"));
        } else {
            revived += 1;
            assert_eq!(g.party[1].hp, (g.party[1].stats.hp / 2).max(1));
            assert!(g.party[1].ailments.is_empty());
        }
    }
    assert!(revived > 0 && failed > 0);
    g.party[1].hp = 0;
    g.cast_field_skill(skill("Revive"), 1);
    assert_eq!(g.party[1].hp, g.party[1].stats.hp);
    assert!(g.battle_message.contains("IS REVIVED"));
}

#[test]
fn only_the_rom_field_skills_can_be_used() {
    let (mut g, _dir) = party();
    for name in ["NumbOff", "DeChaos", "Blaze"] {
        g.party[1].ailments = Ailments(Ailments::PARALYZED | Ailments::CONFUSED);
        g.cast_field_skill(skill(name), 1);
        assert_eq!(g.battle_message, "CANNOT USE NOW.");
        assert_eq!(g.party[0].mp, 200);
    }
    // The grid lists every learned skill.
    let blaze = skill("Blaze");
    g.party[0].learned_skills = [blaze, skill("Heal"), 255, 255, 255, 255, 255, 255];
    assert_eq!(g.field_skill_list(), vec![blaze, skill("Heal")]);
    assert!(!recovery::FIELD_USABLE.contains(&blaze));
    // HealUs names the hurt living members and heals each of them.
    g.party[0].hp = g.party[0].stats.hp;
    g.party[1].hp = 1;
    g.cast_field_skill(skill("HealUs"), 0);
    assert!(g.party[1].hp > 1);
    assert_eq!(g.battle_message.matches("WOUND HEALS").count(), 1);
    // Whistle needs a maze floor.
    g.cast_field_skill(skill("Whistle"), 0);
    assert!(g.battle_message.contains("WHISTLES!"));
    assert!(g.battle_message.contains("NOTHING HAPPENS"));
}

#[test]
fn the_skil_menu_asks_who_casts_first() {
    let (mut g, _dir) = party();
    let heal = skill("Heal");
    g.party[1].learned_skills = [heal, 255, 255, 255, 255, 255, 255, 255];
    g.party[1].mp = 20;
    g.party[0].hp = 1;
    g.open_field_menu();
    g.handle_key(dwm_port::input::DOWN);
    g.handle_key(13);
    assert_eq!(g.scene, Scene::FieldSkills);
    assert_eq!(g.field_caster, None);
    // The second monster casts Heal on the first.
    g.handle_key(dwm_port::input::DOWN);
    g.handle_key(13);
    assert_eq!(g.field_caster, Some(1));
    assert_eq!(g.field_skill_list(), vec![heal]);
    // B steps back to the party list, on the caster.
    g.handle_key(b'x'.into());
    assert_eq!((g.field_caster, g.target_choice), (None, 1));
    g.handle_key(13);
    g.handle_key(13);
    assert!(g.in_target_menu);
    g.handle_key(dwm_port::input::UP);
    g.handle_key(13);
    assert!(g.party[0].hp > 1);
    assert_eq!(g.party[1].mp, 20 - dwm_port::data::SKILLS[heal].mp_cost);
    assert_eq!(g.party[0].mp, 200);
    assert_eq!(g.field_caster, None);
}

#[test]
fn a_knocked_out_monster_cannot_cast() {
    let (mut g, _dir) = party();
    g.party[1].hp = 0;
    g.open_field_menu();
    g.handle_key(dwm_port::input::DOWN);
    g.handle_key(13);
    g.handle_key(dwm_port::input::DOWN);
    g.handle_key(13);
    assert_eq!(g.scene, Scene::Message);
    assert_eq!(
        g.battle_message,
        "CANNOT USE SKILLS OF A KNOCKED OUT MONSTER."
    );
    assert_eq!(g.field_caster, None);
    dismiss(&mut g);
    assert_eq!(g.scene, Scene::Farm);
}
