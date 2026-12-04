# Codebase Map

## Rust Runtime (`src/`)

### Entry, State & Platform
- `src/main.rs` — CLI flags (`--save`, `--seed`, `--frames`, `--mute`), frame loop, and shutdown checkpoint status.
- `src/lib.rs` — Library module exports and generated `OUT_DIR/game_data.rs` inclusion.
- `src/game.rs` — Core owned game state (`Game`, `Scene`, `PartyMonster`), progression, and state helpers.
- `src/platform.rs` — SDL2, FreeType, and `libgme` FFI, including controller input and system font fallback.
- `src/save.rs` — Atomic checkpoint writes, recovery copies, and transactional readers for formats 1–15.
- `src/rng.rs` — Shared random generator (`$00:$12D0`, `$C899:$C89A`) for field, battle, and native sampling.
- `src/audio.rs` — Game-facing sound/music IDs and request wrappers.

### Combat & Monsters
- `src/battle.rs` — Command grid (`FIGHT`/`PLAN`/`ITEM`/`RUN`), ordered rounds, and action execution.
- `src/combat_rules.rs` — Pure-integer ROM arithmetic (damage, crit, accuracy, guards, wards, stats, join).
- `src/skill_effects.rs` — Special skill effect resolution, reflections, redirections, revivals, and Chance.
- `src/ai_scripts.rs` — Bank `$57` per-skill action AI scripts and tactic selection.
- `src/join_score.rs` — Battle recruitment score (`DB83`/`DB84`) writers (meat, heals, cures, staves).
- `src/formation.rs` — Wild and scripted multi-monster enemy team construction.
- `src/battle_anim.rs` — Battle hit blink/shake animations and spell effect playback (`$5F`).
- `src/breeding.rs` — Special/family recipe resolution, offspring stats/tendencies, `$06:$4F9A` skill learner, shrine flow.

### Field, Gates & Story
- `src/field.rs` — Authored ROM towns/rooms, NPC placement, and early-room doors.
- `src/world.rs` — Procedural dungeon floor exploration, encounters, loot, stairs, and gate transitions.
- `src/gates.rs` — Gate configs (`$16:$70A6`), floor carving, special rooms, and encounter pools.
- `src/walking.rs` — Fractional 3/4-pixel player motion, tile stepping, and party follower trails.
- `src/camera.rs` — 160x128 screen-based field camera and 8-pixel edge scrolling.
- `src/npc.rs` — Authored NPC patrols, turning, and gate master encounters (`$06`).
- `src/story.rs` — Bank `$04` event VM interpreter, dialogue runner, and cutscene snapshots.
- `src/arena.rs` — Arena registration (`$09:$5B64`) and 3-match tournament flow.
- `src/farm.rs` — Pulio's farm menu (`DROP OFF`, `PICK UP`, `CHECK`, `SEPARATE`, `SLEEP`).
- `src/shop.rs` — Bazaar shop stock lists, quotes, pricing, and transactions.
- `src/recovery.rs` — Out-of-battle `SKIL` menu (`$07:$5362`, healing, cures, StepGuard, MapMagic, Whistle).
- `src/field_items.rs` — Out-of-battle bag item checks and effects (`$03:$69AB`/`$6E30`).

### UI, Intro & Cinemas
- `src/intro.rs` — Boot logos, shooting stars, title screen, title menu, and play clock.
- `src/input.rs` — Headless keyboard/controller/menu state transitions, including OPTN (TEXT SPD, CH ORDER, CH PLAN, JOURNAL).
- `src/message.rs` — Message window: text-code markers, window pages, typing, `$EC` waits by message speed (`C8EE`).
- `src/render.rs` — 160×144 SDL presentation for field, battle, menus, and windows.
- `src/text_window.rs` — ROM typewriter text window open/scroll/close timing (`$06:$67B5`).
- `src/naming.rs` — Naming screen (`$04` menu 15, `$09:$6120`) for hero, recruits, and newborns.
- `src/effects.rs` — CGB palette fades, flashes, and warps (`$17`).
- `src/wipe.rs` — Battle entry tile wipes (`$13:$7366`).
- `src/cinema.rs` — Recorded bank `$02` cinemas, spirit birth, staff roll, and `TO BE CONTINUED` prompt.

