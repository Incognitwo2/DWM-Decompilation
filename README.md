# Dragon Warrior Monsters: Native Port

This folder contains the original Game Boy Color ROM supplied for the project.
The goal is a native Linux/PC implementation that can grow into a moddable
port. Running the ROM in an emulator is not the end goal.

## Current status

The SDL app now contains a small playable native game slice. It is an early
reimplementation using extracted species, experience, enemy, and skill data; it
is not yet a full or byte-for-byte-faithful port of the original game.

## Development setup

The runtime is written in Rust (edition 2024), using the system SDL2 and FreeType
libraries. On Artix, install `rust`, `base-devel`, `sdl2`, `freetype2`, `game-music-emu`, and a
monospace font such as `ttf-dejavu`. Python 3 extracts local ROM tables during the
Cargo build. No third-party Rust crates or network downloads are required.
Build and run with:

```sh
make
./build/dwm-port
```

Keep `Dragon_Warrior_Monsters.gbc` in this folder. `make` regenerates the local
ignored data files from it when they are missing. Cargo also supports direct builds:

```sh
cargo run --offline --release
cargo test --offline
cargo fmt --all -- --check
cargo clippy --offline --all-targets -- -D warnings
```

`make check` runs the Rust gameplay tests, the independent Python ROM-oracle
suite against a Rust probe, and SDL rendering checks with the dummy video driver.
`make lint` and `make format` run Clippy and rustfmt. The normal application remains
`./build/dwm-port`; `make` copies the Rust release binary there. Optional arguments
are `--save PATH`, `--seed NUMBER`, `--mute`, and `--frames NUMBER` (useful for smoke checks).


The current playable slice has a farm, multiple configured gates, turn-based battles,
recruitment, leveling, MP-based skills, party commands, party switching, farm storage, breeding, status effects,
recovery inside and outside battle, stat changes, enemy skill use, and local save/load. Scripted battles support up to three opponents, with independent HP, MP,
ailments, modified stats and turns. Wild encounters draw one to three opponents from the gate pool as the ROM does. Basic physical damage now follows the
ROM arithmetic, with agility-based evasion, species-dependent critical hits,
elemental/family slashes, and independent multi-hit attacks.
Every learnable and enemy battle skill now resolves, including reflection,
redirection, revival, MP theft, summons, Chance and the boss specials it picks;
`docs/ROM_RESEARCH.md` lists which details are approximations. Inventory
support covers field recovery, seeds, escape tools, and healing/cure items in battle;
battle meat feeding is supported. Bazaar shops now buy and sell using original
stock lists, prices, resale rules, quantities, the 20-item bag limit, and the
99,999G cap. Story dungeons generate gold pickups using the active floor’s
probabilities and the ROM’s tier/depth amounts; pickups work with a full bag.
Staves strike in battle and books shift a tendency, as in the ROM.
In the story route, defeat halves carried gold, removes unprotected bag items,
and returns Terry to the original castle recovery event. That event restores
the party and farm roster and offers the original consolation Herb.
The field uses local ROM art: 96 authored rooms (IDs 0–95), 96 NPC sheets
and all 215 monster field sheets. Decoded room states include original NPC
placements, tilemaps, CGB palettes and collision. Large bosses and props retain
their full sprite bounds and frame counts. NPC animation programs use the
original frame delays and hold/blink commands. Terry's field animation uses only
his six frames (`$02:$41A5` programs); his scripted codes 1, 3, 4 and 6 are
ported, and 7 and `$1A` are unused by the scripts.
All 16 standard dungeon terrain sheets and palette sets are available.
Party followers trail Terry using their species' field sprites.
New games now start in Terry and Milayou's bedroom. The original event words
and dialogue drive bedtime, Warubou's visit, the kidnapping, Watabou's arrival,
and the escort through GreatTree to the King. Press a direction to get Terry
out of bed. Walk between the bedrooms and face the right-hand wardrobe to
follow Watabou. Meet the King, visit Pulio at
the Monster Farm, and pick up Slib from the storage window. Return to the King
to unlock the opening quest and two Herb chests in the adjoining room. Then
walk through Gate Hall to the Room of Beginning and step onto its portal.

Procedural dungeons select terrain, encounter depth bands, loot tables and
boss entrances from the active gate’s configuration. All 32 gate configurations
are supported; authored story flags still control portal access. Special floor
variants and later story services remain incomplete. The first dungeon has
ROM tiles, encounters, ground items and recruitment. Face Hale in his room to start the boss event; winning recruits
Healer, resumes Watabou's dialogue, and returns to the King to free Pulio.
Room-state counters, hidden NPCs, scripted movement, choices, wardrobe tile
swaps and chest patches now follow extracted opening data. All 221 battle
portraits and their CGB palettes use the traced species lookup. Format 14 saves
preserve story flags, monster nicknames, dialogue pages, camera state and
cutscene motion, including saves before acquiring any monsters. Format 15
retains higher-gate state for legacy journeys without enabling the intro.
Formats 1–13 remain readable; older journeys
retain their previous native progression.

The opening now has original music and scripted sound effects, authored NPC
turning and patrol paths, and CGB fades/palette flashes. Event waits distinguish
eighth-frame delays from single-frame delays; cutscenes use the cartridge's
VBlank cadence. The wardrobe jump, spinning teleport, blinking arrival, and
Watabou entry arc now use traced motion rules and tables. Room changes wait
for the fade. The camera stays on the current screen during cutscenes and
scrolls eight pixels per tick when Terry crosses a field-screen edge.

