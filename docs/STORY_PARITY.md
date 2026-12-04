# Story parity checklist

Scripted events and cutscenes compared with the original ROM. Status:

- **verified**: matches a ROM oracle (`tests/test_rom_*.py`) or an exact
  translation checked against the handler, with a script-level test;
- **approximated**: runs, but timing, visuals or state differ as noted;
- **missing**: the port skips the command or the scene.

The event interpreter is bank `$04`: dispatch `$5605`, jump table `$5620`
(op `n` at `$5620 + 2n`), argument reader `$71EF` (forwards to entry 0 of
script banks `$0C`–`$0F`), relative jump `$7212`, next word `$55F5`.
Script tables are `$41BA[map]` in banks `$0C`–`$0F` (`tools/extract_story.py`).
The runner (`$04:$4167`) takes one word a frame (`$41C4`). Handlers that end in
`ret` yield the frame; the rest chain to the next or target word at once
(`$55F5`/`$5605`/`$7212`). `ROM_SCRIPT_YIELDS` is derived from the handlers
(`tools/extract_story.py: handler_exits`) and the port's runner stops there; a
handler that steps `$D8D5`
back by one repeats itself next frame (a wait).

Usage counts below come from walking every map's script table and following
all jump targets (including those of the branch ops listed here).

## Event commands

