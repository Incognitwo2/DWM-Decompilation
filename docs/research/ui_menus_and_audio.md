# UI, menus, text, and audio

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

Battle screen frame (tilemap `$9800` read after `$51:$4000` and the round
start on `tools/sm83.py`, one to three members):
- The status window is 2 + 6 × members columns wide and 6 rows high. Each
  member's six columns hold the name (four text-font tiles, then a blank) in
  row 1, the rule `$EC` `$EB`… `$ED` across row 2, and `$E1` (H) / `$E2` (M)
  with three right-aligned window digits (`$F0`-`$F9`) in rows 3 and 4. It
  shows no level.
- The command window is 13 × 5 at row 13: FIGHT in column 2 and ITEM in column
  8 above PLAN and RUN. Nothing sits to its right.
- `$50:$784D` draws the cursor `$E8` while `D9FB` bit 4 is clear and counts
  `D9FB` once a frame (16 frames shown, 16 hidden). A move (`$7817`) and a
  menu's opening (`$7848`) clear it. A pressed (`C8DA` bit 7) shows `$E9`.
- PLAN erases the command window. The tactic list (11 × 9, row 9) has the
  name window `$6F49` (6 × 3) above it at row 6. For the orders the name moves
  to row 8 over ATK/SKIL/DEF (7 × 7, row 11), and the portraits show around
  both. Native: a name longer than four letters (a species name, see the
  naming screen) widens the name window.
- During a round the text window is 20 × 5 at row 13 and prints on rows 14 and
  16.

Battle text pacing (bank `$56` code table at `$44CE`, entry 6 of `$4001`):
- `$EC` ends most battle lines (`$56:$4574`). With `C8EE` = 7 it waits for a
  button with the `$EA` marker (`C825` bits 2 and 5). Otherwise it sets
  `C825` bit 7 and counts `C836` = `$45A0[C8EE]` (6, 12, 20, 26, 32, 40, 48
  frames) down in ROM0 `$0794`, which no button shortens. `C8EE` is 4 from
  power-on (`$00:$0178`, `$01:$424C`); OPTN's message speed sets 0-7
  (`$07:$5D4C`), a link battle 6 (`$51:$43EE`). So round text goes on by itself.
- `$FA` (`$56:$481B`) and `$F7` (`$47B4`) wait for a button with the marker:
  the victory line and the result pages end with them. `$F1` breaks a line,
  `$F2` (`$474F`) clears the window and goes on at its top, and every message
  starts in a cleared window. `$ED` (`$45A7`, `C826` bit 7) prints the rest
  of the window at once. `$FC n` pauses (bit 6, `C835`), and a button ends
  that pause early (`$077C`). Templates mix case ("Slime\nattacks!").
- Checked by reading the window's text off rendered frames on
  `tools/sm83.py`: "Slime attacks!" types a letter every other frame;
  `$82` ("Slime takes / 2 damage pts!") appears at once; `$83` prints
  "Slime / receives" at once, pauses (`$FC $10`), waits, clears, then types
  "4 damage / pts!".