Arena reception now registers classes G through S, charges the original fees,
and runs three matches per class against the original three-monster teams.
Matches use the normal command grid: FIGHT and PLAN work as in any battle,
except that PLAN's COMMAND row reads NO SP SK and simply attacks; ITEM is
refused, and RUN asks "Give up the battle?" before withdrawing. Defeat returns to reception and
restores the roster without the dungeon's gold/item penalties. Victories resume
the original events that open gates and summon Terry to the King.
The Anger egg/BattleRex quest and Reflection's bodyguards, Terry and Dhuran
battles now resume their events. Starry Night's three finals lead into the
celebration, Master's escort, spirit birth, homecoming, Milayou reunion, staff
credits, the "TO BE CONTINUED" save prompt and Watabou epilogue. Staff names
and monster portraits are extracted locally from the ROM; the Starry Night
victory, starry sky and GreatTree tremor scenes replay recordings of the
cartridge's own routines made at build time (`tools/cinema_recorder.py`). Match opponents, pending commands,
registration and cinematic progress survive saving/loading.

This remains an incomplete reimplementation. Battle
animations/cues, several optional services and some audio behavior still
differ. The spirit birth follows the ROM's scene timeline, sparkle sprites and
hall lighting (`$02:$5FD6`), and the staff roll uses original credits,
portraits and page timing with its fades (`$5F:$40F7`).
Later side content remains unfinished. The opening matches the cartridge frame for frame through Milayou's
dialogue and walk (`tests/test_rom_story_timing.py`), text window lag, letter timing and scrolls included. Mode
loads still lag less than on the cartridge (see `docs/STORY_PARITY.md`, Frame timing).
Maze floors, stairs, arrival, wandering-NPC slots and floor objects come from a
port of the bank `$16` generator on the cartridge RNG. For the same RNG state it
produces the ROM's exact floor (oracle-checked). The RNG is seeded once per gate
entry. The wandering NPC walks as in the ROM. It is a master who challenges
you with its original script: a three-monster battle scaled to your party's
levels, then the script's rewards for a win or penalties for a loss.
Every special room (treasure, rare chest, priest, shop, maze, conveyor,
coliseum and the forest) opens as in the ROM. The coliseum's three teams
follow the original generator, and its rewards (events `$5C`/`$5D`) are paid as
in the ROM (both oracle-checked). The forest's rooms 97-100 are extracted from
the ROM. Empty floor
objects are Mimics and start the ROM's Mimic battle. Gate rooms drain the
encounter counter like maze floors (`$16:$6F05`), Repellent stops encounters
until the next map, and damage floors take the ROM's HP per step. Conveyor
belts in the `$54`-`$56` rooms carry Terry one pixel per frame.
Hold an arrow or WASD key to walk with the ROM's ¾-pixel velocity. Each step
finishes at the next tile center before input/collision are sampled again;
turns have the original short pause. This avoids decorative carpet tiles
trapping Terry mid-step. Position traces match the original field routines for
releases, reversals, turns, and fractional carries. Field cameras use 160×128
screens with edge transitions rather than centering Terry continuously.
Walking and standing animations use the ROM frame delays. Message boxes retain the field or battle scene
behind them, and compact maps from older saves use their own camera bounds.

Terry can walk directly off the scripted bed-jump landing. The walker tests
forward tiles instead of requiring his entire starting cell to be passable.
Saving at that landing preserves his authored position. Arrow keys also reach
intro dialogue choices before they are considered walking input.

Choose commands for each living party member, then the round resolves using
ROM-derived agility keys. Enemies can act before slower party members. Commands,
items, and skills are checked again when their action arrives. ITEM is the
hero's own action (`$50:$4FBB`): choosing it marks every monster still to be
ordered as ordered (`$5697`), so CHARGE/MIXED/CAUTIOUS monsters act on their own
and COMMAND monsters attack (`$57:$6F9E`). The item order (`$DB77`/`$DB78`) joins
the round as actor `$10` with the fixed key `$0200` (`$58:$5599`), so the hero
acts before every agility key and after only priority actions. Opponents fix
their target with their action (`$DCED`, `$58:$441B`) by INT class (`$DD0B`):
class 0 takes a random living monster, class 1 favours the first (1/2, then
1/3 and 1/6), and class 2 applies that bias after moving the monster with
the lowest HP/2 + DEF/2 to the front and the highest to the back
(`tests/test_rom_targeting.py`); when it has fainted by
their turn, Attack and other actions with bit 0 of record byte 2 pick again and
the rest take the first living monster (`$53:$47B2`). The ROM keeps the fainted
target of an opponent with INT below 20 (`$49DC`); the port retargets it.

Run `make check` for native gameplay regression checks. They cover maze
reachability, save/load and legacy migration, party rounds, field recovery,
message pagination, inventory/pickups, farm storage, and LZ stream overlap/window handling. Checks create saves in a temporary directory, not beside
your personal save. The suite does not require a display.

## Interface

