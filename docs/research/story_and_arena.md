# Story events, arena, and ending cinemas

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

## Spirit birth and staff roll

- `$01:$6611` far-calls `$02:$5FD6` in room 8 while `$D951` = 7, unless a fade, warp hold, maze floor or `$D8D7` is active. The scene steps state `$C0FC` with counter `$C0FD`. State 0 counts 240 frames twice (loading `$5B:$18`/`$19` at `$8700`). States 1–7 last 120, 120, 120, 60, 200, 180 and 170 frames. State 5's end raises `$D9CB` to 1 and zeroes the field counter `$C8A6` (`$622E`). States 8, 9 and 12 wait for `(counter × 3 >> 5) & 31` to be 0, 15 and 16, and state 12 raises `$D9CB` to 2. States 10 and 11 last 180 frames each. State 13 flashes `$C89B`/`$C89C` between `$00`/`$FF` and `$C1`/`$D2` every 6 frames for 30 frames. State 14 fades out (speed 3), holds the warp and sets `$D951` = 8 with `$D9CB` = 0. `tests/test_rom_spirit_birth.py` runs the scene in the SM83 interpreter and pins the timeline (1993 frames from a zero counter); `tests/spirit_birth.rs` checks the native scene against it. State 0 uses sparkle A's flag as its half marker.
- The sparkles are six 6-byte records at `$C0D8` (hidden flag, X, Y, metasprite frame, animation step, timer), initialised by `$68A1`–`$69A6` and shown/hidden by `$6A13`–`$6A55`. `$6A80` draws a shown record through `$0D91` with kind `hC7`, tile base `hC9` and attributes `hCA`, then steps its animation (`$4E17[kind]`: frame/duration pairs, `$FE` loops, `$FF` hides). States 2–6 and 10 drop shooting stars (kind 0, tiles `$70`, two pixels down and across per frame) that trigger kind-1 bursts (`$74`) at set X positions; state 10 mirrors two of them (`hCA` = `$22`), and state 6's last lane watches C's X rather than its own (`$6458`). State 11 raises six motes (kind 5) from Y `$90`, each starting the next at a set count and hiding at Y ≥ `$F0`. Metasprites come from `$02:$6A6C` (kind 5 reuses kind 0's), with OBJ palette 2. The oracle records all 2111 draw calls of the scene and `tests/spirit_birth.rs` matches the native draws by count and FNV-1a digest. The port draws them with the fixed object palette table `$5615`.
- Mode 3 (`$02` entry 1 setups `$4EBF`, `$4F85`, `$5012`, `$509F`; frame routine `$512C` by `C88B`: `$5138`, `$5D06`, `$5E98`, `$5F70`). ROM0 `$046B` clears the OAM count `FFCB`, calls `$04FB` (which returns while a fade-out runs, not during a fade-in) and blanks the unused OAM (`$1424`). Scene 3 (GreatTree, tiles `$5B:$1D/$1E`, map `$02:$74B0`, attributes `$3F:7`, palette 4) scrolls SCY from `$70` to 8 one line every fourth frame, holds 121 frames, plays sound `$68` and for 240 frames toggles SCY between 8 and 0 whenever its counter reaches 3 mod 4, holds 61, fades out at speed 4 and returns to the field (`C88A` = 1, `C8EA` bit 7). Scene 0 (the victory: tiles `$5B:$17`-`$1A`, `$2F:0`, `$31:$0D/$0E/$10`, maps `$6DF0`/`$7092`, palette 2) has 30 states over 3554 frames: twelve `$5D` fireworks, music 2 at 2903, LCDC `$8B` (map `$9C00`) from 3272, a speed-4 fade at 3310 and 241 dark frames. `$5CA2`/`$5DF7` swap BG tile pairs every 24/25 frames. `tools/cinema_recorder.py` runs these routines on the SM83 interpreter and the port replays the recording.
- Mode 4 scene 1 (`$5F:$4095`, map 47 `$0E:$47A0` after the first credits) keeps the staff roll's palettes, fills `$8800`-`$97FF` with colour 1, draws the "...TO BE CONTINUED" box (`$42CF` at `$99A0`) and plays music `$31`. Its states (`$41DA`, `C0D8`) run only without a fade: 0 prints through `$4C:$42EA`, 1 clears `C88F`, 2 waits for `C846 & $0F`, then prints bank `$41` mode 2 text `$56` ("Want to record your quest?", YES/NO) in window `$2E07`; 3 waits for the text (`C825`) and on YES (`C83C` = 0) saves (`$2128`, with `D8D7` = 0 and `C8EA` = 1), plays `$59` and prints `$57`, else `$58`. State 4 never ends.
- `$5F:$40F7` (`$C88B` = 0) runs the staff roll while no fade is active. State `$C0D8` 0 holds a page 60 × 5 frames, then fades out at speed 4. State 1 advances page `$C0D9` and draws it, state 2 fades in with `$FC`, and state 3 loops back until page 26. The last page holds another 300 frames, then fades (speed 4) and returns home. Drawing a page runs past 12-16 VBlanks, so pages last 348-352 VBlanks; `tests/test_rom_staff_roll.py` compares the port frame by frame (`docs/STORY_PARITY.md`, Frame timing).