- `tools/extract_battle_text.py` keeps these codes as marker characters
  (`src/message.rs`): a window start, `\n`, instant, pause and button. The
  port splits each window into two-line pages, types them a letter every
  other frame (an `$ED` window at once), and moves battle text on after the
  `$EC` wait for the current speed (plus 16 frames after a `$FC $10`). A
  `$FA`/`$F7` page, the last page of a battle's closing text and text
  outside battle wait for A with the blinking `$EA`; a button types the
  rest of a page. `$F1` (`$56:$472B`) only moves down a line, so battle
  text never scrolls (story dialogue's `$EF` does); every template fits two
  lines a window. `$E8 x y` (`$4529`) moves to column x of line y: the stat
  pages (result text `$1E`/`$1F`) put a second column at 8, which the
  extractor keeps as a tab. Native: the port's own text has no window codes;
  a line longer than 18 letters wraps at a space and a third line starts a
  new page.
- OPTN (`$07:$5C94`, states by `C90E`) redraws the field menu and opens
  `$7A61` (11 × 11 from column 5: TEXT SPD, CH ORDER, CH PLAN, JOURNAL in
  column 7 of rows 3-9, the cursor in column 6). TEXT SPD (`$5D4D`) opens
  `$7AE7` (18 × 5 at row 11: FAST … SLOW, the digits 1-8 in columns 4-18 of
  row 14, the cursor before the chosen one, `C8DC` = `C8EE`). A stores the
  speed (`$5D9A`), plays `$59` and closes the menu; B goes back to the list.
  The port keeps the speed at `C8EE` in its saved story memory, or in a
  `SPEED n` save trailer without story state. JOURNAL saves the port's
  file.
- CH ORDER (`$5DBD`, run on `tools/sm83.py`) opens `$7B48` and `$7B89`
  (8 × 7 at row 11, columns 4 and 12). The left lists the members not yet
  placed with their old numbers (column 5, names from 7, cursor in 6); A
  (sound `$59`) moves the one under the cursor to the next place on the
  right (column 13, names from 15), and the cursor keeps its row while one
  is below it (`$5FAC`). B takes the last placed back, or with none placed
  returns to the list. With all placed the cursor goes; A (`$5FC9`) stores
  the order in `CA8E` and closes the menu.
- CH PLAN (`$634F`) walks the members without the field-faint mark (`CB0B`
  bit 7), each in the name window `$7CD7` (6 × 3 at row 6) over the tactics
  `$7C69` (11 × 9 at row 9, cursor in column 1 of rows 10-16, `$644C`),
  starting on the member's tactic (`CACC` bits 4-5). A stores it (sound
  `$59`) and moves on; after the last, and on B from the first, the list
  returns (`C90E` = 0). B otherwise goes back a member. The OPTN entry
  keeps the dimmed cursor `$E9` while its screen is open.