Battle and field windows use the ROM's rounded frame tiles and 8×8 text font.
The battle screen shows three party status columns and a two-column command
grid, with skill/target selection windows and 18-cell paged messages. The grid
is the ROM's (`$50:$6ED2`, dispatch `$4207`): FIGHT and ITEM above PLAN and RUN.
FIGHT (`$43C8`) starts the round at once, every monster acting on its own
tactic. PLAN (`$441B`) walks the monsters in slot order through the
CHARGE/MIXED/CAUTIOUS/COMMAND list (`$6F60`), passing over any that cannot
take orders (`$5B07`), and COMMAND opens that monster's ATK/SKIL/DEF menu
(`$4794`, `$70C9`). Field exploration uses the full 128-pixel map with a 16-pixel party
HUD; INFO, SKIL, ITEM and OPTN open over it. The shop, the arena reception
(classes with a star once cleared) and the breeding shrine's menu and parent
lists use the cartridge's window layouts. Options provide SAVE, MAP, FARM and
BACK. Party, bag, storage, field skills and breeding use matching ROM-font
windows. Pickup and unavailable-action notices appear in message boxes.

These are ROM assets with native layouts and menu flow. The field menu, INFO
screen and shop draw the ROM's own window streams and letter sheets; original tactics and pixel-perfect UI
matching remain open. Text
appears one character per two frames, and any button but Start finishes the page
(ROM0 `$07CA`–`$07F0`), with per-character voice blips. The overview screen
uses the ROM font.

The game boots into the cartridge's intro: the license, Eidos and Enix logos,
three shooting stars with sparkle trails, the DRAGON WARRIOR logo, two more
stars, then the title screen with its theme. A button press skips ahead as on
the cartridge (the license cannot be skipped). At the title, a press opens the
title menu: NEW GAME alone, or CONTINUE, NEW GAME, VS MODE and BREEDING once a
save exists. CONTINUE shows the master's name, play time and party; confirm to
resume or press X to return to the menu.

## Port structure

- `src/main.rs`: application loop and command-line options.
- `src/game.rs`: owned game state, progression, recruitment, and breeding.
- `src/battle.rs` / `src/combat_rules.rs`: ordered rounds, skills, and ROM arithmetic.
- `src/formation.rs` / `src/arena.rs`: enemy teams, registration and tournament results.
- `src/cinema.rs`: recorded bank `$02` scenes, the save prompt, spirit birth and staff roll.
- `src/intro.rs`: the boot intro, title screen, title menu and play clock.
- `src/field.rs`: ROM towns, NPC interaction, and early-room doors.
- `src/world.rs`: dungeon screens, encounters, loot, movement, and gate progression.
- `src/walking.rs`: fractional player motion, pixel positions, and follower trails.
- `src/save.rs`: atomic saves and transactional readers for formats 1–15.
- `src/story.rs`: native original-event execution, dialogue and cutscene snapshots.
- `src/npc.rs` / `src/effects.rs`: authored patrols, turning, palette fades and warps.
- `src/shop.rs`: original stock selection, gold, quotes and transactions.
- `src/audio.rs`: game sound requests; `platform.rs` owns libgme/SDL audio handles.
- `src/input.rs` / `src/render.rs`: menus, keyboard transitions, and presentation.
- `src/platform.rs`: SDL2/FreeType FFI with owned native resources. Gameplay
  modules forbid unsafe code; native pointers stay inside this module.
- `tools/`: retained Python ROM research/extraction tools and Rust data emitter.
- `data/*.json`: generated local tables; Cargo embeds generated Rust constants
  from its `OUT_DIR`, rather than loading JSON at runtime.
- `tests/*.rs`: gameplay, save compatibility, and SDL rendering tests.
- `tests/test_*.py` / `tests/sm83_leaf.py`: independent original-byte oracles.
- `tools/sm83.py`: a headless, cycle-counted GBC CPU that boots the cartridge for frame-timing oracles.

The previous C++ runtime, header emitter, and C++ test executables have been
replaced. Python remains build/research tooling, and SDL2, FreeType and libgme are system
libraries. Gameplay remains native Rust. Audio uses `libgme` to interpret an
isolated cartridge sound driver; that resource contains no game, map, combat,
or input code. No emulator runs the gameplay.
ROM-derived assets remain local; do not publish the ROM or extracted assets.
See [Rust migration notes](docs/RUST_MIGRATION.md) for validation and architecture.

## Current controls

- Arrow keys or WASD: move, choose battle commands/skills, or select skill targets.
- Enter, Space, or Z: confirm/interact; open the field menu when nothing is nearby.
- Tab, C, or Escape in the field: open INFO / SKIL / ITEM / OPTN.
- Battle command grid: Up/Down changes rows; Left/Right changes columns. In team
  battles, choose an enemy after ATK or a single-target attack skill.
- FIGHT: every monster acts on its own tactic this round (COMMAND ones attack).
- PLAN: pick each monster's tactic in turn. CHARGE, MIXED and CAUTIOUS let it
  act on its own; COMMAND asks for ATK, SKIL or DEF. Escape/X steps back to the
  previous monster, and from the first one to the grid.
- Arena: talk across the receptionist’s counter, choose a class, then confirm
  its fee. During matches, RUN gives up after a YES/NO question.
- P: open the party screen; select a monster to make it active in battle.
- R in legacy/sandbox journeys at the farm: store/take monsters; selecting a farm monster with a full party swaps it with the active monster.
- I: open the 20-slot bag in the field or battle; D discards the selected item.
- M in a dungeon: open the full-floor overview; M or Escape closes it.
- H at the farm or in a dungeon: use the active monster’s learned recovery skills.
- B in legacy/sandbox journeys at the farm: the breeding shrine menu (breed from the party or farm, hatch farm eggs, letters/Backspace to name a newborn).
- Intro: Enter, Space, Z or X skips ahead. Title: a press opens the title menu.
- Title menu: Up/Down picks a row, Enter confirms. CONTINUE loads
  `dwm-save.dat` from the current directory; X backs out of its summary.
