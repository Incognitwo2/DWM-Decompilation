# Data tables, monster creation, and breeding

## Implemented data paths

- Battle portraits now use the verified species lookup at ROM0 `$2B9F`,
  read by `$07:$43AB/$466D`. Each two-byte entry selects an indexed LZ stream
  of 576 bytes, arranged as 36 row-major 2bpp tiles. All 221 species are embedded.
  Slime is `$2F:25`, Healer `$2F:26`, Anteater `$36:14` (decimal stream IDs).
  `$07:$4181` supplies the species to `$17:$41D0`, which selects four RGB555
  colors at `$17:$62FD + species*8`. The previous visually guessed Snaily and
  BoxSlime mappings were incorrect and have been replaced. The empty portrait area uses pixel index 1; index 0 remains a visible
  species color (notably Healer’s blue head).

- Battle screen colour and layout: battle entry `$51:$4073` requests music
  `$27` (`$2B` in room `$5D`) and calls `$17` entry `$0A` (`$4192`), which
  writes attribute palette 7 over the whole `$9800` map. `$17` entry 9
  (`$4102`) loads palette 7 from `$17:$5655` (`$0139 $6BFF $033F $0000`) and
  copies its colours 1 and 3 into all eight BG palettes; `C7D1/C7D5` are palette
  7's own slots in the `$C797` buffer. Blank tiles, window interiors and the
  portrait empty area (index 1) therefore share cream `$6BFF`; the native screen
  previously used black. `$51:$6959` places enemy portraits at map offsets `$C7`
  (one), `$C4/$CA` (two) or `$C1/$C7/$CD` (three), with palettes 4+slot loaded
  through `$17` entry 6. `$52:$5213`/`$53:$6552` load slot tiles at
  `$9000+slot×$240` and record species in `DB00` (WRAM bank 2). The far-call
  convention is `ld hl,$BBNN; rst $10` (bank, jump-table entry); bank tables
  start at `$4001` after a bank-number byte. Verified statically only; not
  compared with an emulator frame.

- Battle hit animations live in bank `$5F`. `$52:$5AD4` calls entry 4
  (`$4A60`) only when the damage word `DB56/57` is nonzero. Entry 4 accepts the
  skill ID in `DB8A` for `$00-$11`, `$37-$40`, `$42`, `$44-$53`, `$55-$69`,
  `$73-$74`, `$7D-$7E`, `$81-$83`, `$99-$9B`, `$A5`, `$AB`, `$AF`, `$C7-$C8`,
  `$CA-$CB`, `$D4`, `$D6-$D9`, `$DD` and `$DF` (Attack is `$3A`), clears
  `DA82-DA87`, and stores type 2 for enemy targets (`DB89` >= 4) or type 3 for
  party targets; `C863` bit 1 swaps the sides. `$84-$87` (the summon skills)
  select type 4. Entry 5 (`$4B1B`) runs one step on every fifth call (`DA34`)
  and dispatches `DA83` through `$4B44`. Type 2 (`$4B6A`) erases and redraws the
  target portrait twice (`$4E3C/$4E1F`, positions `$50FF`, tile bases `$5109`);
  type 3 (`$4C02`) writes SCY 2, 0, 2, 0 and skips Surge (`$81`). `DA82=1`
  marks completion, and `$50:$5EF9` keeps the battle text waiting until then.
  The native port queues one animation per target whose HP fell during an
  action and plays it when that action's message page is shown. It assumes
  entry 5 runs once per frame and that the message box does not scroll with
  SCY. Multi-hit skills animate once per target. Types 4-13 (`$4C4A` palette
  flash and the later routines in the `$4B44` table) are not translated.

- `tools/rom_lz.py` translates the stream format read by ROM0 `$1627` and the
  overlapping copy loop around `$15A5`. Streams use a bank-local pointer table,
  three-byte header, marker, and absolute 12-bit source offsets. Extended copy
  lengths wrap in eight bits; zero counts as 256. Sources below the destination
  window produce zero. Gate extraction decodes 254 unique screen streams.
