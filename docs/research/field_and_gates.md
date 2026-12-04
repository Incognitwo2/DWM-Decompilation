# Field exploration, NPCs, gates, and field skills/items

## Early field graphics and travel

`tools/extract_graphics.py` and `tools/emit_graphics.py` read the canonical
ROM directly; binary assets are generated in Cargo's ignored `OUT_DIR`.
Normal-room descriptors are ROM0 `$26DD` (8 bytes each); room/screen/state
pointers are `$0B:$4B43`. Initial-state layout streams decode to 32×16 tiles;
the visible area is 20×16. Common tiles `$80–$AF` come from `$29:$1D`.
Collision samples each cell's bottom-right subtile against the descriptor's
threshold. NPC and door lists retain their authored positions.

The CGB attribute chain starts at `$17:$476F`. Each screen's initial-state
record supplies an attribute stream and palette pointer. Attributes pack the
left palette in the high nibble and right in the low nibble. RGB555 colors
are expanded to RGB888 without an LCD color-correction filter. Object palettes
come from `$17:$5615`.

NPC sheets resolve through ROM0 `$2ADF`; their six-frame metasprites resolve
through `$05:$407F`, with the palette OR at `$05:$4152`. Each piece supplies
signed Y/X, tile, and attributes; flips, transparency, and per-piece palettes
are applied during extraction. Terry uses NPC draw ID `$5E` over `$2F:0`.
Shared heads and alternate legs are read from metasprite records, rather than
assuming that every frame occupies four consecutive tiles. Props with fewer
than six frames cycle within their actual pointer table.

NPC aliases `$E0/$E1–$E3` resolve to Terry / the current party, matching
`$0B:$4839`. Starting monsters use draw IDs `species+$10`, sheets from `$0B:$4974`, layout
records from `$10:$407F`, and palette ORs from `$10:$417F`. Supported field
species are Slime, Dracky, Anteater, Healer, Snaily, and BoxSlime. These use
actual field art in the party and follower trail. Battles use the separate
species portrait and palette tables described above.

Beginning's maze sheet is `$28:$0D`; its BG palette is selected by
`$17:$51F5[13]`. Each saved cell selects layout `$16:$7896/$7A96` and packed
attributes `$17:$5215/$5415`; stairs overlay tiles `$3C–$3F`. Save 13 appends
room ID, presence/shape flags and 16 cell bytes after save 12's fields.
Legacy mode still writes save 12 and its C++ fixture remains byte-identical.
Loading through the title screen adopts the new ROM field mode while retaining
an older dungeon's existing collision layout.

Opening assets include normal maps 0–31, Bedroom `$2F`, Room of Beginning
`$23`, and boss room `$30`, with extracted room states rather than only state 0.
Legacy journeys retain their convenience travel; story journeys use the authored
exits, guards, interaction spots and event scripts. SDL checks render every
included state. The opening route test walks Bedroom → Well → GreatTree →
Castle → Farm → Castle (two Herb chests) → Gate Hall → Beginning → every maze
floor → Hale, then exercises the combat victory callback and return to the King.
Random battles are suppressed in this route test; combat has separate tests.

## NPC behavior, fades and shops

NPC type dispatch is `$06:$4043`. Type 1 rotates every sixteen field updates;
type 7 restores its authored facing on eighth-frame updates. Patrol types
2–5 and 8–10 read their actual signed steps, target offsets and axes from the
routines at `$4100/$416D/$41FA/$42B5/$438E/$43FD/$446D`. Ordinary turns pause
for sixteen alternate-frame updates. NPC walking frames are independent of
Terry's previous walk frame. Type 6 (`$42D7`, rooms 4, 5, 7, 25, 26, 52 and
67) never moves. It clears the talk-turn bit 6 of record +5 when `D8D7` is 0
and otherwise only runs the shared animation (`$4A83`/`$4AA1`), so it keeps the
facing a conversation gave it. Types 11-13 are idle (`$4070`). Types 14
(`$44C5`) and 15 (`$4691`, the gate wanderer, see below) appear in no authored
room in states 0-11, so towns have no random walkers.