| Op | ROM | Meaning | Status |
|----|-----|---------|--------|
| `$00`/`$01` | `$5711`/`$5740` | jump if flag clear/set | verified (translation) |
| `$02`/`$03` | `$576F`/`$5788` | clear/set flag | verified (translation) |
| `$04` | `$57A1` | open menu `arg0` (`C8EF`; banks `$09`/`$0A`/`$12` dispatch), text base `arg1` | **3 Pulio's farm verified** (translation of `$12:$442D`; `tests/farm.rs`; see ROM_RESEARCH, Service menus). Approximated: menus 0 shop, 4 arena, 5/6 breeding; **15 naming verified** (translation of `$09:$6120`; `tests/naming.rs`: letter grid, BACK/END/Start, forbidden names, family-name default, duplicate question, YES/NO; the battle join uses the same screen); **`$A` Medal Man verified** (translation of `$12:$6AFE`; `tests/story_events.rs`): TinyMedals into the total `C903` (max 999), eggs at 13/18/25/30 (ZapBird, Trumpeter, Spikerous, Metabble; flags `$50`–`$53`). **9 Monster Namer verified** (translation of `$12:$6842`: party list, YES/NO, then the script's `$04 $F` renames while `C8F4` ≠ `$FF`; the master-name refusal `+4` never applies without link trades). `$B` (`$0A:$6966`, take the newborn) runs natively in `breeding.rs` (`TAKE_ALONG`). Service lists use a native picker (`story::PICKER`). **2 Vault verified** (translation of `$09:$4EF9`; `tests/story_events.rs`): STORE / TAKE OUT, then ITEMS (grouped by id with counts, `$5199`/`$55AF`) or GOLD; items in `CA65` (40 slots), gold in `CA4E` (below 1,000,000; carried below 100,000), with the ROM's refusal texts. The window labels and the digit-entry layout are the port's. **7 egg service verified** (translation of `$0A:$6095`): EVALUATE (20 G; stat total 120/420/1020, candidates 10/15/20, cap 30/40/50/80, resistance sum against the species row, gender) and BLESS (plus × 50 + 100 G, at most 99999; flips the gender); the ROM's evaluated mark (`+$63 = 2`) is not kept and text `+$19` is unused in the ROM. 8 Library (`$12:$6061`, map 18) and `$D` Travelers' Gate list (`$09:$5ECA`, map 3) run natively with ROM data (`tests/story_events.rs`; layouts approximated, see ROM_RESEARCH, Service menus) |
| `$05`/`$5A` | `$57EB`/`$6D56` | fight enemy `arg` (`DA02` = 0, `DA03`; `DA09` 1 / 3) | verified (translation): `DA09` is written and `Game::scripted_boss_fight()` reads it; `$5A`/`$5B` fights use the boss rules (no escape, `DB73`), and only the gate's own boss (`GATE_BOSS_FIGHT`) runs the boss join (9868caa). Music `C8ED = $0E` (`$50:$654D`) is battle-side |
| `$06`/`$07`/`$08` | `$5819`/`$5824`/`$5842` | close/open the text window (`C8EB` bit 0, `C915` state) / no-op | **verified** (translation of `$06:$67B5`; `tests/story_events.rs`): a field script's text opens the five-row window over states 0-10 (middle row at 2, rows 1-3 at 6, borders at 9; top or bottom chosen once at state 0) and prints at state 11. Further texts print into the open window; a frame whose words yield without a text starts the close (`$69D0` → `$6AB9`), as does `$06`, and states 12-20 remove the borders, rows 1/3 and row 2. The script waits while the window opens or closes (`$04:$4170`). `$07` opens an empty window. Native: the service screens (pickers, naming, Library, gate list) drop the window at once instead of freezing it behind their menus. Gate NPC scripts on maze floors (field mode too) use the same window and run one word a frame (`tests/gates.rs`) |
| `$09`/`$4D` | `$5843`/`$68BA` | wait `arg` ticks (every 8th frame / every frame) | verified |
| `$0A`/`$0B`/`$1A`/`$1B` | `$5860`… | move actor by delta (waiting / queued) | **verified** (translation of `$04:$41E0`/`$42CD`): 1 px a step, skipping phase 1 of every four frames, X before Y; facing follows unless `$1D`. `$1A`/`$1B` fill queue slot `D8E9 + 8n` with the delta itself, so a repeat replaces what remained; `$22`'s double speed (`D8D7` bit 6, `$41A8`) applies to queued moves only. GreatLog never re-queues a move before it ends, and an actor with both a waited and a queued move shares one target in the port. A moved NPC gets record +5 bit 0 and loses bit 6 (`$42E8`) and drops bit 0 on arrival (`$43C9`). The bedroom route now runs on the ROM's own deltas (`tests/opening.rs` checks Terry wakes 16 px below his bedside spot) |
| `$0C`/`$47`–`$4A` | `$58D0`, `$6822`… | face actor | verified (translation) |
| `$0D` | `$5968` | write actor field | approximated: type, sprite, cell X/Y, flags (+5: bit 0 walking, bit 6 special pose, bit 7 frozen animation, `$06:$4AA1`), patrol leg/pause (+8/+9), facing and pixel X/Y. GreatLog also writes +$10 (map 4 `$0C:$70E3`) and +$14 (`$0C:$6BF3`), which no bank `$06` NPC routine reads by that offset; the port ignores them |
| `$0E` | `$59D2` | jump if on screen `arg0` | verified (translation) |
| `$0F`/`$3B` | `$5A02`/`$65AB` | warp (fade / GreatTree arrival) | **verified** (translation; `tests/story_events.rs`): both store map and pixel X/Y in `C96D…`, end the script (`D8D7` = 0, stopping all moves) and drop the window at once. `$0F` fades with speed 3, which is too fast to fade the music. Every `$3B` (map 47 to 8 and the 37 returns to map 0) takes the wave transition `$06:$6BDC` (`C8EB` bit 5), which requests music 2 and sound `$52`. The wave's timing is the port's existing GreatTree arrival |
| `$10`/`$11` | `$5A6F`/`$5AC5` | walk actor to X / Y | **verified** (translation): the delta is the pixel target minus `FF92`/`FF95` or record +$18/+$1A, run by the waited mover `$41E0` like `$0A`/`$0B` |
| `$12`/`$13`/`$2F` | `$5B1B`/`$5B49`/`$623A` | store byte / word, increment byte | verified (translation) |
| `$14`/`$15` | `$5B79`/`$5B8F` | jump / jump if byte equals | verified (translation): `$15` reads live game state through `Game::event_ram` for the party count `CA8D` and Terry's pixel position `FF92`/`FF95` |
| `$16` | `$5BD4` | refresh party sprites and BG (`$2518`, `$25F1`) | approximated (no-op; the port redraws every frame) |
| `$17` | `$5BDB` | bedroom: swap two VRAM tile rows | **verified** (translation): only in map `$2F` on screen (`C925`) 4 or 5, it swaps tiles `$36/$37`↔`$38/$39` and `$60/$61`↔`$62/$63` (the wardrobe door); the port shows the pre-swapped pictures while `FFF0` is set. Each GreatLog use opens and closes the wardrobe within one cutscene |
| `$18` | `$5C14` | join enemy `arg` to the roster/party | unused by any script |
| `$19` | `$5C6D` | wait for queued moves | verified |
| `$1C` | `$5D1A` | actor animation code | **verified** (translation; `tests/story_events.rs`): the code becomes the queue slot's mode. Terry runs 1, 3, 4, 6, 7 and `$1A` (`$4453`); NPCs run 1, 2, 4, 5 and 8–`$19` (`$45C3`). Any other code is an empty move that ends at once and clears the NPC's record +5 bits 0/6. Every code GreatLog uses has its handler: Terry's 7 (`$4931`, Y table plus 2 px left each update) and `$1A` (`$55A9`, turns with its counter), and NPC `$17` (`$50C6`, the `$18` hop going left) |
| `$1D`/`$1E`/`$22` | `$5D4B`/`$5D53`/`$5E87` | keep facing / double-speed moves | verified |
| `$1F`/`$20` | `$5D5B`/`$5E5E` | arena setup / formation fight | verified (`test_rom_arena.py`) |
| `$21` | `$5E6D` | play sound | verified |
| `$23` | `$5E8F` | jump if party slot knows a fire skill (0–5, `$44`, `$5C`–`$5F`); `D8E1`/`C180` = slot/name | **verified** (`test_rom_story_events.py`) |
| `$24` | `$5F13` → `$0C:$402F` | BG tile patch | verified |
| `$25` | `$5F36` | empty the roster slot of party member `D8E1` | verified (translation; `tests/story_events.rs`) |
| `$26`/`$3E` | `$5F52`/`$6628` | fade and reload | **verified**. `$26` fades with speed 3 and raises `C88F`; after the fade the field reloads (`$01:$4139`), resets the palette registers to `D2`/`D2`/`E2` and fades in with `$FD` (`$41DC`), as the port now does. A mode switch already requested in `C88E` wins instead (ROM0 `$02E2`→`$030F`): the only `$26` in GreatLog, the epilogue's last event (`$0F:$6C02`), sets `C88A` = 0 and `C88B` = 1, and the port now returns to the title menu there (`tests/story_events.rs`). `$3E` fades with speed 4 and raises `C88E` for mode `C88A`: 3 runs bank `$02` scene `C88B` (`$4EBF`, `$4F85`, `$5012`, `$509F`), 4 runs bank `$5F` scene `C88B` (`$4039` staff roll, `$4095`). Every GreatLog `$3E` now runs its scene: mode 3 scene 0 (the Starry Night victory, map 4 `$0C:$6937`), scene 1 (the starry sky, `$0F:$6716`) and scene 3 (GreatTree's tremor, maps 0 and 1 `$0C:$47D0`, `$509C`, `$58AB`) replay recordings of the cartridge's own setup and frame routine (`tools/cinema_recorder.py` runs `$4EBF`/`$4F85`/`$509F` and `$512C` on the SM83 interpreter: VRAM, palettes, scroll, LCDC, OAM, sounds, music and fades per frame), drawn by a small CGB renderer; a fade-out holds the routine as `$04FB` does, and the scene's own mode switch resumes the suspended event (`tests/cinemas.rs`, `tests/test_rom_cinemas.py`). Mode 4 scene 0 is the native staff roll. Mode 4 scene 1 (map 47 `$0E:$47CA`) is the save prompt after the first credits: music `$31`, "...TO BE CONTINUED", a button, "Want to record your quest?" (bank `$41` mode 2, `$56`-`$58`), a save on YES with sound `$59`, then the cartridge waits for the power to go off. The screens are recorded; the text and YES/NO are the port's window. A port save from that screen resumes in the bedroom with no script, the state `$2128` records |
| `$27`/`$35` | `$5F5C`/`$63BB` | restore all roster HP/MP/status | verified |
| `$28`/`$2C` | `$5F67`/`$6064` | jump if roster / bag full | verified (translation) |
| `$29` | `$5F9A` | gift enemy `arg` to the farm | verified (`test_rom_creation.py`) |
| `$2A` | `$5FDB` | give item | verified (translation) |
| `$2B` | `$6002` | jump if a level-10+ monster has a fixed name | unused by any script |
| `$2D` | `$6093` | party-monster chatter: table `$60F4[family]` (`$03:$4461` byte 0), index = personality (`$01:$4C58`: `CB25`×9 + `CB26`×3 + `CB28`, each `$C0`+/`$40`+/else → 0/1/2) | **verified** (oracle runs `$6093`, `$03` entry 1 and `$01:$4C58`) |
| `$2E` | `$61E0` | rock-paper-scissors: Goopi's hand for game `arg`, round `D9DF` (`$620D`) | **verified** (oracle; five-round test) |
| `$30`/`$32` | `$6253`/`$62DD` | jump if party HP ≥ 100 / species `$AF` | unused by any script |
| `$31` | `$62AB` | jump if ≥ 100 species ever owned | **verified** (oracle) |
| `$33` | `$6332` | add gold | verified (translation) |
| `$34` | `$634F` | jump if party slot knows a lightning skill | **verified** (oracle) |
| `$36` | `$63C6` | Mimic chest: fight `$63EF[CAB4]` | **verified** (oracle for the enemy id) |
| `$37` | `$6401` | chest item into the bag | verified |
| `$38` | `$643F` | jump if party slot knows a Call skill (`$84`–`$87`) | **verified** (oracle) |
| `$39` | `$64A7` | open text `arg` | verified (translation) |
| `$3A` | `$64C2` | hatch the egg (`$16` entry 4) and show the newborn | verified (translation; `tests/story_events.rs`, `tests/breeding.rs`): `$16:$474A`, then `C190` names the newborn with `+plus` (when not 0) and the gender glyph `$A7`/`$A8` (`$6583`/`$6598`; the menu path `$0A:$5C92` does the same), and a speed-3 warp to map 8 at (`$48`, `$48`) with `D951` = 2 |
| `$3C`/`$3D` | `$6618`/`$6620` | next text window at the bottom / top (`D8D8` bits 0/1, consumed by `$06:$685E`; otherwise bottom when Terry's screen Y < `$50`) | verified (translation; `tests/story_events.rs`): kept until `$06` or the script ends. Maps 8 and `$5D` (`FFD3 = 0`) are not special-cased |
| `$3F` | `$6632` | `C180` = species name of party slot 0 | verified (translation) |
| `$40` | `$6646` | jump if a roster monster is species `arg0` | **verified** (oracle) |
| `$41`/`$4B` | `$669D`/`$6898` | play music (saving the old one) / restore | verified |
| `$42` | `$66BD` | NPC breeding partner | verified |
| `$43`/`$4E`/`$4F` | `$6723`/`$68D7`/`$690B` | save / return to position | **verified** (translation; `tests/story_events.rs`): `$4E` (like `$42`) keeps `C968`/`C969` (map, or gate terrain and 1), Terry's pixel centre and facing at `C8FB`–`C901`. `$43` and `$4F` are the same code, a `$0F` warp to that point (fade 3, the script ends, the window is dropped). Only `$44`/`$50` read the facing back |
| `$44` | `$676F` | after an NPC's breeding: the NPC (`C902`, from `$42`) faces Terry and says text base (`C8F0`) + 9 | verified (translation; `tests/story_events.rs`): after the egg scene at map 8, map script 0 sees `D951` = `$F2`; Terry takes back facing `C901`, the NPC turns to him and says base + 9 |
| `$45` | `$67B1` | restore the party from `CAB9` | **verified** (translation): `$02:$5DC4`'s stash before the throne room epilogue is ported too (`Game::stash_party`; the monsters wait at the front of the farm), so map 0's `CAB9 = 1` branch (`$0C:$4524`) now works |
| `$46`/`$65` | `$67FD`/`$71D2` | wait for the sound driver's slots 2–5 (`DDB4…`) / 0–1 (`DD80`/`DD9A`) to be free | **verified** (translation; `tests/story_events.rs`): the word repeats until the slots read `$FF`. `$41` only requests its music (`$1AE1`); VBlank steps the driver (`$3473`) and then starts the request (`$1BB1`→`$1AE5`, which frees every slot first), so the first check sees the previous music. When each `$41` id frees its slots is measured by running the cartridge driver in the SM83 oracle (`tools/sound_driver.py`). Fanfares `$3F`/`$47` and the others `$1AE5` starts through `$33CF` use slots 0–1, so `$46` after `$41 $3F` passes as soon as the fanfare starts. Native: ids `$41` never plays count as looping on slots 2–5, and sound effects are not counted in slots 0–1 |
| `$4C` | `$68A1` | wait for a direction key | **verified** (translation; `tests/story_events.rs`): the word repeats, yielding each frame, until `C846 & $F0` (the frame's new direction presses, ROM0 `$1383`) is set, then chains on. The port keeps `C846` for one frame, so a press read in the frame `$4C` is reached counts and an earlier one does not |
| `$50` | `$6957` | Terry takes the saved facing `C901` back; actor 2 faces him | **verified** (translation; `tests/story_events.rs`): `FF8E` = `C901`, then actor 2's record +6 (`D7F8`) = (`C901` + 2) & 3. Used on map 9's breeding paths |
| `$51` | `$696C` | `C180` = species owned, `D8E1` = bracket (`$699D`) | **verified** (oracle) |
| `$52`–`$59` | `$69A9`–`$6BDF` | gate NPC events (`npc.rs`, owned by the gate work) | see gate checklist |
| `$5B` | `$6D84` | op `$20`'s formation fight with `DA09 = 3` | verified (translation): `DA09` as for `$5A` |
| `$5C`/`$5D` | `$6D93`/`$6F64` | coliseum rerun: count `D9CF`, three teams for the party's max level (`$6EB3`, generator in `gates.rs`), reward `$6F44`/`$6F54`[roll & 15] / pay `D9D0` into the bag | **verified** (oracle for `$5C`; `tests/story_events.rs` runs the payout and rerun) |
| `$5E` | `$6F89` | `D951 = 7`, clear `C0D8` | **verified** (translation; `tests/story_events.rs`): clears the 40 bytes `C0D8`–`C0FF` (the spirit birth's state `C0FC`/`C0FD` and sparkle records) so the birth starts at its first state |
| `$5F` | `$6F9B` | jump if party slot is at its level cap; `C180` name, `C190` cap | **verified** (oracle) |
| `$60` | `$6FFB` | jump if gold < (plus + 1) × 10, else pay | verified (translation and oracle `test_hatch_fee_matches_original_bytes`): map 9's script runs it for egg `CA40` |
| `$61` | `$7038` → `$0C:$4110` | BG attribute patch (`C200` nibbles) | **verified** (one argument; was read as text and stopped six scripts) |
| `$62`/`$63` | `$705B`/`$707F` | blank the BG (tile `$DA`, colour 3) / redraw the map | **verified** (translation): `BG_BLANK` makes the renderer fill each cell with colour 3 of its palette (Starry Night narration, map 0 `$4D04`–`$4D1C`) |
| `$64` | `$70D5` | jump if no party member is hurt or ailing (map 81 healer) | **verified** (oracle) |

## Fixed in this pass

- `$61` had no argument in `ROM_SCRIPT_ARGS`; its patch pointer was read as a
  text id and the scene stopped with "Missing original text". Affected: map 2
  scripts 22–23 (bonfire), map 4 script 0 (throne room, hero left hidden),
  map 7 scripts 1 and 3–5 (Goopi's rock-paper-scissors prize and stairs).
  `tests/test_rom_story_events.py` now checks that every text word reachable
  from any script is a dialogue id; `tests/story_events.rs` runs the scenes.

- Text placeholders `$F9 n` name a buffer (`n` = offset from `C180`); texts
  `$686`, `$68D` and `$72C` use them out of order. `RomText::subjects` records
  each placeholder's buffer and `story_say` fills it from that buffer.

## Progression and softlock checks

`tests/test_rom_story_flags.py` walks every script and checks that each flag
tested by `$00`/`$01` is set by a `$03` somewhere, and that each byte compared
by `$15` is written by `$12`/`$13`/`$2F`. The exceptions must be native code,
and each is listed with its source:

- Flags: `$007` (first monster, `$12:$4EDE`; `input.rs`), `$050`/`$053`
  (Medal Man), `$2C1` (never set in the ROM; map 19 script 15 always says
  `$3BA`). The ROM's own flag routines (`$26A0/$26A6/$26AE`) have eight
  callers: the event ops, the Medal Man, the first monster and the gate list.
- Bytes: `C83C` answers, `CA8D` party count, `CAB9` stash, `D8E1`/`D9E0`
  command results, `DB55` battle result, `FF92` Terry's X; `C92C`/`D7D2`
  link play (not ported); `D9E6` the rare-breed count. `$16:$44DA` would
  swap an offspring for an unowned species and raise it, but nothing calls
  or points to it, and the live code only clears it (`$44D6`), so map 9's
  "It's a rare breed!" (`$6FE`) never appears in the ROM either. The port
  matches (the byte stays 0).
- Fixed: `CA8D` read 0, so the bonfire keeper (map 2) and the thunder NPC
  (map 24) would take an only monster and leave the party empty, and the
  growth-limit NPC (map 4 script 29) reported nobody.

## Story chronology

`tests/playthrough.rs` plays one journey from a new game to the credits
through the original scripts. At each chapter it checks: no event error, a
party (or the epilogue stash), a save that resumes to the same story state,
party and bag, and the flags the chapter sets. A flag may only be cleared
where a script clears it with `$02`. Gates are walked floor by floor with
random battles suppressed, and battles are won by setting enemy HP to 0
(combat has its own tests).

| Chapter | Flags set | Owned after | Status |
|---------|-----------|-------------|--------|
| Opening: bedroom, Warubou, Watabou, GreatTree, Slib, chests, first gate, Hale | `$00 $01 $02 $05 $07 $08 $09 $10 $3A $3B $3D` | Slib, Hale | approximated (`tests/opening.rs`; the bedroom route uses the ROM's deltas) |
| Arena G–D | `$30`–`$33`, `$3E $59 $121`, `$44 $5A`, `$48`, `$68 $69` | | approximated (`tests/arena.rs` per rank) |
| Anger (gate 10: egg guardian, Rex) | `$1D $6F $70 $77 $78` | + BattleRex | approximated |
| Arena C–S | `$34 $7D $89`, `$35 $122`, `$36 $94`, `$37 $99 $9A` | | approximated |
| Reflection (gate 21: bodyguards, Terry, Durran) | `$25 $A9 $AA $AB` | + Durran | approximated |
| Starry Night finals | `$E4 $E5 $158` | party set aside (`CAB9`) | approximated; `$62`/`$63` blank verified |
| Homecoming | `$E9` | | approximated |
| Credits and Watabou epilogue | `$EA $EB $ED $EE` | | approximated (`tests/staff_roll.rs`) |
| Rock-paper-scissors prize (map 7) | | | verified (`$2E`, `$61`) |
| Bonfire (map 2) | | | verified (`$23`, `$25`, `$61`, only-monster refusal) |
| Library rating and back room (map 18) | | | verified (`$31`, `$51`); Library menu `$04 8` approximated (native page layout) |
| Medal Man (map 22) | `$50`–`$53` | eggs | verified |

Optional gates outside the main route, link play (map 112) and the
Vault, Library and egg-blessing menus are not covered by the playthrough.

## Frame timing

`tools/sm83.py` runs the cartridge headless: a cycle-counted SM83 with MBC5,
both VRAM banks, WRAM banks, CGB palette RAM, OAM DMA, the joypad and the
VBlank interrupt, and no picture or sound output. LY and STAT follow the
cycle count, so the HBlank waits (`$1AA6`) take their real time. The main
loop's idle pass (`$02DB`) is skipped to the next VBlank, with the same
number of `$12D0` steps. `tests/test_rom_story_timing.py` boots it, picks NEW
GAME and compares every VBlank of the opening with the port's
`--story-trace`. It covers the fade-in, the dance, the sisters' moves, the
first text window, Milayou's whole dialogue (typed, rushed by a press,
scrolled and closed), her walk after it, the sounds and the frame counter
`C8A4`, through frame 1600 (6000 were checked once), and they match exactly.
What the comparison established:

- **Lag frames.** The game never uses double speed. A CGB fade step
  (`$17EC` → `$1705` → bank `$17`) waits for HBlank before each palette
  write and takes about 95,000 dots, more than a frame (70,224). The next
  VBlank finds `C8A2` bit 0 still set and only steps the music (`$045C`):
  no input, no mode routine, no `C8A4`. Every fade step therefore costs two
  VBlanks, so a `$FC`/`$FD` fade takes 14 and a speed-4 fade-out 21. The
  port marks the step (`effects::VBLANK_BUSY`) and its next tick does only
  the driver step.
- **`C8A4` is read before it advances.** ROM0 `$03C9` advances `C8A4` after
  the frame's work, so the movers' phase-1 skip (`$42EC`, `$447C`), the
  eighth-frame waits (`$41C8`) and the other readers see the count of
  earlier frames. The port now advances `story.frame` after the frame.
- **Scripts start in the starting frame.** `$04:$55EC` clears `D8D5` and
  dispatches at once (`$5605`) for map arrival (`$01:$4C44`), spots and talks
  (`$06:$4658`, `$61C2`, `$66E0`). The bedroom's script has run 46 words, its
  facings included, before the fade-in. The port runs a started script's first
  chain at the next field frame (`story::SCRIPT_STARTING`), ahead of the fade
  check. That way a room entered behind a battle message runs its script
  after the field and its music are back.
- **Moves end one update late.** The waited mover (`$41E0`) and the queue
  pass (`$43EC` over `$443D`/`$4584`) clear a slot only on an unskipped update
  that finds nothing left to walk. A frame where `$41E0` ends the move
  fetches no word. `$43EC` ORs each slot's mode before updating it, so
  `D8D7` bit 4 (and 6) clear one pass later, and `$19` chains on in the frame
  they clear. Under `$22` that is the second pass of the same frame.
- The new game fades in with `$FC` (`$01:$404E`), not the warp's `$FD`.
- **The fade step runs after the frame's work.** The handler calls the mode
  routine (`$03B6` → `$046B`) before the fade step (`$03C6` → `$17EC`), so
  a fade that the frame's own work starts takes its first step (or delay
  count) in that frame. The port runs that first step at the end of the
  frame (`effects::FADE_STEPPED`); fades already running keep stepping
  before the frame's work, which stops while they run as `$04:$4167`
  does.

Still different, found by the same oracle:

- **Text, past what the oracle checks.** How far a rushed page overruns
  depends on its letters (the port assumes one VBlank per 13, measured on
  the opening's first page). The port assumes every text start overruns one
  VBlank, as the opening's does. The port's window still swaps whole pages
  rather than scrolling line by line; only the timing follows the
  cartridge. The 22 `...` tiles (`$A4`) type as three letters.

- **Text windows and pages** (`src/text_window.rs`). The window's state-1
  row save overruns one VBlank and the step into state 11 two. The script's
  pass that starts a text (`$56FA` → `$05B6`) overruns one and makes the
  routine's first call. The routine then takes one byte a call: a letter
  once `C839` reaches 2, so every other frame; a code at once. Every text
  newline is `$EF $EE`. On the window's first line `$EF` moves down and
  skips the `$EE`. On the second it scrolls: that pass overruns one VBlank,
  `C836` waits 4 frames, and the `$EE` pass clears the bottom line and
  overruns another. A text's trailing newlines scroll too
  (`RomText::tail`). A press while a page types prints the rest of it in
  one pass (`$0618` with `C826` bit 7) from the next frame. The press on the
  last page lets the routine take the `$F0` on the next frame, and the
  script closes the window on the one after.
- **Staff roll** (`tests/test_rom_staff_roll.py`). Each page is the
  300-frame hold, the speed-4 fade out (21 VBlanks), the frame that draws the
  next page (`$5F:$4140`), the lag VBlanks that drawing overruns, and the
  `$FC` fade in (14). The drawing's overrun depends on the page, 12 to 16
  VBlanks; the port takes it from `cinema::STAFF_ROLL_PAGE_LAGS`, measured on
  the cartridge, and the test checks every page's count. The port matches
  frame for frame until page 23's fade in, where one cartridge fade step
  overruns two VBlanks; the roll then ends one frame earlier than the
  cartridge's.
- **Load time.** Mode loads run with interrupts off (29 VBlanks from the title
  to the bedroom); the port's loads are instant.
