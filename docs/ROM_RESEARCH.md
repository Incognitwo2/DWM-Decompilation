# Native port research notes (index)

Detailed reverse-engineering notes are split by topic under `docs/research/` so you can read only the domain you need.

| Topic file | Key ROM banks / areas | Sections |
|---|---|---|
| [data_and_breeding.md](research/data_and_breeding.md) | `$03` species, `$13` progression, `$14` enemies, `$16` breeding, `$0A:$4BC3` shrine | Implemented data paths; Joined-monster creation; Breeding; Validation; References |
| [combat_mechanics.md](research/combat_mechanics.md) | `$50`–`$54`, `$58`, `$5F`, `$13:$7366` | Physical damage and recruitment; Round ordering, DEF/AGL, accuracy; Guards and BladeD; Critical hits and physical skills; Wards (Barrier, TwinHits, MagicWall, Ironize); Battle transitions; Battle cast animations |
| [combat_ai_and_tendencies.md](research/combat_ai_and_tendencies.md) | `$57` action AI, `$DB42` round flags | Monster tendencies and `$DB42` round flags; Wildness and disobedience; Bank `$57` action AI |
| [special_skills.md](research/special_skills.md) | `$52`–`$54` special skill handlers | Special skills (all learnable and enemy battle skills, Chance, summons, reflection, revival, MP theft) |
| [field_and_gates.md](research/field_and_gates.md) | `$01`, `$02`, `$03`, `$06`, `$07`, `$0B`, `$14`, `$16`, `$17` | Early field graphics and travel; NPC behavior, fades and shops; Defeat and castle recovery; Original stepping and field camera; Expanded field assets, animation and gates; Gate bosses; Wild formations (`$01:$683E`); Room exits; Travelers' gate doors; Gate forest; Gate coliseum; Gate step passes; Field skills; Field items |
| [story_and_arena.md](research/story_and_arena.md) | `$04` event VM, `$0C`–`$0F` scripts, `$02` / `$5F` cinemas | Opening event translation; Arena and main-story continuation; Spirit birth and staff roll |
| [ui_menus_and_audio.md](research/ui_menus_and_audio.md) | `$09`, `$0A`, `$12`, `$2E` LZ sheets, `$56`, ROM0 `$07B0`/`$1AE5` | UI assets and native windows; Original sound playback; Shop windows; Typewriter text; Sound requests and music fades; Service menus `$04` (Farm, Vault, Egg service, Library, Namer, Naming screen menu 15); Menu letter sheets |

## Related docs

- [STORY_PARITY.md](STORY_PARITY.md) — Event opcode parity (`$00`–`$65`), chronology, softlock checks, and frame timing.
- [RUST_MIGRATION.md](RUST_MIGRATION.md) — Rust architecture, native FFI boundary, save format compatibility, and verification.
- [SYSTEMS.md](SYSTEMS.md) — Narrative system behaviors, save format trailers, arithmetic checks, and ROM extraction commands.
- [CURRENT_STATUS.md](CURRENT_STATUS.md) — Concise summary of implemented systems, known approximations, and incomplete areas.
- [CODE_MAP.md](CODE_MAP.md) — 1-line-per-module map across `src/`, `tools/`, and `tests/`.
