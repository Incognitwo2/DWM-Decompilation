use dwm_port::game::*;
#[test]
fn original_cpp_writer_fixture_round_trips_byte_for_byte() {
    // Authored synthetic map/monster values, serialized by the former C++ writer.
    // No ROM graphics or collision screens are embedded in this fixture.
    let fixture = include_str!("fixtures/cpp_v12.save");
    let mut g = Game::default();
    g.decode_save(fixture).unwrap();
    assert_eq!((g.party.len(), g.reserve.len()), (3, 2));
    assert_eq!(g.scene, Scene::Battle);
    assert_eq!(g.active_index, 2);
    assert_eq!(g.round_acted, 3);
    assert_eq!(g.planned_actions[1].kind, ActionKind::Skill);
    assert_eq!(g.planned_actions[1].id, 43);
    assert_eq!(g.enemy_hp, 25);
    assert_eq!(g.enemy_mp, 5);
    assert_eq!(g.party[0].defense(), 60);
    assert_eq!(g.party[0].agility(), 75);
    assert_eq!(g.enemy_accuracy_marks, 2);
    assert_eq!(g.bag, vec![1, 5, 7, 13, 19, 23]);
    assert_eq!(g.floor_items.len(), 2);
    assert_eq!(g.recruitment_score, 410);
    assert_eq!(g.encode_save(), fixture);
}
#[test]
fn truncated_cpp_fixtures_do_not_modify_the_running_game() {
    let mut g = Game::default();
    g.decode_save(include_str!("fixtures/cpp_v12.save"))
        .unwrap();
    let before = g.encode_save();
    for end in (0..before.len()).step_by(19) {
        assert!(
            g.decode_save(&before[..end]).is_err(),
            "unexpected accepted prefix at {end}"
        );
        assert_eq!(g.encode_save(), before);
    }
}
