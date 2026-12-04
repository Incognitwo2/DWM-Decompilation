# Combat AI, tendencies, and disobedience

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

**Escape training** (`$50:$590C`). A successful RUN (`$5808`) moves each
standing party member's four tendencies by a row of `$59B6`, picked like the
tactic rows (level band, plus 4 when evasion is `$97` or more): physical −4/−3/−2/−1
and evasion −10/−5/−3/−2 by band; the high-evasion rows take (−8/−6/−4/−2,
−15/−10/−5/−3), saturating at 0. Ported (`combat_rules::escape_training`,
checked on the emulator in `tests/battle_menu.rs`).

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
