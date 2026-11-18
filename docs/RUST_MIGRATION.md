# Rust runtime migration

The playable SDL application is implemented entirely in Rust. There is no C++
gameplay library, subprocess, generated C++ header, or emulator behind it.
Python extraction tools and the small test-only SM83 interpreter remain separate
from the runtime so the ROM comparisons retain an independent reference.

## Build and native boundary

`Cargo.toml` has no third-party crate dependencies. `build.rs` runs
`tools/emit_rust_data.py`, which validates the local canonical ROM, refreshes
extracted JSON when its inputs change, and writes typed Rust constants to Cargo's
`OUT_DIR`. SDL2, FreeType and libgme are linked from the system. An ordinary C linker is
needed by Rust's toolchain; a C++ compiler is not needed to build or test the port.

`make` builds offline with Cargo and installs the release executable at the
existing `build/dwm-port` path. `cargo run --offline --release` works directly.
The SDL logical resolution, monospace font selection, controls, menus, and
placeholder graphics are retained.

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
without starting the intro. Story journeys continue using version 14. Writes use a sibling
`.tmp` file, sync it, and rename it. Newer state rides in optional trailers
that older saves simply lack (tendencies, wards, ailments, names, a pending join,
the opening round and `WILD` wildness), so every earlier save still loads. A failed read leaves the running state intact.
The default save path is still relative to the working directory. `--save PATH`
lets tests or separate playthroughs select a different file.

`tests/fixtures/cpp_v12.save` contains synthetic monster values and an authored
compact map serialized by the former C++ writer. Rust decodes and re-encodes it
byte for byte, including reserve monsters, inventory, loot, queued actions,
modified stats, accuracy marks, and caught history. All earlier save versions
have migration checks. Existing personal saves are not used by tests.

A boss victory also now places the player at the farm entrance before saving;
the former code could retain dungeon coordinates outside the farm's bounds.
MT19937 is retained, but native shuffle/AI RNG consumption is not promised to
reproduce the C++ port's seeded sequences. RNG state was never serialized; ROM
RNG sequencing and exact world generation were already approximations.

## Verification

- `make check`: Rust unit/gameplay/save tests, 62 Python ROM-oracle tests against
  the Rust probe, and a dummy-driver SDL rendering test.
- `make lint`: Clippy with warnings treated as errors.
- `cargo fmt --all -- --check`: formatting check.
- `SDL_VIDEODRIVER=dummy ./build/dwm-port --frames 3`: executable startup check.

Gameplay checks include 1,000 dungeon seeds, menu/input transitions, a complete
first-gate boss loop, save corruption, recovery, storage, breeding, recruitment,
feeding, turn ordering, resource races, criticals, secondary ailments, and
multi-hit knockout handling. SDL checks render every scene and selection overlay,
verify that text changes the framebuffer, recreate native resources, and pass
keyboard/repeat/quit events through SDL. A migration-time comparison also found
the Rust battle framebuffer byte-identical to the former C++ renderer.

The original-byte arithmetic suite covers 188,640 cases. It validates bounded
routines with external helper stubs; it does not establish complete game fidelity.

The existing AGENTS.md predates this migration and was retained unchanged as
previously requested; README.md and this document describe the current Rust layout.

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