- Gate screen tables `$16:$7896` / `$16:$7A96` select layouts. Native collision
  samples the bottom-right tile of each 16-pixel cell in the 32×16 tile buffer.
  A sampled ID below `$30` blocks movement; `$34–$37` and `$38–$3B` select
  distinct encounter drains. Screen-edge crossings and pickups skip the drain.
- Field randomness uses the cartridge generator `$00:$12D0`: `s = 5s + $1357`,
  high byte in `C899`, low byte in `C89A`. Besides explicit calls, the
  frame wait at `$00:$02DB` steps it on every idle pass while `C86C` is 0.
  Rolls through `$1E0D` divide the byte-swapped word (`C89A:C899`); most others
  read `C899`, sometimes stale without a new call (first-cell mask, object count,
  ground gold, special-room bit 4). `src/gates.rs` ports `$16:$605B`-`$63AE`
  in call order: shape, carve, a refit that rolls even single-candidate pieces,
  variants, stairs `$66AE` with the 3×3 test `$6C96`, NPC `$6585` and its keep
  rule, arrival `$661B`, items `$6432`, and rebuilds after 63 failed tries.
  `$6E14` seeds the encounter counter before the build and matches inclusively.
  `tests/test_rom_gate_floor.py` executes the unmodified routine with only the
  far-call trampoline and `$14CF` screen loader stubbed. Over 548 floors it
  compares every resulting WRAM byte: grid, placements, NPC state, the `D793`
  list and the final RNG state. The port seeds the generator once per gate
  entry, because battles and field NPCs still use a native RNG.
- Item records `$03:$71DA` and names `$41:$48E7` supply field powers, consumption
  chances, prices, and flags. Battle item effects read skill `item_id + $AF`.
  Supported effects cover healing, MP, cures, revival, stat seeds, and escape.
- Ordinary enemy targeting uses bank `$58:$441B`'s front-slot bias: three living
  party members roughly 50/33/17 percent; two roughly 66/34. Individual skill
  targeting modes and enemy finishing tactics still need matching.
- First-gate boss recruitment uses the `$14:$4897` fight/join EID pair. Creation
  applies the stat scaler and cap offset described below.

## Joined-monster creation

`$14:$4821` multiplies a stat by `(205 + (RNG byte mod 52)) / 256`, truncating.
The factor-256 case returns the original value. This is approximately 80–100
percent, with the original byte-modulo bias preserved. The scaler matches
original-byte execution in 2,048 cases, including every RNG byte and 16-bit
value boundaries. Multiplication and 8-bit division helpers are external stubs
in that test; the source sequence and result-byte selection execute as ROM bytes.

The creation path from `$14:$4158` calls it for HP, MP, ATK, DEF, and INT.
Agility (`$41E3–$41EC`, field `$CB1D`) is copied without calling the scaler.
HP/MP current values are then initialized from their rolled maxima. Native HP
has a minimum of 1 to preserve a valid monster even for synthetic one-HP rows.

`$14:$4283–$42A1` varies the species level cap by `RNG byte mod 5 − 2`.
Native individual caps are bounded to 2..99. Remaining differences include
creation RNG sequencing, wildness/personality, full inherited state, and original
skill initialization.

Gift event `$29` (`$04:$5F9A`) calls `$14:$40B4`. That path marks the species as owned
and falls into the same `$4158` creation as joins. Native gifts and the story starter
therefore use the stat, tendency, cap and WLD rolls. Gender (`$42BB`) comes from the
per-enemy-id byte at `$14:$4A1D`: 0 = male and 1 = female, both fixed. A `$FF` byte
rolls against `$459E`, which holds the same thresholds as the breeding table
`$16:$44CC`. The starter and boss joins are fixed male, and eids 101–104 and 153–155
are fixed female. `$14:$4308`–`$4459` give 31 ids a fixed nickname (copied by `$4469`,
e.g. 1 "Slib", `$1E4` "Dran"; three names use glyphs outside the decoded set and are
skipped), and id `$15E` is created as an egg (`$4586`). The legacy sandbox starter
uses the same creation roll but keeps its species name.

