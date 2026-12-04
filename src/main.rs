use dwm_port::{
    game::{Game, Scene},
    input::HeldMovement,
    platform::{Event, Platform},
    render,
    rng::Rng,
};

fn escape_closes_window(game: &Game) -> bool {
    game.scene == Scene::Title && !game.front_end.summary && game.front_end.notice.is_none()
}

fn run() -> Result<(), String> {
    let mut game = Game {
        rng: Rng::from_entropy(),
        ..Game::default()
    };
    let mut frames = None;
    let mut muted = false;
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--mute") => muted = true,
            Some("--save") => {
                game.save_path = args
                    .next()
                    .filter(|path| !path.is_empty())
                    .ok_or("--save requires a path")?
                    .into();
            }
            Some("--seed") => {
                game.rng = Rng::seeded(
                    args.next()
                        .ok_or("--seed requires a number")?
                        .to_str()
                        .and_then(|value| value.parse().ok())
                        .ok_or("Invalid seed")?,
                )
            }
            Some("--frames") => {
                frames = Some(
                    args.next()
                        .ok_or("--frames requires a number")?
                        .to_str()
                        .and_then(|value| value.parse::<u64>().ok())
                        .ok_or("Invalid frame count")?,
                )
            }
            Some("--help" | "-h") => {
                println!(
                    "dwm-port [--save PATH] [--seed NUMBER] [--frames NUMBER] [--mute]\nUse Enter to confirm and choose CONTINUE on the title menu to load a save."
                );
                return Ok(());
            }
            _ => return Err(format!("Unknown argument: {}", arg.to_string_lossy())),
        }
    }
    if frames == Some(0) {
        return Ok(());
    }
    let mut platform = Platform::new()?;
    let mut audio = if muted {
        None
    } else {
        match dwm_port::platform::NativeAudio::new(&platform) {
            Ok(audio) => Some(audio),
            Err(error) => {
                eprintln!("DWM audio unavailable: {error}");
                None
            }
        }
    };
    game.boot_front_end();
    let mut drawn = 0;
    let mut held = HeldMovement::default();
    let tick_duration = std::time::Duration::from_nanos(70_224 * 1_000_000_000 / 4_194_304);
    let mut story_clock = std::time::Instant::now() + tick_duration;
    'frame: loop {
        while let Some(event) = platform.poll_event() {
            match event {
                Event::Quit => break 'frame,
                Event::Key(27) if escape_closes_window(&game) => break 'frame,
                Event::Key(dwm_port::platform::F11) => {
                    if let Err(error) = platform.toggle_fullscreen() {
                        eprintln!("DWM could not change fullscreen mode: {error}");
                    }
                }
                Event::Key(key) => {
                    held.key_down(&mut game, key);
                }
                Event::KeyUp(key) => held.release(key),
                Event::ControllerKey {
                    source,
                    key,
                    pressed: true,
                } => held.key_down_from(&mut game, source, key),
                Event::ControllerKey { source, key, .. } => held.release_from(source, key),
                Event::ControllerRemoved(id) | Event::ControllerRemapped(id) => {
                    held.release_controller(id);
                }
                Event::FocusLost => held.clear(),
                Event::Other => {}
            }
        }
        if !matches!(game.scene, Scene::Farm | Scene::Dungeon) {
            held.clear();
        }
        let mut ticks = 0;
        while std::time::Instant::now() >= story_clock && ticks < 4 {
            // `$00:$02DB`: the frame wait steps the generator while idle.
            game.rng.idle_step();
            game.tick_walking(held.direction());
            game.tick_story();
            story_clock += tick_duration;
            ticks += 1;
        }
        if ticks == 4 && std::time::Instant::now() >= story_clock {
            story_clock = std::time::Instant::now() + tick_duration;
        }
        if let Some(output) = &mut audio
            && let Err(error) = output.pump(&mut game)
        {
            eprintln!("DWM audio stopped: {error}");
            audio = None;
        }
        if audio.is_none() {
            game.audio_events.clear();
        }
        render::draw(&mut game, &mut platform);
        drawn += 1;
        if frames.is_some_and(|limit| drawn >= limit) {
            break;
        }
        if !platform.uses_vsync() {
            std::thread::sleep(story_clock.saturating_duration_since(std::time::Instant::now()));
        }
    }
    game.autosave()
        .map_err(|error| format!("Save failed for {}: {error}", game.save_path.display()))
}
fn main() {
    if let Err(error) = run() {
        eprintln!("DWM: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_quits_only_from_the_title_without_a_dialog() {
        let mut game = Game::default();
        game.boot_front_end();
        assert!(escape_closes_window(&game));

        game.front_end.summary = true;
        assert!(!escape_closes_window(&game));
        game.front_end.summary = false;
        game.front_end.notice = Some(0);
        assert!(!escape_closes_window(&game));

        game.front_end.notice = None;
        game.scene = Scene::Farm;
        assert!(!escape_closes_window(&game));
    }
}
