# Special skills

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
    question and party swap (`$15`, `$18`, `$19`) and naming (`$17`, then
    the naming screen, see Service menus). A pending join and the surprise round survive saves. Farm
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