Event `$09` waits on `C8A4 & 7 == 0` (`$04:$41C8`); `$4D` waits every frame
(`$04:$43DB`). Scripted movement skips phase 1 of each four-frame cycle
(`$04:$42EC/$463F`) and completes X before Y. The application clock uses
70,224 / 4,194,304 seconds per VBlank. Arrival `$14` follows `$04:$4D27/$4D5C`:
its 255 alternate-frame blink counter is preserved. Arrival `$15` reads one of
the four 80-word arcs at `$4DF3/$4E95/$4F37/$4FD9`, moves X by -2 per update,
and starts at `(10-distance)*8+1`, rather than treating distance as a target X.

CGB fades follow `$17:$4410/$4478`: five-level RGB555 steps, timed by the
original speed byte. Outward fades raise each component to a minimum; inward
fades add the decreasing component offset. Warps wait for the fade before
loading the destination. The bedroom's `$3B` warp into GreatTree's well
uses the separate shake and scanline-wave routine at `$06:$6BDC–$6E4E`.
The native transition uses its displacement table and CG palette steps with
the port's field bitmap and frame clock. The destination fades into view
before the well event continues.

GreatTree's arrival hall (map 8) cycles its lighting while the player is in it.
`$01:$4EAA` advances the field frame counter `$C8A6/7` every frame, and map
loading clears it (`$0B:$405E`). `$01:$60E7` skips the update during fades,
pending warps and camera scrolling. Otherwise it dispatches by map through
`$01:$6118`, where only map 8 has a routine (`$6220`). That routine writes the
BG palette register `$C89B`, which `$17:$4272` applies to all eight CGB
background palettes. `$D9CB` selects the pattern. Mode 0 steps through
`$6258` (`D2 D2 D2 D1 C1 C1 C1 D1`) every 32 frames. Mode 1 indexes the
32-entry table at `$6291` with `counter*3 >> 5`, from bright `E7` through
normal `D2` to dark `C1` and back. Mode 2 stops the cycle. Map initialisation
restores `$C89B/$C89C/$C89D` to `D2/D2/E2` (`$01:$41F8`).
Palette writes use `$17:$440C`'s shade order
`[1,2,0,3]`, so normal `$D2` is identity, `$00` selects paper, and `$FF` selects
black. Indexed background/object assets preserve the palette information
needed for separate BG and OBJ flashes. Fade/motion state survives format 14.

Bazaar service 0 starts at `$09:$45F3`. Stock comes from `$476B/$4774/$477D/
$4784/$478C`, selected by screen 0/2/4/5 or special room `$50`. Gold is a
24-bit value at `CA4B–CA4D`; ROM0 `$241A/$24C3` caps it at 99,999. Script
command `$33` grants gold. Native buy/sell confirms the item and quantity,
validates funds/bag/currency limits, then commits the whole transaction. Resale
`$09:$4BC8` pays `price - floor(price/4)`, except item IDs `$18–$1C/$25/$27`,
which pay `floor(price/10)`; special room `$50` pays full value. Stock, prices,
resale and dialogue are extracted; exact menu layout is still native.

## Defeat and castle recovery

`$50:$6559–$65DB` sets castle state `D92B=8`, returns Terry to pixel
`(232,88)` (native cell `(14,5)`), divides carried 24-bit gold by two, and
removes bag items whose record flag bit 2 is clear. This loss happens once;
loading the pending recovery preserves the already adjusted bag and purse.
The native story route now runs the original castle entry and text `$004E`,
including palette flashes, roster restoration and the consolation Herb.
Legacy sandbox defeat remains separate for existing saves and combat fixtures.

Event `$27` (`$04:$5F5C`) and `$35` (`$04:$63BB`) both call roster restoration
`$01:$4BC1`, covering the party and farm slots. `$27` previously refreshed
actors instead of restoring HP/MP/status. Event `$26` (`$04:$5F52`) initiates
fade/reload rather than refreshing actors immediately. An integration test
covers a boss-party wipe, persistent items, odd gold rounding, save/load
before recovery, the authored dialogue and restoration of farm monsters.

## Original stepping and field camera