- Escape or X: back out of a window. OPTN → FARM returns from a dungeon.
- Escape at the title screen, or closing the window: quit.
- F11: switch between the window and fullscreen. The picture scales by whole
  pixels, with borders when the window is not a multiple of 160×144.
- Game controllers work too, and can be plugged in while playing: the D-pad
  or left stick moves, A confirms (Z), B backs out (X), Start opens the field
  menu (Tab), Select opens the floor overview (M), and the left/right
  shoulder buttons open the party screen (P) and the bag (I). A and B are
  the bottom and right face buttons.

In legacy journeys, talk to the King to restore the party. Enter the gate to explore;
the generated maze is a connected 4×4 room graph spanning 40×32 tiles.
Crossing a screen edge moves the view to the next room. Encounters draw from the
active gate's ROM depth pool and terrain step counter. The stair tile advances floors;
OPTN → FARM returns to the farm in legacy journeys; opening journeys use WarpWings.
In the opening, talk to Pulio to manage monsters. Choose PICK UP, pick Slib and
confirm OK, then press X/Esc to leave. Dialogue uses Enter/Space/Z; choices
use Up/Down and confirm. The name window accepts up to four typed letters, or
Enter to keep Terry.

## ROM research

`python3 tools/gbc_tiles.py Dragon_Warrior_Monsters.gbc --bank 0x00 --output /tmp/dwm-bank-00.png`
decodes one 16 KiB ROM bank as raw Game Boy 2bpp tiles. Each tile is 8×8 pixels;
the output is a 32×32 tile sheet. Tile graphics stored compressed or interleaved
will need separate decoding once their format is identified.

`python3 tools/rom_report.py Dragon_Warrior_Monsters.gbc` reports the cartridge
header and byte statistics per bank. `python3 tools/extract_monsters.py
Dragon_Warrior_Monsters.gbc --output /tmp/dwm-monsters.json` decodes the 221
species records into JSON for use by the native game. `python3
tools/extract_progression.py Dragon_Warrior_Monsters.gbc --output
/tmp/dwm-progression.json` extracts the 32 EXP curves and 32 stat growth curves.
`python3 tools/extract_enemy_stats.py Dragon_Warrior_Monsters.gbc --output
/tmp/dwm-enemies.json` extracts 487 battle/enemy rows. `python3
tools/extract_skills.py Dragon_Warrior_Monsters.gbc --output
/tmp/dwm-skills.json` extracts skill names, costs, battle power, target/category
data, and learn requirements.
`python3 tools/extract_breeding.py Dragon_Warrior_Monsters.gbc
data/monster_species.json --output /tmp/dwm-breeding.json` decodes the special
and family breeding tables.
`python3 tools/extract_gate_data.py Dragon_Warrior_Monsters.gbc --output
/tmp/dwm-gates.json` decodes gate-floor configuration, procedural maze tables,
screen lookup tables, and encounter-rate modifiers.

