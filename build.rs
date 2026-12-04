use std::{env, fs, path::PathBuf, process::Command};

fn watch_files(directory: &str, extension: &str, excluded: &[&str]) {
    let mut paths: Vec<_> = fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("Could not list {directory}: {error}"))
        .map(|entry| entry.expect("Could not read build input entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == extension))
        .filter(|path| !excluded.iter().any(|name| path.ends_with(name)))
        .collect();
    paths.sort_unstable();
    for path in paths {
        println!("cargo:rerun-if-changed={}", path.display());
    }
}

fn main() {
    println!("cargo:rerun-if-changed=Dragon_Warrior_Monsters.gbc");
    // tools/sound_driver.py runs the cartridge driver on this interpreter.
    println!("cargo:rerun-if-changed=tests/sm83_leaf.py");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("game_data.rs");
    let status = Command::new("python3")
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .arg("tools/emit_rust_data.py")
        .arg("--output")
        .arg(out)
        .status()
        .expect("Python 3 is required to extract local ROM data");
    assert!(
        status.success(),
        "Generating game data failed ({status}). See the Python error above."
    );
    // These standalone commands never participate in generating the Rust data.
    watch_files(
        "tools",
        "py",
        &[
            "cargo_binary.py",
            "code_index.py",
            "query_data.py",
            "rom_report.py",
        ],
    );
    watch_files("data", "json", &[]);
}
