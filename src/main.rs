use dwm_port::{
    game::{Game, Scene},
    input::HeldMovement,
    platform::{Event, Platform},
    render,
    rng::Rng,
};
fn run() -> Result<(), String> {
    let mut game = Game {
        rng: Rng::from_entropy(),
        ..Game::default()
    };
    let mut frames = None;
    let mut muted = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--mute" => muted = true,
            "--save" => game.save_path = args.next().ok_or("--save requires a path")?.into(),
            "--seed" => {
                game.rng = Rng::seeded(
                    args.next()
                        .ok_or("--seed requires a number")?
                        .parse()
                        .map_err(|_| "Invalid seed")?,
                )
            }
            "--frames" => {
                frames = Some(
                    args.next()
                        .ok_or("--frames requires a number")?
                        .parse::<u64>()
                        .map_err(|_| "Invalid frame count")?,
                )
            }
            "--help" | "-h" => {
                println!(
                    "dwm-port [--save PATH] [--seed NUMBER] [--frames NUMBER] [--mute]\nEnter starts a game; L loads. See README.md for controls."
                );
                return Ok(());
            }
            _ => return Err(format!("Unknown argument: {arg}")),
        }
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
    let mut running = true;
    let mut drawn = 0;
    let mut held = HeldMovement::default();
    let tick_duration = std::time::Duration::from_nanos(70_224 * 1_000_000_000 / 4_194_304);
    let mut story_clock = std::time::Instant::now() + tick_duration;
    while running {
        while let Some(event) = platform.poll_event() {
            match event {
                Event::Quit => running = false,
                Event::Key(27) if game.scene == Scene::Title => running = false,
                Event::Key(dwm_port::platform::F11) => platform.toggle_fullscreen(),
                Event::Key(key) => {
                    held.key_down(&mut game, key);
                }
                Event::KeyUp(key) => held.release(key),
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
            running = false;
        }
    }
    game.save_game();
    Ok(())
}
fn main() {
    if let Err(error) = run() {
        eprintln!("DWM: {error}");
        std::process::exit(1);
    }
}