The former free-pixel walker was incorrect: `$01:$4F70` bypasses new input
while `FF90.0` is set, and `$01:$534C–$5374` clears velocity only at the next
integer tile center. Collision/input are checked once per step, not against
changing decorative subtiles mid-step. The port now follows this behavior,
including `$00C0` 8.8 velocity, five-tick turn pauses, fractional-only initial
ticks, delayed cell-entry callbacks, and completing a step after release.
`tests/test_rom_walking.py` executes `$01:$4F70/$5277` unchanged with only
presentation/probe calls stubbed; native position/carry/cell traces match
78 input histories including changing keys during a step. Carpet regression
checks use real mixed decorative tiles in Castle and Bedroom. Partial-step
state/carry are stored in format 14 memory, without changing legacy layouts.

ROM0 `$1E31` returns the probe class in `FFA9`. A probe outside the map
(`FF9D`/`FF9F`) gives `$FF` (blocked). Inside the map it gives `$0F` (open)
while `C8EB` bit 2 is set (screen scrolling), or when the probe lies outside
the visible 160×128 screen at `FFB7`/`FFBB`. Otherwise it reads the `C300`
tilemap and blocks tiles below byte 0 of the `$26E3`/`$2A63` row for `C968`
(the room threshold, picked by `C969`). So a step across a screen edge is
never blocked by the next screen's tiles, and the port now does the same. The
walking oracle stubs `$1E31`; these cases were run on the unmodified routine.

`$0B:$40CE` initializes camera origins to screen multiples of 160×128 pixels.
`$01:$4EFA` starts edge scrolling at relative center X <7 / >=153 or Y <7 /
>=121. `$06:$62F6` selects a transition direction; scrolling advances eight
pixels per update for twenty columns or sixteen rows. The native camera now
uses canonical `FFB7–B8/FFBB–BC` and `C91D–C91F` registers. During script
execution the current screen stays fixed; an actor's jump/movement no longer
drags it. Remaining transition-phase details are tracked against the source.

Immediate relative `$0A/$0B` and absolute `$10/$11` commands are blocking
walks (`$04:$5860/$5898/$5A6F/$5AC5`), rather than teleports. Queued `$1A/$1B`
moves progress while the VM waits; another actor's jump does not freeze them.
Direction opcodes `$47/$48/$49/$4A` are up/down/left/right (the previous
left/right/down mapping was wrong). The opening route test uses held controls
through Bedroom, GreatTree, the King, Pulio, chests, gate floors and Hale.
Combat outcomes have their own independent tests.

The cartridge's opening starts Terry on the bed at `(48,192)` and returns
control on the bed at `(48,208)`. The native opening starts the dance on the
carpet, walks Terry along the aisle (`x=64`) to the bedside at `(64,208)` before
showing his sleeping pose, and stops
Terry at `(64,192)` after his horizontal exit. The first bedroom animates
only the two flame tiles using local patterns `$4E/$4F` at 32-frame intervals.
Queued dance moves use both update calls selected by `$04:$41A0–$41AD`.
Forward probes and the save loader still accept the original landing
for existing saves. Original 8×8 layouts, thresholds and tile patches supply town collision.
Walking/standing frame delays come from `$02:$41D1/$41BF`; loader ticks add
one to `$0B/$20`. Actor animation and edge-correction details remain under
comparison. Runtime follower history is rebuilt after loading.

## Expanded field assets, animation and gates

The local emitter now includes authored maps 0–95 and their valid state variants,
NPC sheets 0–95, and monster field sheets 0–214. Metasprite bounds are computed
from all decoded frames; large bosses are no longer cropped to a 32×32 box.
Metasprite slot `$5E` lists 21 frames, but only frames 0–5 are Terry's field
poses: his 20-tile sheet `$2F:$00` covers just those. Frames 6–20 are 64×64
images over tiles 0–253, so they depend on another scene's full VRAM; no field
code draws them. Terry's nine programs (`$02:$41A5`) use frames 0–5, modes 9–12
point to an empty program, and his scripted codes (chain `$04:$4459` on `$D8E9`)
only move him: 1/3/4 are tables, 6 (`$48E2`) holds for 63 frames while writing
his position into the follower ring `$C973` (index `$CA37`, 49 entries), 7
(`$4931`) is a hop with x − 2 per step, and `$1A` (`$55A9`) a hop that spins his
facing. A script sweep finds code 6 only in maps 84–86 script 1, and never 7 or
`$1A`. NPC codes (chain `$04:$45C3`) 8 (`$498C`) and `$0D` (`$4B27`) blink
every frame until a counter reaches `$FF` (mask `$0F`/`$07`/`$03`/`$01` from
`$00`/`$20`/`$50`/`$90`), ending shown and hidden respectively. `$18` (`$54C8`)
hops by subtracting a `$D8E3` height table (`$5144`–`$5426`, 1–9, else the last)
from Y with X + 2 per step, and `$19` (`$5546`) runs the Y table `$5559`
with X − 2 on every update. `$5559` has no `$80` after its first 14
words, so it runs on to the `$8080` 39 words in, as the ROM's `$4745` does. All four
are ported (maps 50, 61, 68, 76, 112). Maps above 95 require a different lookup path.

