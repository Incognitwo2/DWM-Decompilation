# Rust runtime migration

The playable SDL application is implemented entirely in Rust. There is no C++
gameplay library, subprocess, generated C++ header, or emulator behind it.
Python extraction tools and the small test-only SM83 interpreter remain separate
from the runtime so the ROM comparisons retain an independent reference.

## Build and native boundary

`Cargo.toml` has no third-party crate dependencies. `build.rs` runs
`tools/emit_rust_data.py`, which validates the local canonical ROM, refreshes
extracted JSON when its inputs change, and writes typed Rust constants to Cargo's
`OUT_DIR`. Cargo reuses generated data across edits to the query tool, code index,
and ROM report. The Rust toolchain's C linker links the system SDL2, FreeType,
and libgme libraries.

`make` builds offline with Cargo and installs the release executable at the
existing `build/dwm-port` path. It uses the executable path reported by Cargo,
including when Cargo is configured with a target triple. `cargo run --offline
--release` works directly.
SDL renders to a 160×144 logical canvas. Integer scaling keeps pixels even at
larger sizes, and fractional scaling keeps the full canvas visible in smaller
windows. The port paces frames against the game clock when SDL reports that
the renderer is running without vsync. FreeType supplies the monospace glyphs
used by native menus.

`src/platform.rs` owns native handles, polls the SDL event union, and caches owned
FreeType glyph points. SDL ownership is exclusive, cleanup works on initialization
failures, and platform handles cannot move between threads. Other gameplay and
presentation modules forbid unsafe Rust. They operate on owned state and indices
rather than native pointers or references invalidated by roster changes.

## Feature and save compatibility

The migration retains the farm, storage, breeding, progression, connected dungeon
screens, encounters, floor loot, inventory, field recovery, recruitment, feeding,
ordered battle commands, skills, ailments, modified stats, accuracy marks,
critical hits, elemental/family cuts, and multi-hit actions. Native opposing teams
now support the arena and scripted group battles. The event VM resumes rank
unlocks, mandatory Anger/Reflection quests, finals and the homecoming epilogue. The original port's
known approximations remain documented in README.md and ROM_RESEARCH.md.

Save format 12 remains available for legacy mode; readers now accept versions
1–15. Version 13 adds the early ROM room ID and maze graphics metadata. Version
14 adds original-event flags, dialogue/motion snapshots and monster nicknames,
and permits the opening’s empty party. Version 15 adds an explicit story-mode
flag for legacy journeys visiting higher gates, retaining their gate/depth data
without starting the intro. Story journeys continue using version 14. Writes use
a unique temporary file beside the checkpoint, sync the contents, and rename the
file into place. Optional trailers store newer state such as tendencies, wards,
ailments, a pending join, the opening round, and wildness. A failed read leaves
the running state intact. The default save path is relative to the working
directory. `--save PATH` selects a separate file.

`tests/fixtures/cpp_v12.save` contains synthetic monster values and an authored
compact map serialized by the former C++ writer. Rust decodes and re-encodes it
byte for byte, including reserve monsters, inventory, loot, queued actions,
modified stats, accuracy marks, and caught history. All earlier save versions
have migration checks. Tests that exercise persistence use temporary save paths.
The combat probe runs in memory. Both Make check targets run the Python suite
from a temporary working directory.

A boss victory also now places the player at the farm entrance before saving;
the former code could retain dungeon coordinates outside the farm's bounds.
The current runtime shares the cartridge's 16-bit generator across field and
battle systems. Checkpoints store its state in the story snapshot or an optional
`RNG` trailer. Legacy saves without either inherit the session's seed.

## Verification

- `make check` runs Rust unit and integration tests, the Python ROM-oracle suite,
  and SDL tests with dummy video and audio drivers.
- `make lint`: Clippy with warnings treated as errors.
- `cargo fmt --all -- --check`: formatting check.
- `SDL_VIDEODRIVER=dummy SDL_RENDER_DRIVER=software ./build/dwm-port --mute --frames 3`
  checks executable startup without a display or audio device.

Gameplay checks include 1,000 dungeon seeds, menu/input transitions, a complete
first-gate boss loop, save corruption, recovery, storage, breeding, recruitment,
feeding, turn ordering, resource races, criticals, secondary ailments, and
multi-hit knockout handling. SDL checks render every scene and selection overlay,
verify text and letterbox borders in the physical framebuffer, recreate native
resources, and pass keyboard/repeat/quit events through SDL. A migration-time
comparison also found the Rust battle framebuffer byte-identical to the former
C++ renderer.

The original-byte arithmetic suite validates individual routines with external
helper stubs. The repository build and test workflow is documented in
[AGENTS.md](../AGENTS.md).

The field fidelity pass adds native shop transactions, NPC path handling and
CGB transitions. Audio is the explicit exception to a fully translated runtime:
libgme interprets only an isolated sound driver/data resource and emits PCM to
SDL; no gameplay is emulated. The system `game-music-emu` package is required
at build/link time. No Rust crate downloads are needed.


Tournament/team state is stored in the existing bounded story snapshot. Current
opponent fields remain compatible with the original single-enemy save layout;
other slots retain their own HP/MP/status/stats in snapshot memory. Field battles
reload their authored coordinates instead of treating them as dungeon positions.
Registration and cinematic scenes restore from service markers. Format 14 floor
item zero denotes a gold pickup, while inventory IDs remain unchanged. Earlier
format fixtures continue to round-trip without these extensions.