The ROM's MD5 is `1ca6579359f21d8e27b446f865bf6b83`, matching the canonical USA
ROM used by [banner88/dwm1_disassembly](https://github.com/banner88/dwm1_disassembly).
Its documentation identifies the monster table at bank `$03:$4461` and defines
its 43-byte record layout. That project is a byte-perfect GBC disassembly/editor;
its assembly still needs to be translated into native game systems here.

## Suggested milestones

1. Runtime shell, configurable controls, and scale/filter options.
2. ROM research tooling for tile, palette, map, text, and audio data.
3. Native rendering of the original presentation and one controllable scene.
4. Menus, dungeon navigation, encounters, combat, breeding, and saves.
5. Mod data formats and user-facing configuration.

The project should identify each implemented system and compare it against the
ROM during development; the first window alone is not evidence of a completed
port.

## Current reverse-engineering findings

- The input ROM is the canonical USA build (SHA-1
  `728e458d4b13cdc8a0026dc28c5a14f1d72d9da4`, MD5
  `1ca6579359f21d8e27b446f865bf6b83`); the header checksum is valid.
- The species table has 221 records of 43 bytes in bank `$03` at `$4461`.
  The extracted data includes names, family, level cap, skills, growth-curve
  IDs, resistances, and tier. Names come from the 221-entry pointer table at
  bank `$41:$4339` and strings terminated by `$F0`; examples include DrakSlime,
  SpotSlime, and `1EyeClown`.
- Bank `$13` has 32 experience curves and 32 stat-growth curves, each with 99
  level entries. The raw EXP data contains one decrease on curve 6 at the
  level-84 threshold; it is preserved as-is and recorded in
  `data/progression.json`. No species using that curve can reach level 84, based
  on the extracted level caps.
- The enemy stats table has 487 rows of 25 bytes in bank `$14` at `$4C1D`.
  EID 1 is the distinct starter slime row; EID 2 is the first wild slime row.
  The four bytes formerly called enemy-row AI weights are per-monster tendencies
  (see Battle rounds below); battle skill choice uses the per-skill AI weights
  from the skill records.
- Skill names, MP costs, battle parameters, and learn requirements come from
  banks `$41`, `$07`, `$54`, and `$06`. The SDL battle menu uses the correct
  party/enemy power fields, elemental and status resistance tables, per-skill
  AI weights, and target modes for supported skills. Save format 12 stores up to
  eight learned skills per monster and still reads the earlier formats. Physical
  damage modifiers, enemy-row AI behavior, multi-enemy fights,
  item skills, and some special-skill details (listed in `docs/ROM_RESEARCH.md`)
  still need closer ROM matching.
- Breeding data comes from bank `$16`: 825 ordered special recipes at `$4B30`
  and 221 family-recipe slots at `$4974`. `src/breeding.rs` ports the resolver
  and plus (`$456E`/`$4653`), and the offspring record (`$4015`): stats
  (sum / 4), tendencies, resistance inheritance, and the 25 skill candidates
  of the skill lines at `$4874`. It also ports the `$06:$4F9A` skill learner,
  where upgrades replace their prerequisite. The shrine follows the original
  dialogue. Both parents must be level 10 or higher and of opposite genders,
  and the party may not be emptied. The egg goes to the farm. Hatching it costs
  (plus + 1) × 10 G, at once or later. You then name the newborn (four letters)
  and choose whether it travels with you. The original game has no egg walking.
  In the story the shrine hands over to the cartridge's altar scenes at map 8
  between its menus (the parents vanish, the egg hatches), as NPC breeding does.
  `tests/test_rom_breeding.py` checks these rules against the original bytes.
  Trainers who offer their own monster (menu 5) use the same rules; their
  master counts as a foreign ancestor. Gifts get the ROM's fixed nicknames.
  Still native: the menu labels (see `docs/ROM_RESEARCH.md`).
  The extractor now re-encodes both decoded tables and requires byte-for-byte
  equality with the ROM; it also checks the 197 family recipes, 24 `$FFFF`
  separators, and `$0000` terminator.
- The front end is mode `$C88A` = 0 (ROM0 `$030F` → `$15:$4009`/`$42B3`).
  `$C88B` 0 runs the intro handler `$5F:$4619`; screen `$C88C` (logo
  `$C88D`) is loaded by `$5F:$441C`, and a raised `$C88E` makes the main loop
  (`$02DB`) wait for the fade-out and reload. The logos hold 60, 180 and 180
  frames, and the DRAGON WARRIOR logo 120. Each star pass is two `$C0DC` object
  records drawn by `$02:$6A78`, which step the frame lists at `$02:$4E17`. The
  title plays music `$06` and restarts it when it ends (`$49B3`, about 89 s).
  A, B or Start skips (`$463F`): Eidos to Enix, anything later to the title,
  the title to the menu. `$C88B` 1 is the title menu (`$15:$42F1`): windows
  `$15:$6454`/`$647D`, a blinking `$E8` cursor (16 frames on, 16 off) that turns
  `$E9` when chosen, and the CONTINUE summary `$15:$673B`. Its names take
  four tiles each (`$15:$5E2E` copies at most four characters through
  `$0C80`). The master's name `$CA42` is always `$D3`–`$D6`, a squeezed
  "TERRY" in the text font, which field entry (`$01:$427D`) writes over the
  Japanese default `$6E $86 $9C`. VS MODE and
  BREEDING show bank `$41` text `$021B` when no partner answers.
  `tests/test_rom_intro.py` runs the cartridge's handler alongside the port and
  compares every object, timer and sound.
  The play clock is `$CAB5`–`$CAB8` (frames, seconds, minutes, hours, held at
  99:59:59), advanced only by field mode 1 (`$01:$4E26` → `$67F8`, not during
  a warp or the `$C8AA` pause) and battle mode 2 (`$50:$5E46` → `$6D78`, not
  while `$C850` fades or in a link battle). The other `$C88A` modes never
  touch it: 3-5 are cinemas, and 6-12 (banks `$18`/`$55`/`$56`/`$59`) belong
  to link play as far as traced. The battle end enters mode 6 only when
  `$C86E` is set (`$50:$65E6`), which is cleared with the link flag `$C86C`.
  Mode 11 is entered from the serial interrupt (`$55:$4B64`), and modes 7/12
  from VBlank requests behind `$C842` bit 3 (`$0412`/`$0440`). Gates, menus,
  shops and the shrine all run inside field mode 1 (no other mode switches
  there). The port has no warp hold, pause or link play, so it advances the
  clock on every story frame outside cinemas and battle fades. Still native:
  the link options answer at once rather than after the ROM's serial
  attempt. Party slot tiles `$DA`–`$DC` are blank in the loaded sheet.
- Gate generation is also table-driven in bank `$16`. The new extractor decodes
  all 32 gate configurations, floor-type probability rows, maze piece/order and
  pattern data, screen lookup tables, encounter-rate modifiers, and boss EIDs.
  The SDL dungeon uses the Gate of Beginning's configured fifth-floor limit and
  starts its decoded boss encounter there. Before the boss, it now draws wild
  monsters from the Gate of Beginning's decoded Slime/Dracky/Anteater pool and
  selects the ROM's 1,100–6,000 step-counter distribution, then drains it using
  the decoded floor rate. Floor interiors now use decoded ROM collision screens;
  the native generator follows the original carve structure but uses its own RNG.
  The ROM builds standard floors as connected 4×4 screen grids,
  with separate special-room and boss-floor paths.

## Save behavior

Monster tendencies are saved in an optional trailing `TENDENCIES` line, written
only when a roster monster differs from neutral `$80`. Older saves load as neutral.
Tactics use an optional `TACTICS` line (tactic and last non-COMMAND tactic per
roster monster); saves without it predate tactics and load COMMAND. A battle in
progress also writes an optional `ROUND` line (`$DB76`); older saves resume at
round 0, where running always works.
Mid-battle guards and wards (Barrier, MagicWall, TwinHits, Ironize) use a similar
optional `WARDS` line, five values per opponent and roster monster. Other skill
states (Dodge, SideStep, reflection, seals, Cover partners, ...) follow on an
optional `STATES` line, a state bitset and cover slot per battler.
Stacked ailments (`$DB02` bits, StopSpell and stuns) go on an optional
`AILMENTS` line, one bitset per battler. It is written only when the legacy
status columns cannot express a set. Earlier builds read those columns, which
show the most visible ailment, and older saves convert from them.
Save format 13 adds the ROM room ID and maze cell/shape metadata, so the
original floor graphics survive a reload. Format 12 preserves the generated floor, stairs, active party member,
encounter counter, status effects, an unfinished battle/party round, the full
20-monster roster, inventory, uncollected floor items, recruitment score, and
caught-species history. It also preserves queued commands, modified DEF/AGL,
and independent Surround/SandStorm marks. Earlier stat stages and accuracy
ailments are migrated when loading. It reads
formats 1–15. Formats 1–4 receive a new dungeon floor because their layouts
were not stored; format 5 preserves its older compact map. Writes use a temporary
file followed by rename, and closing the window during the intro or title
menu leaves the existing save intact. Story saves keep the play clock in
their `$CAB5`–`$CAB8` snapshot, so earlier saves start it at 0:00.

The recovery menu follows the ROM's field skill menu (`src/recovery.rs`).
SKIL first asks which party member casts (H skips that and uses the active
monster); a knocked-out monster cannot. The grid lists every learned skill, but only Heal, HealMore, HealAll, HealUs, HealUsAll,
Vivify, Revive, Antidote, CurseOff, StepGuard, MapMagic and Whistle work.
A cast that would change nothing costs no MP. Vivify fails half the time; Revive
always works. StepGuard keeps damage floors from hurting the party until the next floor.
Bag items outside battle follow the ROM's checks, texts and consumption
(`src/field_items.rs`): an item that would do nothing is kept, BadMeat poisons,
seeds stop at the stat cap, and Repellent, ShinyHarp, MapHerb, BeastTail and
BookMark work as in the original. Long battle results are paged;
confirm each page before continuing.

The shared LZ decoder in `tools/rom_lz.py` follows ROM0's indexed stream reader
at `$1627`. Gate extraction decodes all 254 distinct screen layouts across both
maze lookup tables. Collision uses the bottom-right tile of each 16-pixel cell;
IDs below `$30` block movement. Floors use the ROM's plain/random variants and
mode-2 patterns. Beginning-floor graphics and packed palette attributes now render from the ROM.
The carving RNG, placement passes and the wandering NPC are checked against the
original generator (`tests/test_rom_gate_floor.py`).

## Battle messages

`tools/extract_battle_text.py` decodes the 256 page-0 battle message templates
in bank `$4C` (page table `$4C:$4009`) and the per-action announcement table at
`$58:$5806` into the local `data/battle_text.json`, together with page 1
(`$4C:$4215`) and the post-battle results in bank `$41` (page `$0B` of
`$41:$4007`). Turn announcements, damage, misses, criticals, counters, wards,
stat changes, ailments, knockouts, victory, escape, experience, level-ups and
the join prompt use these templates, including the ROM's party/opponent
variants, as do encounter openings, battle items and feeding. Encounters also
roll the ROM's 1/32 first-strike and ambush chances. Experience follows the ROM
split (standing members share the total, farm monsters get a sixteenth), and a
monster that gets up after a battle waits for A (yes) or B (no). Recruits get
the ROM's wildness (WLD, shown on the INFO screen); a wild monster may ignore its
order ("is not listening to you!") and attack, defend or daydream instead, and
feeding it meat outside battle tames it. See `docs/ROM_RESEARCH.md` for the
remaining approximations.

## Inventory data and behavior

`tools/extract_items.py` reads 44 twelve-byte records at `$03:$71DA` and names
from `$41:$48E7`. Native item behavior uses their field powers, consumption
percentages, and stat caps; supported battle items use skill records indexed by
`item_id + $AF`. Press I to open the bag and select a target. In battle the hero
uses the item in its own turn while the monsters act. Orders given earlier in
the round are kept, a native allowance: the ROM asks for ITEM before any
monster's order.

Ground loot uses the active gate’s decoded item-count and cumulative item tables.
Story floors also select gold from the original ground-object probabilities.
Gold amounts follow `$01:$5AC5`, including the depth/encounter-pool formula in
later gates. Placement selects reachable cells directly; original retry and
blocking-object rules remain unfinished. A full bag leaves items on the floor
and still allows gold pickup. Format 14 stores gold pickups with ground-item ID
zero; actual inventory items continue to start at one.

## Farm roster and recruitment

The farm holds up to 20 monsters in total, with at most three in the active
party. In the story, Pulio runs the cartridge's farm menu (`$12:$442D`, see
`src/farm.rs`): DROP OFF, PICK UP (with replacing when the party is full),
CHECK (counts and INFO pages), SEPARATE (release to the wild) and SLEEP, which
swaps the farm with a second 20-monster sleeping box and saves. Legacy journeys
keep the native R storage list: Enter stores a party monster, withdraws a
farm monster into an empty party slot, or swaps with the active monster when all
three slots are occupied. At least one monster remains in the party.

