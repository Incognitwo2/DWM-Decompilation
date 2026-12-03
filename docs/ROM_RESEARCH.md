# Native port research notes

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

## Opening event translation

`tools/extract_story.py` resolves all 2,560 original text IDs through ROM0
`$0AD9`'s handler cascade. The small lookup routines are evaluated offline to
extract text pointers; the application executes native event handlers, not CPU
instructions. Runtime commands use `$04:$5620`'s dispatch table and the original
words in banks `$0C–$0F`. Per-map script tables start at `$41BA + map*2` in the
selected bank. Flag bits are **MSB first**, matching ROM0 `$26D5`.

Bedroom entry is `$0E:$4336`, with screen 4/5 branches. Closet command `$17`
swaps tile pairs at `$9380/$9360` and `$9600/$9620`. Command `$24` consumes an
additional patch pointer and applies `$D8` newlines / `$D9` termination. Jump
and closet motion tables come from `$04:$4770/$485D/$4892/$4C6B/$4CA5`.
Wake-up command `$4C` waits for a newly pressed direction (`$04:$68A1`).
Command `$0D` writes Milayou's X-coordinate low byte before she enters the
kidnapping scene. The coordinate at NPC record offset `$18` is a pixel center
(`$04:$5968/$467B`). Commands `$1D/$1E` lock and release automatic facing
during scripted moves (`$04:$5D4B/$5D53`).
Unconditional jump `$14` must skip later scenes, not fall through. Warp `$0F`
and `$3B` coordinates are pixels, not screen indices. First PICK UP sets flag 7,
as verified at `$12:$4EDE`; the King sets flag 8 and unlocks both Herb chests.

Boss script `$0E:$4E5C` invokes encounter 11 through command `$5A`. The native
victory callback recruits the configured join EID, then resumes the event so
Watabou returns Terry to the King. Script state, actors, pending motion, current
text and flags are encoded in bounded format-14 snapshots. Early scenes allow
an empty party; legacy save formats continue using their prior layouts.

The opening command path includes original eighth-frame waits (`$09`),
single-frame waits (`$4D`), three-of-four-frame scripted movement, the additional
jump/spin tables, and the blinking/curved entrances described below. Later
services and commands remain incomplete; reaching the opening boss does not
establish full-ROM accuracy.

The upstream [room-format reference](https://github.com/banner88/dwm1_disassembly/blob/master/documentation/ROOM_DATA_FORMAT.md)
and [gate-rendering notes](https://github.com/banner88/dwm1_disassembly/blob/master/documentation/GATE_GENERATION.md)
provided table leads; the extractor reads and validates the supplied ROM.

## UI assets and native windows

The display text font is read from `$4F:$4010 + code×16` (256 2bpp tiles).
English ASCII is mapped to its ROM glyph codes; unsupported Unicode displays
as `?`. UI messages wrap at 18 characters and advance three lines per native
page. No font scaling or synthetic glyph shapes are used for these windows.

Indexed stream `$2E:0` supplies 48 UI tiles: window `$FA–$FF` correspond to
sheet offsets 42–47; horizontal edges `$EE/$EF` correspond to offsets 30/31.
The native window painter places those pieces on an 8-pixel grid. ROM layout
streams `$07:$704D` and `$50:$6ED2` provided the field and battle command-box
structure: INFO/ITEM above SKIL/OPTN, FIGHT/ITEM above PLAN/RUN.

**Battle command grid** (`$50:$4017`, state `$D9F4`; grid input `$4114`,
cursor `$C8DA`; dispatch `$4207`). Checked by driving the menu on
`tools/sm83.py` (a three-monster party, A on each command):
- FIGHT (cursor 0, `$43C8`): `$43D0` sets `$DD13` = 1 for every monster
  `$2FA5` passes and the round starts with `$C8DA` = `$80`. Each acts on its
  stored tactic (`$DD03`); COMMAND (3) attacks (`$57:$6F9A`).
- PLAN (cursor 1, `$441B`): `$4162` opens the tactic list (`$44B0`,
  `$D9F5` = 3, `$C8DB` = `$81`) on the first monster `$5B07` accepts; with
  none it prints page 2 line 0, "No monsters that can give commands!"
  (`$41B9`). `$5B07` refuses a monster that cannot act (`$2F76`), is
  confused, airborne (`$DB06 & $0C`) or held by `$DB07 & $F0`; the list skips
  those, and `$46C6` lets them act on their own. A tactic (`$45F5`) is stored
  in `$DD03` and, unless COMMAND, in `$C876` (`$473D`), and the list moves to
  the next slot; after the last the round starts. The cursor opens on the
  slot's last pick this battle (`$D9FE`-`$DA00`, cleared by `$51:$42AE`), not
  on the stored tactic. B (`$4581`) returns to the previous monster given
  orders (dropping them) or, from the first, to the grid (`$45D6`). The
  scope window (`$444F`/`$446E`, `$6F1A`) has no entry outside the arena's
  `$4550` path: no state reaches `$D9F5` = 2 from the grid.
- COMMAND (`$471F`, `$C8DA` = 4 → `$4794`): the monster's name (`$6F49`) and
  ATK/SKIL/DEF (`$70C9`, cursor `$C8DE`, starting on ATK). ATK orders Attack
  (`$DCEC` = `$3A`, the chosen opponent), DEF Defence (`$8D`), SKIL the skill
  list (`$7113`), or the no-skill message and back. A confirmed order
  (`$4EB2`) and B (`$48B7`) both return to the tactic list with `$C8DA` =
  `$81`: the next monster after an order, the same one (on COMMAND) after B.
- ITEM (cursor 2, `$4FBB`) leaves `$C8DA` = `$82`; RUN is cursor 3 (`$5712`).

Window labels in `$70C9` and `$7113` are tiles the menu loads at run time;
the port draws ATK, SKIL and DEF in the shared font.

Native field menus preserve the underlying exploration scene and route into
existing party/item/skill screens. SAVE from the menu retains dungeon location;
Escape returns through windows instead of immediately leaving the dungeon or
quitting from the farm. Battle arrows follow the visible two-column geometry.
Story dialogue reveals characters on the ROM's letter delay (`$00:$07DB`,
see Typewriter text), with the cartridge's scrolls; a press during the
reveal prints the rest of the page from the next frame.
The original screen-specific menu font and complete window tile maps remain
partially translated. Table leads came from the upstream
[text-system reference](https://github.com/banner88/dwm1_disassembly/blob/master/documentation/TEXT_SYSTEM.md);
font and border pixels are extracted from the user's canonical ROM.

## Physical damage and recruitment translations

`src/combat_rules.rs` translates the ordinary physical arithmetic at
`$52:$60D7–$61A8`: defense-halving, low-damage branch, spread/jitter from one
RNG word, zero-damage retry bit, and the third-slot 80-percent modifier.
Critical hits, supported physical-skill modifiers, evasion, and stat changes
are translated below.
The arithmetic matches bounded original-byte execution in 3,600 cases.

Bank `$54:$55BB` is the post-battle join decision. `$5683` accepts tier 0,
refuses tier 7, otherwise compares a scaled score with a random value 10–100,
then applies a separate 90-percent gate. `$560E` is the uncaught-species scale;
`$5655` is the previously-caught scale. Both paths and the decision match the
native translation in 2,512 original-byte cases. `$CA94` is indexed by species;
creation sets its bit at `$14:$4152`, so this tracks caught history. Capacity
comments in `bank_054.asm` are misleading.

The join score starts at 10 (`$51:$432A–$4334`, direct writes to `$DB83/84`).
A direct-write scan alone misses feeding: `$52:$5940` writes through HL and adds
record **enemy power** (+15), capped at 1600. BadMeat `$52:$59B8` adds 5 capped
at 1024. These paths match in 90 cases, including wrap/cap boundaries. Earlier
claims that bank `$58:$5C0B` computes the bonus are wrong: that routine selects a
message subject. `$58:$591E` is the food-message path, not the score update.

Native victory now runs the join decision and records caught history. Every
writer of `DB83/84` is now known. They all sit in the hero's item handlers
(`$52:$55C1`, indexed by item id − 1), and each applies to whichever side
`DB89` names (bit 2 = an opponent):
- `$5BD1` adds BC unchecked; `$5BE3` subtracts BC, floored at 0.
- HP items (`$5672`: Herb, Lovewater; SageStone and WorldDew are all-party)
  add half the HP actually restored to an opponent (`$5733`, `$6B32`).
- Potion/ElfWater (`$577A`) add all the MP restored to an opponent (`$5811`).
- Antidote (`$584D`) adds 100 when it cures an opponent's poison (`DB02`
  bits 0-1, `$5868` → `$5BAA`). The other cures (`$5872`-`$58FF`) and
  WorldLeaf leave the score alone.
- Staffs (`$5A03`-`$5A9A` → `$5AD4`): a hit cut to 0 by resistance or by the
  `DB09` guard (bit 1 a tenth, bit 0 half, `$5AF6`) costs 2 (`$5B98`).
  Otherwise `$5B26` takes up to the target's HP and subtracts half of what it
  took, on either side.
- Meat (`$5940`/`$59B8`) on an opponent raises the score as above. On your own
  monster it lowers its battle WLD (`DC23`) by the record's party power
  (`DB4E` = `$0B`), or by 5 for BadMeat, floored at 0.
The item records' target mode `$31` means one monster on either side, so the
battle ITEM menu lists the living opponents after the party for those items.
Physical damage and spells never touch the score. The arithmetic matches 1,000
original-routine cases (`tests/test_rom_join_score.py`). Not modelled: the
`DB09` guard on staff hits (the port passes 0).
The monster offered after a win is the last opponent to fall: `DD61` is set
when a hit knocks an opponent out (`$51:$540F`-`$543C`) and when its own
end-of-turn HP loss, such as poison, takes it to 0 (`$50:$6C59`-`$6C97`).
`$50:$63EA` then loads `DA03 + 2 * (DD61 - 4)`. The port keeps that opponent
selected. The hero's item turn is actor `$10` with the fixed key `$0200`
(see the turn order notes).
Normal stat updates do not automatically imply a join-score change: the calls
to `$52:$5BD1` must be traced in context (HP healing, MP healing, and cures).

## Round ordering, DEF/AGL, and accuracy

`$58:$5662` builds an agility key using `span = 1 + AGL/4 + AGL/16` and the
low ten RNG bits. Its repeated subtraction preserves a remainder equal to the
span. `$5537–$5564` adds action priorities and floors ordinary keys at two.
SquallHit receives two `$200` additions; PsycheUp ends at one. The translated
key matches 2,819 original-byte cases, including low-stat priority boundaries.

**Command phase.** `$58:$53CF` is a state machine on `$D9ED`. State 0
(`$53DF`) finds the next slot (`$DB88` 0-7) with `$DD13` = 1, state 1
(`$541E`) runs the bank `$57` action AI, and state 2 (`$5427`) fixes the
target and rolls the tendency passes before it sets `$DD13` = 2. So the draws
come slot by slot, in this order:
- the obedience byte (`$57:$7A16`, one `$7F2C` call). Every party monster
  that `$2F76` passes and that is not confused draws it. Opponents do not:
  battle setup fills their `$DD03` with `$FF`, and bit 6 sends `$6E97` straight
  to `$7129` (confirmed by a full-CPU round trace).
- the action AI (`$7129`), also for incapacitated actors.
- the target (`$5498`). An incapacitated actor (`$543D`) takes Attack at
  itself and draws nothing.
- for party slots that `$2F76` passes, the two tendency bytes (`$5C3E`). Each
  pass draws before it tests `$DB06 & $0C`, so an airborne actor spends both.

`$50:$68FC` sets the surprised side's `$DD13` to 0 or 3, so that side draws
nothing in the opening round. The key builder `$54D1` then draws one word per
slot with `$DD13` = 2, in slot order. Outside link play it then appends
key `$0200` with actor `$10` while `$DB77` ≠ `$FF` (`$558C`-`$55B1`). That is
the hero's item order: `$50:$4751` clears `$DB77`/`$DB78` to `$FF` each
round, and `$50:$5123` stores the item's target code and id there. The
executor (`$53:$453C`) runs actor `$10` as the hero's turn (`$D9ED` = 9).
The hero's slot 3 never gets `$DD13` = 1 (`$50:$4764` and `$5697` mark only
the monsters), so it draws no obedience byte and no key word. Its fixed key
beats every agility key (at most AGL ≤ 511), so the hero acts first unless a
priority action (`$55`, or `+$600`) outranks it.

**Who enters the command phase.** The menu (`$50:$45A9`-`$4F5F`) sets
`$DD13` = 1 for monsters under a tactic and for ordered monsters
(`$4F45`, `$DD03` = 3). Under COMMAND, an airborne monster or one in
LifeSong (`$DB06` bit 2, `$DB07` bit 4) skips the menu with `$DD13` = 2
(`$4EC9`), so it draws nothing in the command phase.

**Disobedience by tactic.** `$6EF1` → `$6EF4` marks a disobedient monster
with `$DD03` bit 6 (`$6F11`). Outside link play `$DD72` is the grid's
`$C8DA` (`$57:$6EC7`). After PLAN it is `$81` (`$4162`; `$50:$48BB` and
`$4EB2` restore it after the order menu), so under every tactic `$6F13` goes
on to `$6F1F`: a free monster shows `$B4` and takes `$7F5F`'s own action in
the command phase. After FIGHT (`$80`) or ITEM (`$82`) `$6F18` sends it to the
action AI (`$7129`) instead, without a message, its order dropped (`$6EF4`). That action also rolls
the tendencies and keys the turn: Defence gets `+$600`. Only the ordered
group's tendency in the roll differs by tactic (`$78D4`). An actor held by
`$DB02 & $DC`, `$DB05 & $1F`, `$DB06` bit 2 or `$DB07 & $D0` falls through
to `$7129` instead. If the AI re-enters mid-round (below), bit 6 sends
`$6E97` → `$6F64` straight back to the own action without a message.
`$50:$5FD5` clears the bit with the other high bits of `$DD03`.

**Sorter** (`$55C2`-`$565B`). Keys sit at `$DB61` and actors at `$DB4C`. It is
a bubble sort: pass `d` = 8 down to 1 compares the pairs `(e, e+1)` for
`e` < `d` with `$2F45`, and swaps unless the later key is lower, so equal
keys trade places on every comparison. The first pass's last pair reads past
the 16-byte table into `$DB71` (no other code addresses it) with actor
`$DB54` = `$FF`. A key that loses to it pushes `$FF` into the order, and the
copy to `$DB79` stops at the first `$FF`. While `$DB71` is 0 nothing changes,
because real keys are at least 1. `rules::round_order` matches 2,700
original-byte tables with 0-8 entries, forced ties and nonzero tails
(`tests/test_rom_order.py`).

