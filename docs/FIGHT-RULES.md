# When a fight starts and ends, and what DPS means: built 2026-12-22, version 0.3, checked against ACT in 0.3.1

> **Overturned on 2026-12-22 by running ACT itself, see "Against ACT" below:**
> - "Starts on a hit, a miss, a hit that does nothing" was incomplete. **Taunts, other hate changes and power drains start a fight too**, in ACT and in a second parser we compared with.
> - ACT's 6 seconds and its rule to end on changing zone are no longer hearsay: both are in its own settings and plugin source.
> - "Damage taken" used to be what got through the wards. It is now the full hit, as in ACT.
> - The counts against the second parser in the table are those of 0.3. With 0.3.1, over 199 fights: times 190 same and 9 known, damage 989 and 13, healing 896 and 62.

## Against ACT (3.8.5.288, English plugin 1.4.2.30)

ACT was run on a copy of one 13-day log, 247 MB, and its own numbers were written out by a small add-on (`tools/ActDump.cs`). Only fights of 30 s or more were compared:
446 in ACT, of which 442 are also ours.
`python -I tools/compare_act.py <ACT's fights> <the same log>` prints PASS or FAIL. Version 0.3 fails it.

| | Same | Known reason |
|---|---|---|
| Start and end, to the second | 418 | 18: ACT stops at our side's last blow, we stop at anyone's (a boss still hitting the group). 6: ACT goes on while strangers fight nearby |
| Damage per person | 1,505 | 12: `Bob hits  for ...`, a mob that had just vanished. ACT cannot read the line, we count it |
| Damage per ability | 33,472 | 13: the same lines. Hits, crits and biggest hit are the same in all of them |
| Healing per person | 1,394 | 123: a ward or heal written just before the first blow, which we count |
| Healing received | 1,398 | 119: the same |
| Damage taken | 1,106 | 411: see below |
| Cures | 1,509 | 8: ACT also counts taking a buff off a mob |
| Deaths | 1,517 | 0 |

The other 4 ACT fights are strangers' fights in which we did no damage. The name of the fight differs in 12: ours prefers a named mob.

**Damage taken.** The log writes a ward first and the hit after it, less what the ward took. Both programs add the ward back. The 411 differ because of details in ACT:
it remembers a ward for one person at a time, so two people warded in the same second lose one; it cannot read `YOU are hit for 5 falling damage`; and with a ward and an
interception on one hit it counts only the ward. For all 411 both numbers were worked out again from the raw log by each program's own rule, and both came out.
This is a second reading of the log by a script of ours, so it is weaker evidence than the rows where the two programs simply agree.

**Found by this and fixed in 0.3.1**
- Taunts and power drains start and lengthen a fight.
- Hits count in full, wards and interceptions included. The details window shows the share that was absorbed.
- A ward also absorbs power drains, in the same words. That part is not damage.
- `YOUR Aura relieves YOU of Doom` is a cure. Only the form `relieves Doom from Bob` was read before; 88 of 3,265 lines were missed.
- A ward stays with its hit even when the person is only recognised as ours later (`Tracker::pair`). The first version of the full-hit rule got this wrong.

## Results of version 0.3

**Everything in the plan below is built.** The measurements and the "Ours today" column describe version 0.2, before it. What came out:

- All fights of 30 s or more that the second parser saved (194 at the time) agree with ours, or differ for a known reason. Version 0.2 fails the same check.

| | Same to the last digit | Known reason |
|---|---|---|
| Start and end | 185 | 9: strangers nearby, which the second parser counts |
| Damage per person | 964 | 13: `Bob hits  for 5.0T ...`, a hit on a mob that had just vanished, so the name is empty. Theirs drops it, ours counts it |
| Healing per person | 871 | 62: a ward or heal written in the same second but just before the first blow (61), or in the very last quiet second (1). Ours counts both |

- **Channeler, corrected from the plan:** interceptions are healing, but `X's Focus repairs X` is not. It mends the channeler's own pet; ACT's pattern only
  accepts "heals". Focus damage a channeler takes belongs to the pet too and no longer counts as damage taken.
- **Found on the way:** if people became known to be ours only after a short fight had closed, one fight came out as two or three pieces. A new fight now
  joins onto the pieces before it, and `fight::keep` drops those from the list.
