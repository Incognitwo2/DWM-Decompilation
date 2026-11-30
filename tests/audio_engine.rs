mod common;
use common::*;
use dwm_port::audio::AudioEvent;

#[test]
fn a_later_sound_in_the_same_frame_replaces_the_earlier_one() {
    let (mut g, _dir) = new_game();
    g.audio_events.clear();
    g.play_sound(0x59);
    g.play_sound(0x5c);
    assert_eq!(g.audio_events, vec![AudioEvent::Sound(0x5c)]);
}

#[test]
fn text_voice_blips_once_per_character() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.story_say(0x680);
    assert_eq!(g.story.get(0xc840), 0x5b);
    g.audio_events.clear();
    for _ in 0..8 {
        g.tick_story();
    }
    let blips = g
        .audio_events
        .iter()
        .filter(|e| **e == AudioEvent::Sound(0x5b))
        .count();
    assert!(blips >= 1, "{:?}", g.audio_events);
    // Text 6 opens with `$E9 $60` and has no voice.
    g.audio_events.clear();
    g.story_say(6);
    assert_eq!(g.story.get(0xc826) & 1, 0);
    assert_eq!(g.audio_events, vec![AudioEvent::Sound(0x60)]);
}

#[test]
fn fading_out_the_screen_fades_the_music_to_silence() {
    let (mut g, _dir) = new_game();
    g.story.enabled = true;
    g.start_rom_fade(8);
    g.audio_events.clear();
    for _ in 0..40 {
        g.tick_music_fade();
    }
    let volumes: Vec<u8> = g
        .audio_events
        .iter()
        .filter_map(|e| match e {
            AudioEvent::Volume(v) => Some(*v),
            _ => None,
        })
        .collect();
    // `$1BD5` halves interval 2 on a Game Boy Color; `$1C18` then steps
    // every interval + 1 frames, 7 steps from `$77` to 0.
    assert_eq!(volumes, vec![0x66, 0x55, 0x44, 0x33, 0x22, 0x11, 0x00]);
    assert_eq!(g.audio_events.last(), Some(&AudioEvent::Music(0)));
    // Interval 0 (speed 3) leaves the music alone (`$1BE2`), and so does
    // interval 1 (speed 4), which halving turns into 0 (`$1C25`).
    for speed in [3, 4] {
        let (mut g, _dir) = new_game();
        g.start_rom_fade(speed);
        g.audio_events.clear();
        for _ in 0..40 {
            g.tick_music_fade();
        }
        assert!(g.audio_events.is_empty(), "{speed}");
    }
}
