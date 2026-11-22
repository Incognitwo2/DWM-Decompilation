mod common;
use common::*;

/// The same list as tests/test_rom_spirit_birth.py, which runs `$02:$5FD6`.
const TIMELINE: [(u32, u8); 15] = [
    (479, 1),
    (599, 2),
    (719, 3),
    (839, 4),
    (899, 5),
    (1099, 6),
    (1279, 7),
    (1449, 8),
    (1450, 9),
    (1601, 10),
    (1781, 11),
    (1961, 12),
    (1962, 13),
    (1992, 14),
    (1993, 0),
];

#[test]
fn spirit_birth_follows_the_rom_timeline() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.rom_room = Some(8);
    g.story.set(0xd951, 7);
    let (mut timeline, mut lights, mut state) = (vec![], vec![], 0);
    for frame in 0..3000u32 {
        let counter = u16::from_le_bytes([g.story.get(0xc8a6), g.story.get(0xc8a7)]) + 1;
        let [low, high] = counter.to_le_bytes();
        g.story.set(0xc8a6, low);
        g.story.set(0xc8a7, high);
        let before = g.story.get(0xd9cb);
        assert!(g.tick_shrine_birth());
        if g.story.get(0xc0fc) != state {
            state = g.story.get(0xc0fc);
            timeline.push((frame, state));
        }
        if g.story.get(0xd9cb) != before {
            lights.push((frame, g.story.get(0xd9cb)));
        }
        if frame == 1981 {
            // State 13 (`$681F`): counts 6–11, 18–23 and 30 light the palette.
            assert_eq!((g.story.get(0xc89b), g.story.get(0xc89c)), (0xc1, 0xd2));
        }
        if g.story.get(0xd951) == 8 {
            break;
        }
    }
    assert_eq!(timeline, TIMELINE);
    assert_eq!(lights, [(1099, 1), (1962, 2), (1993, 0)]);
    assert_eq!(g.story.get(0xf310), 2, "the field reloads after the fade");
}