`$02:$400D` selects nine idle/walk/fixed direction programs per NPC from
`$40E3`. `src/npc.rs` follows frame delays, terminator holds, permanent holds
and hidden frames. `tests/test_rom_animation.py` compares 160 ticks for all
96×9 programs against the original engine. Additional NPC cutscene tables
`$09–$0C/$0E–$11` now implement spinning jumps, lifts and falls. `$0E` advances
once every four updates; `$0C` decrements only the low X byte twice per update,
including the Y-table terminator. `tests/test_rom_field_motion.py` checks these
against the original handlers, as well as both Watabou entry arc directions
`$15/$16` for nine distances and four height tables.

Gate selection uses `C935`, all 32 eight-byte configurations at `$16:$70A6`,
and fight/recruit records at `$14:$4897`. `$01:$69E1` selects encounter pools
from bases at `$6A22` and depth bands at `$6A42`. Normal terrain selection follows
`$16:$5FC0`'s inclusive cumulative thresholds. All 16 standard terrain sheets
and palette sets are emitted. `tests/test_rom_gate_progression.py` verifies all
32 gates over 99 depths and all 16 terrain rows over 200 input words. Native
route checks cover the second portal, authored boss entrances, and the Dragon's
princess dialogue, fight, recruitment and Watabou return event. The special
floors, wild formations and tournaments have their own sections below.

Event `$29` (`$04:$5F9A`) grants an enemy-table monster to a free farm roster
slot, leaving active party selection to the farm service. The opening test now
checks Slib exists before visiting Pulio; gift tests check capacity and save/load.

## Gate bosses

- `$16:$5B4E` advances `C939` and loads `C935`'s `$70A6` row: `C936`-`C93C`
  (terrain row, special-room row, contents, last floor, boss map, boss depth
  tier). When `C939 + 1` reaches the last floor (`$5BA6`), `$5BE1` loads the
  boss map at `$70AA` with `C969` = 0 and the spawn cell (`x * 16 + 8`).
  Otherwise, on gates other than 0, `C899` bit 4 and `C939 % 3 = 2` pick a
  special room. All eight row fields are read natively.
- Boss fights are started by the boss rooms' scripts with events `$5A`
  (`$04:$6D56`) and `$5B` (`$6D84`, a formation built with `$13` writes to
  `DA03`/`DA05`/`DA07`), both `DA09` = 3. Event `$05` (`$57EB`) uses `DA09` = 1.
  There is no per-gate boss table: `$14:$4869` swaps a joining monster's id
  through the 34 `[fight, join]` word pairs at `$4893` (FFFF-terminated; the
  first is `$04` → `$1E6`). Reading 32 rows from `$4897` as one row per gate
  holds only through gate 23, whose map 71 fights Hargon (`$CB`) and Sidoh
  (`$CD`). From gate 24 on, the real bosses are `$CF` (Baramos) onward. Gate
  17's map 64 is a lobby whose three doors (`D987`) lead to map 65's KingSlime
  (`$99`), Toadstool (`$9B`) and Lipsy (`$9C`); only `$99` has a swap. Map 79
  (gate 31) starts no fight. The extractor now derives each gate's row from
  its boss room's `$5A`/`$5B` fights (one exit hop for map 64), and a boss win
  joins through the swap table.
- `$51:$43C9` turns `DA09` into `DB73`: 0 for wild fights, else 1, or 2 when
  `D8D3` = `$5D` (and in link play). The RUN command (`$50:$571E`) prints `$F5`
  for `DB73` = 1, so no scripted fight can be fled. `DB73` = 2 escapes through
  `$5772`. After a `DA09` = 3 win with `D92B` = 7, `$50:$654D` sets `C8ED` =
  `$0E`, which hides the three follower sprites (`$01:$5670`).