- **How it looks back:** lines between people we cannot place are kept for 3 minutes (`Tracker::stray`) and looked at again whenever someone turns out to be ours.
- **Remembered across zones:** group members, and one-word names that healed or were healed by one of us. Forgotten when they leave the group.
- Late mark: first action later than 10 s and 10% of the fight. About one person in six in boss fights, more than half of those mercenaries and pets.
- Heals in the quiet seconds after the last blow still count as healing, as in both other programs. The time does not.

## The rules of the three programs

| | ACT | The second parser | Ours today |
|---|---|---|---|
| Starts on | a hit, a miss, a hit that does nothing, a taunt or other hate change, or a power drain, by anyone (its EQ2 plugin's source, and measured) | the same (measured) | the same lines, but only if someone known to be on our side is in it |
| Healing and wards | recorded, never start a fight | never start it or keep it going (measured) | the same |
| Ends after | 6 s, or changing zone (its settings and source) | 6 s | 6 s, or changing zone |
| Quiet seconds at the end | not counted: last action minus first action | not counted (measured) | not counted |
| Damage with no attacker (falling) | recorded only if a fight is already running | does not start one (measured) | **starts and lengthens fights: wrong** |
| Main DPS | EncDPS: damage / whole fight | EncDPS, the same | the same |
| Second DPS | "DPS": damage / own time, first to last action | "DPS", the same, and "Active %" | none |

Neither program has a special rule for joining late, as far as their pages say.
The second parser also has an option, off at first: end 2 s after every enemy is dead.

## Measured on 308 boss fights of 30 s or more (`private/rules.py`)

- 296 already have the right start and end. **12 are wrong, 6 of them by more than 5% of DPS**, the worst by 24%.
- Cause 1, starts 7 to 14 s late: after changing zone the meter forgets who is in the group. If the tank pulls before anyone heals or is healed by
  you, those first seconds are missed. The damage in them is missed too.
- Cause 2, starts early or ends late: falling damage counted as fighting.
- Nobody joined the group during a boss fight in this log, so that case can only be tested with made-up lines.
- In 161 of 976 cases a person first acted after more than 10% of the fight had passed; pets with their own name are among them.

## Plan

1. **Start.** First hit, miss or hit that does nothing, with one of us in it. Remember the group across zones. When someone turns out to be on our side, go
   back and count what they did since this fight began. Strangers fighting nearby still do not count: in open zones that is better than both others.
2. **End.** 6 s after the last such line, or on changing zone. *Except when the game itself stopped (0.11.3):* 6 to 30 s without one line of any kind, straight after a busy log (40 lines in 3 s), and then an enemy
   that was there before and had not died. Then the fight goes on and those seconds count. Seen twice on Tzarveth, 23 Dec: nothing for 7 s, then 2,082 lines in one second. ACT makes three fights of it (47, 11 and 51 s), we make
   one (124 s). **Trap:** without "busy", two pulls of somebody playing alone were glued together, because their log is that quiet anyway. The quiet seconds are not counted. Falling neither starts nor lengthens a fight.
3. **DPS on the overlay stays damage / whole fight.** Same as ACT, so numbers can be compared, and the % adds up to 100.
4. **Late joiners.** A small mark beside the name when someone's first action came more than 10 s and more than 10% into the fight. The details window shows
   "Joined at 2:00" and a second number, **DPS since joining** = damage / (fight end - first action).
   *Different from ACT on purpose:* ACT divides by first to last action, so dying or stopping early raises the number. Real case: a 36 s fight, first action
   at 27 s, last at 33 s: whole fight 1.02T, ACT's way 6.12T, since joining 4.08T.
   If you yourself arrive late, what happened before is not in your log. No program can show it.
5. **Channeler healing.** Count `X reduces the damage from M to P by N` as healing by X, then compare again.
6. **The 11 damage totals** that differ slightly from the second parser: find the reason.
7. **Checks that must stay.** A test with made-up lines for each rule above, and one command comparing starts, ends, damage and healing with the second parser's
   saved fights. Then one fight against ACT itself, if the author has it.

Later idea, not in this plan: a boss-only clock, from the first hit on the boss to its death, for fights where trash was pulled along.