The port follows this order: per slot, the obedience byte, the tactic or
opponent AI, the target and the tendency bytes, then the keys and the ROM
sorter with `$DB71` = 0. The obedience result is still applied at the
monster's turn. Conditions and resources are rechecked on execution, and
victory, escape or defeat cancels the remaining actions. Status timers tick
once at round end. Item plans store item IDs, so prior consumption cannot
invalidate bag indices. The port decides disobedience in the command phase
and prints `$B4` at the monster's turn; the ROM prints it during the command
phase.

**Draws inside a turn** (`$53`). After the turn start's word (`$45CA`, read
only by the curse `$4C50` through `$C89A`), each target step draws an unused
word (`$5421`) and the accuracy word (`$5763`). Spells, heals and breaths roll
power from that word's `$C899`. A strike then rolls the critical gate
(`$58AC`) only with record byte 8 bit 4 set, not full force and not TwinHits,
then damage (`$52:$60D7`) and BladeD's counter (`$7C16`). The dodge check
(`$5091`) sits between the step word and accuracy and redraws while it lands
back on the dodger (`$514C`). The status ladders (`$52:$67EC`-`$6825`) draw
only for rank-dependent rungs (`rules::lazy_roll`); the sleep check (`$4AEB`)
and the poison spread (`$50:$6BC4`) read the current state without drawing.
After the HP and MP curses the monster still acts unless its HP reached 0
(`$45E3`).

**Mid-round AI re-entry** (`$53:$46A8`). At its turn, after `$45CA`, an
actor of class 2 (`$DD0B`) that is not the round's first actor (`$DB82` ≠
0) runs the action AI again (`$D9ED` = `$18`) and then its target pick, unless
`$DD72` or `$C88B` is set, it is an ordered COMMAND monster (`$4E01`), it
holds tendency flags (`$DB42`), plans `$55` or an action with record byte 7
bit 3, is confused, airborne or in LifeSong's second turn. The re-entry AI
(`$D9ED` ≥ `$15`) never guards: a rank-3 first group attacks at cursor 4
(`$73FF`) and a weak rank-3 group moves on (`$7614`). A party slot's re-entry first rolls obedience again (`$6E97` →
`$6EDE`, a `$7A4A` draw). A monster that now disobeys takes `$7F5F`'s action
without `$B4` (`$6F1F` → `$6F64`, as `$D9ED` ≠ 1). One that disobeyed in the
command phase keeps that action (bit 6). `$53:$44E0` clears `$DD72` at
every turn's start. Without a re-entry,
`$4733` has every class-1 or class-2 actor that is not confused nor under
COMMAND re-pick its living target (`$D9ED` = `$19` → `$58:$5C48` → `$5498`);
Farewell, `$95`, `$96` and `$AD` keep theirs, and Sacrifice re-picks unless
`$DB03` bit 0 is set.

**Targets by action** (`$58:$5498`). The table at `$58:$401D` gives each
action its routine. Group, self and ally routines (`$62BF`, `$62CD`,
`$635F`, `$6367`, `$63D6`) draw nothing. `$642C` (HighJump, QuadHits,
CallHelp, YellHelp, HitEnemy, Trip) draws once and takes living slot
`C899 % count` (`$63FD`). Massacre (`$6379`) reads `$C899`/`$C89A` without
a draw. Attack's `$41E9` sends an opponent to `$441B`. For a party actor it
is a target AI of its own that rolls a damage estimate (`$52:$60D7`) per foe
and checks metal bodies (`$660D`). The elemental slashes (`$5339`-`$53B6`),
Sleep, Sap and the other single-foe routines have their own rules too.

**LifeSong** (`$52:$4DA0`). The cast sets `$DB07` bit 5. The round-end
aging (`$50:$6B06`, before the next command phase) moves it to bit 4. Bit 4
forces AI action `$95` and, under COMMAND, skips the menu. The second turn
(`$4DAA`) clears both bits after the turn start, draws a target step, then
rolls `$4DAE`: below `$80`, or with no fallen ally, `$CB`.

The port draws all of the above for opponents, and runs the re-entry, its
obedience roll and the own action for tactic-driven party members. Still
native:
- the party's `$41E9` target AI: a tactic member takes living foe
  `C899 % count` in the command phase and does not re-pick at its turn
  (`$4733`), so its `$60D7` draws are missing.
- the single-foe target routines other than `$441B` and `$642C`
  (approximated by `$441B`), and Massacre's pick.

DEF movers `$52:$5DFC/$5E3E` and AGL movers `$5EB4/$5F08` operate on current
values using half the base stat, not percentage stages. DEF can reach zero; AGL
floors at one. Buff limits differ by side (2× enemy, 4× party), with DEF 999
and AGL 511 limits and the original cap-order quirks. These match 2,804 byte
cases. The stat-debuff rank ladder `$52:$6710` matches 4,096 cases including
flags5 `$40/$80`. Native stat casts currently use the ordinary flags5 path.
Upper/Increase now raise DEF; changes persist independently of ailments.

`$53:$5747–$57F5` tests airborne blocking, attacker accuracy marks, SideStep,
and natural agility dodge against a shared RNG word. Surround misses on low
byte `<160`; SandStorm/Radiant miss on high byte `<96`. Natural dodge thresholds
are 2, 8, or 43 out of 256 for AGL `<32`, `<448`, or higher. SideStep's even-low-byte
gate falls through to ordinary dodge on odd bytes. The complete gate matches
9,144 original-byte cases with RNG, target eligibility, agility access, and
presentation helpers stubbed. Native physical attacks use decoded flags7/flags8
and separate persistent accuracy marks. SideStep and airborne states are tested
in the pure gate. SideStep is native, and so are the airborne states (see HighJump). The native
incapacitation check uses supported ailment IDs; the complete ROM flag model and
pre-gate DB42 guard state still need translation.

Follow-up on that pre-gate: `$53:$5640–$5677` indexes `$DB42` with the current
`$DB89` actor/target slot and checks bit 7 before entering `$53:$5747`'s normal
accuracy pipeline. When set, control takes the early presentation branch
(`$C823 = $6E`) and returns without running the ordinary gate. This confirms
that `$DB42` carries a per-slot guard-like state which can prevent an attack
before accuracy/evasion. At `$50:$5FCF–$5FD8`, a loop clears all eight `$DB42`
bytes at round setup, so the state is round-scoped. Bit 7 is the evasion
tendency's "easily dodges" flag described below.

Save format 12 appends accuracy marks after format 11's queued commands and
format 10's modified stats. Versions 1–11 remain readable. Versions 9–11 have
explicit migration regressions; old accuracy ailment 8 becomes Surround because
those formats did not distinguish its source.

## Monster tendencies and `$DB42` round flags

Each enemy row's bytes 17–20 (previously recorded as `ai_weights_raw`) are four
per-monster tendencies. Enemy loading copies the row to `$DA18`, and `$51:$48EF`
places `$DA29/$DA2B/$DA2A/$DA2C` into the per-slot arrays `$DC44` (physical),
`$DC4C` (status), `$DC54` (support) and `$DC5C` (evasion). Joined monsters keep
them at record `+$25..+$28` in row order (`$14:$41FB–$4234`); each one is scaled by
`$14:$47FD`, the 8-bit form of the 205..256/256 creation roll.
`$80` is neutral.

After each command is fixed, `$58:$5478` calls `$5A40` and `$5BA1`. Each pass
draws its own RNG byte and returns early for incapacitated actors, and also for
slots ≥3 unless `$C86C` (link play) is set, so ordinary enemies never roll.
Pass 1 classifies the command (`$5A83–$5AEC`). The "high" ladder
`$5B25` gives 1/2/4/8 out of 256 for values `$81/$A2/$C3/$E4` and above. The
"low" ladder `$5B63` gives 2/4/8/16 for values below `$80/$60/$3F/$1E`.
A hit ORs one bit into `$DB42[slot]`:

| Bit | Source | Message | Effect |
|---|---|---|---|
| 0 | physical high: Attack, `$44–$4E`, Bi/QuadHits, SquallHit, `$67–$69`, `$D6–$D8` | `$67` full force | `$53:$589B` takes the critical path without the species roll |
| 1 | physical low: `$8D/$8E/$90` guards | `$68` fear boosts guard | `$53:$5A32` halves damage again after a target guard applies |
| 2 | status high: 34 status/debuff skills | `$69` focuses energy | `$52:$6ADC` lands the effect unless the target rank is 3 |
| 3 | status low, pass 2: BladeD | — | `$52:$7C27` (not traced further) |
| 4 | support high: heals, cures, revives, Surge, `$93–$95` | `$6B` celestial light | `$53:$4A10` skips MP deduction |
| 5 | support low: Dodge `$8C` | `$6A` counters | `$53:$511E/$53DC/$5571` counter path |
| 6 | evasion high, pass 2: spells `<$12`, Attack, `$44–$51`, `$55–$69`, `$D6–$D9` | `$6D` battle cry | `$53:$59CF` adds half the damage; criticals and breath reach it too |
| 7 | evasion low: SideStep, or forced by `$DB07 & $0C` | `$6E` easy dodge | `$53:$5652` blocks the attack before accuracy |

A `$DB06 & $0C` actor state suppresses both passes. The write-back at `$51:$4B1E`
raises a surviving party member's evasion tendency by one, saturating at `$FF`,
when `$DB55` is zero.

The two passes, both ladders, battle cry and the focus gate match 45,168 + 1,020
+ 1,024 original-byte cases (`tests/test_rom_tendency.py`). Native battles store
tendencies per monster, roll both passes for party commands, and apply bits 0, 2,
4 and 6 with their messages.

Guards make bits 1 and 3 reachable natively. Bit 5 feeds the Dodge redirect.
Bit 7 is consumed by `$53:$5640`: a target holding it that passes `$2F76` (no
`$DB02 & $D0`, `$DB05 & $3F` or `$DB07 & $C0` state) dodges any action with record
byte 8 bit 7 before the accuracy roll, with `$6E`. The port applies this to opponent
strikes on the party; ordinary opponents never roll the bit.

Still unverified or approximate:
- The `$DB06/$DB07` state bits are rebuilt from native wards for the action AI
  (`rom_state_bytes`), including HighJump's airborne bits `$DB06 & $0C`.
  `$DB07` bit 4 has no native state.
- `$53:$5622-$5677` is the generic per-target step, so easy dodge precedes every
  handler. The port gates strikes (Whistle, StepGuard and MapMagic among them)
  and Ramming/Kamikaze (`easily_dodges`, no recoil or self-KO). Ahhh (`$DD`) and
  CALLEVIL (`$AB`) are not native battle skills, and whether the confused strikes
  (`$99`/`$9A`, `$519A`) pass through this step is unverified.
- Bred offspring inherit all four bytes through `$16:$41FF` (see the egg
  record under breeding), with no roll. The carry of the sum is lost, so two
  neutral parents give `$00` in every group: an ordinary pair breeds a
  low-tendency child that keeps the low ladders' chances (`$5B63`).
  `$16:$474A` (hatching) writes the name, `+$0C`, the skill block, WLD and the
  egg flag but not the tendencies (farm record `+$64..+$67`, `$CB25` for slot
  0 from `$CAC1`), which the oracle checks on random records. Saves older than
  the tendency trailer load neutral bytes.
- Story gifts, including the starter, now take the creation roll (see Joined-monster creation).
- Round-start RNG order follows the ROM (see the turn order notes), and so do the draws inside executed turns (`tests/test_rom_battle_round.py` plays whole rounds on the cartridge CPU).

## Wildness and disobedience

WLD is roster `+$60` (`$CB21`, a word capped at `$FF` by ROM0 `$236C`/`$2379`).
The status screen shows it (`$07:$458C`) and battle setup copies it to `$DC23`
(`$51:$45CE`), with the write-back at `$51:$4B84`.

- **Creation** (`$14:$4237`–`$426F`): level × 5 − cleared arena classes
  (`$CAB4`) × 10, clamped to 0..255. Breeding zeroes it (`$16:$474A`).
- **Field meat** (`$03:$7015`/`$7025`/`$7040`) lowers it by the item's power
  (BeefJerky 5, PorkChop 10, Rib 20, BadMeat 5, Sirloin 100). BadMeat also sets
  roster `$CB0B` bit 2. In battle, meat fed to your own monster lowers it by the
  record's `+$0B` word (`$52:$5984`), or by 5 for BadMeat (`$59E0`).
- **The roll** (`$57:$6EDE` → `$7A5D`): below `$15` the monster always obeys;
  from `$F0` it never does. Otherwise it disobeys when
  `ordered/10 + evasion/10 + table` is below `WLD/4 + roll`:
  - `ordered` is the tendency of the tactic's group (`$78D4`: CHARGE
    physical, MIXED status, CAUTIOUS support, COMMAND none).
  - `table` is `$57:$7997`, 27 entries per tactic, indexed by the physical,
    support and status buckets (`$791A`).
  - `roll` is `$C899 & $3F` reduced below 5/7/9/11/13/15 by WLD bucket
    (`$7A16`; an exact multiple gives the bucket).