### Oracle Probe Binaries (`src/bin/`)
- `src/bin/combat_probe.rs` — Line-protocol CLI exposing `combat_rules` to Python ROM-oracle tests.
- `src/bin/breeding_probe.rs` — Line-protocol CLI exposing `breeding` rules to Python ROM-oracle tests.

## Python Tools (`tools/`)
- **Build & Emitters**: `cargo_binary.py` reads Cargo's executable paths for Make. `build.rs` invokes `emit_rust_data.py`, which coordinates the audio, effect, graphics, and story emitters.
- **ROM Extractors (`data/*.json`)**: `extract_monsters.py`, `extract_enemy_stats.py`, `extract_progression.py`, `extract_skills.py`, `extract_breeding.py`, `extract_gate_data.py`, `extract_items.py`, `extract_battle_text.py`, `extract_graphics.py`, `extract_intro.py`, `extract_story.py`, `rom_lz.py`.
- **Recorders & CPU Reference**: `sm83.py` (cycle-counted GBC CPU), `cinema_recorder.py`, `effect_recorder.py`, `sound_driver.py`, `battle_rng_trace.py`.
- **Inspection & Agent Query Helpers**: `query_data.py` (query `data/*.json`), `code_index.py` (symbol outline / large files), `rom_report.py` (`--summary` / `--bank`), `gb_disasm.py`, `gbc_tiles.py`.
- **Progress Report**: `progress_report.py` (with the `progress_report.html` template) writes a decomp.dev-style page to `build/progress/index.html`: reachable ROM functions found from the vectors and `rst $10` far calls, marked ported (cited in `src/`) or documented (cited elsewhere), event opcode parity, and per-commit history (`--no-history` skips it).

## Tests (`tests/`)
- **Combat & AI**: `combat_rules` via `tests/test_rom_*.py`, `tests/action_ai.rs`, `tests/battle_soak.rs`, `tests/battle_text.rs`, `tests/guards.rs`, `tests/high_jump.rs`, `tests/party_call.rs`, `tests/special_skills.rs`, `tests/spell_effects.rs`, `tests/tactics.rs`, `tests/tendency.rs`, `tests/wards.rs`, `tests/battle_end_jingles.rs`.
- **Field, Gates & Exploration**: `tests/gates.rs`, `tests/world_graph.rs`, `tests/walking.rs`, `tests/rom_field.rs`, `tests/recovery.rs`, `tests/field_items.rs`, `tests/shop.rs`.
- **Story, Arena & Cinemas**: `tests/story_events.rs`, `tests/story_assets.rs`, `tests/story_rewards.rs`, `tests/opening.rs`, `tests/playthrough.rs`, `tests/arena.rs`, `tests/cinemas.rs`, `tests/spirit_birth.rs`, `tests/staff_roll.rs`, `tests/typewriter.rs`, `tests/hero_codes.rs`, `tests/letter_sheets.rs`.
- **Roster, Saves, UI & Audio**: `tests/breeding.rs`, `tests/farm.rs`, `tests/naming.rs`, `tests/recruitment.rs`, `tests/intro.rs`, `tests/ui.rs`, `tests/options.rs`, `tests/beast_tail.rs`, `tests/save_compatibility.rs`, `tests/save_roundtrip.rs`, `tests/audio_engine.rs`, `tests/gameplay.rs`, `tests/fidelity.rs`, `tests/sdl_smoke.rs` (ignored; runs under `SDL_VIDEODRIVER=dummy`).
- **Command-Line Checks** — `tests/cli.rs` verifies launcher flags and probe save isolation.
- **Python ROM Oracles & Tooling** — `tests/test_rom_*.py`, `tests/test_disasm.py`, `tests/test_query_tools.py`, `tests/test_atomic_output.py`, and `tests/sm83_leaf.py`. Make runs the Python suite in a disposable working directory through `tests/__main__.py`.
