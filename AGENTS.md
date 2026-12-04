# Repository Guidelines

Native Linux Rust (edition 2024) reimplementation of Dragon Warrior Monsters using system SDL2, FreeType, and `game-music-emu` with no third-party crates. Place `Dragon_Warrior_Monsters.gbc` in the repository root.

## Navigation Entrypoints

- `docs/CURRENT_STATUS.md` — Implemented systems, approximations, and gaps.
- `docs/CODE_MAP.md` — Module-by-module map of `src/`, `tools/`, and `tests/`.
- `docs/ROM_RESEARCH.md` — Index into topic files under `docs/research/*.md`.
- `docs/STORY_PARITY.md` — Event opcodes (`$00`–`$65`), chronology, and timing.

## Build, Test & Verification Commands

- `make`: Regenerate missing/stale `data/*.json` and compile `./build/dwm-port`.
- `make check-quiet`: Quiet full check (Rust tests, Python ROM-oracle suite, dummy-driver SDL tests).
- `make check`: Verbose full check; `make lint` (`clippy -D warnings`); `make format` (`cargo fmt --all`).
- Targeted iteration (prefer over full suite while developing):
  - `cargo test --offline -q --test <name>`
  - `python3 -m unittest tests/test_<name>.py`

## Never Read Whole (Context Guardrails)

| Target | Why | Use Instead |
|---|---|---|
| Large `src/*.rs` (`battle`, `story`, `render`, `combat_rules`, `ai_scripts`, `skill_effects`, `game`, `farm`, `save`, `breeding`, `gates`, `platform`, `bin/combat_probe`) | 1,000–4,000 lines | `python3 tools/code_index.py <file>` or `rg -n`, then read < 150-line slices |
| `data/*.json` (~1.7 MB total) | Generated tables | `python3 tools/query_data.py --summary` / `--species` / `--skill` / `--enemy` / `--item` / `--gate` / `--breeding` / `--battle-text` / `--progression` |
| `OUT_DIR/game_data.rs` | Generated at build | Edit `tools/extract_*.py` or `tools/emit_*.py` |
| Large tests (`tests/story_events.rs`, `gameplay.rs`, `gates.rs`) | 980–1,300 lines | `rg -n '^fn ' <file>` + bounded slice; put new feature tests in focused `tests/<feature>.rs` |
| `docs/research/*.md` | 125–440 lines each | Check `docs/ROM_RESEARCH.md` index and read only the matching topic |
| `tools/rom_report.py` | 128-bank dump | Pass `--summary` or `--bank 0xNN` unless all banks are needed |

## Context Hygiene

- Locate with `rg -n` or `python3 tools/code_index.py` before opening files; read bounded line ranges (< 150 lines).
- Bound noisy command output (`| tail -n 50`) and iterate on single tests before running `make check-quiet`.
- Run `make check-quiet` and `make lint` after final edits; keep tests writing saves in temporary directories.

## Style, Testing & Data Safety

- Use 4-space indentation in Rust and Python (Makefile recipes require tabs). Follow `rustfmt`, `clippy -D warnings`, and Python `snake_case`, uppercase constants, type hints, and `argparse`.
- Extractor changes must validate canonical ROM hashes, record counts, boundaries, and byte round trips where applicable.
- Keep `Dragon_Warrior_Monsters.gbc`, extracted copyrighted assets, `data/*.json`, and personal saves (`*.sav`, `*.ss*`, `dwm-save.dat`) out of public commits. Preserve save backward compatibility (`tests/fixtures/`).
- Use concise, imperative commit subjects (e.g., `Decode gate encounter pools`) and distinguish verified ROM behavior from native approximations in docs.
