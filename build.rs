use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=Dragon_Warrior_Monsters.gbc");
    println!("cargo:rerun-if-changed=tools");
    // tools/sound_driver.py runs the cartridge driver on this interpreter.
    println!("cargo:rerun-if-changed=tests/sm83_leaf.py");
    println!("cargo:rerun-if-changed=data");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("game_data.rs");
    let status = Command::new("python3")
        .arg("tools/emit_rust_data.py")
        .arg("--output")
        .arg(out)
        .status()
        .expect("Python 3 is required to extract local ROM data");
    assert!(
        status.success(),
        "ROM extraction failed; place the canonical USA ROM in the repository root"
    );
}