Monsters can join after a victory; recruits go to the farm when the party is full. The
Gate of Beginning's boss uses the decoded fight-to-join EID redirect after a win.
Joined monsters use the decoded 205..256-over-256 stat rolls for HP, MP,
attack, defense, and intelligence; agility is copied unchanged. Their individual
level caps vary by the decoded species-cap offset of −2..+2, bounded to 2..99. The former SCOUT shortcut has been replaced by ITEMS.
Post-battle recruitment uses the decoded tier scaling and two roll gates, with
separate scaling for previously caught species. Older saves infer caught history
from the saved roster; historical species absent from that roster cannot be recovered.

Use I or ITEMS in battle to feed BeefJerky, PorkChop, Rib, BadMeat, or Sirloin to
a foe or to one of your monsters. Food uses the skill record's enemy-side power.
Normal food caps the join score at 1600; BadMeat adds 5 with a separate cap of
1024. Food fed to your own monster lowers its wildness instead. Herbs, MP items
and cures can also be used on a foe: restoring its HP raises the score by half
the HP restored, its MP by all of it, and an Antidote that cures its poison adds
100. Every staff hit lowers the score by half the damage it deals, or by 2 when
it deals none. These writers match the original routines
(`tests/test_rom_join_score.py`).

See [docs/ROM_RESEARCH.md](docs/ROM_RESEARCH.md) for source addresses, validation
limits, and the current recruitment investigation.