## Breeding (bank `$16`, shrine menu `$0A:$4BC3`)

Ported in `src/breeding.rs`. `tests/test_rom_breeding.py` runs the original bytes against the native rules.
- **Egg record** `$16:$4015`: word stats are (father + mother) / 4 plus 2% per foreign ancestor (`$41B8`/`$4313`; 0 natively), never 0. All four tendencies (farm record `+$64..+$67`) are (a + b) / 2 from the same parent bytes (`$41FF`). The high byte uses `add` rather than `adc`, so sums above 255 wrap (two `$80` parents give `$00`). Level 1, cap = species cap + 2 × plus, clamped to 2..99. The species is marked owned when the egg is made (`$4092`). Gender comes from `$44CC`.
- **Resistances** `$4360`: start from the offspring species row and may rise with the parents' summed ranks. Each chance is "16-bit RNG mod n < plus".
- **Skills**: 25 candidates (roster `+$31`) built from the line bases (`$4874` = `$14:$491D`) of the child, father and mother species skills, then both parents' learned skills. The newborn starts with no learned skills.
- **Learner** `$06:$4F9A` (called from `$51:$5764`): picks a candidate, or a skill whose prerequisites are all known. A single-prerequisite upgrade replaces its prerequisite in place. The ROM tests level + 1 because the level-up states run it before `$51:$5AE5` calls `$5B31`, which raises the level byte and adds the stat gains. Natively the level rises first, and the learner still sees the stats from before the gains.
- **Flow** (`$0D:$5D28`, texts `$6F0`–`$70E`): parents must be level 10+ (`$0A:$505F`) and of opposite gender, and the party may not be emptied. The egg goes to the farm. Hatching costs (plus + 1) × 10 G (`$04:$6FFB`). Event `$3A` → `$16:$474A` clears the egg flag and WLD.
- **Altar scenes** (map 8 script 0 picks by `D951`): after "OK! Wait overnight." (`$6FC`) the menu lays the egg, puts the parents' sprites in `D7CA`/`D7CC` (species + `$10`) and warps to map 8 at (`$48`, `$48`) with `D951` = 0 (`$0A:$565F`/`$573E`). `$0D:$5726` walks them onto the altar and reloads with `D951` = 1; `$5792` says "X & Y disappeared." (names copied to `C180`/`C190` by `$0C80`) and returns with `$4F` and `D951` = `$F0`. When `C88B` = 1 (the story's first breeding) it warps to map `$5E` instead (`D99A` = 1). Map 9's `$F0` script (`$0D:$5D52`) runs `$50` (actor 2 faces `C901` turned round, `$04:$6957`), asks `$6FF` (`C1A0` species, `C1B0` fee), and on YES runs `$60` (pay or jump to `$70E`) and `$3A`, which hatches egg `CA40` and warps with `D951` = 2. HATCH EGG pays in the menu, says `$705` and takes the same warp (`$0A:$5C64`/`$5D19`). `$0D:$5818` says "X was born." (`C190`) and returns with `D951` = `$F1`; `$5DA2` runs `$50`, menu 15 (naming), `$708` and menu 11 (`C83C` = 1 when the newborn stays at the farm), then "Anything else?" and menu 6 again. NPC breeding (`$0A:$4AD3`) warps with `D951` = 4: `$587A`/`$58E0` (`D951` 5) end with `D951` = `$F2` and `$43`, and maps 6, 30 and 31 run `$44` (actor `C902` faces Terry; text `C8F0` + 9). Native: the egg's slot is `$F341`, names use a literal text-buffer kind, and `$50` refills `C1A0`/`C1B0` because the port's buffers are used up by each line. Without story scripts (the sandbox shrine) the native screen keeps the whole dialogue.
- Newborns are named with the join flow's four-letter limit (`$09:$6540`); an empty name keeps the species name.
- **NPC breeding** (menu 5, `$0A:$442D`): script op `$42` leaves the NPC's enemy id at `$C8F7`, and menu op `$04 05 base` opens it. Texts are base + 1..9: offer, pick, too low a level (`$48CF`, level 10), last party member (`$48EA`), sure?, start?, journal, begin, egg to the farm. The NPC's monster is created in slot `$15` (`$14:$40B4`) with the opposite gender (`$4A6A`), the player's monster leaves the roster (`$4A4F`), and `$16:$4015` lays the egg. The NPC master name makes it one foreign ancestor (`$4313` compares parent and grandparent `+$0C` names with `$CA42`). Natively the journal answer is not recorded.
- **Rare breed**: `$16:$44DA` would swap in a random unowned species (chance `$C899` < 3, or < 14) and count `$D9E6`, but nothing calls, jumps to or points to it, so it is dead code. `$44D0` only clears `$D9E6`; map 9's hatch script reads it (`$15 D9E6 0`, `$0D:$5D60`), so "It's a rare breed!" (`$6FE`) never shows (`tests/test_rom_story_flags.py`).
- **Shrine screen** (`$0A:$4BC3`, rendered from VRAM by running the menu on `tools/sm83.py` with the UI tiles `$2E:$00` preloaded): the menu `$75AB` (9×7 at the origin) reads BREED, HATCH and EXIT in column 2 of rows 1, 3 and 5; gold is `$6F86` (8×3 at column 12, as `$09:$6F1F`). BREED dims the menu cursor to `$E9` and opens `$75F3` (7×11 at row 2): "WHO", a rule (`$EC $EB… $ED`), then four names (runtime tiles `$61`-`$70`) in column 2 of rows 5, 7, 9 and 11, cursor `$E8` in column 1. Beside it `$76A7` (11×5 at column 9, row 8) shows the highlighted monster: `$DE` (L) in column 10, the level from column 11, the name and gender from column 13 (tiles `$71`-`$75`); its second row (`$76`-`$7A`) stayed blank for a level-1 monster. Text uses `$2E07`. The port draws these screens for the menu and the parent and egg lists; later states, which print text the harness does not stub, keep native layouts.
- Battles read a party target's own `+$68` ranks (`PartyMonster::resistance_ranks`). These cover ailments, debuffs and physical-skill riders, so inherited resistances take effect.