- **The own action** (`$7F5F`): Daze (`$98`) when no physical, status or support
  tendency reaches `$3F`; Attack when physical does and is not below the other
  two; otherwise Defence (`$8D`). `$6F1F` shows `$B4` ("is not listening to
  you!") for a monster that can act.

The roll and the own-action pick match 7,608 + 432 original-byte cases
(`tests/test_rom_obedience.py`). The port draws the byte in the command phase,
as the ROM does. Under every tactic a disobedient monster takes the own action;
see the turn order notes. Saves keep WLD in an optional `WILD` trailer; older
saves load 0.

**Tactic training** (`$57:$6FD2`-`$708F`). After an obedient roll in the
command phase of a menu round (`$D9EC` = 5, `$DD72` = `$81`), the monster's
four tendencies (`$DC44`/`$DC4C`/`$DC54`/`$DC5C`) move by a signed row of the
tactic's table: CHARGE `$70A9`, MIXED `$70C9`, CAUTIOUS `$70E9` and COMMAND
`$7109`. Rows 4-7 apply when the fourth tendency is `$97` or more; within
four rows, `$DB9B[slot]` picks 0 below 10, 1 below 20, 2 below 30, else 3.
Each tendency saturates at 0 and `$FF` (`$7092`). CHARGE adds 2-10 to physical
and 1-4 to the fourth tendency, with −1 status; MIXED and CAUTIOUS do the same
for status and support; COMMAND takes 1-2 off the fourth tendency.

Not ported: tactic training, BadMeat's roster flag, and wildness for gift
monsters and the starter (left at 0).

## Bank `$57` action AI

`$58:$541E` calls `$57:$6E0E` for each actor: a state machine on `$D9EE` with
states `$6E2A`, `$7129`, `$73B9`, `$7529`, `$7439`, `$75A2`, `$7859` and `$7865`.
State 0 runs the obedience roll above and clears `$DCE4`, `$DCFC`-`$DD02` and the
carried `$DB50`-`$DB52`. An obedient party slot then sets its tactic's entry
(`$DB50` CHARGE, `$DB51` MIXED, `$DB52` CAUTIOUS) to `$2D`, or `$14` outside a
menu round (`$6FBC`). An actor that is not free or is confused (`$6E7F`)
goes to `$7129` without the roll or the bonus. The action lands in `$DCEC[slot]`.
Each `$7F2C` call refreshes `$C899:$C89A`; the port's `word` argument stands for
it. ROM slots are 0-2 for the party and 4-6 for opponents.

**Class** (`$DD0B`). A party monster uses its INT word (`$51:$47A5`): 0 below 20,
1 below 179, else 2. An opponent's loader (`$51:$48A4`) tests only the INT low
byte: 0 below 21, 1 below 181, else 2.

**Skill groups.** `$51:$4A28` stores each known skill's record byte 1 high nibble
in `$DC64[slot*16 + 2k]`, beside the id at `$DC65`; empty entries get 0. Groups 1-3
are physical, status and support. Skills in groups 4, 5, 6 and 8 never match a
ranked group, except the class-0 quirk below.

**Scores** (`$71B9`, `$72CE`). Each group scores its `$DB50`-`$DB52` entry +
tendency/10 + word mod divisor, 8-bit wrap; only party slots 0-2 read `$DB50`. The divisor is 10, except for ordinary opponents (slot ≥ 3, no link
play), where it falls with the tendency: 30 below 50, 25 below 100, 20 below 150,
10 above.
- Physical gains 30 when the actor holds `$DB03 & $0C` (TwinHits/ALLCHANGE) or
  `$DB06 & $33` (ChargeUP/SuckAir). The earlier note read `$DB05`, but the walk is
  `$DB03`, `[hl+]`, two `inc hl`. Party slots 0-2 skip it whenever `$C8DA` is
  `$81` (`$7202`), which both menu exits set, so under any tactic.
- Class 2 (`$7267`) adds 30 to support when the actor knows a heal (`$2B`-`$2F`,
  `$93`, `$94`) and one of the first `$DB74/$DB75` living members of its side has
  6 × HP (`$DBA3`, 16-bit) below max HP (`$DBB3`).
- `$719B` takes 30 off support (floor 0) when `$DB76` is 0. `$DB76` is the round
  counter (`$50:$6D6F`): 1 in the first ordinary round, 0 only during a surprise
  opening round. Slots 0-3 are exempt while `$C8DA` is `$81` (`$71A2`).
- Party slots under COMMAND (`$C8DA` = `$81`, `$DD03` = 3) skip straight to
  `$7859` and keep their order.

**Ranking** (`$7322`). The groups are ranked into `$DCFF`-`$DD01` by score, with
ties keeping the earlier group: physical against status, then the better of those
against support. When physical is not first it gains 30, and only ranks 2 and 3
are compared again. The cursor `$DD02` starts at 3, so `$DCFC[$DD02]` is the
current rank's group.

**Forced actions** (`$75A2`, every class). Confusion (`$DB02` bit 4) gives Attack,
`$DB06` bit 2 gives HighJump (`$42`), and `$DB07` bit 4 gives LifeSong (`$95`).

**Class 0** (`$76DF`):
- Each skill whose group equals `$DCFC[$DD02]` gets a 1-8 roll (`$C899 & 7`, one
  word each) in `$DB61[k]`.
- One more word always follows. Its `$C89A & 7 + 1` goes to Attack (`$DB69`,
  group 1) or Defence (`$DB6A`, any other group), but not to status.
- A status rank with no skill moves the cursor on.
- The highest entry wins, and ties go to the later entry. Entry 8 is Attack; entry
  9 is Defence under CAUTIOUS (`$DD03` = 2) and Attack otherwise.
- Quirk: the scan reads one entry past the table (`$DB6B`, never cleared here).
  If that value wins, it acts like entry 9.
- Quirk: a cursor that runs past rank 3 reads `$DD02` itself (6) as the group, so
  group-6 skills can then match.
- Class 0 never checks MP or seals.

**Classes 1 and 2:**
- `$73B9` maps the cursor to a group:
  - rank 1 is used directly;
  - at rank 2, Attack follows if physical ranked first. If support ranked first,
    CAUTIOUS goes to the guard test and other tactics use rank 2;
  - at rank 3, Attack follows if rank 2 is physical;
  - past rank 3, Attack.
- `$7529` adds each skill's record weight (byte 3) and a word mod 16 into
  `$DCE4[k]`, saturating.
- `$7439` zeroes the other groups' entries, and every entry after the first empty
  one.
- For the group's skills it runs the script list `$57:$4302[group-1]` (states
  4/7). Each script may reject (`$DD27` = `$FF`, weight 0) or set a bonus `$DD26`
  and penalty `$DD27`. The finish (`$78A2`) zeroes the weight when the penalty
  exceeds the bonus, else adds bonus − penalty with 8-bit wrap.
- `$75D0` takes the heaviest entry, and each tie flips `$C899` bit 0. With all
  weights 0 the cursor moves on.
- **Physical:** Attack when the Attack weight (below) is at least the best weight.
- **Status:** the skill.
- **Support:** the skill at weight 20 or more. Otherwise CAUTIOUS runs the guard
  test and other tactics move to the next rank.

**Attack weight** (`$58:$67BA`, far entry `$580B`). It starts at 20.
- It gains 10 for each of 1, 1.5, 2 and 2.5 × the lowest living opponent DEF
  (`$68A5`) that the actor's ATK reaches, stopping at the first miss (16-bit
  thresholds).
- It gains 30 with `$DB03 & $0C` or `$DB06 & $03`, saturating.
- It becomes 1 when every living opponent is airborne (`$DB06 & $0C`), dodging
  (`$DB08` bit 5) or under BladeD (`$DB09` bit 2).

**Guard test** (`$77B4`, party slots 0-2 only). It returns Defence (`$8D`) when a
living opponent's ATK is at least half the actor's HP plus half its DEF. It also
returns Defence when the actor's ATK is below every living opponent's half max HP
plus half DEF. Otherwise Attack.

**Usability script** (`$45F2`), the second entry of every group list:
- It rejects a skill whose record MP byte (byte 4) exceeds current MP (`$DBC3`).
- It rejects a skill blocked by StopSpell, DanceShut or MouthShut (record byte 7
  bits 6, 5 and 4 against `$DB03` bits 0, 6 and 7).
- It rejects skill `$83` or a byte-7-bit-6 skill while the side holds `$DB00/$DB01`
  bit 3.
- The first entry, `$6784`, only acts when `$D9ED` ≥ `$15`, which the per-actor
  counter does not reach in ordinary play.

`$57:$4302` points the three groups at `$4308`, `$4358` and `$4404`: 39, 85 and
40 entries, 131 distinct handlers in `$57:$45F2`-`$6CF2`. All are ported in
`src/ai_scripts.rs`, one match arm per ROM address. They test the skill id, the
actor's class (`$7C6E`: class 2 only), state bytes, packed resistance ranks,
stat words, known skills, family (`$DC3C` → `$03:$0301` → `$DA33`) and
`$DB8B` (metal body bit 0, flier bit 4). Most add a bonus or penalty (`$455F`,
saturating) or reject. ROM quirks the port keeps:
- `$7DBE` adds its running DEF total (0) back into each DEF, so the "average" is
  0 for one or two living opponents and 0/0 = `$FFFF` (`$1E0D`) otherwise.
  `$551B` likewise divides the ATK sum by its own high byte.
- `$7D4D` falls through into `$7D54`, so the rank-sum bonuses (`$5FFD`-`$622C`)
  always count the first opponent once more.
- Loops that never advance: `$4E36`, `$6BCB` and `$44A7` (`$4C41`'s family
  slayers) test only the first opponent.
- Clobbered registers: `$4E76` doubles the first opponent's ATK, `$54BE` tests
  slot foe+3 (`$62E0` reuses E), `$51DA`/`$52DC` lose the self-skip after
  `$2F4B` zeroes D, and `$5739` scales the actor index twice ("slot 2·actor").
- `$64FB` compares HP with the max HP word's *address*, so it rejects whenever
  all three allies are alive; `$59F7` also matches the `$FF` list end;
  `$6AF5`'s heal count compares the group byte and never counts.
- `$DB61`-`$DB6A` (heal flags) and the `$DB58` word, which `$5660` reads
  without writing, carry over between skills in one decision (`Scratch`). Each
  native decision starts them at 0; the ROM keeps whatever earlier code left.

`tests/test_rom_action_ai.py` runs `$7129`-`$7859` from the original bytes with
the script lists cut to the ported handlers (`combat-probe --ai-ported`).
`$58:$67BA` runs in a second bank copy, and `$1E0D` runs from ROM. Three
oracles agree with the port:
- 6,000 random decisions (action and RNG words drawn);
- 10,000 direct bonus/penalty totals per skill and group;
- every handler alone, 60 cases each, on skill ids that pass its guard (found
  by logging RAM reads past the id and class checks).
Stubs stand in for the stored base DEF/AGL (`$57:$424A`, `$457D`) and the family
lookup. Mutation runs confirm the checks are sensitive. Surviving mutants need
rare shapes: `$5C5D`'s scan exits, `$5A4C`'s HP tie, and a living slot 3.

