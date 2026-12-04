# Combat mechanics, guards, wards, and animations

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
(`$4F45`, `$DD03` = 3). PLAN's list passes over an airborne monster or
one in LifeSong (`$5B07`: `$DB06 & $0C`, `$DB07 & $F0`), and `$46C6`
marks it `$DD13` = 1 once the last monster has its tactic, so it acts on
its own. `$4EC9` (`$DD13` = 2) and the rest of `$4ED7`-`$4F34` run only
when `C8DB` = `$80`, which only the unreachable PLAN substate 1 (`$444F`)
would set: they are dead code, like substates 0-2 (`$442B`-`$44A9`, the
`$6F1A` window) and the `$DB61` pick at `$40BC` that only substate 2 reads.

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
- `$52:$7DFC` (an Imitate path that ignores a fresh `$0C` jump) is not
  ported. `$50:$40D3` (a `$DB61` slot pick) feeds only dead PLAN code.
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

## Battle transitions (`$13:$7366`, `$50:$6418`)

- A walking encounter (`$16:$6F93`) or script op 5/`$5A` (`$04:$580A`, `$6D56`) sets `C8EB` bit 6, and the field hands over to `$13:$7366` (states in `C905`). State 0 plays jingle `$4B`, or `$4D` when `C969` = 0 (a map, not a maze floor) and map `C968` ≥ `$30`, and picks the wipe `C899 % 3`.
- The wipes write tile `$E6` through `$777F`/`$7788` into the 32×32 BG map from `C90B`/`C90C`. Stripes (`$7420`) take 20 frames; the spiral (`$7486`) runs two `$B4`-tile halves at six tiles a frame; the rings (`$75D7`) draw nine rings, one every other frame. `$779F` then waits until the music channels `DDB4/DDCE/DDE8/DE02` are all `$FF`.
- State 2 clears bit 6, calls `$17` entry 10, fades to white with `$1688(4)` and sets `C88A` = 2. Battle mode fades in with `$FC` (`$51:$4033`).
- Battles end with `$1688(4)` (`$50:$6418`, `$55:$4DAB`) and `C88A` = 1; field mode fades the room in with `$FC` (`$01:$404E`).
- Native: `wipe.rs` reproduces the jingle, the three patterns and the jingle wait, and the battle's music starts once it ends. State 0 fills tile `$E6` with colour 3 (`$73C6`), so each wipe tile takes its cell's darkest palette colour (black on every maze floor; dark tints in some rooms). The grid is the screen's; the ROM's starts at the BG scroll (`$FFB7`/`$FFBB`), which rests on tile boundaries when an encounter starts. The fades run only in story mode, where the port draws `$1688` fades; no input is taken during the wipe or the exit fade. The native flag `$F340` marks a battle screen (1) and its exit fade (2).
- Event `$46` (`$04:$67FD`) waits on the same channels; the port counts down the jingle's length (`ROM_JINGLE_FRAMES`, measured with libgme at build time) from op `$41`.

## Battle cast animations

