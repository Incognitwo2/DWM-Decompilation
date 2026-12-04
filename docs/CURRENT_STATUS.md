# Current Status

Native Linux/PC Rust (edition 2024) reimplementation of Dragon Warrior Monsters using SDL2, FreeType, and `game-music-emu` (`libgme`), with no third-party Rust crates.

## Implemented & Verified Systems

- **Boot, Intro, Title & Play Clock**: Boot logos, star passes, title screen/menu (`CONTINUE`, `NEW GAME`, `VS MODE`, `BREEDING`), and `$CAB5`–`$CAB8` play clock (`tests/intro.rs`, `tests/test_rom_intro.py`).
- **Story Events & Opening**: Event VM (`$04`), bedroom/GreatTree/Hale opening matched frame-for-frame through Milayou's walk, typewriter text lag/scrolling, CGB palette fades, NPC patrols, and authored room/sprite assets (`docs/STORY_PARITY.md`, `tests/test_rom_story_timing.py`, `tests/playthrough.rs`).
- **Gates & Dungeon Exploration**: All 32 gate configs, bank `$16` procedural floor carving, special rooms (treasure, rare chest, priest, shop, maze, conveyor, coliseum, forest), wandering masters, Mimics, field skills, and field items (`tests/gates.rs`, `tests/test_rom_gate_floor.py`).
- **Combat & AI**: 1v1 and 3-monster team battles, ROM arithmetic (`combat_rules`), tactics (`CHARGE`/`MIXED`/`CAUTIOUS`/`COMMAND`), bank `$57` action AI, obedience, tendencies, guards/BladeD, wards, special skills, battle animations/spell effects, and join score (`tests/test_rom_*.py`, `tests/special_skills.rs`). Bank `$50` (battle flow) is fully cited: command menu refusals and fixed targets, FireStaff's opponent list, numbered same-species opponent names (`Slime1`), group target names, encounter/surprise lines, status-window ailment icons, escape training, and the travelling-monster experience clamp were checked on the emulator (`tests/battle_menu.rs`).
- **Services, Breeding & Shops**: Pulio's farm (`DROP OFF`, `PICK UP`, `CHECK`, `SEPARATE`, `SLEEP`), Vault, Medal Man, Monster Namer, Naming screen (menu 15), Library, Travelers' Gate list, breeding shrine/recipes/offspring/skill learning, egg evaluate/bless, and bazaar shops (`tests/farm.rs`, `tests/naming.rs`, `tests/breeding.rs`, `tests/shop.rs`).
- **Arena, Late Main Story & Ending**: Arena classes G–S, Anger/BattleRex, Reflection/Dhuran, Starry Night finals, recorded bank `$02` cinemas, spirit birth, staff roll, save prompt, and Watabou epilogue (`tests/arena.rs`, `tests/cinemas.rs`, `tests/spirit_birth.rs`, `tests/staff_roll.rs`).
- **Saves & Audio**: Atomic saves (`dwm-save.dat`), formats 1–15 backward compatibility (format 14 story, format 15 legacy higher gates), and `libgme`-backed music/SFX/fades (`tests/save_compatibility.rs`, `tests/test_rom_audio.py`, `tests/test_rom_music_fade.py`).

## Known Approximations & Incomplete Areas

- **Presentation & UI layouts**: Service list pickers, Vault digit entry, Library, Gate list, shop/breeding layouts, and battle status/menu window layouts are partially native rather than pixel-identical to the cartridge (`docs/STORY_PARITY.md`, `docs/research/ui_menus_and_audio.md`).
- **Combat & Status Edge Cases**: Simultaneous-ailment combinations, full incapacitation flags, charged attacks, exact status recovery, and enemy retargeting with INT < 20 have documented approximations (`docs/research/combat_mechanics.md`, `docs/research/special_skills.md`).
- **Battle Menu**: An item refused in battle returns to the command grid (the cartridge reopens the list); Massacre's party-side pick falls back to the first standing opponent; status icons are picked every frame rather than when `$50:$7C4D` reloads them; the battle screen is drawn natively rather than through the `C500` shadow map.
- **Text & Timing**: Rushed text overrun uses a fixed per-letter estimate; mode loads are instant rather than stalling 29 VBlanks (`docs/STORY_PARITY.md` Frame timing).
- **Audio**: Live sound timing and fade-out behavior on non-SGB targets have minor differences (`docs/SYSTEMS.md`).
- **Side Content & Link Play**: Optional gates outside the main route, link battle/breeding (`VS MODE` / map 112), and several minor side services remain unfinished.

## Where to Look Next

- [STORY_PARITY.md](STORY_PARITY.md) — Event opcode-by-opcode parity table and chapter checklist.
- [ROM_RESEARCH.md](ROM_RESEARCH.md) — Topic index for ROM bank addresses, formulas, and limits.
- [SYSTEMS.md](SYSTEMS.md) — Detailed prose descriptions of runtime systems, saves, and verification counts.