Natively, `choose_enemy_skill` builds the input from the battle. Opponents use
tactic `$FF` (battle setup's fill) and the INT low-byte class. The party keeps
COMMAND. `$DB73` is 2 in the arena, 1 in a boss battle, else 0; base DEF/AGL
come from the monster's unboosted stats.

Not ported:
- CHARGE/MIXED/CAUTIOUS for the party;
- `$DB00/$DB01` bit 3 (passed as clear);
- `$DB6B`'s real contents (passed as 0);
- `$DB07` bit 4, which native battles do not set. HighJump's airborne `$DB06`
  bits are set (see HighJump).

A skill the native engine cannot run counts as rejected. A class-0 pick it cannot
run becomes Attack.

## Guards and the BladeD counter

`$52:$4C81` runs Defence `$8D`, StrongD `$8E` and BladeD `$90`. It writes guard type
`action − $8C` (Defence 1, StrongD 2) or 4 (BladeD) into `$DB09` bits 0–2 and keeps
the high nibble, which holds the cover partner. Battle setup `$51:$549B`/`$54B4`
zeroes `$DB02–$DB41`, and the round aging below also zeroes every slot's `$DB09`.
A guard therefore lasts only the round in which it is used. Dodge writes type 0.
An earlier note said guards lasted the battle; it missed the `[hl+]` walk at
`$50:$6AE1`.

### Round aging (`$50:$6ABC`)

Battle state 10 (`$50:$6AAC`, entered from `$60CB`) runs substate 0, `$6ABC`, once
per round after the commands and turn order are fixed and before the first
action. It clears bits 4 and 6 of `$DB00/$DB01`, then walks the eight 8-byte slot
blocks at `$DB02`:

- `$DB04` loses bit 7 (the critical flag).
- `$DB06` becomes `rrca & $55`. Two-bit timers last into the next round: HighJump's
  `$0C` becomes `$04`, then 0; ChargeUP `$03` becomes `$01`, then 0; SuckAir `$30`
  becomes `$10`; Focus bit 7 moves to bit 6.
- `$DB07` is rewritten (`$6B06`) only when bits 4–5 are set: LifeSong's bit 5
  moves to bit 4 and bit 4 clears. SideStep (bits 2–3) and Ironize (bits 6–7) stay.
- `$DB08 &= $C0`, which drops SuckAll, Beserker, Imitate, Cover and Dodge.
- `$DB09` (the guard) becomes 0.
- The eight `$DB42` round flags clear.

`tests/test_rom_round_aging.py` runs the routine in the SM83 interpreter against
`Wards::age_round` over 500 slot states. Natively, `age_battle_round` ages every
party member and opponent. Not ported: the `$DB06` timers of ChargeUP, SuckAir and
Focus, and LifeSong's `$DB07` step. These have no combat consumer natively, and
`finish_song` runs LifeSong's second turn.

### HighJump (`$52:$46CF`)

- **Jump turn:** the MP check (`$53:$480E`) and deduction (`$49E8`) run as usual.
  `$53:$52F8` skips target selection. The handler sets the actor's `$DB06 |= $0C`,
  queues nothing (`$548D`) and ends the action (`$D9ED = 6`). The only text is the
  announcement `$32` ("flies high in the sky!").
- **Command skip:** at the next command phase, `$50:$47C9`/`$488E`/`$4F01` skip an
  airborne party member's menu. `$57:$75A2` forces `$42` for every AI class.
- **Landing turn:** `$53:$493D` skips the MP check and `$4B92`/`$4BC3` the
  deduction. `$58:$57C5` announces `$33` ("dives down with force!"). The target is
  the planned one (`$DCED`). The handler clears `$DB06 & $0C`, takes the ordinary
  strike (`$519A` → `$60D7`) and scales it by 1.5 (`$6979`).
- **Against an airborne target:** `$53:$5427` stops any action with record byte 9
  bit 5, and `$5747` any byte-7-bit-7 strike, with `$C1` ("But it doesn't reach").
  Dodge's redirect skips airborne slots (`$5192`). The tendency passes and the
  bank `$57/$58` AI weights also read the bits.

Natively, HighJump is a special skill. Party and opponent landings follow the
rules above, and the target's airborne state blocks strikes in `physical_hit`.
`tests/high_jump.rs` covers both turns, the 1.5× landing and the blocked strikes.

Still unverified or approximate:
- The command menu still opens for an airborne party member, and its order is
  replaced by the landing.
- Non-strike skills with byte 9 bit 5 (dances, licks, status breaths) are not yet
  stopped by an airborne target.
- `$52:$7DFC` (an Imitate path that ignores a fresh `$0C` jump) and
  `$50:$40D3` (a `$DB61` slot pick) are not ported.
- The landing goes through the native strike, so guards and Beserker apply. The
  `$519A`/`$54EA` path may skip them.

`$53:$59EC–$5A42` applies the target's guard after battle cry. The test uses skill
record byte 7 (`$DCFD`, the port's `flags7`):
- **Types 1 and 3:** halve damage that has bit 0 set (Attack, spells, breaths).
- **Type 2 (StrongD):** divides that damage by ten (`$1E0D`).
- **Type 4 (BladeD):** halves only bit-7 (physical) damage.

A guard that applied is halved again by the target's round bit 1 ("fear boosts
its guard"). Type 0 instead doubles bit-7 damage when `$DB08` bit 2 is set (not
skills `$3C/$3E`); the port applies it to strikes on a Beserker. `$52:$5AF6` is a second reader for
another damage path; it halves for types 1/3 and divides by ten for type 2,
without the record test.

Counter order: `$52:$6ECF` checks the target before the ordinary damage call
`$53:$11`. The incoming attack must be bit-7 (physical), the target must have
BladeD, and it must be the first hit (`$DD6E = 0`). Control then goes to
`$52:$7BEC` instead of the normal call. There the counter succeeds when the RNG
byte is even, or always with round bit 3 (fierce, message `$6A`), unless half the
handler's damage is zero. Messages are `$D5`/`$D6`.

On success, `$7CA9` halves `$DB56` in place and subtracts it from the attacker's
HP. Both outcomes then reach group 5 (`$6F56`, the normal damage call). The attack
therefore still lands with its handler damage halved by the counter, and BladeD's
physical halving applies on top. Bank `$57:$4B90` raises an enemy AI weight while
an opponent guards (types 1, 3 or 4); the native AI does not model it.

When the counter empties the attacker's HP, `$7CA9` advances to `$7D22`, which
queues `$E3` ("collapses", party) or `$E4` ("is knocked out", opponent) by the
attacker's side bit, runs the defeat handling (`$51:$03`) and still falls through
to group 5, so the strike lands. Multi-hit attacks end there.

The guard reduction matches 19,584 original-byte cases and the counter gate
6,144. Natively, both sides can use the three guards. Party guards are kept on
each monster and reset at battle start; opponent guards use snapshot value 11 of
each opponent slot. Mid-battle saves add an optional `WARDS` trailer.

The guard skill `$8D` was previously handled as the DEF-lowering spell `$1D`
because both are named "Defence", so it lowered the caster's own DEF. Stat-skill
checks now use skill IDs.

Guard announcements are the ROM's `$28`/`$54`/`$55`.

## Critical hits and physical skills

Species critical bytes come from `$53:$4025` (party) and `$4102` (non-link enemy),
221 bytes each. `$5ED9` turns raw 0/1/2/3 into thresholds 0/1/2/4 out of 256.
Flags8 bit4 enables the ordinary roll. Native attacks and supported physical
skills use these tables. Massacre, EvilSlash on a helpless target and the
full-force round bit take the critical path outright; TwinHits doubles instead of
rolling.

Critical damage `$53:$5941–$5977/$5D73` replaces the ordinary handler result
with ATK (half ATK for QuadHits). With `q=ATK/10`, the low ten RNG bits are
reduced by repeated subtraction while greater than q. Even remainders add
half the remainder; odd remainders subtract it. Small ATK with q zero remains
unchanged. Defense, ordinary skill multipliers, and the rear-slot physical
reduction do not enter this replacement. Both the gate and replacement match
7,304 original-byte cases, including every species, both sides, low-stat edges,
and 16-bit wrap. EvilSlash `$52:$4683` separately rejects RNG bytes below 160
for mobile targets and guarantees the critical path against helpless targets;
its gate matches 512 cases with target-eligibility helpers stubbed.

`$52:$462F` multiplies TwinSlash/PsycheUp damage by 1.5 with truncation;
SquallHit `$4897` uses 80 percent. Elemental slashes `$6298–$62DB/$6782` use
integer ladders: ordinary ranks 0/1/2/3 give `d+d/4+d/16`, `d+d/8+d/32`,
`d/2+d/4`, and `(d*6/10)/2`. A target under MagicWall (`$DB05` bit 6, tested
by `$6782`) takes the `$683C` ladder instead: `d`, 85%, `d/2`, 0. Both ladders
match the original bytes in `tests/test_rom_physical_skills.py`.
Family cuts `$6304–$6380` apply 1.5× against the matching family. MetalCut
`$62DC` applies 1.5× plus one against a metal body. These replace earlier
percentage approximations and missing family bonuses.

BiAttack/QuadHits `$4798` calculate each ordinary hit with ATK/2+ATK/4 and
ATK/2+ATK/8 respectively, then restore ATK. The driver at `$6F83/$6F71`
ends after two/four passes. Native execution rolls each pass independently and
charges MP once. BiAttack keeps a living target and re-picks after a knockout;
QuadHits picks uniformly from living opponents every pass. Victory/party defeat
ends the loop immediately. Party multi-hits retarget the same way across a
formation.
The supported skill arithmetic matches 3,360 original-byte cases with normal
damage, presentation, and percentage-math services stubbed. Native tests cover
MP cost, zero damage, critical replacement, knockout retargeting, and early stop.

PoisonHit `$67`, NapAttack `$68`, and Paralyze `$69` share Attack's `$4625`
damage handler. Native combat now deals damage before attempting the ailment
on a surviving target. `$52:$6749/$6825` uses byte thresholds 191/127/63/0,
with an alternate amplified-target ladder; both rows match 2,048 cases. The
ordinary native row is active. Boss Paralyze vetoes only its secondary effect.
The timing of the paralysis defeat check, complete boss-protection flags,
original RNG sequencing, and the full charge/guard/post-calc pipeline still differ.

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

## Wards: Barrier, TwinHits, MagicWall and Ironize

Bank `$52`'s per-skill handler table sits at `$4011 + 2*id` and is dispatched
from `$6CB2` through `rst $08`. The four battle-long wards are slot bits:

| Skill | Handler | State | Consumer |
|---|---|---|---|
| Barrier `$24` | `$43C0` | `$DB04` bit 2, all four slots of the target side | `$5539` halves `$DB56`; only called by the fire/ice breath handlers `$4932`/`$493C` (`$5C–$63`) |
| TwinHits `$25` | `$43FB` | `$DB03` bit 2 of the target | `$53:$5919` doubles `$DB56` for flags8-bit-5 actions and jumps to `$59C3`, skipping the critical stage |
| MagicWall `$26` | `$4415` | `$DB05` bit 6 of the actor's side | resistance ladder `$6710` picks `$680F` |
| Ironize `$2A` | `$447F` | `$DB07` bits 6–7 = 3 | `$53:$56E8` blocks flags8-bit-2 actions with message `$BA`; `$50:$6B2C` counts down |

Ironize covers the target's whole side, except outside link play when the
target is an opponent slot (bit 2 of `$DB89`); then only that slot turns to iron.
`$5844` exempts HighJump (`$42`) only while its actor is not airborne
(`$DB06 & $0C`). The countdown at `$50:$6B2C` runs before the sleep and paralysis
checks. Every nonzero count skips the turn. The turn on which 1 becomes 0 prints
`$DD` ("Ironize wears off!") and is still skipped. CallHelp/YellHelp and
Sacrifice have separate blocked paths that the port does not need yet.

The status checks `$5C8F–$5EB4` call focus `$6ADC`, then a ladder. `$6710`
serves Sleep, StopSpell, Surround, Radiant, LushLicks, RobMagic/RobDance/OddDance,
Sap/Defence and Slow/SlowAll. `$6749` serves SleepAll, SleepAir, SandStorm,
PanicAll, PaniDance and SickLick, selected by the `cp $15/$72/$7A` tests at
`$5CAE`, `$5CF5` and `$5DEC`. Each ladder lands when the RNG byte is below a
threshold for ranks 0, 1 and 2 (rank 3 always fails):

| Ladder | Rank 0 | Rank 1 | Rank 2 |
|---|---|---|---|
| `$67EC` | always | `$D8` | `$7F` |
| `$680F` | always | `$BF` | `$66` |
| `$6802` | always | always | `$BF` |
| `$6825` | `$BF` | `$7F` | `$3F` |

`$6710` uses `$680F` with bit 6, `$6802` with bit 7, and `$67EC` otherwise. `$6749`
uses `$67EC` with bit 7 and `$6825` otherwise, so it ignores MagicWall. EerieLite
(`$74`) writes `$DB05` bit 7, and the port feeds it to both ladders.
Every ailment handler's own check is now ported; see "Ailment landing checks".

`tests/test_rom_wards.py` executes `$56E1`, `$6B25`, `$5539`, `$5916`, `$6710` and
`$6749` against the native rules. Natively, wards live in `Wards` on each party
monster and in opponent snapshot values 11–15. They reset at battle start.

## Special skills

`src/skill_effects.rs` resolves the remaining battle skills with one routine per
skill for both sides (`Who::Party`/`Who::Enemy`). New per-battler states live in
`Wards::states` (`ST_*`) and `Wards::cover`. Opponent snapshot value 12 packs
barrier/wall/twin and the cover slot, and values 13–14 hold the state bitset.

Verified against the original bytes (`tests/test_rom_special_skills.py`):

- `$52:$6756` resistance scaling of handler damage by status rank, with
  `$DB05` bit 6 → `$684F`, bit 7 → `$6862`, otherwise `$683C`:

  | ladder | rank 0 | rank 1 | rank 2 | rank 3 |
  |---|---|---|---|---|
  | `$683C` | ×1 | ×0.85 | ×0.5 | 0 |
  | `$684F` (MagicWall) | ×1 | ×0.75 | ×0.4 | 0 |
  | `$6862` (EerieLite) | ×1.3125 | ×1.15625 | ×0.75 | ×0.3 |

  `$1DE6` returns a 24-bit product, and `$1E1E` keeps a 16-bit quotient.
- Ramming (`$6214`): target HP × 8/10 + 1, scaled by the status-15 ladder.
  Recoil takes the same amount from the actor's HP.
- Kamikaze gate `$6733` (`$680F`/`$6825`/`$6802`). On success the target drops to
  1 HP, or takes (actor HP − 1)/2 when `$DB73` ≠ 0 (fixed, boss or link
  battles; natively `boss_encounter || arena`). The actor is left at 1 HP, or
  faints if it was already at 1.
- RainSlash cuts later targets with `$69B7`/`$69D2`/`$69E1` (80/60/40%).
  Smashlime, Sheldodge and Branching apply `$6979` (×1.5) against the Slime, Bug
  and Plant families.
- MegaMagic (`$653E`): sum = 2·MP + 2·level, base = sum × 0.8 / 8. Damage is
  sum ± (`$C89A:$C899` mod base), with the low random bit as the sign; a zero
  base leaves the sum. It spends all MP (`mp 999`), and so does Farewell.
- Boss handler addresses for Chance's outcomes (`$A2`–`$AF`) and the
  Smashlime entry are checked statically.
- **Spell and breath damage:**
  - Power is `min + ($C899 mod (range+1))` (`$66D6`/`$679C`), using the party
    row at record offset `$0B` or the enemy row at `$0F`.
  - Spells (`$5BFF`–`$5C4D`) then use `$6756`. Breaths, RockThrow, BigBang and
    MegaMagic (`$6506`–`$653A`, `$65AA`) use `$676C`: ×1/×0.75/×0.4/0, with
    MagicWall `$6879` (×0.75/×0.5/×0.25/0) and EerieLite `$6862`.
  - This replaces the former 100/85/50% and 100/75/40% tables. The oracle runs
    every damaging spell and breath family for both sides.
- **Packed resistances:** the per-slot table at `$DD28 + 7·slot` is packed by
  `$51:$4404` (byte 0 holds r26/r0/r1/r2, then four ranks per byte). Every
  check reads its skill's `status_id` slot from it. The oracles pack 27 random
  ranks with the original packer.
- **Debuff checks:**
  - `$5C51` sends actions below `$72` to `$6749`, UltraDown to `$6733`, and
    EerieLite to `$6710`.
  - `$5D25` (OddDance/RobMagic/RobDance) and SickLick's `$5DCC` land outright
    for a focused caster (`$6ADC`). The thieves then use `$6710`, SickLick
    `$6749`.
  - DanceShut (`$6692`), MouthShut (`$669E`) and Ahhh (`$65E3`) use `$6710`.
- **UltraDown** (`$53:$65C8`): the cut is max(base/2, 1), reduced to DEF − 1
  when it would reach zero.
- **Dodge** (`$53:$5091`), slot for slot:
  - Below `$33` it fails (`$7F`), unless the `$DB42` bit 5 counter flag
    retries band A.
  - Band A (`$33`–`$65`) picks the dodger's own side, slots 0/1/2, so the
    dodger or a teammate can take the hit.
  - Band B (`$66`–`$98`) picks the attacker's side, slot 0 or 2 by `$C89A`
    bit 1, then the other, then 1.
  - Band C (`$99`–`$CB`) picks base + 1/2, then base − 2/1, then base.
  - `$CC` and above picks the dodger's neighbours, retrying a band via `$5130`.
- **Sacrifice** (`$53:$67B4`): one `$4E33` roll. Rank 3 is immune and rank 2
  needs `$C899` < `$C0`. `$C89A` < `$7F` kills outright (`$E9`); otherwise the
  damage is HP − max(HP/100, 1), and a zero remainder kills. A covered target
  is replaced by its protector (`$6752`).
- **CallHelp/YellHelp** (`$480C`, `$6F9C`/`$6FA8`, `$63DC`):
  - `$C899` bit 0 decides success. The index starts at `$0F`, plus one for an
    enemy CallHelp or two for an enemy YellHelp.
  - Before each strike, CallHelp stops at `$13` or a 2-bit match with the
    random byte; YellHelp stops at `$17` or a 3-bit match.
  - Each strike deals level × 2 (party) or × 1.5 (enemy), through `$6756` on
    the Aid slot.
- **Chance** (`$53:$4D7E`): `$C899 & $0F` picks the outcome. Fixed battles
  reroll when record byte 9 bit 1 is clear, and enemy slots outside link play
  reroll `$A2`/`$A4`.
- **Sleep:**
  - Sleep (`$52:$4235`) refuses a sleeper (`$BD`) before its check and otherwise
    sets `$DB02 |= $8C`, so the counter starts at 3.
  - On each of the sleeper's turns, `$53:$4AEB` wakes it when `$C899` ≤
    `$60/$A0/$E0/$FF` for counter 3/2/1/0 (`$DB`), or else lowers the counter.
    The turn is lost either way.
  - The end of the round no longer counts sleep down.
- **Wake on hit** (`$53:$5F29`): a damaging hit from a skill with record
  byte 9 bit 3 (Attack, the slashes, multi-hits, RockThrow, PoisonHit, …)
  clears sleep or confusion (`$DB02 & $90`, then `& $63`) when `$C899` is
  below `$40` for an enemy target outside link play, or `$AA` otherwise
  (`$DB` wakes, `$DC` comes to its senses). Link play is not modelled.
- **Durations:**
  - The round aging (`$50:$6ABC`, see Guards) ages `$DB04`/`$DB06`–`$DB09` but
    never touches `$DB02`.
  - So paralysis (bit 6), confusion (bit 4), curse (bit 5) and poison
    (bits 0/1) last until cured: NumbOff (`$45A7`, `& $33`), DeChaos (`$45D8`),
    Antidote (`$458F`), a waking hit (`$5F29`, sleep and confusion only), or
    the end of the battle.
  - StopSpell (`$DB03` bit 0) and Surround (bit 1) are equally permanent.
  - The turn start (`$53:$4546`) skips a paralyzed monster without a roll
    (message `$13`).
- **Stuns:** LureDance (`$DB05` bit 1), LushLicks/SickLick (bit 3),
  LegSweep/BigTrip (bit 2) and WarCry (bit 4) set `$DB05` bits that the round
  end leaves alone. The target's next turn start (`$53:$4594`) skips it and
  `$4B39` clears them. So a stun on a monster that already acted carries into
  the next round. Each handler refuses a monster already carrying its bit
  (`$548D`).
- **Curse** (`$53:$45CA`, `$4C50`), on the cursed monster's turn:
  - It fires when `$C899` < `$40`. `$C89A` then picks:
    - below `$40`: the turn is lost (`$1A`);
    - below `$80`: HP − max HP/6, floored at 0 (`$1B`);
    - below `$C0`: MP − max MP/6, at most the MP left (`$1C`; silent when 0);
    - otherwise: the monster becomes confused and acts confused (`$19`).
  - The first three end the turn.
  - Quirk: `$4CE5` tests `$DBA3` without the slot offset, i.e. the party
    lead's HP. With a fainted lead the HP outcome silently does nothing.
  - A curse that confuses keeps the curse as well.
- **Ailments stack** as in the ROM:
  - Each battler holds an `Ailments` set. Its low byte is `$DB02` bit for bit:
    poison 0, PoisonAir 1, sleep counter 2–3, confusion 4, curse 5,
    paralysis 6, sleep 7.
  - Above that come StopSpell (`$DB03` bit 0), the six `$DB05` stun bits, and
    a transient Beat/Defeat mark.
  - Each skill sets only its own bit, so a sleeping monster keeps taking
    poison damage and a cursed one can also be confused.
  - Cures use the ROM masks: Antidote `& $FC`, NumbOff `& $33` (sleep and
    paralysis), DeChaos `& $EF`. A waking hit clears sleep and confusion
    together (`& $63`). DeMagic lifts StopSpell (`DB03 & $30`).
  - Poison outlasts the battle; everything else ends with it.
  - The turn start runs in `$53:$4546`'s order: paralysis, the sleep roll,
    stuns, the curse roll, then confusion. Any skipped turn clears the stun
    bits (`$4B39`).
- **Paralysis defeat** (`$52:$76C8`): a party whose members are all fainted or
  paralyzed loses (`$BA`). It is checked after every action (`$53:$4AC1`) and at
  the round end (`$50:$6C9B`), so the remaining battlers never act. Enemy
  paralysis counts only in link play.
- **Ailment landing checks** (`tests/test_rom_special_skills.py`, all 26
  handlers, 400 random ranks/bytes/wards each):

  | Wrapper | Handlers | Ladder |
  |---|---|---|
  | `$5C8F` | Sleep, SleepAll, NapAttack | `$6710` for Sleep, else `$6749` |
  | `$5CBC` | StopSpell, SpellSeal | `$6710` / `$6749` |
  | `$5CDA` | Surround, SandStorm, Radiant | `$6710` / `$6749` |
  | `$5D05` | PanicAll, PaniDance | `$6749` |
  | `$65B5` | PalsyAir, Paralyze | boss gate, then `$6749` |
  | `$65C9` | PoisonGas, PoisonHit | `$6749` |
  | `$65D5` | Curse | `$6749` |
  | `$65E3` | stuns | actions below `$7C` `$6710`, else `$6749` |
  | `$65FF` | LegSweep, BigTrip | never a flier, then `$65E3` |
  | `$5C51` | Beat, Defeat, K.O.Dance | `$6749` |

  - The first four wrappers ask `$6ADC` first. A focused caster (`$DB42` bit 2)
    lands outright unless the target is immune (rank 3); every other wrapper
    ignores focus. The thieves and SickLick follow the same rank-3 rule.
  - `$65FF` refuses a flying target (`$DB8B` bit 4, filled by `$51:$435E` from
    species record byte 4, `can_fly`) with message `$C1`.
- **Boss gate** (`$53:$51AA`, via `$52:$6B21`): outside link play, when the
  target is an opponent and `$DB73` = 1, Beat, Defeat, Sacrifice, Kamikaze,
  Paralyze, PalsyAir and K.O.Dance do nothing. `$DB73` is 0 in an ordinary
  battle, 1 in a fixed non-arena battle and 2 in the arena (room `$5D`) or
  link play. Callers: `$5C51` (Beat/Defeat/K.O.Dance), `$65B5` (PalsyAir,
  Paralyze) and Sacrifice's `$53:$67AD`, which shows `$B8` before its roll
  while the caster still falls. Kamikaze's `$6232` never calls it, so its
  entry is dead code and Kamikaze is not gated.
- **Physical riders** (`$52:$7B31`/`$7B75`/`$7BB7`), after a damaging hit:
  - PoisonHit skips a target with either poison bit, NapAttack a sleeper and
    Paralyze a paralyzed one, without rolling.
  - A failed check is silent. PoisonHit only sets bit 0 (`$7B60`), so it never
    downgrades PoisonAir; PoisonGas sets bit 0 and clears bit 1 (`$49BB`).
- **Stun refusals:** Ahhh (`$52:$4A03`), SickLick (`$4AEA`) and the FREEZY
  chance outcome (`$4FCC`, no roll) refuse a target already carrying their
  `$DB05` bit.
- **Confused turns** (`$53:$4BEB`): one `$4E33` roll replaces the planned action
  (`$DB8A`, then state `$10`):
  - `$C899` bit 1 → HitAlly (`$99`), else bit 0 → HitEnemy (`$9A`).
  - Otherwise an opponent outside link play takes `$9A + ($C89A & 7)`: HitEnemy,
    HitRandom (itself), Scared, Dance, Trip, Paralyze, CANTMOVE or RUN; RUN
    rerolls in a special battle (`$DB73` ≠ 0).
  - The party (or link play) trips below `$55`, else hits itself (`$9B`) or is
    scared (`$9C`) by bit 0.
  - HitAlly (`$52:$4E8A`) misses below `$40`, HitEnemy (`$4EA4`) below `$C0`.
    Trip sets `$DB05` bit 2, Paralyze/CANTMOVE set `$DB02` bit 6 on the
    confused monster itself, RUN is the enemy flight (`$4E3A`).
  - The turn opens with `$10` (`$53:$45FD`), or `$19` when the curse caused it
    (`$4C70`, straight to state `$11`), then the action's announcement from
    `$58:$5806` (`$22` for both strikes, `$57`, `$58`, `$5C`, `$59`, `$5A`,
    `$5B`, `$29`). Paralyze/CANTMOVE add `$CF`.
  - Targets: HitAlly and HitEnemy are single-target modes (`$DCFC & 3` = 1)
    that strike the actor's planned target (`$DCED`, loaded by `$53:$4736`);
    there is no side swap. HitRandom sets `$DB89` = `$DB88`.
  - Strikes run `$519A` → `$60D7`: the ordinary physical formula with battle
    ATK/DEF and the slot-2 cut (`$61EC`), no critical or accuracy roll. The
    result is `$82`/`$83`, or `$B6`/`$B7` for zero damage (`$54EA`); HitAlly
    and HitEnemy may wake or unconfuse their target (record byte 9 bit 3),
    HitRandom may not.
  - The action pick and both miss thresholds are oracle-checked.
  - A fainted planned target is replaced through `$53:$47B2`. Actions whose
    `$54:$4013` record byte 2 (`$DCFC`) has bit 0 set (both confused
    strikes among them) ask `$49DC`/`$4E01` (control-mode bytes
    `$DD0B`/`$DD03`) and then the bank `$58` retarget (`$5808` →
    `$58:$5498`), which re-runs the action's own targeting through the jump
    table at `$58:$401D` (indexed by `$DB8A`). HitEnemy (`$58:$642C`) takes
    living battler `$C899 % count` on the actor's opposite side, HitAlly
    (`$6479`) on its own side; the port does the same. Other actions keep the
    first living battler of the target's group (`$47E8`).
  - `$53:$49DC` keeps the fainted target when the actor's `$DD0B` class is 0.
    `$51:$47A5` sets that class from INT (`$DC13`): 0 below 20, 1 below 179,
    2 otherwise. The port leaves such an actor striking nobody. `$4E01` (an
    actor under the COMMAND tactic `$81`, `$DD03` = 3) is not modelled.
- **Battle messages** (`tools/extract_battle_text.py`, local
  `data/battle_text.json`): bank `$4C` entry 0 prints message `$C823` of page
  `$C822` from the page table at `$4C:$4009`; `$F9` arguments 0/`$10`/`$20`
  are the subject, a value and the other monster. Handlers queue messages
  in `$DD6F`-`$DD71`, read back at `$53:$5A73`:
  - mode `$40` (`$548D`) shows nothing, which makes most refusals silent;
  - `$545D` (mode `$80`) shows the id as is;
  - modes with bit 3 adjust it by side (`$5C8D`: target below slot 4).
    Results use `$5BC6` (`$82`→`$83`, `$CC`→`$CD`, `$E8`→`$E3`, `$88`/`$8A`/`$86`/
    `$8E`/`$95`/`$B0`/`$B2` + 1, `$B5`→`$D2`). Failures from `$5469` use
    `$5C07`: `$C9`/`$CA` → `$C7` (`$C4` for WarCry) against the party, `$C3` →
    `$B8` against an opponent, `$B6` → `$B7`, and `$B8` against the party →
    `$C3` (airs), `$C4` (Curse), `$CA` (Ahhh) or action + `$53`
    (SandStorm/Radiant/EerieLite). Both are oracle-checked.
  - Ailment handlers: Sleep `$BD`/`$BC`/`$CC`; StopSpell `$B8`/`$88`;
    Surround `$B8`/`$98`; Panic `$BE`/`$B8`/`$8E`; PalsyAir `$C3`/`$CF`;
    PoisonGas/PoisonAir `$C3`/`$CE`/`$D0`; Curse `$B8`/`$D1`;
    SandStorm/Radiant `$B8`/`$A2`/`$A3`; LureDance `$C8`/`$A6`; LushLicks
    `$CA`/`$A8`; SickLick `$CA`/`$A9`; Ahhh `$B8`/`$A7`; LegSweep/BigTrip
    `$C9` (`$C1` for a flier)/`$AB`; WarCry `$CA`/`$AA`; Beat/Defeat/K.O.Dance
    `$B8`/`$E8`; FREEZY `$B5`; riders `$CE`/`$CC`/`$CF`, silent on failure.
  - Turn start: paralysis `$13`, sleep `$0F`/`$DB`, stuns in the order bit
    2, 0, 1, 3, 4, 5 (`$16 $12 $14 $15 $17 $18`), curse `$19`-`$1C` (a zero
    HP/MP drain loses the turn silently), confusion `$10`.
  - Cures (`$52:$458F`-`$4615`): Antidote `$9C`, NumbOff `$9D` (or `$DB` for a
    sleeper), DeChaos `$DC`, CurseOff `$9F`, else `$BB`. Poison `$E1`/`$E2`,
    wake-on-hit `$DB`/`$DC`.
  - Turn flow: every action opens with its `$58:$5806` announcement
    (`$FF` = none, the handler prints its own line); damage is `$82`/`$83`
    or the miss `$B6`/`$B7` (`$54EA`); criticals `$79`; counters
    `$D5`/`$D6`/`$6A`; reflections `$7C`/`$7D`/`$81`; dodges `$7E`/`$7F`;
    stat changes `$86`/`$87`/`$92`/`$95`/`$96`/`$97`; wards
    `$90`/`$93`/`$94`/`$BA`/`$DD`/`$DE`; heals `$84`;
    revives `$9E`; tendencies `$67`-`$6D`; MP shortage `$1D`; blocked spells
    `$1E`; bound mouths/dances `$20`/`$21`; escape `$2A` naming the hero
    (`$50:$574C`) + `$B9`; no escape `$F5`.
  - Ward handlers (bank `$52`): Barrier (`$43C0`) shows page 1 `$09` +
    `$DD72` (one monster, "the X's gang", the monsters; `$58:$5955`) and
    nothing when no member changed; TwinHits (`$43FB`) `$90` or nothing;
    MagicWall (`$4415`) never queues a message; MagicBack/Bounce (`$4434`)
    set `$DB04` bit 5/bit 1, clear the other, and show `$99`/`$9A`, or `$BB`
    when already up; Ironize (`$447F`, `$5506`) shows `$93` when more than
    one party member stands, else `$94`.
  - Encounters (`$50:$696D`): `$DB4C` is 0 for one opponent, 1 for a gang of
    one species, 2 for two different, and 3/4/5 for three with only the
    first/last two alike or none. The opening is `$00` + min(`$DB4C`, 2).
    Outside fixed battles (`$DB73` = 0), `$50:$5D29` rolls a party first
    strike when `$C899 & $1F = $1F` (`$03` + (`$C89A` & 1)·3 + class,
    `$DB55` = 0) and otherwise an ambush when `$C89A & $1F = $1F` (`$09` +
    (`$C899` & 1)·3 + class, `$DB55` = 1). `$50:$68FC` makes the surprised
    side sit out the opening round; the port plays the ambush round before
    the first command.
  - Items: the hero's announcement at `$AF` + item (`$5D` uses, `$5F`
    SageStone, `$60` WorldDew, `$5E` thrown meat), then the spell lines
    (`$84`, `$76`, the cures, `$9E`, else `$BB`).
  - Knockouts (`$53:$4A99`, `$6C59` on the fainted slot): a party monster
    collapses (`$E3`), an opponent is out of HP and faints (`$E7`).
  - Victory (`$50:$5C7E`): `$EC` + min(`$DB4C`, 2), or `$EF` + class when
    every opponent ran.
  - Experience (`$50:$6197`-`$62DC`): the 24-bit total (`$DD23`) is divided
    by the members still standing (`$62DD`, roster `+$4A` bit 7 clear); three
    members get one more point, a lone member one less. Standing members
    below level 99 and their own limit (`+$4C`) gain the share, farm
    monsters a sixteenth of the total, and experience saturates at
    9,999,999. `$0D` shows the share; nothing is shown when the total is 0.
    Oracle-checked in `tests/test_rom_experience.py`.
  - Joining (`$51:$5D27`-`$5EF9`): `$10` waits for A/B. No gives `$12`; yes
    with a full roster gives `$11`, else `$15` (yes joins the party, no sends
    it to the farm with `$16`).
  - Page 1 (`$4C:$4215`, 39 entries) holds feeding, veils, the MP-shortage
    lines of state skills, and the command errors (`$14` no battle skills,
    `$17` not enough MP).
  - Post-battle results come from bank `$41`'s text table (`$41:$4007`),
    page `$0B` (`$41:$49CD`): `$0D` experience, `$01`/`$02` level-ups (with a
    learned skill), `$10` the join prompt, `$16` heads to the farm; loose
    entry `$97` is the wipe-out line. Win/lose `$C3`/`$C4` are arena lines.
  - The port shows the templates in its upper-case style.
  - The join flow follows `$51:$5C33`: release for a full roster (`$11`,
    `$13`/`$14`, refused with `$24` for the last standing lead), the quest
    question and party swap (`$15`, `$18`, `$19`) and naming (`$17`, four
    letters). A pending join and the surprise round survive saves. Farm
    level-ups are silent and learn nothing (`$51:$5B31`). Cover and Guardian
    queue nothing on cast (`$52:$4C31`); `$80` appears on each redirect.
    Feeding uses the class lines `$00`-`$08`. Not ported: the INFO entries of
    the release/swap lists and the egg branch; the release list is party
    first rather than roster order. Enemy AI still picks skills by weight, and opponent
    cures/revives act on their own side with the party's messages.