## Battle rounds and stat effects

**Tactics.** Each monster keeps its tactic (record byte 2 bits 4-7,
`$51:$44F7`/`$4AC0`); new monsters start on CHARGE (`$14:$401D` clears the
record). Monsters under CHARGE, MIXED or CAUTIOUS take their action from the
`$57:$7129` action AI when the round resolves. Disobedience (`$57:$6EDE`,
`$7A5D`) rolls against each monster's own tactic. A single-ally skill chosen
this way goes to the ally with the lowest HP share (a native choice).

**Random numbers.** Battles and the field share the cartridge generator
(`$00:$12D0`, `$C899:$C89A`). Rolls read the refreshed `$C899`, or `$C899` |
`$C89A` << 8 for 16-bit rolls, as in the ROM. The binary seeds it from the OS
and steps it once per frame, standing in for the ROM's idle stepping
(`$00:$02DB`). Rolls with no ROM counterpart (native ranges and shuffles) use
the same state. At the start of a round, draws come slot by slot as in
`$58:$53CF`: the obedience byte, the action AI, the target and the tendency
bytes. The turn keys follow, then the hero's item turn with the fixed key
`$0200`, so the hero usually acts first. The order comes from the ROM's
bubble sort (`$58:$55C2`), which swaps equal keys on every comparison. Only
monsters given orders (COMMAND) can ignore them; under CHARGE, MIXED or
CAUTIOUS the AI's choice stands.

**Running.** Any scripted fight (`$DA09` ≠ 0: bosses, masters and scripted
battles) cannot be fled (`$51:$43C9`, `$50:$571E`, message `$F5`). Elsewhere
`$50:$57AD` decides. Round `$DB76` 0 (a surprise opening) or 4+ always gets
away. Rounds 1-3 need `$C899` below `$40`, `$80` or `$C0`; failing that, the
party still escapes when every opponent is asleep, stunned or ironized
(`$58A6`) or its best level is more than 4 above the opponents' (`$58D0`).

Upper/Increase raise DEF rather than ATK; Sap/Defence lower DEF. Speed/SpeedUp
and Slow/SlowAll modify AGL. These changes use the original base-stat increments,
side-dependent caps, and rounding, and last until the battle ends. They coexist
with ailments and affect subsequent damage, evasion, and round ordering.
Barrier halves fire and ice breaths. MagicWall moves status skills that use the
resistant ladder (Sleep, StopSpell, Surround, Rob/Odd dances, Sap, Slow, ...) one
step harder; SleepAll, PanicAll and the other plain-ladder checks ignore it.
TwinHits doubles eligible physical damage and skips the critical roll. Ironize
makes the caster's side (only the caster, for an enemy) immune to most actions
for three of its own turns, which are skipped; the third prints the wear-off
message. All four last for the battle.

Each monster carries four hidden tendencies: physical, status, support and
evasion. Joined monsters roll them from the enemy row. Bred offspring take each
parent pair's sum halved, with the cartridge's lost carry: two neutral parents
give the lowest value. Once a party command is chosen, they can trigger the
original round flags:
- **Full force:** a guaranteed critical hit.
- **Focus:** a status skill lands unless the target is immune.
- **Celestial light:** a support cast costs no MP.
- **Battle cry:** 1.5× damage.

Low tendencies set the guard, counter and easy-dodge flags. Victories raise
evasion by one.

Defence halves damage taken from attacks and spells for the rest of the battle;
StrongD divides it by ten. BladeD halves physical damage. It also counters the
first physical hit about half the time, returning half the handler damage to the
attacker; the attack still lands, halved again. Enemies use the same guards.

