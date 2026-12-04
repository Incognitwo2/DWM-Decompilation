# Dragon Warrior Monsters: Native Port

Native Linux/PC reimplementation of Dragon Warrior Monsters in Rust (edition 2024), using system SDL2, FreeType, and `game-music-emu` (`libgme`) with no third-party Rust crates. See [docs/CURRENT_STATUS.md](docs/CURRENT_STATUS.md) for implemented systems and known approximations.

> **Disclaimer:** The code, tools, tests, and documentation in this repository
> were written by AI coding assistants. They may contain bugs or inaccuracies,
> including in the documented ROM research, so verify behavior before relying
> on it.

## Development Setup & Commands (Linux)

Install Rust 1.88 or later, Python 3.10 or later, `base-devel`, `sdl2`,
`freetype2`, `game-music-emu`, and a monospace font such as
`ttf-dejavu`. Place the canonical USA ROM (`Dragon_Warrior_Monsters.gbc`) in
the repository root. `make` regenerates ignored local data tables from it.
If the standard font paths are unavailable, the port can find an installed
monospace font through Fontconfig's `fc-match`.

```sh
make                 # Extract missing/stale data and build release binary at ./build/dwm-port
./build/dwm-port     # Launch (optional flags: --save PATH, --seed N, --mute, --frames N)
make check           # Run Rust tests, Python ROM-oracle tests, and dummy-driver SDL tests
make check-quiet     # Quiet variant of `make check`
make lint            # Run Clippy with -D warnings
make format          # Run cargo fmt --all
make clean           # Remove the installed executable and this package's Cargo artifacts
```

Direct Cargo equivalents: `cargo run --offline --release`, `cargo test --offline`, `cargo fmt --all -- --check`, `cargo clippy --offline --all-targets -- -D warnings`.
For a targeted Python oracle run, build its debug probe first with
`cargo build --offline --bin combat-probe` or
`cargo build --offline --bin breeding_probe`, then run
`python3 -m unittest tests/test_<name>.py`.

## Building on macOS and Windows

The ROM is only read at build time: its tables are embedded in the
executable, so the built game needs just the SDL2, FreeType, and `libgme`
shared libraries and a monospace font at runtime. The `Makefile` relies on GNU
`mv`/`install`, so on these platforms build with Cargo directly. Either way,
place `Dragon_Warrior_Monsters.gbc` in the repository root first.

### macOS (Homebrew)

```sh
xcode-select --install       # Apple's C toolchain and linker
brew install rustup python sdl2 freetype game-music-emu fontconfig
rustup-init -y && source "$HOME/.cargo/env"   # skip if Rust 1.88+ is installed
# Homebrew's library directory is not on the default linker path.
export RUSTFLAGS="-L $(brew --prefix)/lib"
cargo build --offline --release
./target/release/dwm-port
```

`fontconfig` provides `fc-match`, which the port uses to find a system
monospace font (such as Menlo) because the Linux font paths do not exist on
macOS.

### Windows (MSYS2)

Install [MSYS2](https://www.msys2.org/), open the **MSYS2 UCRT64** shell, and
use its MinGW toolchain (the MSVC Rust toolchain cannot find these libraries):

```sh
pacman -S --needed git mingw-w64-ucrt-x86_64-{rust,gcc,python,SDL2,freetype,libgme,fontconfig}
cargo build --offline --release
./target/release/dwm-port.exe
```

`fontconfig`'s `fc-match` locates a Windows monospace font (such as Consolas).
To launch the game outside the UCRT64 shell, add `C:\msys64\ucrt64\bin` to
`PATH`, or copy the DLLs listed by
`ldd target/release/dwm-port.exe | grep -i ucrt64` next to the executable.

`--save PATH` selects a save file. The default is `dwm-save.dat` in the working
directory. `--frames N` exits after drawing N frames, and `--frames 0` validates
the arguments without starting SDL.

## Controls

- **Arrows / WASD**: Move, navigate battle commands/skills/menus, or pick targets.
- **Enter / Space / Z**: Confirm/interact; open field menu when nothing is nearby; skip intro/title screens.
- **Tab / C / Escape**: Open field menu (`INFO` / `SKIL` / `ITEM` / `OPTN`). **Escape / X** backs out of menus. **Escape** quits from the title screen when no dialog is open.
- **P / I / M / H**: Open party (`P`), 20-slot bag (`I`, `D` discards), dungeon floor overview (`M`), or active monster recovery skills (`H`).
- **R / B (legacy/sandbox farm)**: Farm storage list (`R`) and breeding shrine menu (`B`).
- **Naming screen**: Arrows/WASD move over letters, Enter/Z adds one, Escape/X/Backspace deletes, Tab jumps to `END`; `END` asks `YES/NO`.
- **Battle grid**: `FIGHT` (all act on tactic), `PLAN` (`CHARGE`/`MIXED`/`CAUTIOUS`/`COMMAND` -> `ATK`/`SKIL`/`DEF`), `ITEM` (hero item turn), `RUN` (`Give up?` in arena).
- **F11**: Toggle integer-scaled fullscreen.
- **Game controllers**: D-pad/left stick move, A (bottom) confirms, B (right) backs out, Start opens field menu, Select opens floor overview, L/R shoulders open party/bag.

## Repository Overview

- `src/`: Rust runtime (`dwm_port` library, `main.rs`, and `bin/combat_probe.rs` / `bin/breeding_probe.rs`).
- `tools/`: Python ROM extractors, Rust data emitters (`build.rs`), headless SM83 CPU reference (`sm83.py`), and read-only query/index CLI helpers (`query_data.py`, `code_index.py`, `rom_report.py`).
- `data/*.json`: Local ROM-derived tables (ignored by Git); Cargo embeds generated constants from `OUT_DIR`.
- `tests/`: Rust integration tests (`*.rs`), Python ROM-oracle suites (`test_*.py`), and save fixtures (`tests/fixtures/`).

## Documentation

- [docs/CURRENT_STATUS.md](docs/CURRENT_STATUS.md) — Summary of verified systems, approximations, and remaining gaps.
- [docs/CODE_MAP.md](docs/CODE_MAP.md) — Module-by-module map of `src/`, `tools/`, and `tests/`.
- [docs/SYSTEMS.md](docs/SYSTEMS.md) — Detailed prose on gameplay systems, save formats, ROM research commands, and verification.
- [docs/ROM_RESEARCH.md](docs/ROM_RESEARCH.md) — Topic index into `docs/research/*.md` (ROM bank addresses and formulas).
- [docs/STORY_PARITY.md](docs/STORY_PARITY.md) — Event opcode parity (`$00`–`$65`), chronology, softlock checks, and frame timing.
- [docs/RUST_MIGRATION.md](docs/RUST_MIGRATION.md) — Native FFI boundary, save compatibility, and migration notes.

## ROM & Data Safety

Keep `Dragon_Warrior_Monsters.gbc`, extracted copyrighted assets, `data/*.json`, and personal saves (`*.sav`, `*.ss*`, `dwm-save.dat`) out of public commits.