- **Poison** (`$50:$6B5E`), slots 0–7 in order, party first:
  - Ordinary poison (bit 0, `$E1`) deals max HP/16, at least 1. A share of 10
    or more becomes 10 + (`$C899:$C89A` mod 6).
  - PoisonAir (bit 1 only, `$E2`) deals max HP/6, and from 30 up it becomes
    30 + (word mod 11).
  - PoisonGas refuses any poisoned target. PoisonAir refuses only its own
    poison, so it can upgrade ordinary poison (`$52:$497B`).

Implemented from static reading, without an executed oracle yet:

- **No combat consumer:** ChargeUP (`$DB06` bits 0–1), SuckAir (bits 4–5) and
  Focus (bit 7) set their states, but only AI weights in bank `$57` read them.
  ALLCHANGE's `$DB03` bit 3 is likewise inert.
- **Physical modifiers:**
  - Beserker doubles its own damage and marks the actor (`$DB08` bit 2).
    Unguarded physical hits on a marked monster double, except Ramming and
    Kamikaze.
  - Massacre always takes the critical path.
- **Strike redirection:**
  - SideStep sets the existing 50% dodge in `attack_lands`.
  - Cover/Guardian redirect physical strikes to the protector (`$80`).
- **Reflection and absorption:**
  - MagicBack (one-shot) and Bounce (permanent) reflect flags8-bit-0 spells.
  - TailWind/StormWind reflect a breath once.
  - SuckAll absorbs every breath aimed at its side.
  - TakeMagic gains the skill's record MP cost (byte-9 bit 0 skills) without
    cancelling the skill.
  - Imitate answers byte-9-bit-4 skills in kind (`$D3`).
