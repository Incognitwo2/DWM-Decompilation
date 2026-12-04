mod common;

use common::TestDir;
use std::{
    ffi::OsStr,
    fs,
    io::Write as _,
    os::unix::ffi::OsStrExt,
    process::{Command, Stdio},
};

#[test]
fn a_save_path_can_contain_non_utf8_bytes() {
    let dir = TestDir::new();
    let save_path = dir.0.join(OsStr::from_bytes(b"profile-\xff.dat"));
    let output = Command::new(env!("CARGO_BIN_EXE_dwm-port"))
        .env("SDL_VIDEODRIVER", "dummy")
        .env("SDL_RENDER_DRIVER", "software")
        .args(["--mute", "--frames", "1", "--save"])
        .arg(&save_path)
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!save_path.exists());
}

#[test]
fn a_zero_frame_run_needs_no_video_driver() {
    let output = Command::new(env!("CARGO_BIN_EXE_dwm-port"))
        .env("SDL_VIDEODRIVER", "unavailable-video-driver")
        .args(["--mute", "--frames", "0"])
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn an_empty_save_path_is_rejected_before_launch() {
    let output = Command::new(env!("CARGO_BIN_EXE_dwm-port"))
        .args(["--save", "", "--frames", "0"])
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("--save requires a path"));
}

#[test]
fn combat_probes_leave_the_default_save_untouched() {
    let dir = TestDir::new();
    let save_path = dir.0.join("dwm-save.dat");
    let contents = b"existing save fixture";
    fs::write(&save_path, contents).unwrap();

    for (mode, input) in [
        ("--story-trace", "1\n"),
        (
            "--battle-round",
            "123 1 10 10 0 0 8 8 8 8 0 128 128 128 128 1 10 58\n",
        ),
    ] {
        let mut probe = Command::new(env!("CARGO_BIN_EXE_combat-probe"))
            .current_dir(&dir.0)
            .arg(mode)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        probe
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let output = probe.wait_with_output().unwrap();
        assert!(
            output.status.success(),
            "{mode}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(fs::read(&save_path).unwrap(), contents);
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
    }
}