The battle screen uses the ROM's palette-7 cream background and enemy portrait
columns. Damaging hits blink the struck enemy portrait or shake the screen,
following bank `$5F`'s animation tables and timing; the battle text waits until
each animation ends. Skills that start with a palette effect play it first,
from the ROM's per-side tables: the flashes of Radiant, EerieLite, Surge and
the four Call skills, the darkening of UltraDown, ThickFog and FilthZone,
Chance's inversion, and the shake of a party member's TwinSlash, Ramming or
Kamikaze. They play once per action, an approximation of the ROM's per-step
filter. Spells and skills with a sprite effect (fireballs, bolts, slashes,
breaths, an opponent's heal) replay what the cartridge's own effect routines
draw, with their sounds: `tools/effect_recorder.py` runs them on the CPU
emulator for every skill, caster side and placement. They run beside the
target's blink and do not hold the text. Hits play the ROM's hit sound
before blinking or shaking, and the miss, dodge, no-effect, illusion and
collapse lines play their sounds when their page appears. A battle ends as
`$52:$7743` does: music 2, then the victory jingle (`$69`) or the wipe-out
one (`$4F`), when the line that ends it is shown. Meat and staffs the hero
throws at an opponent play the effect of skill `item + $AF` (`$5F:$5630`);
items used on the party start none.

Physical attacks use each skill's accuracy/evasion flags. Ordinary evasion uses
current target AGL: 2/256 below 32, 8/256 below 448, and 43/256 above that.
Surround and SandStorm/Radiant apply distinct attacker miss gates and can coexist.
HighJump takes two turns: the jump puts the monster out of reach of strikes, and
the landing hits for 1.5× ordinary damage. Guards, Dodge, Beserker, Imitate and
SuckAll last one round, as the ROM's per-round aging (`$50:$6ABC`) has it. Full
incapacitation flags, charged attacks and exact status recovery still need matching. See [research notes](docs/ROM_RESEARCH.md).

Critical hits replace damage with a defense-bypassing ATK roll; party/enemy
species tables determine their chance. EvilSlash has its own miss-or-critical
gate. TwinSlash/PsycheUp boost ordinary damage; SquallHit trades damage for
priority. BiAttack and QuadHits perform two/four attempts with reduced ATK and
one MP cost; enemies can retarget between hits. Elemental slashes use the decoded
resistance bonus ladder, family cuts reward matching targets, and MetalCut gains
its special bonus against metal bodies. PoisonHit, NapAttack, and Paralyze deal
physical damage before rolling their secondary ailment. Boss paralysis protection
blocks the ailment while preserving damage. The full simultaneous-ailment model
and charge/guard interactions remain unfinished.

## Arithmetic translation checks

`src/combat_rules.rs` contains SDL-independent combat and recruitment arithmetic.
`make check` compares it with bounded execution of the original ROM instructions:
3,600 damage cases, 2,512 join cases, 90 food-score cases, 2,048 creation stat cases,
2,804 DEF/AGL changes, 4,096 stat-debuff rolls, 2,819 turn keys, 9,144 accuracy gates,
7,304 critical cases, 512 EvilSlash gates, 3,360 physical-skill transforms,
2,048 secondary-ailment rolls, 45,168 tendency passes, 1,020 battle-cry products,
1,024 focus gates, 19,584 guard reductions, 6,144 BladeD counter gates,
17,600 Ironize gates, 256 Ironize countdowns, 1,648 Barrier cases,
1,696 TwinHits cases, 10,240 status-ladder rolls, 3,160 resistance-ladder
scalings, 4,096 Kamikaze gates, 816 Ramming damages, 242 RainSlash/family
multipliers, 216 MegaMagic rolls, 5,400 debuff landing checks, 3,600
spell/breath damages, 3,000 Dodge redirects, 1,280 Sacrifice outcomes, 1,500
Chance picks, 1,024 sleep turns, 3,264 wake-on-hit rolls, 498 poison
damages, 800 curse turns, 10,400 ailment landing checks, 3,000 confused-action
picks, 512 confused-strike gates, 704 battle-message variants, and 48 UltraDown
cuts.
Native tests also cover partial command saves, queued item consumption, immediate
victory/defeat cancellation, and persistent battle effects.
The test interpreter only supports the required CPU instructions and stubs RNG,
record loading, division, presentation, and the separate positional multiplier.
It is an arithmetic oracle, not a complete battle emulator or fidelity census.

`python3 tools/gb_disasm.py Dragon_Warrior_Monsters.gbc --bank 0x52
--start 0x5940 --length 0x78` prints a bounded SM83 listing for research.
The listing is linear; embedded tables must be distinguished from code manually.

## Audio and fidelity checks

The build isolates ROM0 `$316E–$3C24`, the sound request wrappers, and music
banks `$1C–$1E` into local GBS audio assets in Cargo's ignored `OUT_DIR`. The
runtime decodes these through the system `libgme` library and queues stereo PCM
to SDL. It does not synthesize replacement melodies. Room tracks come from
`$01:$4373`; event commands `$21`, `$41`, and `$4B` trigger sounds, change
music, and restore previous music. `--mute` disables playback.

`make check` compares isolated audio samples with the full cartridge reference,
including a minute of GreatTree and bedroom music. It also checks merchant
interaction, transactional failure cases, mid-purchase saves, NPC path phases,
cutscene frame clocks, blink/arc motion, CGB fades, and defeat/recovery across
save/load. SDL checks use
both dummy video and audio drivers. As in ROM0 `$1B2C`/`$1BC4`, one sound
request starts per frame and a later one replaces it. Screen fade-outs fade the
music through NR50 (`$1BD5`/`$1C18`, applied to the mixed PCM). `$1BD5` halves
the fade interval unless `$C81C`, the Super Game Boy flag, is set; on a Game Boy
Color it is clear, so speed 4-7 fade-outs (interval 1) leave the music playing.
`tests/test_rom_music_fade.py` runs both routines against the port. Text voices
(`$EA`/`$EB`) blip per character, and opening sounds (`$E9`) play. Matching the
isolated decoder samples does not establish identical live sound timing across
the whole game.