- **Seals:** DanceShut/MouthShut block flags7 bit 5 or bit 4 skills.
- **Debuffs:**
  - Ahhh, SickLick and FREEZY cost the target its next turn (`$DB05`
    bits 5/3/0 → `$53:$45B2`). SickLick also sets DEF to 1.
  - EerieLite sets `$DB05` bit 7.
  - UltraDown applies once (`$DB08` bit 7). `$DD72` is taken to be base DEF.
  - OddDance/RobMagic/RobDance move min(level/4 + 5, MP) (`$5D7A`, read).
- **Dispels and cures:**
  - DeMagic, ThickFog and FILTHZONE share `$53:$60B3`. Per battler
    (`$60DD`) it applies `DB03 & $30`, `DB04 & $C8`, `DB05 & $3F`,
    `DB07 & $33`, `DB08 & $3D` and clears `DB09` bit 2. That drops twin,
    seals, TakeMagic, Bounce, Barrier, MagicBack, MagicWall, EerieLite, iron,
    SideStep, SuckAll, UltraDown, Transform, BladeD and StopSpell. It then
    prints `$AC` whether or not anything was lifted. TailWind ends with `$D9`
    (`$6132`) and a transformed monster returns with `$AD` (`$6152`). DEF and
    AGL go back to base either way (`$626B`/`$647C`). Beserker, Imitate,
    Cover and Dodge survive.
  - The sweep starts at the target's slot and runs to slot 2 (`$61C2`), so
    DeMagic on the second opponent spares the first. That side's called
    monster (slot 3) then leaves (`$61E3` → `$650C`, `$D8`). ThickFog and
    FILTHZONE go on with the caster's side from slot 0 (`$620B`), including
    the caster's own called monster.
    `tests/party_call.rs` replays the sweeps traced on the cartridge.
  - Surge fully cures allies and restores lowered DEF/AGL.
- **Self-sacrifice and revival:**
  - Sacrifice skips iron targets, and the actor faints.
  - Farewell and LifeDance (50%) restore every ally and revive the fallen.
  - LifeSong revives one fallen ally at half HP on the singer's next turn (50%).
- **Calls** (`$52:$4BD0`): `$84`–`$87` work once per side (`$DB00` bit 2,
  else `$BB`) and succeed below `$C0` (else `$CB`). On success, `$6648`
  builds the monster in the caller side's slot 3 (`$DB88 & 4 | 3`, `$51`
  entries 5–8), with `$AF`. Its stats are fixed immediates, equal to enemy
  rows 344–347, except that BazooCall writes 700 HP with 444 max HP. Every
  tendency is `$FA` (`$DC44`) and `$DD03` is `$FF`, so it takes no orders.
  - The called monster joins after the round's keys and first acts in the
    next round, through the action AI.
  - Opponents never pick it as a single target.
  - It stays until it faints, a dispel sends it away, or the battle ends.
  - The port keeps a party Call's monster as the last party entry
    (`Game::called_guest`): it is never saved, gains nothing, and the menus
    pass it by.
  - An enemy Call adds the monster to a free formation slot, marked
    `ST_SUMMONED` so dispels can send it away.
  - `tests/test_rom_party_call.py` plays the Call round on the cartridge
    (HP, the called monster and the RNG state) and checks the four stat
    blocks.
- **Chance outcomes:**
  - CALLHOROR and Smashed set HP to 0, METEOR leaves 1 HP, MP0 empties MP.
  - BIGSLEEP sleeps foes (`$8C`), RESTOREMP refills allies, ALLREVIVE uses the
    revive handler.
  - CALLEVIL strikes every foe.
- **Other:**
  - BeDragon follows `$91` with a random Attack, Scorching, IceStorm or DeMagic
    (`$7AB5`).
  - Transform copies the target's DEF and AGL (the values `$64BA` restores).
  - Enemy RUN (`$DB`) ends a lone ordinary battle without rewards; in a
    formation the runner gives no experience.

Native approximations:

- Called monsters:
  - The party's called monster plans with the party tactic AI. The
    cartridge's slot 3 draws differently: the party target AI (`$58:$41E9`)
    and three `$57:$7A95` draws, so its rounds are not RNG-exact.
  - With the rest of the party fainted or paralyzed, the battle is lost even
    if the called monster still stands; this case is untested.
  - An enemy's called monster takes a formation slot instead of slot 7.
- MegaMagic: `$53:$4A10` first takes the record cost (low byte at record +4 of
  `$54:$4013`, 1 MP), `$52:$653E` reads the MP left, and `$52:$7B1A` empties MP
  at the end of the action, as it does for Farewell.
- Battle lines come from bank `$4C` (`data/battle_text.json`). The
  exceptions are the port's own guard for an item that left the bag mid-round
  and the field item lines (`USED X.`, `THAT ITEM HAS NO EFFECT HERE.`,
  `RETURNED TO THE FARM.`).
- Link play (`$C86C`, `$C863`) is not modelled.

## Validation

The native runtime and probes are now Rust. The original-byte Python oracles
are retained independently of the implementation language. `make check` invokes
Cargo tests plus those oracles and a headless SDL screen/font smoke test.
See [Rust migration notes](RUST_MIGRATION.md) for save-format compatibility checks.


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

## Original sound playback

ROM0 `$3331` initializes the sound engine; `$3473` updates it each VBlank.
`$1AE5` requests background music and `$1B30` requests effects with the original
one/two/three-channel splits. The local extractor isolates only the waveforms,
engine, request wrappers and banks `$1C–$1E` into GBS resources. No gameplay
code is present. System libgme interprets that audio driver and produces PCM;
gameplay and sound-request orchestration remain Rust.

Room music IDs come from `$01:$432D/$4373`; battle theme `$27` is requested
at `$51:$4073`, and title theme `$24` at `$15:$412D`. Event `$41` saves the
previous track; `$4B` restores it. Effect voice masks come from the original
request records. Effect lengths are measured from complete playback, preserving
rests rather than terminating at the first quiet interval. Native SDL output
uses a bounded stereo queue and owns device/decoder lifetimes.

Audio isolation tests compare PCM against the full cartridge resource through
the same decoder, including one minute of tracks `$09/$9D`. This verifies the
isolated data path, not the full live mix: sound-effect priority, shared-channel
state, volume fades and battle cue timing still need direct comparison and
translation. GameMusicEmu's chip model is not a claim of analog hardware identity.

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


## Arena and main-story continuation

Registration service 4 is `$09:$5B64`; its fees at `$5D23` are 0, 10, 50,
100, 500, 1000, 5000 and 10000G. `CAB4` marks cleared classes. Reception offers
G–D initially and C–S later; the original receptionist event enforces the Anger
quest before permitting higher ranks. Room 6's background counter spot invokes
the service, not a synthetic shortcut.

`$04:$5D5B` prepares class/match enemy records: `224 + class*9 + match*3`,
three consecutive rows, with special postgame rows 481–483. Arena room 93's
script increments `D9CD` before battle; `D9CE` retains the registered class.
`$1F` supplies the opponent/master field aliases, and `$20` starts a match.
Outside the arena, `$20` instead uses `DA02` and `DA03/05/07` for authored teams;
this distinction is required for Reflection's two Servants. Arena victory and
withdrawal return to the original room events, which award rank flags/unlock
counters. Arena matches give no experience or recruitment. In the arena
(`DB73` = 2) the battle keeps the whole command grid (checked by driving
`$50:$5F2F` with `DB73` = 2; `$C86C` in the grid code is the link flag, not
the arena). FIGHT and PLAN behave as elsewhere, except that `$4550` redraws
the tactic list's COMMAND row as NO SP SK and `$5C2F` sends it to `$4620`:
the member is stored with tactic 3 (`DD03`), which the action AI turns into
an attack (`$57:$6F9A`), and no order menu opens. ITEM prints `$F4` "Can't
use items in this battle!" (`$4FE2`). RUN (`$571E`) prints `$F5` unless the
room (`$D8D3`) is the arena hall `$5D`, where `$5772` asks page 2 line 5,
"Give up the battle?", in window `$2E07` with YES/NO (`$7213`, the cursor
`$C1D5` on NO). YES (`$583B`) prints line 6, "{0}s gives up the battle!"
with the master's name (`$CA42`), plays `$6D` and ends the battle as an
escape (`$5808`); NO or B return to the grid on FIGHT (`$5895`). The port
follows all of this (`src/arena.rs`: `arena_command`, `answer_give_up`).

`tests/test_rom_arena.py` compares all 30 arena/finals team selections against
unmodified `$04:$5D5B`. Native route tests cover all eight rank event chains,
registration fees/cancellation, save/load, actual automatic wins and defeat,
Anger's egg/BattleRex quest, Reflection's Servants/Terry/Dhuran sequence, the
Starry Night finals, celebration, escort, homecoming, reunion and epilogue.
A connected test additionally starts a fresh game, follows the opening, clears
all ranks and mandatory gates, and reaches the credits/epilogue without setting
progression flags directly. It uses location/resource fixtures and injected
victories to skip grinding. This does not replace an uninterrupted manual
playthrough. A G-class
test wins all three matches through the combat scheduler without victory injection.

Enemy teams retain independent states and initiative keys. Single-target menus
and group skills address their own opponents. Group spells spend MP once.
Enemy group magic addresses every living party member; group healing and
stat support address the enemy team without charging the caster again.
Team/registration/cinematic state survives the existing story snapshot; earlier
save-format fixtures remain unchanged. Field battle loads use field coordinates.

`$02:$4F85` supplies the Starry Night sky: streams `$5B:$1B/$1C`, tile patch
`$02:$720E`, attributes `$3F:6`, palettes `$17:$69BD + 3*64` (`$17:$4712`
loads palette `C81E` from `$69BD + 64 × C81E`). The staff roll
uses bank `$4C` text modes 5/6 and monster IDs `$5F:$43F4`. Credits return Terry
to room 47 at the original center `(56,200)` (`$5F:$418A`). The staff roll's page
timing and the spirit birth are checked against the cartridge (see Spirit birth and
staff roll). `$01:$6611` runs
birth while room 8/state 7 is idle; its completion changes state to 8 and resumes
the field event. Omitting this transition strands the ending before homecoming.

Floor object kinds are selected from the first nine cumulative entries of
`$16:$7326` rows. Kind 7 has gold subtype zero. `$01:$5AC5` gives 7–19G in tier 1,
40–69G in tier 2, and `(pool+10)*depth*(50+RNG_byte%50)/100` in tier 3, using a
24-bit intermediate. The Python oracle executes its multiplication/division
helpers unchanged over 384 cases. Placement follows `$6432` (see above). Each
new tile runs `$5A66` (taken bit 7; kinds with bits `$78` also get bit 5 and
sub-kind `$20`), `$5A29` (all taken, `C92D=4`) and `$5A4D` (200 steps without a
pickup, `C92D=7`). The next floor's NPC keep rule reads `C92D`. Loading a maze
screen sets its `C950+n` flag (`$0B:$4207`/`$422D`; `$16:$6074` clears them).
On the stairs (`$46A7`), `$46DA` counts the grid cells whose high nibble is not
`$F`. If one of them is unexplored it returns; otherwise `C92D` becomes 5 when
all 16 are used and 6 when exactly 2 are. The oracle runs it on 600 grids.
Natively the flag is set when the player steps onto a screen, which is when the
ROM loads that screen.

Special rooms: on floors 3, 6, 9... of gates other than 0, a set bit 4 in the
stale `C899` takes `$5C1C`. It rolls `FloorTypeSelectionTable2[C937]` and
dispatches through `$5C32`:
- 0: treasure, 8 `FloorLayoutData` chests via `$6DB0`;
- 1: one rare chest: slot `C899 & 3`, item `$6E04[C899 & 15]` via `$6DDB`,
  other chests `$FF`;
- 2: forest `$53`; 3: priest `$51`; 4: shop `$50`; 5: coliseum `$52`;
- 6: mazes `$57`-`$59`; 7: conveyors `$54`-`$56`.

Treasure, maze and conveyor layouts are chosen by the stale `C899 % 3`. Each
handler sets `C968`, clears `C969` and gives a spawn pixel. Entry 6 then seeds
the counter and clears the NPC. Chest scripts (bank `$0F`) test `D9CF+n` for
0 (opened) or `$FF` (empty), then run event op `$37` (`$04:$6415`). That op
stores the item in the first free bag slot and copies its name to the `C180`
buffer printed by text code `$F9`. Exits flagged `$80` continue the dive. The
oracle runs `$5C1C` with its handlers on 640 seeds; coliseum team creation
(`$5E38`, far call `$14:$01`) is stubbed. Natively every kind opens its
room: the forest, coliseum and conveyor belts are described below, and the
authored rooms drain the encounter counter (see Gate step passes).