- Natively the boss flag is still set only when the fought id equals the
  gate's row in its boss map, so Sidoh, gate 17's door bosses and gate 16's
  `$5B` formation are not bosses. Fights from `$05`/`$5B` can also still be
  fled.

## Wild formations (`$01:$683E`)

`$16:$6F8F` calls `$01:$683E` (bank 1 entry `$0B`) when the encounter counter
runs out. `$69E1` picks pool `CA38` and stores its rate code in `C8A9`. Totals
of the three group codes (`$69C0`: 0, 10, 20, 30, 40, 50, 70, 100 percent)
pick the group size, and totals of the five slot codes pick each slot.
`$6989` steps `C899`, divides the swapped word by 100 (`$1E0D`) and takes the
first nonzero total at or above the remainder, or a total of 100. The first
slot's `max_count` (row +20) of 1, or a group of one, makes a lone monster.
The second and third slots are drawn again while their slot appears more often
than its `max_count` (`$6941`, counting `DA03`/`DA05`/`DA07` up to the first
`$FF`) or that count is 1. `DA03`/`DA05`/`DA07` start at `$FF`; drawn slots
take the enemy-id words at row +10, and `DA02` becomes the count minus 1.
`tests/test_rom_wild_formation.py` runs the routine unmodified on 1,280 cases
over all 32 gates. Natively, a single opponent is an ordinary battle and two or
three use `start_formation`.

## Room exits (`$0B:$4B43`, `$0B:$45A8`)

