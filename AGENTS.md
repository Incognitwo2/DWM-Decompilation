# Repository Guidelines

## Project Structure & Module Organization

This project reimplements Dragon Warrior Monsters as a native Linux application in Rust (edition 2024), using SDL2 and FreeType with no third-party crates.

- `src/*.rs`: the `dwm_port` library (`game`, `story`, `battle`, `render`, `save`, `walking`, ...) and `main.rs` entry point.
- `src/bin/combat_probe.rs`: combat probe used by the Python ROM-oracle tests.
- `build.rs`: runs `tools/emit_rust_data.py` to generate `game_data.rs` in Cargo's `OUT_DIR`.
- `tools/`: Python ROM inspection, extraction, and Rust data generation scripts.
- `data/*.json`: generated local game tables, ignored by Git.
- Generated `game_data.rs` (in `OUT_DIR`): edit extractors or the emitter instead.
- `build/dwm-port`: compiled application copied from `target/release`.
- `tests/`: Rust integration tests (`*.rs`, shared helpers in `tests/common/`) and Python ROM-oracle tests (`test_*.py`).
- `README.md`: setup, controls, research findings, and known approximations.

Graphics and maps include placeholders; keep ROM-derived assets local.

## Build, Test, and Development Commands

Install `rust`, `base-devel`, `sdl2`, `freetype2`, and `game-music-emu` on Artix, and ensure Python 3 and `pkg-config` are available. Place `Dragon_Warrior_Monsters.gbc` in the repository root.

- `make`: regenerate missing or outdated data and compile the application (`cargo build --offline --release`).
- `make check`: Rust tests, Python ROM-oracle tests, and SDL tests (dummy video/audio drivers).
- `make lint` / `make format`: Clippy with `-D warnings` / rustfmt.
- `./build/dwm-port`: launch from the repository root; saves use the current directory.
- `make clean`: remove `build/` and Cargo output; the next build regenerates the data and binary.
- `python3 tools/rom_report.py Dragon_Warrior_Monsters.gbc`: inspect cartridge metadata.
- `make data/gate_generation.json`: regenerate gate and encounter data explicitly.

## Coding Style & Naming Conventions

Use four-space indentation in Rust and Python; Makefile recipes require tabs. Rust follows standard conventions (`PascalCase` types, `snake_case` functions, `SCREAMING_SNAKE_CASE` constants) and rustfmt. Python uses `snake_case`, uppercase constants, type hints, and `argparse` entry points. Keep `make lint` clean.

## Testing Guidelines

Run `make check` and keep it passing. Also exercise changed gameplay paths manually, including save/load compatibility. Use temporary working directories for checks that write saves. Extractor changes should validate canonical ROM hashes, record counts, boundaries, and byte round trips where applicable. Document what was checked and any unverified behavior.

## Commit & Pull Request Guidelines

Git history is unavailable in this checkout, so no established commit convention can be confirmed. Use concise, imperative subjects, such as `Decode gate encounter pools`. Pull requests should describe behavior changes, validation commands, remaining approximations, and relevant ROM bank/address evidence. Link issues when available and include screenshots for visible changes.

## ROM Research & Data Safety

Keep the ROM, extracted copyrighted assets, generated tables, and personal saves out of public commits. Preserve existing saves and backward compatibility. Prioritize core gameplay; distinguish verified ROM behavior from native approximations in documentation.