- BeastTail in battle (the hero's turn with `DB78` = `$D5`, `$52:$727A`)
  runs `$54:$5405` instead of the item handler: page 4 texts 0 and 1, then
  for each species among the opponents standing (`$2FA5`; a slot repeating
  a standing slot's species is passed over) text 2 if it has been owned
  (`CA94`, `$267E`) or 3. After each text's `$EC` wait it holds `DA33`
  frames: `$20` + 10 × speed after the first (`$55A0`), 10 × (speed + 1)
  after the others (`$5591`), none at speed 7. Read from the code; the
  port carries the holds as markers in the message. The other
  `C8EE` reader, `$53:$4F32`, follows a skipped turn's text (`$462C`, texts
  `$11`-`$18`): it holds speed + 3 frames (`DB4C`, `$4F3F`) without waiting
  for `C825`, so the hold runs while the text prints; the port has no
  separate hold for it.

Battle sub-menus (tilemaps read on `tools/sm83.py` after PLAN → COMMAND →
SKIL and ITEM, bag `CA51`):
- SKIL and ITEM share an 11 × 9 list at row 9: four names a page in column 2
  of rows 10, 12, 14 and 16, the cursor in column 1, no costs. Up and down
  wrap on the page; left and right turn it and keep the row. A list of more than
  one page shows its number and `$E7` in columns 9-10 of the bottom border.
  Checked with eight and with six skills: the skill list pages the same
  way, and a turn to a shorter page stops on its last row.
- Opponent targets: 13 × 7 at row 11, names in column 2 of rows 12, 14 and
  16. Ally targets: 7 × 9 at row 9 with "WHO", a rule (`$EC`/`$EB`/`$ED`) and
  4-letter names in rows 12, 14 and 16. Either-side items first show WHO with
  US and FOE (7 × 7 at row 11). Each target window replaces the list.
- Battle colours: with `C81D` = 1 set before `$51:$4000` the palettes land
  in the shadow buffer at `C797` (BG then OBJ, 8 bytes each), which the
  frame's VBlank would upload. The port's battle screen matches the frame
  rendered with them pixel for pixel in the portraits, paper and frame.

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

- Menu 15, the naming screen (`$09:$6120`, `src/naming.rs`; states `C905`). The caller sets `C8F4` (0 for the hero, else species + `$10`), `C8F5` the species, `C8F6` bit 0 for a female and `C8F2` the record's name: the battle join (`$51:$683D`), the Monster Namer (`$12:$6AA4`) and the shrine's newborn (`$0A:$5CE3`) all do. `$621F` copies the current name into `C0C8` (an empty monster name would take the species' two-letter code, bank `$41` group 7, but `$01:$4D4B` names every new record from group 3, sixteen per family by the species record's first byte (`$03:$4461`) and `$C899 & $0F`). The screen loads `$2E:$1E` at `$9000` (digits at tiles `$04`-`$0D`), `$2E:$1F` at `$8800` and the underline `$2E:$20` at `$8A00`; object `$0403` shows the monster at (`$21`, `$19`) with the gender sign at column 4, row 3. Windows: the name box `$7CA5` (tiles 0-3 at row 2; `$6AC8` underlines the next letter's place) and the letter page `$7DC9` (`$7CCB`, chosen when `C8DC` ≠ 0, is a leftover kana page). The grid is 17 × 5 (`C8DA`/`C8DB`, cell = row × 17 + column, positions `$6607`): left/right wrap (rows 3-4 to BACK/END), columns 6-12 have four rows, the digit column leads down to BACK and END, and `$63F5` skips the empty cells `$4A`/`$50` and the tails of BACK (`$40`) and END (`$51`). The underline blinks on `C90C` bit 4 and restarts on each move. A adds the letter (sound `$59`; `$64C8` remaps the digits to text-font tiles), at four letters the cursor jumps to END; B or BACK deletes (the hero's first B, `DF0E`, clears the whole name); Start jumps to END. END (`$66B3`) fills an empty name (`$688E`: the hero's `$D3`-`$D6`, or a group-3 name by `$C899 & 7` and the gender), refuses four identical letters or a `$6985` entry with "Please choose another name." (group 2 `$0A`), then asks `$09` (hero), `$0F` or `$45` (another record has the name, `$692A`) with C180 the name and C190 the species and gender sign. The YES/NO box `$6EB0` (cursor column 15, rows 9/11, sound `$5C`) writes the name back on YES (`$67DD`); NO or B returns to the letters. Native: the question prints at once instead of typing out; the monster's sprite position is approximate; the port's records have no name until this screen, which offers a group-3 name then.

## Menu letter sheets (bank `$2E` LZ streams)

- `$2E:$00` loads at `$8D00` (tiles `$D0`–`$FF`) on every menu screen: Y E S (`$D4`–`$D6`), G L V (`$DD`–`$DF`), blank `$E0`, H M P (`$E1`–`$E3`), `:` `$E4`, `/` `$E5`, cursors `$E8`/`$E9`, separators `$EB`–`$ED`, digits `$F0`–`$F9`, and the window borders `$FA`–`$FF`.
- Each screen adds its own letters. Bank `$07` menus load `$2E:$0D` at `$9000` (tiles `$00`–`$16`: A C D F H I K M N O R T U W J X ! B and three symbols); the window streams at `$07:$704D`–`$7CEE` (INFO/ITEM/SKIL/OPTN, stats, USE/DEL, YES/NO, OPTN, tactics) decode with them. The bank `$09` shop loads `$2E:$0E` at `$8800`, with B I L O N T U X at `$A4`–`$AB`; other bank `$09` services load `$0F`, `$11` and `$1E`–`$20`.
- The field menu `$07:$704D` is 12×5, with labels in columns 2 and 7 of rows 1 and 3.
- Bank `$09` sheet `$2E:$11` (tiles `$90`–`$9F`: A C D F H I K L R T U W O N M and a "Lv" glyph) serves the services' INFO/OK, WHO and YES/NO windows (`$6ED5`, `$705E`, `$73FC`, `$758C`, `$7957`, `$79B5`, `$7C4C`); `$2E:$0F` holds only four kana tiles. Many bank `$09` windows (`$6CDE`, `$7216`–`$73A2`, `$7426`–`$7A3F`, `$7CCB`) are mostly runtime-drawn text and have no native counterpart yet.
- The INFO screen is `$07:$70AD` (INFO and three 4-tile names), `$70F7` (column 7: name, the `$12` "Lv" tile and level, ATK/DEF/AGL/INT/WLD after the colons of column 14) and `$71AF` (column 7, row 13: HP and MP current/maximum). Its runtime tiles `$30`/`$80` in column 13–14 of the name row are undecoded; the port shows the plus value there.
- `emit_graphics` emits the drawn streams as `ROM_WINDOWS`, and `rom_window` draws them with their sheet, leaving runtime tiles to the caller. The field menu, INFO screen and every shop window (`$6EFA`, `$6F1F`, `$6F3C`, `$6F7D`, `$7033`, `$7044`) use them.
- Native: `menu_text` draws a character from the screen's sheet, then from the shared sheet, then from the dialogue font. The field menu, the full-screen menu titles and the shop's labels, numbers and cursors use it; item and monster names stay in the dialogue font, as in the ROM.