An exit record is `[x, y, destination, gate flag, screen, spawn x, spawn y]`.
`$45A8` takes the destination screen's origin from ROM0 `$2DE7` (`index % 4 *
10`, `index / 4 * 8` cells), centres Terry at `cell * 16 + 8` in `C96F`-`C972`,
and adds 8 pixels to Y when screen bit 7 is set. The port rounds that half cell
to the next cell. `tests/world_graph.rs` walks all 791 exits of every emitted
room state: 660 room links, 117 gate doors (flag 1) and 14 returns to the gate
floor (flag `$80`). Every destination exists and every spawn is in bounds.
Only two half-cell spawns, rooms 25 and 26 into the Great Tree, round onto a
solid cell. Terry can still step off them, since the probe checks the cell
he's moving into.

Every map load (`$01:$42E4`) picks its music with `$432D` and restarts it only
when it differs from `C8B5`. With `C969` = 0, rooms below `$50`, the coliseum
`$52` and `$5D`-`$60` play their `$01:$4373` entry. Maze floors and the gate
rooms `$50`/`$51`/`$53`-`$5C`/`$61`+ play `$34`, except when `C939 = C93A - 2`
(the floor before the boss), which plays the boss map's entry `[$4373 +
C93B]`. The port used to play the table entry for every authored room and
`$34` for every floor.

Map 96 (`$60`) was missing: its screen list at `$0B:$7144` is the tail of map
66's at `$7142`, so its only screen is map 66's second record `$7184` and the
first-pointer count ran on into WRAM pointers. It is the end of map 66's
looping screens, uses map 66's script table (`$0F:$454E`), and is now
extracted like the forest rooms.

## Travelers' gate doors

- Gate doors are `$0B:$4B43` screen exits with gate flag 1. They are picked
  per screen state like every other exit, so some doors exist only in later
  states: gate 8 on map 24 screen 4 (states 1-2), gate 14 on map 7 screen 1
  (states 2-7), gate 29 there too (states 4-7), and gate 28 on map 2 screen 6
  (states 5-8). Every other gate from 0 to 30 has a door in its gate-hall room
  (maps 35-46) or town (maps 4, 13, 19, 22) from state 0 or 1. The port emits
  these states and selects them from the screen's counter, so the doors open
  with the story. A game without story state stays in state 0, where those
  four gates have no door (native-only mode).
- Gate 31 (`$70A6` row `[15, 15, 15, 99, 79, 5, 6, 3]`, a 99-floor gate whose
  boss map 79 has only an empty script table) has no door in bank `$0B`. No
  script writes it through `C8FB`/`C8FC` for `$43`/`$4F` or `$0F`/`$3B`, and no
  code stores `$1F` to `C935` or `C8FB` directly. `C935` is written only by the
  gate load (`$16:$5B6B`, `C935 = C968` when `C969` = 1, i.e. an exit or warp
  destination) and cleared at `$55:$4DFA`. No script in maps 0-112 has a
  gate warp (`$0F`/`$3B` with a high byte) or writes `C8FB`/`C8FC`/`C935`
  through `$12`/`$13`. The other code writers of `C968`/`C969` load fixed maps
  (`$15:$4652` map `$2F`, `$15:$5BE5` map `$08`) or restore the saved map
  (`$55:$4DBF`). As far as this search goes, gate 31 is unreachable in the
  retail ROM.

## Gate forest (special-room kind 2, rooms `$53` and `$61`-`$64`)

Kind 2 (`$16:$5CCB`) enters room `$53` at (4, 6). The forest rooms are
static: ROM0 `$26DD` gives each a 160×128 header (LZ `$23:$18`), and bank
`$0B`'s screen lists (`$4B43` → `$784D`-`$7853`) hold one record per room
whose state address is `$D998` and whose single state is layout
`$23:$1A`-`$1D`, no NPCs (`$787D`), and exits `$789B`/`$78B8`/`$78CE`/`$78F9`.
The lists overlap, so the extractor's first-pointer screen count is limited to
one for these rooms. The exits form a lost-woods chain: from `$53`, (1, 0) and
(9, 3) lead to `$61`, (0, 3) to `$62` and (8, 0) to `$63`. Wrong exits loop
back. `$64`'s (4, 4) `$80` exit is the stairs. None of these rooms has damage
or conveyor tiles; the single class-`$0F` cell in `$64` is the stairs. Their
steps run the encounter check at base `$64`. Maps 97-100 share script table
`$0F:$5A6C`, whose script 0 (`$6F72`) is empty.

## Gate coliseum (special-room kind 5, room `$52`)

- `$16:$5D2E` clears `D9CF` (wins) and `D9D0` (reward), then calls `$5E38`
  three times. `$5E38` averages the party's levels (`$5E91`, `+$CB0C` per
  `$95`-byte roster slot, divided by `$1E0D`). Below 4/10/16/22/28/34/40/46
  it picks (base, range) `$02`/9, `$0D`/18, `$21`, `$39`, `$51`, `$69`, `$81`,
  `$9D`, else `$B5` (all /18), and `$5EC9` draws each of three ids as base +
  `C899 % range` after a `$12D0` step. The first two teams go to `D9D1` and
  `D9D9` (matches 2 and 3), the third stays in `DA03`-`DA08` (`DA02` = 2) for
  match 1. `$5DC6` writes `D7CA`/`D7CC`/`D7CE` = species (`$14:$01` → `DA18`) +
  `$10` with flag 1; room NPC sprites `$F0`-`$F2` draw them. Spawn `(6, 6)`,
  `D9CD` = 0. `tests/test_rom_coliseum.py` runs `$5D2E` unchanged, with only
  the far call stubbed, and compares every byte.
- Map 82 script 0 branches on `D9CD`: texts `$09FE`/`$09F3` (first match,
  `D9CF` = 0 or not), `$09FD`, `$09FC`, then op `$20` fights `DA03`…. At 3 it
  gives `D9D0` (op `$5D`) if set, offers the next reward (op `$5C`, `$09F0`),
  and rewarps to `$52` on yes.
- After every battle in room `$52`, `$50:$64E7` calls `$67AE`: `D7CA` is reset,
  then `D9CD` 0 → 1 loads `D9D1`, 1 → 2 loads `D9D9`, else `D9CD` = 3. `C8EA`
  bit 7 is cleared, so the map reloads fully and script 0 reruns. A loss then
  takes `$6559` (wipe-out).
- Op `$5C` (`$04:$6D93`) increments `D9CF` unless bit 7 is set and
  regenerates the teams through its own copy `$6EB3`, which uses the highest
  party level instead of the average. It then picks `D9D0` = `$6F44[C899 & 15]`
  (`$6F54` once `D9CF` ≥ 9). Op `$5D` puts `D9D0` in the first free bag slot.

## Gate step passes (`$01:$53AF`)

Each new cell runs, in order: floor objects (`$5A66`/`$5A29`/`$5A4D`), the
bank `$0B` step (`$0B:$451D`: exits, stairs, then the encounter check), farm
step counters (`$5510`), `$5C65`, damage floors (`$5E19`), the field faint
check (`$5EA9`) and conveyors (`$5D6D`).

- `$01:$54EB` lists the authored rooms these passes run in: `$53`, `$54`-`$59`
  and `$61`-`$64`. Maze floors (`C969` ≠ 0) always run them.
- `$16:$6F05` (bank `$16` entry 8, called from `$0B:$4674` and `$46A7`)
  returns while `C8EB` bits 2/5/6, `C850` or Repellent (`C93E` bit 1) are set.
  Maze floors use `$6FAB[C968]` by tile class `$0C`/`$0D`/`$0E` (other classes
  skip the drain); authored rooms use `$50` in `$54`-`$56` and `$64` elsewhere.
  `$01:$0D` refreshes the pool, `$702B[C8A9]` scales the rate (`$1DE6`, then
  / 64 by `$1E1E`), and a drain above `CA39` starts `$01:$0B`, sets `C8EB`
  bit 6 and clears `DA09`.
- `$5E19` (skipped once `C8EB` bit 6 is set, so an encounter step deals no
  damage) and StepGuard (`C93E` bit 0) gate tile class `$0E`: every member
  without the field-faint mark (`+$CB0B` bit 7) loses `$5E7D[C968]` HP,
  floored at 0 (`$22BE`/`$2496`), with sound `$6C`, `C8A8` = 8 and `C89B` =
  `$2D`. The table is 16 terrain bytes (3: 5, 6: 10, 12 and 14: 2); room IDs
  read past it into code. `$5EA9` then marks members at 0 HP and names them in
  `C180`/`C190` for text `$0217` + count (`$0218`, `$0219`); with every member
  marked it plays music `$4F` and shows `$021A` instead.
- Conveyors (`$5D6D`/`$5D9C`, authored gate rooms only, `C850` clear): tile
  classes `$0F`/`$10`/`$11`/`$12` set `$A1`/`$A2` (x) or `$A3`/`$A4` (y) to
  `+$0100`/`-$0100` (right, left, down, up; 1 px per frame against the walk's
  `$00C0`) and set `$FF90` bits 0-1. Every new cell re-tests the tile; when the
  belt ends, `$5D6D` far-calls `$04:$05` with `D8D3` = `$54`. Only rooms
  `$54`-`$56` contain these classes. Natively the belt ignores input, the
  walk animation holds, a blocked next cell ends the slide, and the `$04:$05`
  follow-up is not reproduced. The slide flag is kept at native `$F40C`.
- `C93E` is cleared by every map load (`$01:$4234`, unless `C8EA` is set) and
  by the floor advance `$16:$5B5E`.
- Natively the screen flash (`C89B`), the faint sprite swap and the `C8EB`
  bit 0 follow-up are not reproduced; the wipe-out takes the battle loss path.
  Authored rooms, like maze floors, skip the drain when a step crosses screens.

Kind 8 (sub-kind `$FF`) is a Mimic. `$01:$5B7B` requests
field text `$0217` (bank `$41` mode 2, index `$17`, "The treasure box is really
a Mimic!"). `$06:$6A1A` sees `C917 = $17`, and `$6AD7` starts a battle with
enemy `$06:$6B0C[CAB4]`: ids `$13D`-`$144`, species 194, levels 1-38. The
extractor validates both, and `tests/gates.rs` steps onto one. Natively the
encounter text follows the Mimic line. `$6AD7` sets `DA03` to the enemy,
`DA02` = 0 (one opponent; `DA02` is the count minus one) and `DA09` = 0, the
wild-battle kind that the field encounter (`$16:$6F9E`) also writes; masters
use 1-3 (bank `$04`). `$51:$43C9` turns `DA09` = 0 into `DB73` = 0, so
`$50:$5D29` rolls the surprise rounds for a Mimic as for any wild encounter.

## Field skills (bank `$07`, effects `$14:$7BAC`/`$7D12`)

Ported in `src/recovery.rs`; texts are bank `$41` page `$0E`, which the page table places at page `$0D` + `$30` (`FIELD_TEXT[0x30..]`).
- The grid shows all learned skills (`$CAEA`). `$07:$5667` accepts `$2B`–`$31`, `$33`, `$36`, `$37`, `$38` and `$7E`; anything else prints "Cannot use now." (`$0E0A`). NumbOff and DeChaos are not field skills.
- A cast prints `$0E00` (Whistle `$0E09`), then "But not enough MP!" (`$0E02`) when MP is short. `$14:$7BAC` then sets `$DA5E` = `$FF` when nothing would change, which prints "But nothing happens!" (`$0E01`) and skips the MP deduction at `$07:$5B1E`.
- Checks: single heals need a living target below full HP; HealUs/HealUsAll need one such member; Vivify/Revive need a fallen target (`+$4A` bit 7); Antidote/CurseOff need a living target with bit 2/bit 0; StepGuard fails when `$C93E` bit 0 is set; Whistle needs a maze floor (`$C969`). MapMagic's check at `$7CE5` is reached by `jp z` and opens with `ret z` before any flag changes, so it never fails and `$0E08` is unreachable.
- Effects: Heal 30 + r % 11, HealMore 75 + r % 16, HealUs 90 + r % 31 per living member, HealAll/HealUsAll full (`$1DFB` divides, `$22A0` caps). Vivify fails with `$0E05` when `$C899` bit 0 is set, otherwise clears `+$4A` and restores max / 2. Revive always restores full HP. HealUs lines (`$07:$5B94`–`$5C34`) name living members below full HP before the heal. StepGuard sets `$C93E` bit 0 (skips the damage-tile check `$01:$5E34`, cleared on floor load `$01:$4234`). MapMagic fills `$C950`. Whistle far-calls `$01:$0B` for an encounter.
- Native: Vivify's bit comes from the native RNG; a 1-HP maximum revives at 1 rather than 0. The party list (`$07:$53E1`, cursor `$C8DB`) picks the caster first; a fallen pick prints `$0E0B` and, natively, closes to the field. The native H shortcut casts from the active monster without the list.

## Field items (bank `$07` `$4F3B`, checks `$03:$69AB`, effects `$03:$6E30`)

Ported in `src/field_items.rs` (`use_field_item` hands non-battle use to it); texts are bank `$41` page `$0D`.
- Item record `$03:$71DA` (12 bytes, copied to `$DA62`): +3 consume chance, +4 field use (2/3 print "uses the X as a tool." `$0D01` and do nothing), +5 target (0/2/4 open the target list, `$07:$4D5C`), +7 opening line, +8 result line, +9/+10 power min/max.
- A failed check prints "But nothing happens." (`$0D02`) and keeps the item. Otherwise the effect runs and `$7134` consumes the item when rng16 % 100 < chance; an item with a chance below 100 then prints `$0D00`.
- Checks: Herb/Lovewater a living hurt target; SageStone/WorldDew a hurt living member (lines `$27`–`$29` name up to three); Potion/ElfWater a living target below full MP; cures the matching `+$4A` bit (Antidote 2, MoonHerb 3, SkyBell 4, Laurel 0, AwakeSand 1); WorldLeaf a fallen target; seeds a living target below the cap (`$7110`: 999/999/999/999/511/255, gain printed as min(power, room)); meat a living target; books a tendency not already at `$FF`/0; BeastTail, WarpStaff, ShinyHarp, MapHerb a maze floor (`$C969`); Repellent also `$C93E` bit 1 clear; BookMark no maze floor and room `$C968` ≥ `$53` other than `$5A`–`$5D`, `$60`. WarpWing has no check.
- Effects: heals power + r % 11; BadMeat lowers WLD and sets poison (`$7025`, "is poisoned" `$0D16`); Repellent sets `$C93E` bit 1; MapHerb fills `$C950`; ShinyHarp starts an encounter (`$01:$0B`); BeastTail names the stairs' direction (`$6CCF`, page 2 `$3A`+ arrow glyphs, shown natively as compass words) and is never used up; BookMark records the journal.
- Native: WarpWing and WarpStaff return to the farm from a dungeon (the ROM warps WarpWing to map 6 from anywhere); BookMark saves without the yes/no prompt.