- Bank `$5F` entry 6 (`$52F0`) runs as a skill handler starts (`$52:$7230`, `$73B3`, `$77D5`, ...). While `$D9EC` = 7 it skips some steps by `$D9ED`-`$D9EF`. It then reads a command for skill `$DB8A` from `$58DD` (party caster: `$53E9` takes it for `DB88` < 4 while `$C863` bit 1, set only by link play, is clear), `$59C3` (enemy caster) or `$5AA9` (`$C86C` set, `$D9EC`-`$D9EE` = 7, 1, 5), and dispatches through `$58BD`. Started on the cartridge, a party TwinSlash gets type 3 and an opponent's type 13. Commands 0-3 start effect sprites (`$5630`/`$5696`, effect IDs from `$56ED`/`$57D5`, drawn by `$02` entry 0); 4-12, 14 and 15 call `$4A60` and then set animation type 4-12, 3 or 13; 13 does nothing.
- With ordinary flags, the reachable types are: 4 for Radiant, EerieLite, Surge and the Call skills; 5 for UltraDown, ThickFog and FilthZone; 6 for Chance; 3 for a party member's TwinSlash, Ramming or Kamikaze. An opponent using those three gets type 13, which ends at once unless `$C863` bit 1 is set.
- Entry 5 runs a step every fifth call. Type 4 (`$4C4E`) alternates `$C89B`-`$C89D` between 0 and `$D2`/`$D2`/`$E2` over seven steps. Type 5 darkens every shade four times (`$506E`), holds for ten steps, then restores (16 steps). Type 6 (`$4CDC`) inverts the registers twelve times (13 steps).
- The port queues the cast animation once per action, ahead of the hit animations. The battle canvas uses its palette, and enemy portraits now pass their shades through BGP. Not ported: types 7-13 and the exact per-step filter.
- Effect sprites (commands 0-3, `$5591`-`$55B1`): the command sets `DD68` (and `DB54` through `$544E` for 0 and 2) and calls `$55BB`. `$5630` picks the effect `DA81`: from `$56ED` for a party caster (or the hero's item turn, `DB88` = `$10`) on an opponent, from `$57D5` for an opponent on its own side, or for skills `$1A`, `$1B`, `$29`, `$80`, `$AA` and `$D5` on any target; otherwise `$FF`, and nothing starts. So opponents' spells on the party and party heals draw no effect. `$5696` starts the bank `$02` entry 0 sprite script (`DD62` = 0, `DD63` = `$60`, `DD64` = `DAA4`), `$3103` the metasprite routine of bank `$5C` (`DA81` < `$0E`), `$5D` (< `$21`) or `$5E` (entry 1; `DD60`; `FFC3`-`FFC8` are the metasprite drawer's position and frame), and `DA80` = 1. The battle's frame routine (`$50` entry 1, `$5E21`, from ROM0 `$0537`) then loads OBJ palette 0 from `$17:$6B0D + 8 × DA81` (`$17:$4751`, Game Boy Color only) and tiles `$5A`/`$5B` stream `DA81` at `$8000`, sets `DA80` = 2, and every frame runs `$3001` (entry 0 of the metasprite bank) and the sprite script until `DD62` is 0 (`DA80` = 0). The battle waits only for the load (`$53:$536E`); the next action's start clears `DD60`/`DD62`. In a Blaze round on the full CPU, the target's blink starts two frames after the effect.
- `tools/effect_recorder.py` records the effects on `tools/sm83.py`: a loaded battle with one to three opponents, `$5F` entry 6, then `$5E21` once a frame with `FFCB` cleared before and `$1424` after. It keeps OBJ palette 0, the bank-0 tiles the sprites use, the shadow OAM and the sound requests of each frame, and checks that VRAM does not change after the load, the scroll stays 0 and sprites use palette 0 from VRAM bank 0 (attribute bit 4, the DMG palette, is ignored). The battle's LCDC is `$83` (8×8 sprites). What an effect draws depends on the opponent count and target (party caster), and on the caster's slot as well (opponent caster), so every skill (143 with a command 0-3 and an effect) is recorded at every placement: 1,106 placements, 376 distinct recordings. Skills sharing a command and an effect id (Firebal and FireAir) still draw differently. `tests/test_rom_battle_effects.py` checks the selection and Blaze; `tests/spell_effects.rs` the playback. The hero's item turn (actor `$10`) carries skill `item + $AF` in `DB78` and the target in `DB77` (`$52:$73A1` copies them to `DB89`/`DB8A`; `$52:$72AA` takes the item back as `DB78 - $AF`); `$5F:$5630` starts `$56ED[skill]` for an opponent target and nothing for a party one. Driving the round on the emulator gives Herb `$14`, BeefJerky `$2C`, BoltStaff `$0F` and FireStaff `$02` at an opponent, and no effect for Herb on the party. The port plays the party-monster recording of that skill: the hero's run draws the same sprites, with a few of them one frame earlier or later (a native approximation). A group spell (target mode `$x2`) runs `$52F0` once per opponent standing (`$DD1B` = 0), in slot order. Its filter returns early only in later states of the action: for Bang's block (`$53A4`), with `D9EC` = 7, when `D9ED` = 1 and `D9EE` ≠ 5, or `D9ED` = `$0A` and `D9EF` = 1. So each of those runs reaches `$5696` and sets the effect up again. In a full round of party Bang at three opponents it starts at `DB89` = 4, 5 and 6 within two frames; with one opponent down it skips that one. Starts at 4 and 5 and then 6 draw only the sprites the start at 6 draws (`test_a_group_spell_restarts_its_effect_at_each_opponent`, `test_the_last_start_is_the_effect_drawn`), so the effect plays at the last opponent standing. The port plays that recording.
- SleepAll (`$16`) starts an effect on each opponent it puts to sleep. Its
  handler (`$52:$4235`) writes `DD6F = $98` on success, `$80` on a failed
  resistance check, and `$84` if the target is already asleep. The result
  handler at `$53:$5AD2` requires bit 4 set and bit 2 clear before it calls
  `$5F` entry 6. The animation dispatch at `$5F:$5382` admits that call at
  `D9EC/D9ED/D9EE = $07/$01/$0E`.
- The SleepAll oracle runs real battle updates with text windows stubbed
  as complete. After each update it draws through `$50:$5E21` and ROM0
  `$1424`, then checks shadow OAM against the isolated effect at each
  placement. With three susceptible opponents, all three starts produce
  visible sprites in slot order. An immune, sleeping, or fainted opponent
  contributes no start or sprites, and an entirely immune side produces
  no effect (`test_sleepall_draws_at_each_newly_sleeping_opponent`).
  The native port still selects the last standing opponent for group
  spell playback.
- The result gate also controls the starts for StopSpell, Surround, PanicAll,
  Defence, SlowAll, SleepAir, PalsyAir, PoisonGas, PoisonAir, PaniDance, Curse,
  SandStorm, LureDance and DanceShut. Successful targets return `DD6F = $90`
  or `$98` and reach the start at `$07/$01/$0E`. Immune targets return
  `$80` or `$88` and skip it. The oracle checks a susceptible target on
  either side of an immune one using ranks packed by `$51:$4404`
  (`test_group_debuff_animation_uses_the_target_result`).
- SlowAll (`$21`) runs the resistance check `$52:$5E94` before the agility
  mover `$5EB4`. Its handler at `$52:$4385` returns `DD6F = $80` with
  message `$B8` on resistance. If resistance passes but current agility is
  below 2, the mover clears carry and the handler returns `$84` with
  message `$BB`. Both outcomes skip the start. In the mixed round, a
  susceptible target at 2 agility drops to 1 and starts the effect, the
  immune target at 1 reports resistance, and the susceptible target at 1
  reports no effect.
- A hit's HP is written after its damage line and animation (`$50` state 7,
  `D9ED` = 4, seen on `tools/sm83.py` with the text running). The status
  window's digits change in that frame, and a fallen opponent's portrait is
  erased then, before its collapse line prints. The port logs each turn's
  screen values (`battle_anim::ScreenState`) and moves its blinks and
  shakes to the end of its damage lines (`place_turn_hits`). A hit starts
  once its line has typed, and the values change after the turn's last hit
  (or once its text is out). The killing blow of a battle's last round
  animates too: the round's lines run on until the closing line
  (`battle_closing`).
- Battle sounds go through `$1B2C` next to the message display (`$4C00`). After a damage line, `$52:$7C76` starts the hit animation (entry 4) unless the target has dropped out (`$2FA5`), and sets `$DB54` = `$80`; entry 5's next run (`$4B2E`) plays `$6C` instead of a step. The `$52:$5AD4` path clears `$DB54` and stays silent. Lines with fixed sounds: `$6F` for misses, dodges and no effect (`$6E`, `$78`, `$B6`-`$B8`, `$BB`, `$C1`; `$52:$5123`-`$5194`, `$53:$544E`-`$5831`), `$84` for `$98` (`$53:$669B`), and `$9C` for the collapse lines `$E3`/`$E9` (`$DD73`, `$53:$6837`). `$52:$7743` ends a battle with `$69` (victory, `$5009`) or `$4F` (line `$EB`, wiped out). `$DD73`/`$DB5C` carry further per-skill sounds.
- The port records each cue line as `rom_text` builds it and plays the sound when the line's message page is shown. The battle-end jingle (`$7743`: music 2, then `$69` once every opponent has dropped out at `$7727`, or `$4F` after the wipe-out line at `$76F6`) plays when the page with the port's first ending line is shown; the cartridge plays it as the last action's text ends, before the result lines (`tests/battle_end_jingles.rs`). Not ported: the `$DD73`/`$DB5C` skill sounds, and the `$2FA5` check, so a knockout still blinks with a sound.
