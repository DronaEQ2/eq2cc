# Reading the EQ2 log

Everything here was measured on Scout1's 241 MB log unless marked **(read)**, which means it comes from another parser's help pages.

## The file

- `<EverQuest 2>\logs\<Server>\eq2log_<Character>.txt`. The character's name is only in the file name.
- Logging must be on in the game. Typing `/log` should switch it (from memory: check in game).
- Each line: `(epoch seconds)[date] text`. Whole seconds only.
- Not known yet: how quickly the game writes lines during a fight. Test this first with the live overlay.

**How big it gets (measured 26 Dec 2026):** 362 MB in 17 days for one character, 60 to 70 MB on a busy day. The game goes on in the same file after every login and never starts another. If the file is gone it makes a new one (read on a player's blog, seen with made-up logs only).
**Old logs:** a name in the game is only letters. Anything more behind it, as in `eq2log_Hero.2026.12.26.txt` from ACT, is an old log of the same character. Up to 0.4.0 it was taken for somebody called "Hero.2026.12.26". **Not known:** whether the game keeps the log open while it runs. The split does not depend on it.

## Lines

| Kind | Example |
|---|---|
| Damage | `YOUR Gut hits X for a critical of 39.9T crushing damage.` |
| Auto attack | `YOU multi attack X for ...`; also `hits`, `flurries`, `aoe attacks` |
| Several types in one hit | amounts are listed one after another; add them all |
| No damage | `... hits X but fails to inflict any damage.` |
| Missed | `X tries to slash Tank1, but Tank1 parries.`; also misses, resists, ripostes |
| Crit tier | `a critical of`, `a Legendary / Fabled / Mythical critical of` |
| Heal | `Healer1's Nightmares heals Tank1 for a critical of 2.1B hit points.` |
| Ward | `Healer1's Defiling Hex Ward absorbs 366.2M points of damage from being done to Tank1 ...` (counts as healing, crit unknown) |
| Det cure | `Healer1's Cure relieves Tapped from Tank1.` |
| Curse cure | `Healer1's Cure Curse relieves Tagged for Slaughter from Tank1.` |
| Kill | `X has killed Y.` / `You have killed Y.` / `X has killed you.` |
| Zone | `You have entered Khor Boldir: Corrupted Burrow [Heroic].` |
| Boss message | `\#00FFFFTAKE COVER! Chironox is launching ...` (colour code, then text) |
| Group change | `Tank2 has joined the group.` No line lists a group that already exists |
| Class | `Guildmate: Scout2 has logged in ( 135 Beastlord / 135 Provisioner ).` |

## Rules

- **Fight starts and ends:** see `FIGHT-RULES.md`. Ends after 6 s without combat, or on a zone change. This matches ACT **(read)**.
- **DPS and HPS** = total / whole fight length, the same for everyone.
- **Title** = the named mob that took the most damage per death. Mobs starting with `a ` or `an `, or a small letter, are trash.
- **Kill** = that mob died, or somebody took something out of its chest or corpse (0.11.3, see "A kill without a line"). **Wipe** = it did not, and all but one of the players (or more) died, or you went to a revive point (0.15.1, see "A wipe of which the log misses deaths"). Otherwise **Ended**.
- **Class** = the class whose spells the player used, from the spell list. Tried on one fight with the full list: right for all 6 players. Count only spells owned by one or two classes.
  Census gives today's class: it says Mystic for Scout2, who played Beastlord in that fight.

## Traps. Each needs a test

1. `X is hit by mirror image for ...` has no attacker. The prototype invented a player called "X is".
2. Owners: `Scout1's shadow's mirror image` belongs to Scout1 (first `'s `). But `Tray'Vix`, `D'Ryil` and `Rohden Aug` are whole names.
3. `YOU`, `YOUR`, `YOURSELF`, `you`, `Your` all mean the character in the file name.
4. Players with no damage vanished from fights (Scout2 on Kal'Kirkya).
5. A player missing from Census vanished from every fight (Mage3, 21 Dec).
6. `umbral thoughtbleeder` is trash although it does not start with `a `.
7. Market and item lines also start with a colour code. Ignore those with `ITEM`.
8. Several mobs with one name cannot be told apart, so one of them dying can look like a kill.

## What no parser can fix

Amounts are rounded by the game (`39.9T`). Cures on far-away players may not say who cast them **(read)**. Some very large ward absorbs are never written,
a game bug **(read)**. Same-name mobs look like one **(read)**.

## Numbers to test against

Desecratia D'Ryil, 20 Dec 2026, epochs 1797799819 to 1797800091, 272 s, 31,070 lines. Group 17.5T/s.

| Player | Damage | DPS |
|---|---|---|
| Scout1 | 2,752.9T | 10.12T |
| Mage1 | 583.1T | 2.14T |
| Tank1 | 562.6T | 2.07T |
| Healer1 | 471.6T | 1.73T, with 65 det and 4 curse cures |
| Scout2 | 295.7T | 1.09T |
| Mage2 | 97.6T | 0.36T |

These come from two of our own scripts that agree. An independent count matched for a 205 s part of the fight.
Since compared with ACT and a second parser: see `FIGHT-RULES.md`.

Player names in these docs are made up. The real ones are only in `private/`, which git ignores.

## Added while building the parser (2026-12-22)

| What | Line |
|---|---|
| Area damage | `Tank1 is hit by Fungal Drip for 9.7B poison damage.`, `YOU are hit by ...`. No attacker named |
| Area damage, no spell | `Tank1 is hit for 9.3B falling damage.` |
| Unknown target | `Mage2's Daydream multi attacks Unknown for ...`. Counted as damage, never listed as a person |
| Repair | `... repairs Tank1 for 534448697 hit points.` A channeler's own pet. **Not** a heal |
| Name ending in s | `Doris' Fireball hits ...`, not `Doris's` |
| Cure on yourself | `YOUR Aura relieves YOU of Doom.` The other form is `relieves Doom from Bob` |
| Taunt, hate change | `Tank1's Taunt increases THEIR hate with a rat for a critical of 26.6B threat.`, `... reduces THEIR hate position with a rat for 1 position.` Counts as fighting, not as damage |
| Power drain | `a rat's Coil zaps Tank1 draining 3.5T points of power.` The same |
| Warded hit | `... absorbs 60 points of damage from being done to Tank1 ...`, then in the same second `a rat hits Tank1 for 10 ...`. The hit was 70. A drain can follow instead of a hit |

- Cures and heals in the last seconds after the final hit still count for that fight, but do not make it longer.
- `X's Absorb Magic relieves Y from <mob>` is a dispel, not a cure. It is not counted.
- A pet with its own name (`Rex hits ...`) cannot be told from a player. It is shown as its own person, by choice.

**Checked:** 1,319 player damage totals over 440 fights match a separate recount (`prototype/verify.py`). The same recount moved by 4 seconds
disagrees on 465, so it can fail. 1,319 of 1,319 curse counts match, and 1,315 det counts; the other 4 are the two rules just above.

## Deaths and Cure Curse, added 2026-12-22

- `Grak has killed Bob.`, `Grak has killed you.` The killer is always named. The killing hit is in the log, in the same second, for about 8 in 10 deaths; otherwise the recap says it is not shown.
- **Two lines say that somebody died** (the second one since 0.11.1): "Grak has killed Bob." and "Alas, Bob has died from pain and suffering.", which names no killer (damage over time, falling, or nothing at all in the log).
  Up to 0.11.0 the second was not read: 13 of 213 deaths were missing in 13 days, and three fights called "ended" were wipes. **Trap:** both lines can be there for one death, a second apart at most and in any order
  (10 times). Then it is one death, and the line with the killer counts. A third way for a person was looked for and not found: before every one of 66 revivals of the log's owner stands one of the two.
  Not covered: "Your mercenary has been killed" without either line, once in a fight. It gives no name.
- **One of us dies once a second at most** (0.11.3), however many lines there are: Agni Orrin on 23 Dec wrote "Alas" twice and the killer once for one person, and the meter counted two deaths. ACT had one.
  Enemies are different: two rats can die in one second, so for them only an "Alas" beside a line with a killer is the same death.
- **A kill without a line** (0.11.3): what dies too far away is not in the log, for example while you lie dead somewhere else. "... from the Exquisite Chest of Frightfin." up to 5 minutes after the fight
  shows it. Two boss fights in two weeks were "ended" for that reason (Ankou, Frightfin). Only for bosses, in the same zone visit, and not if there was another fight with that boss.
- **A wipe of which the log misses deaths** (0.15.1): Rohden Aug on 23 Dec was a wipe of six, but only three deaths were written, because the log's owner lay dead and then left. It was called "ended" and had no
  wipe report. "Reviving in <zone> at <place>." comes when you go to a revive point. Now it is a wipe if the boss is not dead, you died in the fight and left like that (up to 5 minutes later, before another boss),
  nobody fought on for more than 6 seconds, and at least half of the group is known to be dead. Measured on three logs: the line follows 37 of 40 known wipes, and the only two "ended" boss fights with it
  were this one and Terrorcotta on 18 Dec (five of eight dead). A new try the same evening (21:11, four of six deaths written) was called right without the rule having seen it. The deaths that are not in the log stay unknown; the report does not guess them.
  **Not usable:** "This encounter will no longer give encounter rewards." It comes at every wipe, but also in 215 boss fights that were won.
- The "Alas" line is also written for pets that run out. Pets with a name of their own (a beastlord's warder) count as people here, so their deaths are listed too.
- Hits on someone we only recognise later are read after the line that says they died. So recaps are worked out when asked for, from stored hits in line order (`Fight::recaps`), never at the moment of death.
- A second is too coarse: more hits can follow in the second of the death. Every line has a number, and only those before the kill count.
- Dead or alive: own spells and wards go on working after death (91 of 136 deaths). Nobody was hit or avoided a hit within 2 s after dying. So being hit, healed, warded, or swinging a weapon means back up.
- Cure Curse: the log only shows casts that cured something, and may not name who cured someone far away **(read)**. The shortest gap between two casts of one person was 62 s.
  **Overturned on 26 Dec 2026, both sentences.** The start of the cast has a line of its own: `Divine energies begin to coalesce about Healer1.`, 1 to 2 s before the cure. It stood before 155 of 161 cures, and only the five people who cure curses ever had it.
  Of 178 starts 6 were interrupted and 9 cured nothing: those 9 the countdown did not see up to 0.4.0. Shortest gaps now: 27 s once and 53 s once, everything else 61 s or more. The author says that Ready Up does not reset it and that some bosses' abilities do.
  27 s was inside one fight with Tray'Vix Prime; in the 53 s Medusozoa died and the next boss was pulled. One case each, so what reset it is not known. Built in 0.5.0, `curse.rs`.
  An interrupted cast begins again within 1 to 5 s and must not count. After two of the 9 that cured nothing the next one came 39 and 54 s later, so whether those use it up is not certain: they start the countdown, but nothing is learned from them. Scripts: `private/curse_*.py`, `examples/curses`.
- The game sometimes writes your own name instead of `YOU` (`Grak's Slam hits Hero but fails ...`).
- **Checked:** `tools/check_deaths.py` reads the raw log again on its own: 196 deaths over 13 days, 2,156 seconds, killer, got through, absorbed, healed and hits all the same. It fails if the code is broken on purpose.

## What bosses say and giving up, added 2026-12-23

- `\aNPC 1234 Grak:Grak\/a says, "..."`: a boss talking. Kept with its time, because phases are announced this way. The id tells two mobs with the same name apart.
- Group or raid chat that gives up ("wipe pls", "wipe it"): only the time is kept. Not "wipe?", "dont wipe", "if we wipe", or anything longer than 5 words.
- The first read of a log starts near its end, so the last `You have entered` line before that is looked for as well. Otherwise the first fights have no zone.

## More reasons for a wipe, added 2026-12-23 (0.15.2)

Measured on 41 wipes and 544 kills of bosses in one log. A reason is compared with the six nearest kills of the same boss in the same kind of zone. `crates/parser/src/why.rs`, tests in `tests/why.rs`.

- **Slow start:** damage of all per second in the first 30 s, or until the first death if that is after 15 s, below 75% of the slowest of at least three kills. True for 12 wipes, but also for 49 kills (about one in ten):
  it is a difference that was measured, not a proof. The page says both numbers.
- **Adds that keep coming:** those that say or do something with their own number, 4 or more of a kind, all kinds together. Came minus killed is at least 1.5 times and 4 more than in any kill. 5 wipes, no kill of 26
  with such adds. Only used where the older rule (how long an add lives) finds nothing, because in the kills of Rohden Aug hardly any add dies either. **How many were alive at once is not known:** one area attack
  hit them at most 12 times in a second while 24 had come, which may be its limit or may mean that some had left.
- **Cures that miss somebody:** an effect was taken off others at least 3 times, 5 s or more apart, while this one had it both in the 6 s before and in the 6 s after, and that more often than in any kill. "Had it" is a hit or a
  power drain by that effect. Without the 6 s, somebody who simply did not have it for minutes was counted. Why a cure misses is not in the log.
- **Refused:** `You cannot cast a spell when stunned!`, `You cannot perform an art while feared!` (also stifled), 3 times or more and more often than in any kill. Only written when you press something, only for the log's owner.
  17 such lines in two weeks, 8 of them in the one fight the author had asked about.
- **Not usable:** the longest time in which somebody alive did nothing. In kills it is as long, for people out of reach, late or in a pause of the boss.
- The five Terrorcotta wipes of 18 Dec, and six other wipes in groups, still have no reason.

## Hits and misses, added 2026-12-23 (0.8.0)

- Seven kinds: resist, parry, riposte, dodge, block, miss, anything else (reflect, deflect). The kind of swing can stand behind it: "parries the multi attack", also "the flurry attack" and "the aoe attack".
  Until 0.7.3 only "the multi attack" was taken off and the other two became "other". Nobody saw it, as the kind was not shown.
- "but fails to inflict any damage" is a hit, here and in ACT. On people at least 60% of them had a ward, an interception or a stoneskin in the same second. They are counted apart as `zero`.
- A pet's misses count for its owner, like its hits.
- Checked against a separate count of the raw log, fights of a minute or more: 2,407 of 2,416 numbers the same. The others are lines without a normal name, which that count skipped.

## What the meter learns by itself, added 2026-12-23 (0.11.0)

**This overturns, below: every list of names that can double cast, and `ticks.tsv` as measured numbers.** `can_double.tsv`, `find_can_double.py` and `find_ticks.py` are gone.
The author: the game has 25 classes and changes with every patch, so nothing goes into the program that the logs can tell. All of it is in `crates/parser/src/learn.rs`.

- **From where:** the saved fights of all characters, within 30 days before and after the fight that is shown, the nearest days first. So an old fight keeps the rules of its own time, and after a patch the new days win.
- **What can double cast:** anything seen to double. It is dropped when, over about ten expected doubles, it did less than half of them. "Expected" is the middle one of the same person's abilities on that day.
  **Trap:** not the sum of all. A shadowknight has three that double 98% of the time among a dozen that do 25 to 30%; next to a sum the dozen looked like exceptions and vanished.
- **How long a cast works and its ticks:** casts that stop at the same length again and again. Either their doubles hold from the first tick to the last, or there are very many. Casts cut short by a death are left out,
  or next to enemies that die fast every spell looks short. Ten whole casts are enough. If it is not clear, no ticks are shown.
- **What is still built in, and why:** (1) 44 direct attacks and how many hits one cast writes (`double_hits.tsv`): nothing in the log marks their double. (2) `ticks.tsv`, 44 spells, and `heal_ticks.tsv`, 28 heals,
  from the game's own words only (`tools/make_tick_table.py`, `find_heal_ticks.py`). They hold until the meter has seen enough itself. (3) Icons, classes and spell names from the game's data.
- **If the logs contradict what is built in, it is not used and a dash is shown:** a direct attack that doubles far too seldom or too often, or whose hits do not fit; a heal whose ticks come at another pace.
  Without a contradiction in enough casts (40 or more) nobody would notice.
- **A new spell has a dash until it doubled once.** In these logs that took 1.5 casts in the middle.
- **Measured on 1,554 fights of 13 days,** against the 93 spells measured by hand: 81 the same, 6 different by a tick or two or a few seconds, 6 not learned, 2 new ones.
  DPS, crit and to hit did not change anywhere. ADC in long fights did not move for 13 of the 14 people with the most casts in the biggest log.
  The paladin went from 54% of 2,925 casts to 47% of 3,736. In another log a shadowknight went from 78% of 2,788 to 39% of 8,205: the old list was made against the sum of all (the trap above)
  and had thrown out most of that person's attacks. So ADC up to 0.10.1 was too high for people whose attacks double less often than their spells.
- **Checked with made-up patches** (`crates/parser/tests/learn.rs`): a spell loses its double, another gets it, a spell of 24 s becomes one of 12 s, a direct attack lands three times instead of once. **No real patch has been seen yet.**
- A fight keeps what was seen second by second, not the verdict, so it can be judged again. Fights saved before 0.11 have only the verdict; they are replaced once from the logs, and shown as they are if the log is gone.

## Ticks and casts, added 2026-12-23 (0.9.0)

**Overturned in 0.11.0:** *`data/ticks.tsv` holds measured numbers* and *left out by hand*. See above. How ticks and casts are counted still holds.

- The log writes a tick like any other hit. Nothing says that something works over time, or where one cast ends and the next begins. Both are worked out.
- One tick = one second with a hit by one ability on one target. The extra hit of a double cast in that second is the same tick.
- `data/ticks.tsv`: ability, the most seconds one cast works, the usual number of ticks. 93 abilities, made from logs by `tools/find_ticks.py`. No third column: seen too seldom, so it is used for ADC but not shown.
- A cast ends after that many **seconds**, after 7 s without a tick, or when doubled and not doubled change. Not after a number of ticks: one player gets 11 in the 25 s in which others get 9,
  and another gets the 9 in 19 s. **Known limit:** for the last kind, a new cast right after the old one begins up to 6 s late.
- What begins on several targets within a second is one cast. Ticks are added up over all targets.
- A full cast has the usual number of ticks, or more if more of that person's casts have more.
- Left out, because the log is not clear enough: abilities that go off all the time (Ward's Bane, Venomous Runes, Planar Wrack), and a direct hit with ticks after it (Quick Strike, Defile): there doubled and not doubled are mixed.
- The game's own time (Census, `duration`) agrees within 2 s for 28 of 41. For the others the log is shorter with about the same ticks (Maelstrom 18 s, not 40), so the log is what counts. Why is not known.
- "Casts" for a class's own spell, "uses" for the rest: some of those set themselves off, and the log does not tell. Heals have their own rule, below. Nothing is shown for incoming damage and heals.
- ACT does not count ticks. It counts each one as a hit, and has a hidden column "AvgDelay".
- **Checked:** `tools/check_ticks.py` counts again from the raw log: 1,350 of 1,351 numbers the same. The other is a line in which the game left out the enemy's name.

- **By the game's words alone** (0.10.1, fourth column `words`): 30 spells these logs hold too little of, such as a wizard's Immolation and Hail Storm. Texts: `tools/fetch_dots.py`.
  Only what works "instantly and every N seconds": of the 14 of those that logs know well, 13 keep their double from the first tick to the last (the other is Darksong Spin, 44 of 50, left out). **Trap:** "a hit, then every N seconds"
  looks the same and is not. Of 43, 8 double the hit apart from its ticks (Quick Strike, Death Cloud, Ruin, Truespirit Venom, Holy Strike), so casts would be counted twice.
  Those need a log first: a wizard's Incinerate, Winter's Grip, Glacial Wind and Storm of Lightning have no ticks yet. Over 35 measured spells the words give 9,417 casts, the logs 9,667.

### Heals over time, added 2026-12-23 (0.10.0)

- **A tick on somebody with full health is not written.** 115,941 heal lines, none for 0. After a tick of Executioner's Strength the next one is there 77% of the time if the person was hit in between, 12% if not.
  So only ticks that healed are counted, and an empty box means full health or a cast cut short. The log cannot tell which.
- A gap therefore ends nothing. A cast ends only when its seconds are over.
- A heal on the whole group ticks on everybody at once: one second in which it healed anybody is one tick. A heal on one person counts for each person. The 4th column of `data/heal_ticks.tsv` says which.
- The list starts from the game's own words (Census `effect_list`, kept in `gamedata/heals.json`), by `tools/find_heal_ticks.py`. 28 abilities. What does damage in the same ticks takes the measured time from `ticks.tsv`.
  Torpor, Painbringer, U'lla's Resolution and Forceful Channeling tick as often in the logs as the game says. **For 20, most of them warden and fury, there is only the game's word:** nobody casts them in these logs.
  Quick Regeneration and Impatience tick every 6 s, not 3, so they are left out.
- **Checked:** Dark Siphoning, Nightmares and Maelstrom do damage and heal in the same ticks, so the damage side knows the casts: 74 in 32 fights, the heals are 4 off. `tools/check_ticks.py` counts again from the raw log: 40 of 40 the same.
- Heals up to 6 s after the last blow belong to the fight, as they always did in the healing total.

## Ability double cast (ADC), added 2026-12-22

**Overturned 2026-12-23 (0.11.0):** *`can_double.tsv`, a list of what can double.* The meter learns it, see "What the meter learns by itself". How casts are counted still holds.

**Changed 2026-12-23 (0.9.0):** *a cast ends after its number of ticks, in `can_double.tsv`'s second column* is overturned: it ends after its seconds, see above. That column is gone, the numbers are in `ticks.tsv`.
For the players with the most fights it moved ADC by a point at most.

**Overturned again 2026-12-23 (0.8.0):**
- *One tick is one use* was wrong. All ticks of a cast are doubled or none are (95 to 100% of them do what the one before did), so one unlucky cast of nine ticks counted as nine.
  `can_double.tsv` has a second column: the ticks of one cast. A cast ends there, after 7 s without a tick, or when doubled turns into not doubled.
  Too small a number only splits a cast; too large would merge two casts and push the rate down. One player's spread between fights went from 7.9 to 4.5 points.
- *An ability is listed from 1/20 of the usual rate* was wrong. Avenging Ancestors doubles 7% beside 97% for the rest and pulled that player's total down to 72%. The limit is now half:
  97%, and a spread of 5.3 instead of 17.6. 251 names are left, not the 281 below. Such an ability still shows its own number when it did double.

**Overturned 2026-12-23 (0.7.3), after the author saw 100% for a fight that did not look like it:**
- *"All abilities" over the abilities that doubled in this fight* was wrong: it leaves out what did not double. Under 40 s it was 18 points too high on average (408 fights),
  in fights over 2 minutes 9. It now covers every ability that **can** double: `data/can_double.tsv`, 281 names, made from logs by `tools/find_can_double.py`, and `data/double_hits.tsv`.
- *A resisted hit is no use of its own* was wrong: it may have been the double. Uses with a miss in the same second looked doubled 57% of the time, the others 95%. They no longer count
  (direct attacks are the exception: there a miss is counted as a line). Same for a use in the second its target died, also when it is seen to be doubled, or the rate would go up.
- After both, this player has 94% in fights under 40 s and 97% in longer ones, which is what one stat should look like.
- *Fewer than 5 uses are shown as "1 of 2", not as a percentage* (until 0.11.1). Since 0.11.2 there are always both, and a reason instead of a bare dash when no use could be judged:
  "target died" if any use landed in the second its target died, else what stopped most of its attacks. In two weeks of one log 2,486 cells of its owner have a reason, and the raw log bears out all of them.
- **Against ACT:** the lines with "multi attacks" are the same for all 548 pairs of person and ability in 45 MB of log, 27,155 lines.
  *"ACT has no percentage" was wrong, corrected the same day:* right-click a person in ACT's tree, "Special Attacks Report". It divides the lines marked `multi` by the lines marked nothing,
  resists included. It has no option for ADC. Over 109 pairs with 30 uses or more it is within 5 points of ours for 63, and 3.4 points lower in the middle. It is lower where it cannot
  know better: 72% against 100% for an ability with resists and dead targets (Stealth Assault), and 0% for 27 of 28 direct attacks, which write a double as plain hits.
  A "Multi %" as another parser has it is the share of hits that are doubles, so always doubling reads 50% there.
- A class nobody in these logs played has few names on the list. Its "All abilities" is then a dash or covers only those: run the tool on such a log.

- The log has no words for it. The extra hit is written as `X's Dark Pyre multi attacks Y for ...`, next to the ordinary `hits` line.
  EQ2's patch notes call the stat "Ability Doubleattack". That this line *is* the double cast is **inferred**, from:
  spells do it too; the same person, ability and target has an ordinary hit within 2 seconds before it 84% of the time, against 15% for a random other
  ability of theirs; and a doubled tick has exactly the same amount twice. Not compared with a character sheet yet.
- A doubled tick writes the double first, then the hit. A doubled cast writes its hits first, then one double.
- **Trap:** doubles divided by hits is wrong. Gushing Wound lands three hits and one double per cast and would show about 50%. So it is counted per use:
  one ability, one target, one second. Was it doubled, yes or no? 0.29% of doubled uses fall across two seconds and are counted a little low.
- `X multi attacks Y` with no ability, or from a pet, is the ordinary weapon kind and is not counted.
- **Overturned 2026-12-22 (0.4.1): "Many abilities never double (Gut, Assassinate, Masked Strike)" was wrong.** They do, but without the words "multi attacks":
  **a direct attack writes its double as more plain `hits` lines** in the same second. Gut: 1 line or 2. Assassinate: 2 lines or 4. Quick Strike does both: its cast
  this way, its ticks with "multi attacks".
- Proof: on two days this player's "multi attacks" rate was 47% and 52%, and these abilities doubled 46% and 53% of the time. From the third day on, 98% and 99%.
- **Is one Assassinate really two hits?** Asked by the author (5 hits, but "1 of 1"), checked again on 23 Dec over two weeks: when the target lives on, one use writes 1, 2, 3 or 4 hits 18, 102, 9 and 481 times.
  From 11 to 12 Dec the rate of everything whose double the game marks itself went from 45-49% to 61-79%, and Gut from 29-38% to 70-100%. Read as 2 hits, doubled 4, Assassinate goes from 28-33% to 90-100% with them.
  Read as 1 hit, doubled 2, it would be 95% before and after, and not move. So one cast is 2 hits. Why the game writes two is not known: its text says one. The 5 hits were one doubled cast and one that killed its target with the first hit.
- Census tells the two kinds apart by a full stop: `Inflicts 1 - 2 melee damage on target` is a direct attack, `... on target.` is spell damage.
- How many lines one normal cast has is **not** in Census (Assassinate has one line of text and two hits). So `data/double_hits.tsv` is measured, by
  `tools/find_double_hits.py`: 44 abilities, of an assassin, a ranger, a paladin and some of a guardian. Run it on other logs to add more.
- **Trap:** always two hits is not a double. Massacre lands two on every day alike, and next to somebody who doubles 98% of the time that looks like proof. An ability only
  gets on the list if it follows a rate below 70%. Slam, Decimate, Overpower and others of the guardian have only been seen near 100%, so they are left out until a log shows more.
- A dash means: no use could be judged, or this ability never doubles. A listed ability that did not double shows 0.
- A use in the second its target died does not count, for any ability: the second half may be missing because nobody was left to hit.
- **Known weak spot:** a listed area attack on two enemies with the same name looks doubled when it was not.
- Heals have no such line, so there is no ADC for heals.
- Checked: doubles per player in the Desecratia fight match a separate count (170, 409, 643, 65).

## Against a second parser (2026-12-22)

Its saved totals were compared with ours for 172 fights of 30 s or more that both split the same way.

- **Damage: 901 of 912 player totals are identical**, 8 more within 1%, the largest gap 2.9%. The reason for those 11 is not found yet.
- **Healing: 820 of 870 identical.** 46 of the 48 gaps over 0.1% are one player, a **channeler**, by up to 59%. Likely cause, not proven: 24,065 lines of
  `X reduces the damage from M to P by N`, which we ignored. **Fixed in 0.3**, with everything else in this list: `FIGHT-RULES.md` has the new count.
- Its "multi" count per ability equals our double casts (Gushing Wound 40, Impale 36, Tracing Wound 16 in the Desecratia fight).
- 19 more fights start or end at another moment (often 7 to 14 s) or were not in this log. Not looked into.

## Buffs of the others (2026-12-23, `crates/parser/src/buffs.rs`)

Nothing here is a list written by hand. The names, whom a spell is cast on, how long it lasts and when it can be cast again come from `data/spells.tsv`, the rest from the wording.

- **Death saves** have a wording of their own: `X is protected from death by Redemption!` and `X protects your life with Redemption!`. Only Redemption was ever seen (7 times).
- **Named by the game**: a sentence that ends in `.` or `!`, with no quotes and no links, where the spell stands at the end after "by", or as `The <spell> <verb> <name>`. Malevolent Diatribe has a start and an end that way.
- **Not quite named**: "is buffeted by a Maelstrom" is Maelstrom of Sound, "inspired by the Jester" is Jester's Cap. A long word that only one helpful spell has is enough.
- **Called in the group or raid chat**: a spell's name and a time in the message ("Bladedance AE prevent 32 sec"). The last time in the message counts. A macro calls it also when the cast failed, so this is less sure, and the page says "called in chat".
- The same buff on the same person within 8 s is the same one.
- **Overturned:** the first try took any line with a spell's name for a cast. It counted trades, loot and power lines.
- **By what they do (24 Dec 2026).** `Tank1's Unholy Stampede multi attacks a rat` names a buff that runs, though no line says when it was cast. Taken are the helpful spells of the table for others, 5 s to 10 min long, that cannot be cast again for 30 s or more and longer than they last. What always runs (Breeze, Runic Armor) needs no timer.
  - The name must go on with a verb in small letters, `'s` or a rank: "Chaos Essence" is an item, not the berserker's Chaos.
  - The next cast is one after more silence than the buff is long, or after 6 s of silence once 45% of the recast time has passed, as the game lets nobody bring that below half. With silence alone, a ward that nobody hit was a new cast (13 s apart); with this rule the horses are 59 to 61 s apart and Forceful Channeling 54 to 56.
  - The length is the one that comes again and again, because any fight that ends cuts it short: 30 s for the horses (table 18.9), 79 s for Foretold Prophecy (60), 51 s for Forceful Channeling (60). Fewer than 5 alike: the table's.
  - A buff of the group is named with everybody it works for. So it counts only if somebody in the fight is of a class that can cast it, and that one is taken for the caster.
  - Left out: seen fewer than 3 times, over at once (Lay on Hands, Holy Aid, Bloodletter) or going on and on (Natural Infusion, 14 casts from 0 to 40 s long).
  - Found in 847 fights: 10 buffs, of the shadowknight (104 casts), coercer (145), mystic, defiler, channeler, monk and warden. Of a brigand in 57 fights: nothing. "deceives their target!" (75 times) names no spell.
- **Overturned on 25 Dec 2026 (0.3.0): "only the helpful spells for others" and "seen fewer than 3 times is left out".** The author had grouped with a berserker and saw none of their buffs. Adrenaline was in the log, twice, 39 and 41 s long (table 28), but the table says it is cast on oneself. Now also taken:
  - What people cast **on themselves**. It runs for each of them on its own, and only the one who is named can be the caster.
  - What the table gives to **no class**: spells that come with points spent, and things worn. Whose it is comes from who cast it: one class with 90% of the casts, or two that share 90% with 5 or more each (Totemic Protection: defiler and mystic). Otherwise everybody can have it (Peace of Mind, Xenolith), and nobody is named, because a buff of the group is named with everybody it works for.
  - **Rare ones**, if they lasted 5 s or more. Their length is the table's, or the longest that was seen, and the page says it is not sure. From five times on without a length of its own it is the table's: the longest is then two casts in one (Ether Balance 88 s, the table says 60).
  - The length that comes again and again counts from half of the table's on (before: three quarters), and also where most casts last longer than the table allows. Crusader's Faith lasts 25 s, the table says 16.
  - In the logs of 25 Dec: 67 buffs of 18 classes, before 22 of 12. Of a brigand still nothing. Chaos, the berserker's buff for the group, is not in the log under any wording.
  - Not solved: things worn that work like a buff (Savage Blaze, Ralissk's Insight) stand with the class that wore them.
- Many buffs leave nothing at all. The page says so and does not list them.

## What weakens the enemy (31 Dec 2026, `crates/parser/src/debuffs.rs`)

The log never says that a debuff begins or ends. It has the hits of the spell, and those that tick have their ticks.

- **Which spells**: those for an enemy, 5 s to 10 min long, whose Census text says that they weaken it (230 of 627). A few points more damage without a percent sign do not count: nobody would notice, and it made a debuff of Shadow.
- **A cast or a tick**: ticks come at even steps, the ones of the table or faster, never slower. A hit out of beat, after a silence longer than the beat and 1.5 s, or past its length is a new cast, if 45% of the recast time has passed or it had run out. Without ticks every such hit is a cast.
- **Gone early**: a ticking one that is silent for its beat and 2 s is gone. That also corrects the length, which depends on the quality of the spell (Tracing Wound: 24 to 36 s).
- **One without ticks** cannot be seen to end. Its bar goes by the length in the table.
- A cast on five enemies is one cast.
- **Companions**: `YOUR shadow hits a rat` is the spell Shadow, called in small letters after its name. Learned like buffs by what they do. In one log: Shadow 187 casts, 28 s; Netherlord 35 casts, 36 s.
- Measured in the author's logs: 85 debuffs of about 20 classes. All saved fights are looked through once for this, 2,646 in 4.7 s.
- Replayed one real log through the bars (`how_the_bars_do_in_a_real_log` in `warn.rs`): Tracing Wound up 3,263 s, missing 968 s, 13 times back from missing, each time by a real cast. The first try showed 0 s missing, because the replay forgot the clock; it now fails if nothing is ever missing.
- Saved fights are version 17 (companions), so the logs are read again once.

## Barrage, bulwark and Ready Up (2026-12-23, measured on one assassin's log, 14 days)

- **Barrage**: `X prepares to unleash a barrage of attacks!` and, 5 to 6 s later, `X releases a barrage of attacks!`; damage 6 to 10 s after the warning, as `Barrage: Subtunarian Salvo`. From one warning to the next 40 to 49 s (17 times, 6 bosses).
- **The fighter's counter is a bulwark**: `<name> applies a bulwark to the group.`, once for each member, the fighter first, 1 to 3 s after the warning; `Your bulwark fades.` about 10 s after the warning. It was never seen at any other time.
  With one, 29 of 31 barrages left no damage line. Without one, 9 of 12 did damage, and after one of the other three a bulwark was seen to fade.
- **`Readied Up!`** is only in the log of the player whose it is (711 times). It has no name in front. Never less than 80 s apart but for 11 times; inside a boss fight half come within 84 s, nine in ten within 104 s.
  When it is free at the pull, half come within 11 s. Players say it goes off by itself and is not pressed (forum, 2020); the log cannot tell.
- It resets combat arts: after it Jugular Slice and Fatal Followup come back in 5 to 25 s, which without it take 31 s. Blightshadow Scourge, 69 s, is not reset, so it is not everything.
- **Overturned:** a player's report that a lockout of 120 s keeps every second one from resetting. Those 80 to 89 s after the last one show a reset more often (58%) than any later ones; without a Ready Up the same test gives 15%.

## When a boss takes less damage, measured 2026-12-24 (built in 0.16.0)

The author asked whether it can be seen that a boss is immune. Measured on 417 boss fights of 25 s or more: every hit divided by the usual size of the same ability of the same person in that fight, then the middle value per second.
Scripts: `private/immune/`. At 297 random moments that value stays at 1.0, so what follows is not noise.

- **While a boss winds up a barrage it takes 15 to 20% of the usual damage**, from 1 or 2 s after "readies a barrage!" until it is released at 5 s, and full damage from 7 s on. 55 times in 30 fights.
  Davalk takes almost nothing (up to 84% of the hits "fail to inflict any damage").
- The same for other announced attacks: Chironox "TAKE COVER!" (6 s, 20%, 35 times), Frightfin's leap (6 s, 30%, 15 times), Dreadweave gathering silk (6 s, 17%, 6 times).
- Desecratia D'Ryil, from "Take my pain, through a bond of blood." to "Ahh, the pain returns!": about a third, then more than usual for some seconds.
- 200 drops of 5 s or more after the pull; 153 had a line by the boss or on the screen at their start. The others (Makoo the Mad most of all) can only be noticed from the hits themselves.
- "X slash Lythriss, but Lythriss is invulnerable." exists, 5 times, in one fight. The word "immune" is only written for control effects.
- What it costs: about 12% of the author's own damage in the fights that have such moments. An estimate: the usual hit minus what landed.
- Effects on people: of 107 that were cured three times or more in boss fights, 81 also hit or drain and are seen while they last; 26 are only seen when somebody cures them (Attention, Greedy Grip, Tagged for Slaughter).
- Texts of a boss's own buffs and of effects on people are neither in the log nor in Census (none of the usual boss attacks is in its 167,325 spells) nor in the data the game gives its own windows by name.

**Can it be learned with no boss name in the code? Tried on the same 417 fights**
- Rule: a line counts as an announcement once it was seen at least 3 times and at least 80% of those times hits fell below 45% of the 5 seconds before, within 4 s and for 3 s or more. Learned only from earlier fights and tried on the next one, it was right 260 of 271 times. The count holds each line twice, once for its boss and once for any boss.
- Times from the line until hits are normal again: barrage 7 s, Smack Down, leap and shockwave 8 s. Rifki's lines are followed by 8 to 31 s, so they get a range.
- **Makoo cannot be hurt from the pull until "No hoarders left, means it's all mine!"** Every hit does nothing until then, in 5 of 5 fights, 27 to 122 s long.
- Not announced: "every hit does nothing for 5 seconds" called 6 shields in 417 fights, none of them over within a second. After 3 seconds it called 32, and 19 of those were over a second later. "Hits are small" without a line is no use: 73 of 110 calls were over within 3 seconds.
- Wrong turn: measured only against the same fight, Makoo was never found, because no hit had landed yet to compare with. The usual size has to come from earlier fights too.

**As built in 0.16.0** (`crates/parser/src/shield.rs`; look with `target/ex/release/examples/shields <log> all`)
- A fight keeps how big hits were in each second (`felt`), and what everybody's own hits lost in seconds in which they were small (`lost`). Which seconds were a shield is worked out later, with what all fights teach.
- The usual size of a hit is the middle one of the same person, ability and kind of swing, first of the whole fight and then again without the seconds in which hits were small. With the first alone, a shield made its own cost
  look small: 49T instead of 88T on Rohden Aug (21 Dec). That fight was counted a second time straight from the log: 88T and 66 hits, the app says 89T and 66.
- Pets count for finding a shield, because without them there are too few hits in a second, but not as "your hits".
- A line is learned with the same numbers as above, from the newest 30 times. Lines that come together are one. If nearly all lasted within 2 seconds of the same time it is counted down, otherwise it is over at a line that nearly
  always ends it, or when hits are normal in 2 seconds, or 2 seconds after the longest one ever if hits are not small then.
- **Found by itself in the author's log: 14.** Barrage of any boss, Chironox, Davalk ("digs deep!"), Desecratia D'Ryil (13 s, 8%, ended by "Ahh, the pain returns!"), Draveth ("BAT!" to "VAMPIRE!"), Dreadweave, Frightfin, Horrorhusk (2), Rifki (3),
  and from the pull Makoo and Chenoshk. The scripts had not found Desecratia's: they looked for one length.
- From the pull: hits do nothing from the first one on, in 3 fights and 80% of those that can tell. A fight in which nobody touched the boss before the line that ends it says nothing.
- **Heard live in every fight, knowing only the fights before it: 165 calls.** 123 with a shield, 8 with none, and 34 in which too few hits landed to tell, or in which it was short. The end was called within 1 second of the real one 77 times
  in 118, within 3 seconds 102 times, more than 3 too soon 5 times. Three of the 8 were about another boss of the same fight.
- Limit: if a boss is shielded for more than half of all hits of a fight, the small ones look usual, and that fight shows none.