The wandering NPC uses kind `C92B` to pick a `$0B:$42C8` record ([type 15,
sprite, 1, 1, script], at `$42D8`). `$0B:$4737` places it at `C927`-`C92A` in actor
slot `D7D2`, with home = screen origin + (1,1). Type 15 (`$06:$4691`) acts on
even `C8A6` frames while `C925 == C926`, once timer +7 is 0 and flag bit 6 and
`D8D7` are clear. Direction +6 (0 down, 1 left, 2 up, 3 right) moves it one pixel.
At a metatile centre the next metatile must be class `$0C`-`$0E` (stairs are
`$0F`). The NPC stays within `$70` px of home horizontally and `$50` vertically.
When blocked it snaps to the centre, sets timer 8 and turns to `C899 & 3`.
Reaching a centre sets timer `$10` and turns only when `C899 & $C0` is 0. It
draws no RNG value of its own. `$4A48` then decrements the timer and clears
moving bit 0. `tests/test_rom_gate_floor.py` runs the handler for 120 frames
in 150 cases and compares the slot bytes after each frame.

Talking to it runs map `$70` (112) script `slot+4` (1-6): `$06:$6197` sets
`D8D3 = $70` whenever `C969` is set. The six are master battles whose lines
branch on `C92C`:
- `$52` (`$04:$69A9`) builds the team. The party level sum (roster `+$0C`)
  plus one, divided by 20 and capped at 7, picks `$6A3C[n]` (`$160 + $10n`).
  Each member adds `C899 & 15` after its own `$12D0` call. It sets
  `DA02 = 2` (enemy count - 1; the Mimic's 0 means one enemy) and `DA09 = 2`
  (master battle; the Mimic's 0 means wild).
- At battle end (`$50:$64F5`), a master loss (`DB55 = 1`) is no game over.
  If the party is wiped, `$651B` gives the first member 1 HP, and the script
  takes its loss branch: `$55` removes a random bag item, `$56` takes a tenth
  of the gold.
- With `DB73` set (`$51:$43CF`, non-wild), escape skips the roll (`$50:$57AD`)
  and counts as a loss (`$5826`).
- Rewards: `$54` gives item `C899 % 37 + 1`, `$57` gives `$13 + C899 % 5`
  until the bag is full, and `$58` warps `C939` 19 floors on, stopping two
  before the boss.
- `$59 n` adds 20 to party slot n's first stat (max HP, max MP, attack,
  defense, agility x2, intelligence x4) whose weighted value is not above any
  later one. Caps are 999/999/999/999/511/255, and names come from text
  `$02:$35`+.
- Each script ends with effect `$0D` on actor 1 (`$04:$4B27`), which
  flickers the NPC out and leaves it hidden.

`tests/test_rom_gate_floor.py` runs `$52`, `$58` and `$59` unchanged.
`tests/gates.rs` wins and loses a master fight and saves during the battle.
Natively: the flicker is skipped and the NPC is removed; the merchant loop
steps the RNG once per gift where the ROM's idle frames step it an unknown
number of times; and `$1C`'s other effects in these scripts wait 32 frames.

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

## Shop windows (bank `$09` `$45F3`)

`$40C9` draws tile streams (tilemap offset, tiles, `$D8` new row, `$D9` end); the shop's are in bank `$09`.
- `$465A` keeps the menu `$6F3C` (column 0, row 0, 8×7: BUY/SELL/EXIT on rows 1/3/5, cursor table `$46DF`) and gold `$6F1F` (column 12, row 0, 8×3: a `$DD` "G" tile in column 13, then the amount from column 14) under every later window.
- The list `$6F7D` (column 1, row 4, 19×9) shows four items per page (`$47CD`/`$480A` from `$C0D8` + 4 × page `$C8E3`): name tiles from column 3, prices from column 13 with a `$DD` "G" after five digits, cursor in column 2 (`$48EC`). `$4256`: up/down move within the page, left/right flip pages with wraparound and keep the row when the new page has it.
- Quantity (`$434A`, two digits from `$C8DC` = 1, the units): left/right choose the digit, up/down roll it 0–9 (`$43FE`/`$43B7`), rolling the units down to a zero total gives 9 (`$43DF`), and the total is capped at 20 when buying (`$494C`) or the number held when selling. The buy box is `$7033` (column 0, row 10, 4×3), the sell box `$7044` (7×3, two fields around the shared sheet's `$E5` "/" tile).
- Texts are the script's base + n (base `$680` for the GreatTree shop): 0 greeting, 3/4 what would you like, 5 how many, 6/13 the quote, 7 no money, 8 20 items, 9 thank you, 10–12 selling, 14 the 99,999 G limit.
- The YES/NO box after the quote is `$6EFA` (column 14, row 8, 6×5, cursor in column 15). Native: a zero quantity cannot be confirmed.

## Typewriter text (ROM0 `$07B0`–`$0853`, codes bank `$56`)

- The field calls the routine once per completed frame while `C825` is set (`$03:$441B`; ROM0 `$03BF` elsewhere). Each call takes one byte. A code (`$E0` and up, `$8D`/`$8E`) runs at once. A letter waits until `C839` reaches 2 (`$07DB`), or `C833` when `C825` bit 3 is set; `C825` bit 1 prints instantly. `C839` counts every call (`$0853`), waits included, and is zeroed by the text's start (`$05F2`) and each letter (`$07F1`). So letters come every other frame, and the first one comes two calls after the start.
- Any pressed or held button but Start (`$C846 | $C84A`, `and $F7`, `$07CA`) sets `$C826` bit 7 as that frame's letter is typed. From the next frame `$0618` loops the routine until a wait code clears it, so the rest of the page prints in one main-loop pass, which overruns VBlanks (the opening's 25 letters overrun one). Native: held buttons are not tracked across pages.
- Every newline is `$EF $EE` (`$56:$4640`, `$45AD`). On the window's first line `$EF` moves down and skips the `$EE` (`$0954`). On the second it scrolls the window: that pass overruns a VBlank and sets `C825` bit 7 with `C836` = 4 (`$0794` counts it down). Then `$EE` clears the bottom line in a pass that overruns another VBlank, so the next byte runs 8 frames after the `$EF`. `extract_story.text_tail` keeps the count of a text's trailing newlines, which still scroll before the text ends.
- Contractions are single tiles (`$66`-`$71`: `'l 't 's 'r 'm 'y 'v 'd 'e 'c 'n 'T`, 1,867 uses against 3 plain apostrophes between letters), so the port types a letter, an apostrophe and one of those letters as one tile. `...` is mostly three `.` tiles; the 22 `$A4` tiles are typed as three.
- Control codes dispatch through `$56:$44C7` (table `$44CE`, from `$E0`): `$E9 n` plays sound n inline, `$EA`/`$EB` set `$C826` bit 0 with voice sound `$5B`/`$5A` (`$C840`), which `$0815` plays per character except tiles `$90`/`$9A`; `$FD`/`$FE` turn the voice on/off and opening a text (`$05EE`) clears it. All 2343 voice codes and the 7 `$E9 $60` sounds but one sit before the first character, so `extract_story.text_sounds` gives each `RomText` one `voice` and one `sound`; the one mid-text `$EA` is treated as starting the voice early.

## Sound requests and music fades (ROM0 `$1AE5`–`$1C88`, driver `$3331`–`$3473`)

- `$1B2C` stores a sound in `$C8B8` and `$1AE1` music in `$C8B7`; `$1BB1` starts each once per frame, so the last request in a frame wins. `$1B30` starts 1–3 driver channels per id (the two/three-channel id lists), and the driver's channel slots (`$DD80`) preempt whatever holds that channel. Music masks are `ROM_EFFECT_MASKS`.
- `$1BD5(a)`, called by the screen fades (`$16BF`, `$176D`, `$17B9`) with interval `$C850 >> 2` (or `+ 2`), fades the music unless `$C88F` (warp hold) is set, the interval is 0 or above `$7F`, or NR50 is silent. On CGB (`$C81C` = 1) the interval is not halved.
- `$1C18`, every frame: after `$C895` frames both NR50 nibbles drop by 1 (max 8 steps, `$C896`); at 0 the driver stops (`$3331`, unless `$C86C`). The music then starts at full `$77` again. Native: `audio.rs` keeps the same state in `$C894`–`$C897` and sends `AudioEvent::Volume`, which `platform.rs` applies as (n + 1) / 8 per side.

## Battle transitions (`$13:$7366`, `$50:$6418`)

- A walking encounter (`$16:$6F93`) or script op 5/`$5A` (`$04:$580A`, `$6D56`) sets `C8EB` bit 6, and the field hands over to `$13:$7366` (states in `C905`). State 0 plays jingle `$4B`, or `$4D` when `C969` = 0 (a map, not a maze floor) and map `C968` ≥ `$30`, and picks the wipe `C899 % 3`.
- The wipes write tile `$E6` through `$777F`/`$7788` into the 32×32 BG map from `C90B`/`C90C`. Stripes (`$7420`) take 20 frames; the spiral (`$7486`) runs two `$B4`-tile halves at six tiles a frame; the rings (`$75D7`) draw nine rings, one every other frame. `$779F` then waits until the music channels `DDB4/DDCE/DDE8/DE02` are all `$FF`.
- State 2 clears bit 6, calls `$17` entry 10, fades to white with `$1688(4)` and sets `C88A` = 2. Battle mode fades in with `$FC` (`$51:$4033`).
- Battles end with `$1688(4)` (`$50:$6418`, `$55:$4DAB`) and `C88A` = 1; field mode fades the room in with `$FC` (`$01:$404E`).
- Native: `wipe.rs` reproduces the jingle, the three patterns and the jingle wait, and the battle's music starts once it ends. State 0 fills tile `$E6` with colour 3 (`$73C6`), so each wipe tile takes its cell's darkest palette colour (black on every maze floor; dark tints in some rooms). The grid is the screen's; the ROM's starts at the BG scroll (`$FFB7`/`$FFBB`), which rests on tile boundaries when an encounter starts. The fades run only in story mode, where the port draws `$1688` fades; no input is taken during the wipe or the exit fade. The native flag `$F340` marks a battle screen (1) and its exit fade (2).
- Event `$46` (`$04:$67FD`) waits on the same channels; the port counts down the jingle's length (`ROM_JINGLE_FRAMES`, measured with libgme at build time) from op `$41`.

## Service menus `$04` (`$09:$4005`, index `C8EF`)

- Menu 4, arena reception (`$09:$5B64`, states `C905`; checked by running it on `tools/sm83.py` and reading VRAM). `$5C53` draws `$2E07` (text), `$74A0` (17×9 at row 4) and the gold window `$6F1F`; `$2E:$11` at `$8800` has the "CLA" of each row's "CLASS". `$5C28` fills `$C0D8`-`$C0DF` with `$90` (blank) and `$AC` (★) for the first `CAB4` classes, and `$5C97` writes the page's class letters (`$5D1B`: G F E D, C B A S) and those marks through the text font into tiles `$80`-`$87`: the star in column 1, the letter in column 3. `$5CE0` right-aligns the fees (`$5D23`) to column 15. The page is classes 4-7 once four are cleared (`C8E3`), the cursor `$E8` sits in column 2 and opens on the first uncleared class, and A on a cleared class (`$C0D8` ≠ `$90`) prints the menu's text 6 instead (`$5D6F`). The port draws this layout (`render.rs` `arena_registration`); its dialogue in the text window stays native.
- Menu 8, the Library (`$12:$6061`): a family, then an owned species (`CA94`) of it, then its page (`$12:$63D0`). The page prints the species name (bank `$41` string group 5), the two breeding parents (bank `$4D` group 0, nine tiles each, where `$10`+n is family n's icon) and three lines of description (group 1), then the skills from `DA39`. B on a page returns to the species grid. Native: the page layout.
- Menu 13, the Travelers' Gates list (`$09:$5F24`, `$604D`): per gate, flag `$609E` lists it, flag `$607E` shows its boss and `$608E` names the species (`$6004`, bank `$41` group 5; otherwise group 2 entry `$6F`, empty). Eight gates a page, with a `$E7` marker when there are more than eight. Native: boss names are cut to seven letters (the ROM's strip holds nine).

- Menu 3, Pulio's farm (`$12:$442D`, `src/farm.rs`; text base `$6C0` from map 4 `$0C:$6EE7`). Roster records are 20 × `$95` bytes at `$CAC1` (status 0 empty, 1 farm, 2 party; `+$63` egg) and the party order is `CA8E`. `$01:$05` (`$46F6`) clears party entries whose record is empty, sets every used record to 1 and the party's to 2. The main window `$710C` (DROP OFF, PICK UP, CHECK, SEPARATE, SLEEP, EXIT; cursor `C8DA`, bit 7 once chosen, shown as `$E9`) stays under every later window with the text window `$2E07` (ROM0, rows 13-17); B or Start closes. Lists of farm records (`$4CE5`, `C0D8`) skip the party and eggs and follow record order, four a page (`$4241`: left/right turn pages with wraparound, `$43C0` puts the page digit and `$E7` in the bottom border when there are more than four). `$759A` shows the record under the cursor (L and level from column 10, name tiles `$65`-`$68`, gender, and `P` for a party member). INFO (`$07:$6468`) takes the list in `C930`-`C933` and returns the shown index in `C934`; up/down step through the list.
  - DROP OFF: no party prints `$6E1` ("Select [PICK UP]…", also for CHECK, SEPARATE and SLEEP); one member prints `+4` and, with a farm monster, offers `+7` YES/NO and a swap (`+8`-`+$0A`) into party place 0; otherwise WHO (`$71AA`), `+5`, INFO/OK (`$7B42`), then `CA8E[row]` = `$FF` and `+6`.
  - PICK UP: an empty farm prints `+$0C`; a full party prints `+$0D` and offers `+$10` YES/NO, then a party member (`+$11`, `+$12`) and a farm monster (`+$13`, `+$14`) to swap (`+$15`); otherwise the grid, `+$0E`, OK appends the pick (`+$0F`). With no party the pick is record 0 and flag 7 is set (`$4EB6`); the port falls back to the picked record when record 0 is not at the farm.
  - CHECK: `$7768` counts the farm's monsters and eggs and (tile `$63`) the sleeping box's (`$CA41` bit 7 marks the box made); MONSTER lists every monster record, party included (`$5670`), EGG every egg (`$77CD`), then INFO.
  - SEPARATE: the farm's monsters or eggs, `+$1D`, OK empties the record: "`+$1E` returned to the wild", or bank `$41` mode `$0B` string `$1D` ("Returns the egg to the wild.") for an egg.
  - SLEEP: `+$22` when the farm has a monster, else `+$25` when the box has one, else `$6CC`; YES (`$78AB`) prints `+$26`/`+$24`/`+$23` and (`$5F4F`) swaps the k-th record outside the party with sleeping record k (`$B124`, made by `$5FDE`), then saves (`$2128`) with no script or menu running. The port keeps the box in `Game::sleeping` (save trailer `SLEEP n`) and record indices in `PartyMonster::slot` (`SLOTS`; older saves number the roster in order, and a monster gets the first free record on the frame after it joins).
  - Native: names use the dialogue font in the windows' runtime tiles; the egg grid shows the species name in place of the record +9 mode-5 string; INFO shows page 1 (eggs show a plain EGG page); sounds `$59` (A) and `$5C` (window) play, the `$56:$05` call on B does not exist natively.

## Menu letter sheets (bank `$2E` LZ streams)

- `$2E:$00` loads at `$8D00` (tiles `$D0`–`$FF`) on every menu screen: Y E S (`$D4`–`$D6`), G L V (`$DD`–`$DF`), blank `$E0`, H M P (`$E1`–`$E3`), `:` `$E4`, `/` `$E5`, cursors `$E8`/`$E9`, separators `$EB`–`$ED`, digits `$F0`–`$F9`, and the window borders `$FA`–`$FF`.
- Each screen adds its own letters. Bank `$07` menus load `$2E:$0D` at `$9000` (tiles `$00`–`$16`: A C D F H I K M N O R T U W J X ! B and three symbols); the window streams at `$07:$704D`–`$7CEE` (INFO/ITEM/SKIL/OPTN, stats, USE/DEL, YES/NO, OPTN, tactics) decode with them. The bank `$09` shop loads `$2E:$0E` at `$8800`, with B I L O N T U X at `$A4`–`$AB`; other bank `$09` services load `$0F`, `$11` and `$1E`–`$20`.
- The field menu `$07:$704D` is 12×5, with labels in columns 2 and 7 of rows 1 and 3.
- Bank `$09` sheet `$2E:$11` (tiles `$90`–`$9F`: A C D F H I K L R T U W O N M and a "Lv" glyph) serves the services' INFO/OK, WHO and YES/NO windows (`$6ED5`, `$705E`, `$73FC`, `$758C`, `$7957`, `$79B5`, `$7C4C`); `$2E:$0F` holds only four kana tiles. Many bank `$09` windows (`$6CDE`, `$7216`–`$73A2`, `$7426`–`$7A3F`, `$7CCB`) are mostly runtime-drawn text and have no native counterpart yet.
- The INFO screen is `$07:$70AD` (INFO and three 4-tile names), `$70F7` (column 7: name, the `$12` "Lv" tile and level, ATK/DEF/AGL/INT/WLD after the colons of column 14) and `$71AF` (column 7, row 13: HP and MP current/maximum). Its runtime tiles `$30`/`$80` in column 13–14 of the name row are undecoded; the port shows the plus value there.
- `emit_graphics` emits the drawn streams as `ROM_WINDOWS`, and `rom_window` draws them with their sheet, leaving runtime tiles to the caller. The field menu, INFO screen and every shop window (`$6EFA`, `$6F1F`, `$6F3C`, `$6F7D`, `$7033`, `$7044`) use them.
- Native: `menu_text` draws a character from the screen's sheet, then from the shared sheet, then from the dialogue font. The field menu, the full-screen menu titles and the shop's labels, numbers and cursors use it; item and monster names stay in the dialogue font, as in the ROM.

## Spirit birth and staff roll

- `$01:$6611` far-calls `$02:$5FD6` in room 8 while `$D951` = 7, unless a fade, warp hold, maze floor or `$D8D7` is active. The scene steps state `$C0FC` with counter `$C0FD`. State 0 counts 240 frames twice (loading `$5B:$18`/`$19` at `$8700`). States 1–7 last 120, 120, 120, 60, 200, 180 and 170 frames. State 5's end raises `$D9CB` to 1 and zeroes the field counter `$C8A6` (`$622E`). States 8, 9 and 12 wait for `(counter × 3 >> 5) & 31` to be 0, 15 and 16, and state 12 raises `$D9CB` to 2. States 10 and 11 last 180 frames each. State 13 flashes `$C89B`/`$C89C` between `$00`/`$FF` and `$C1`/`$D2` every 6 frames for 30 frames. State 14 fades out (speed 3), holds the warp and sets `$D951` = 8 with `$D9CB` = 0. `tests/test_rom_spirit_birth.py` runs the scene in the SM83 interpreter and pins the timeline (1993 frames from a zero counter); `tests/spirit_birth.rs` checks the native scene against it. State 0 uses sparkle A's flag as its half marker.
- The sparkles are six 6-byte records at `$C0D8` (hidden flag, X, Y, metasprite frame, animation step, timer), initialised by `$68A1`–`$69A6` and shown/hidden by `$6A13`–`$6A55`. `$6A80` draws a shown record through `$0D91` with kind `hC7`, tile base `hC9` and attributes `hCA`, then steps its animation (`$4E17[kind]`: frame/duration pairs, `$FE` loops, `$FF` hides). States 2–6 and 10 drop shooting stars (kind 0, tiles `$70`, two pixels down and across per frame) that trigger kind-1 bursts (`$74`) at set X positions; state 10 mirrors two of them (`hCA` = `$22`), and state 6's last lane watches C's X rather than its own (`$6458`). State 11 raises six motes (kind 5) from Y `$90`, each starting the next at a set count and hiding at Y ≥ `$F0`. Metasprites come from `$02:$6A6C` (kind 5 reuses kind 0's), with OBJ palette 2. The oracle records all 2111 draw calls of the scene and `tests/spirit_birth.rs` matches the native draws by count and FNV-1a digest. The port draws them with the fixed object palette table `$5615`.
- Mode 3 (`$02` entry 1 setups `$4EBF`, `$4F85`, `$5012`, `$509F`; frame routine `$512C` by `C88B`: `$5138`, `$5D06`, `$5E98`, `$5F70`). ROM0 `$046B` clears the OAM count `FFCB`, calls `$04FB` (which returns while a fade-out runs, not during a fade-in) and blanks the unused OAM (`$1424`). Scene 3 (GreatTree, tiles `$5B:$1D/$1E`, map `$02:$74B0`, attributes `$3F:7`, palette 4) scrolls SCY from `$70` to 8 one line every fourth frame, holds 121 frames, plays sound `$68` and for 240 frames toggles SCY between 8 and 0 whenever its counter reaches 3 mod 4, holds 61, fades out at speed 4 and returns to the field (`C88A` = 1, `C8EA` bit 7). Scene 0 (the victory: tiles `$5B:$17`-`$1A`, `$2F:0`, `$31:$0D/$0E/$10`, maps `$6DF0`/`$7092`, palette 2) has 30 states over 3554 frames: twelve `$5D` fireworks, music 2 at 2903, LCDC `$8B` (map `$9C00`) from 3272, a speed-4 fade at 3310 and 241 dark frames. `$5CA2`/`$5DF7` swap BG tile pairs every 24/25 frames. `tools/cinema_recorder.py` runs these routines on the SM83 interpreter and the port replays the recording.
- Mode 4 scene 1 (`$5F:$4095`, map 47 `$0E:$47A0` after the first credits) keeps the staff roll's palettes, fills `$8800`-`$97FF` with colour 1, draws the "...TO BE CONTINUED" box (`$42CF` at `$99A0`) and plays music `$31`. Its states (`$41DA`, `C0D8`) run only without a fade: 0 prints through `$4C:$42EA`, 1 clears `C88F`, 2 waits for `C846 & $0F`, then prints bank `$41` mode 2 text `$56` ("Want to record your quest?", YES/NO) in window `$2E07`; 3 waits for the text (`C825`) and on YES (`C83C` = 0) saves (`$2128`, with `D8D7` = 0 and `C8EA` = 1), plays `$59` and prints `$57`, else `$58`. State 4 never ends.
- `$5F:$40F7` (`$C88B` = 0) runs the staff roll while no fade is active. State `$C0D8` 0 holds a page 60 × 5 frames, then fades out at speed 4. State 1 advances page `$C0D9` and draws it, state 2 fades in with `$FC`, and state 3 loops back until page 26. The last page holds another 300 frames, then fades (speed 4) and returns home. Drawing a page runs past 12-16 VBlanks, so pages last 348-352 VBlanks; `tests/test_rom_staff_roll.py` compares the port frame by frame (`docs/STORY_PARITY.md`, Frame timing).

## Battle cast animations

- Bank `$5F` entry 6 (`$52F0`) runs as a skill handler starts (`$52:$7230`, `$73B3`, `$77D5`, ...). While `$D9EC` = 7 it skips some steps by `$D9ED`-`$D9EF`. It then reads a command for skill `$DB8A` from `$58DD` (party caster: `$53E9` takes it for `DB88` < 4 while `$C863` bit 1, set only by link play, is clear), `$59C3` (enemy caster) or `$5AA9` (`$C86C` set, `$D9EC`-`$D9EE` = 7, 1, 5), and dispatches through `$58BD`. Started on the cartridge, a party TwinSlash gets type 3 and an opponent's type 13. Commands 0-3 start effect sprites (`$5630`/`$5696`, effect IDs from `$56ED`/`$57D5`, drawn by `$02` entry 0); 4-12, 14 and 15 call `$4A60` and then set animation type 4-12, 3 or 13; 13 does nothing.
- With ordinary flags, the reachable types are: 4 for Radiant, EerieLite, Surge and the Call skills; 5 for UltraDown, ThickFog and FilthZone; 6 for Chance; 3 for a party member's TwinSlash, Ramming or Kamikaze. An opponent using those three gets type 13, which ends at once unless `$C863` bit 1 is set.
- Entry 5 runs a step every fifth call. Type 4 (`$4C4E`) alternates `$C89B`-`$C89D` between 0 and `$D2`/`$D2`/`$E2` over seven steps. Type 5 darkens every shade four times (`$506E`), holds for ten steps, then restores (16 steps). Type 6 (`$4CDC`) inverts the registers twelve times (13 steps).
- The port queues the cast animation once per action, ahead of the hit animations. The battle canvas uses its palette, and enemy portraits now pass their shades through BGP. Not ported: types 7-13 and the exact per-step filter.
- Effect sprites (commands 0-3, `$5591`-`$55B1`): the command sets `DD68` (and `DB54` through `$544E` for 0 and 2) and calls `$55BB`. `$5630` picks the effect `DA81`: from `$56ED` for a party caster (or the hero's item turn, `DB88` = `$10`) on an opponent, from `$57D5` for an opponent on its own side, or for skills `$1A`, `$1B`, `$29`, `$80`, `$AA` and `$D5` on any target; otherwise `$FF`, and nothing starts. So opponents' spells on the party and party heals draw no effect. `$5696` starts the bank `$02` entry 0 sprite script (`DD62` = 0, `DD63` = `$60`, `DD64` = `DAA4`), `$3103` the metasprite routine of bank `$5C` (`DA81` < `$0E`), `$5D` (< `$21`) or `$5E` (entry 1; `DD60`; `FFC3`-`FFC8` are the metasprite drawer's position and frame), and `DA80` = 1. The battle's frame routine (`$50` entry 1, `$5E21`, from ROM0 `$0537`) then loads OBJ palette 0 from `$17:$6B0D + 8 × DA81` (`$17:$4751`, Game Boy Color only) and tiles `$5A`/`$5B` stream `DA81` at `$8000`, sets `DA80` = 2, and every frame runs `$3001` (entry 0 of the metasprite bank) and the sprite script until `DD62` is 0 (`DA80` = 0). The battle waits only for the load (`$53:$536E`); the next action's start clears `DD60`/`DD62`. In a Blaze round on the full CPU, the target's blink starts two frames after the effect.
- `tools/effect_recorder.py` records the effects on `tools/sm83.py`: a loaded battle with one to three opponents, `$5F` entry 6, then `$5E21` once a frame with `FFCB` cleared before and `$1424` after. It keeps OBJ palette 0, the bank-0 tiles the sprites use, the shadow OAM and the sound requests of each frame, and checks that VRAM does not change after the load, the scroll stays 0 and sprites use palette 0 from VRAM bank 0 (attribute bit 4, the DMG palette, is ignored). The battle's LCDC is `$83` (8×8 sprites). What an effect draws depends on the opponent count and target (party caster), and on the caster's slot as well (opponent caster), so every skill (143 with a command 0-3 and an effect) is recorded at every placement: 1,106 placements, 376 distinct recordings. Skills sharing a command and an effect id (Firebal and FireAir) still draw differently. `tests/test_rom_battle_effects.py` checks the selection and Blaze; `tests/spell_effects.rs` the playback. The hero's item turn (actor `$10`) carries skill `item + $AF` in `DB78` and the target in `DB77` (`$52:$73A1` copies them to `DB89`/`DB8A`; `$52:$72AA` takes the item back as `DB78 - $AF`); `$5F:$5630` starts `$56ED[skill]` for an opponent target and nothing for a party one. Driving the round on the emulator gives Herb `$14`, BeefJerky `$2C`, BoltStaff `$0F` and FireStaff `$02` at an opponent, and no effect for Herb on the party. The port plays the party-monster recording of that skill: the hero's run draws the same sprites, with a few of them one frame earlier or later (a native approximation). A group spell (target mode `$x2`) runs `$52F0` once per opponent standing (`$DD1B` = 0), in slot order. Its filter returns early only in later states of the action: for Bang's block (`$53A4`), with `D9EC` = 7, when `D9ED` = 1 and `D9EE` ≠ 5, or `D9ED` = `$0A` and `D9EF` = 1. So each of those runs reaches `$5696` and sets the effect up again. In a full round of party Bang at three opponents it starts at `DB89` = 4, 5 and 6 within two frames; with one opponent down it skips that one. Starts at 4 and 5 and then 6 draw only the sprites the start at 6 draws (`test_a_group_spell_restarts_its_effect_at_each_opponent`, `test_the_last_start_is_the_effect_drawn`), so the effect plays at the last opponent standing. The port plays that recording. Status spells (`$5382`, such as SleepAll) start at `D9EE` = `$0E` only for the targets the spell takes, so the cartridge's last start can be an earlier opponent than the port's (not ported).
- Battle sounds go through `$1B2C` next to the message display (`$4C00`). After a damage line, `$52:$7C76` starts the hit animation (entry 4) unless the target has dropped out (`$2FA5`), and sets `$DB54` = `$80`; entry 5's next run (`$4B2E`) plays `$6C` instead of a step. The `$52:$5AD4` path clears `$DB54` and stays silent. Lines with fixed sounds: `$6F` for misses, dodges and no effect (`$6E`, `$78`, `$B6`-`$B8`, `$BB`, `$C1`; `$52:$5123`-`$5194`, `$53:$544E`-`$5831`), `$84` for `$98` (`$53:$669B`), and `$9C` for the collapse lines `$E3`/`$E9` (`$DD73`, `$53:$6837`). `$52:$7743` ends a battle with `$69` (victory, `$5009`) or `$4F` (line `$EB`, wiped out). `$DD73`/`$DB5C` carry further per-skill sounds.
- The port records each cue line as `rom_text` builds it and plays the sound when the line's message page is shown. The battle-end jingle (`$7743`: music 2, then `$69` once every opponent has dropped out at `$7727`, or `$4F` after the wipe-out line at `$76F6`) plays when the page with the port's first ending line is shown; the cartridge plays it as the last action's text ends, before the result lines (`tests/battle_end_jingles.rs`). Not ported: the `$DD73`/`$DB5C` skill sounds, and the `$2FA5` check, so a knockout still blinks with a sound.