## Validation

The native runtime and probes are now Rust. The original-byte Python oracles
are retained independently of the implementation language. `make check` invokes
Cargo tests plus those oracles and a headless SDL screen/font smoke test.
See [Rust migration notes](../RUST_MIGRATION.md) for save-format compatibility checks.


`make check` runs synthetic LZ edge cases and native gameplay regressions in a
temporary directory. Native checks cover 1,000 generated floors, save migration,
mid-round battle resume, party actions, targeting bias, recovery, item pickup/use,
roster limits/storage, first-boss joining, persistent caught history, and feeding. Gameplay checks establish native invariants. The bounded test CPU executes
original arithmetic routines with fixed RNG and external-service stubs; it does
not reproduce the full battle engine. Unsupported CPU instructions fail explicitly.

## References

- [Gate generation](https://raw.githubusercontent.com/banner88/dwm1_disassembly/master/documentation/GATE_GENERATION.md)
- [Item records and other structures](https://raw.githubusercontent.com/banner88/dwm1_disassembly/master/documentation/DATA_STRUCTURES.md)
- [ROM0 decompressor](https://raw.githubusercontent.com/banner88/dwm1_disassembly/master/disassembly/bank_000.asm)
- [Join decision](https://raw.githubusercontent.com/banner88/dwm1_disassembly/master/disassembly/bank_054.asm)
- [Monster creation and join redirects](https://raw.githubusercontent.com/banner88/dwm1_disassembly/master/documentation/MONSTER_DATA.md)
- [Battle skill and scheduling research](https://raw.githubusercontent.com/banner88/dwm1_disassembly/master/documentation/BATTLE_SKILL_SYSTEM.md)
