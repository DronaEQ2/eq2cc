# Part 2: boss timers, warnings, buffs and triggers

**Step 1 (big text, voice, bells, Warnings tab) is built, version 0.14.0, 23 Dec 2026: read "Step 1 as built" at the end.** **The triggers page with timer bars, Class and sharing is built too, version 0.15.0, same day: "The triggers page as built" at the end.** What is still only a drawing is listed there.

Designed and mocked up before the first build was done. Like Deadly Boss Mods, but the meter learns the bosses by itself.

> **Overturned on 23 Dec 2026, read the section "Proposals of 23 Dec" first:**
> - "Buffs are taught once ... pick the spell; icon and duration come from the spell list": the *name* still cannot be found, but the *length* can, from the log alone.
> - "These two are the only pairs found so far": Frightfin's fin warning is a third, with a window of 13 to 18 s instead of one number.
> - Timers that say "about": they should show a window, earliest to latest.
> - "Importing ACT triggers: format not studied yet": studied, see below.
> - "These two are the only pairs found so far" and "11 have a timer that passes": far more were found once a message and the attack after it were matched over all fights, see "Step 1 as built".
> - "how old fights stop counting is still open": solved, same place.

## Screens

| Picture in `mockups/` | Shows |
|---|---|
| `14_part2_timer_styles.png` | Timer styles. **Bars**, accepted 22 Dec 2026. Rings and lane rejected |
| `15_part2_in_game.png` | Bars and the big warning over the game |
| `16_part2_boss_setup.png` | Per boss: timer, big warning, voice and words for each ability |
| `17_part2_triggers_buffs.png` | Making a trigger from a past log line, and the buff list |
| `18_part2_learn_pick_remember.png` | The whole flow: learn, pick, remember |

The author's idea, 22 Dec: the app studies mob behaviour by itself, people choose from a list, and the app remembers.

## What the log allows

**(Measured with `prototype/boss_learn.py` on Scout1's whole log, 360 fights of 30 s or more)**
- Bosses announce big attacks in coloured lines (`\#RRGGBB` then text): 165 different lines (some are not about bosses), in 24 zones.
- *Exact timers*: a message, then the hit a fixed time later. Chironox "TAKE COVER!" to Spirebell Smack Down is 6 s: 23 of 24 within 1 s.
  Dreadweave's shockwave is 6 s, 3 of 3. **These two are the only pairs found so far.**
- *Repeat timers*, each fight predicted only from the other fights: within 3 s for 100% of Agni Orrin's Formed Tools and Ankou's Tantrum,
  80% of Desecratia's Focused Terror; but useless for Chironox's Stinging Lace. So a timer is offered only if it passes this test, and says "about".
- Samples are small (often 4 to 10 repeats). Solo and Heroic must be learned separately.
- *Buffs*: most lines are nameless ("You feel drained!"). Followable: buffs whose fade line names them (Carrion Warding; "Your runic armor dissipates",
  taken to be Runic Armor), group chat macros (Tank1's Unyielding Will, 3 min 30), and Cure Curse (Healer1 never under 65 s apart).
- Trap: a first version of the test demanded every pair agree and reported no exact timers at all; one odd case in 24 had hidden them.

**Part 1 must leave room for this:** keep the coloured lines, and the time of every enemy ability, in the saved fights. Then part 2 can learn from
every fight recorded since day one.

## How warnings and buffs get set up (proposed 2026-12-22, `mockups/18_part2_learn_pick_remember.png`)

1. **Bosses are learned.** After a fight the meter lists that boss's abilities and messages, with timers only where the test passes. The player ticks what
   they want. Choices are saved per boss and used from then on. Also available for every boss in imported logs.
   Measured on Scout1's log: 76 bosses fought twice or more and killed (Solo and Heroic apart): 76 have named abilities, 46 have messages in their fights,
   11 have a timer that passes. So most bosses get "warn when it happens", and only some get a countdown.
2. **Buffs are taught once.** Automatic naming was tested and fails: of 32 common nameless lines, none could be tied to one of Scout1's own damage or heal
   abilities (best was 61%, against 33% by chance). So: cast it, click the line that appeared, pick the spell; icon and duration come from the spell list.
   A buff that writes no line cannot be followed this way. A macro that says it in group chat can, as Tank1 does for Unyielding Will.
3. **Remembered and shareable.** Saved in the app, can be sent to the group. A starter list learned from Scout1's log could ship with the app.

## Still open

- Importing ACT triggers: wanted; the format is in "Proposals of 23 Dec".
- Whether a starter list made from Scout1's log ships with the app.

## A boss worked out from the log alone: Desecratia D'Ryil, heroic (22 Dec)

One wipe (12:31) against three kills (2:34, 7:30, 4:32). Scripts: `private/act/desec*.py`. This is what boss timers and a wipe report could learn by themselves.

| What the boss says | What follows | Measured |
|---|---|---|
| "Come, my children." | two "D'Ryil destroyers" | every 25 to 30 s |
| "Take my pain, through a bond of blood." | the boss takes about a tenth of the damage (a quarter in one kill) | the same ability before and after, 66 to 102 abilities in each fight |
| "Ahh, the pain returns!" | full damage again. One dead destroyer is enough, even with others alive | damage with one alive is the same as with none |
| "Join our immortal curse." | the curse "Tagged for Slaughter", every 65 s | 22 were cured and nobody died of it. The 2 missed before the group gave up: a death exactly 10 s later |

- Every one of those deaths healed the boss for 75.6T, 3% of about 2.5Q (all three kills took that much damage). A death to a destroyer did not.
- In the wipe destroyers lived about 110 s, in the kills 18 to 30 s. Up to 29 were alive, in the kills never more than about 4. They also drain power, 322B from the tank against 14B in the next kill.
- **The last deaths of a wipe are often not the reason.** Six of eight came after the group had decided to give up. A report that starts at the end points at the wrong moment.
- A destroyer costs about 70T, so two in 28 s need about 5T DPS on them alone.

## Proposals of 23 Dec 2026 (step 1 of them is built)

**Picked by the author on 23 Dec: layout A**, timers in a window of their own (picture 56). B and C are not to be built. Step 1 approved and built the same day.

| Picture in `mockups/` (drawn by `part15.py`) | Shows |
|---|---|
| `56_timers_A_two_windows.png` | **A, picked**: big text in the middle and one window with boss timers above, buffs below |
| `57_timers_B_in_the_meter.png` | B: the same timers under the meter's rows. Nothing to place, but the meter changes height in the fight |
| `58_timers_C_three_places.png` | C: boss bars, buffs as icons by the character, big text. Most to set up |
| `59_warn_from_the_story.png` | A bell on every line of the Story tab: click it to be warned next time |
| `60_warnings_of_a_boss.png` | A fourth tab, Warnings: everything the boss does and says, with switches |
| `61_buffs_own_share.png` | Learned buffs, a warning of one's own, and ACT text in and out |
| `62_the_big_text.png` | The big text when the time is exact, a range, or not known |

**The big text always has four parts** (accepted in picture 15, 22 Dec; the first drawings of 56 to 58 had lost them and the author caught it):
the ability's icon with the skull badge, a short order in capitals ("GET BACK"), the countdown in white, and the ability's name below.
- Exact time: counts down to the hit. Range: counts down to the earliest moment, then "NOW". No time known: no number at all.
- The order is the player's own words, typed in the Warnings tab. A message with no known ability gets a "!" instead of an icon.
- Bars stand on their own dark ground, and boss bars carry the skull badge too.

### What the other three do

- **ACT**: everything by hand. A trigger is a regular expression with a sound or a spoken text, and may start a named timer. A timer has a length, a warning time, a
  colour, "only me" and so on. Shared by pasting `<Trigger R= SD= ST= CR= C= T= TN= Ta= />` and `<Spell N= T= WV= RV= ... />` in chat. Nearly every shared EQ2 trigger is in this format.
- **A newer parser**: the most complete. Triggers in plain words, tried against past fights; an inbox for shared ones; guides per boss in a timeline language; it can
  find a boss's cycles from past pulls. Powerful, but a lot to learn.
- **EQ2Parser** (MIT): ACT's format, a ready-made pack from EQ2Lexicon, and callouts for control effects on the group that need no setup.
- **Taken over**: ACT's format in and out, trying a trigger on past fights, the inbox, no sound twice in a row.
  **Left out on purpose**: a timeline language, rings, and cooldowns of one's own abilities (damage over time and resets make them unreliable in the log, and the hotbar shows them).

### Measured on Scout1's log, up to 23 Dec

- 163 heroic boss fights of 30 s or more, 42 bosses: 97 fights have a boss message, usually one. The median fight is 74 s. So "warn when it happens" is the core and countdowns are the extra.
- Timers, each fight knowing only the fights before it, offered after 4 repeats when the window is narrow: the next one came inside the window 51 of 64 times, 8 early and 5 late.
  13 abilities or messages of 9 bosses earn one. Offered after 2 repeats: 79 of 106, for 16 bosses.
- Frightfin's fin: warned 7 times, and Scout1 died of it 4 times, 13 to 18 s after the warning. No mistake is easier to prevent.
- Its stare came back 9 times over four fights, always 35 to 38 s after the last one. That range is made from those same 9, so it is not a success rate.
- Buff lengths from a start line and an end line on the same person, learned on half the data and tried on the other half, within 1 s: "You feel drained" 18 s (84%), Cannibalize
  Thoughts' exhaustion 24 s (87%), group in golden light 33 s (73%), group more mobile 33 s (93%), synergy 25 s (100%), chlorophyll 8 s (72%). About ten are real;
  the rest were false pairs, so they are offered in a list and never switched on by themselves.
- A buff that writes no line still cannot be followed. The game's own buff window already counts down one's own buffs, so only chosen ones belong in the meter.

### Rules for building it

- Nothing is hard-coded: bosses, times and buffs come from the player's own fights. Solo and heroic stay apart, and old fights must stop counting when a patch changes a boss (how is still open).
- Warnings about the player ("at <name>'s location") fire only for the player, unless asked otherwise.
- Order, each step usable and tried in the game before the next:
  1. Big text, voice, the bells on the Story and the Warnings tab. The text sits in a window of its own that lets clicks through to the game; it is moved in an "Arrange" mode with a sample in it.
  2. The timer window.
  3. Buffs.
  4. A warning of one's own, and ACT text in and out.
- **Measure first in step 1: how late the game writes its log.** A 6 s countdown is worth little if the line arrives 3 s late. Every line carries its own time, so a countdown must
  run from that time and not from when the line was read. Tried on 23 Dec by comparing the two, but the game was not running, so this is still unknown.

## Step 1 as built (0.14.0, 23 Dec 2026)

| Where | What |
|---|---|
| `crates/parser/src/boss.rs` | Learns a boss from its saved fights, and listens for what was chosen. `Lesson` (one fight), `rows` (what is known), `Watch` (live) |
| `app/src-tauri/src/warn.rs` | Choices, the texts to show, the window, the delay of the log |
| `app/src-tauri/src/voice.rs` | The Windows voice (the player's default one), on its own thread |
| `app/ui/src/warnings.ts`, `warning.ts` | Tab, bells and card; the big text itself |
| `crates/parser/examples/bosses.rs` | `bosses <log> [boss or all] [test]`: every boss's rows, and countdowns tried on later fights |

### How it learns

- A lesson is one boss fight: what was said, what hit, who died, second by second. Kept in the saved fights folder (`learned.gz`), made again from the fights if missing.
- After a message, the first attack that always follows within 25 s becomes its countdown. It needs 3 cases and must not be explained by chance (under 2%).
- **Two things that each repeat by themselves can keep step by chance** (Desecratia's lines and Focused Terror). If the attack repeats anyway, only whole fights count as proof. This took wrong countdowns from 29 to 4.
- **Patches:** only the 14 newest fights count, and if old and new fights each agree but with different times, the new ones win. No list of patches is needed.
- Labels: *Exact* (narrow), *Range*, *Message only*, *No pattern*. Nothing is offered as a countdown unless it was learned.

### Rules when it warns

- Countdowns run from the time stamped in the line, to the **earliest** moment, then NOW until the latest. A second too early is better than too late.
- One text for one attack: if a message and its attack are both chosen, or a better time comes later, there is still one. At most three texts.
- What comes again is announced 5 s ahead. Lines older than 10 s never warn (the log was only just opened).
- A message about somebody warns only when it is the player, unless "Also when it is not you" is on. Then the voice adds the name.
- Choices are kept by boss and place, solo and heroic apart, for all characters, in `warnings.json` (now `triggers.json`, beside the exe). "Reset all settings" does not touch it. A file that cannot be read is put aside, never overwritten.
- The details window takes the keyboard only while words are typed, and gives it back to the window that had it.

### Measured

- Countdowns on Scout1's whole log, each fight knowing only earlier ones. After a message: 141 in time, 4 early, 4 late, 18 did not come. Comes again: 272 in time, 53 early, 35 late. So the first kind can be trusted, the second is a hint.
- New exact ones: Frightfin's Guardian leap, then Pilbippi Pounce 6 s later (12 of 12 in 4 heroic fights); "stares down", then Terrorizing Stare 6 to 7 s; Dreadweave's "Get back", 6 to 7 s.
- Two heroic fights played at real speed into the app, with lessons cut off before them: all countdowns shown on time, text on screen 0.1 to 0.2 s after the line was written.
- **Not measured yet: how late the real game writes its log.** The meter measures it in every fight: Settings, Warnings, and `log-delay.json` in "Settings". In six old logs the last line was written 0.03 to 0.99 s after its own second.
- Not tried yet: over the real game, in full screen, and with sound (the tests run silent).

### Trap

- A test copy that had already saved the fight it is shown has learned from it. Cut the log before that fight first (`private/fair.py`, `private/live.sh`).

## One place for everything that is switched on (23 Dec 2026: A was picked, then **open again**, see the last section; not built)

The author's question: later nobody remembers what was switched on, and most of it belongs to one zone. Pictures from `mockups/part16.py`:

| Picture | Shows |
|---|---|
| `63_my_warnings_A_one_list.png` | **A, recommended**: one list by zone, the zone one is in on top. Solo and Heroic are two buttons on the same line |
| `64_my_warnings_B_zones_left.png` | B: zones on the left, one zone at a time |
| `65_my_warnings_C_cards.png` | C: a card for each boss, the rest after a click |
| `66_the_bell_on_the_meter.png` | A bell with the number that is ready in this zone; an outline if none; a dot if some are set only for the other version |
| `67_solo_and_heroic.png` | "In Solo too" on the card of a warning |

- Today a warning set for Solo is silent in Heroic, and nothing says so. In the saved fights of 23 Dec 44 of 73 bosses appear in more than one version of a zone, nearly always solo and heroic.
- Words and switches are copied to the other version; times are always learned apart (Frightfin's fin: 13 to 18 s in heroic, no time in solo yet).
- Later timers, buffs and one's own warnings go into the same list, with a group "Everywhere" for what belongs to no zone.

**The author picked A on 23 Dec and asked for three things** (`mockups/part17.py`: `68_my_warnings_A_folding.png`, `69_any_boss.png`):

1. **Untold and raids.** Untold (harder than heroic) and raids (24 people) have bosses of their own, raids also zone names of their own. So nothing may assume just Solo and Heroic: the version is whatever
   the zone's name has in brackets, and the button for the other version only shows where the same boss says the same thing there. Seen in the logs so far: `[Solo]`, `[Heroic]`, `[Untold Heroic]`,
   `[Signature]`, `[Tradeskill]`, and names without brackets. **No log has an Untold boss fight or a raid yet**, so both are untested.
2. **Any boss.** What several bosses do gets one switch for every zone, also for bosses never fought. Found by the meter, not a list: the same words with the boss's name taken out, at 3 bosses or more.
   A boss's own setting goes before the general one, so nothing warns twice.
   Barrage, measured over four people's logs (`private/barrage.py`): announced 43 times by 7 bosses in 5 zones; released 5 s (34) or 6 s (4) later, 5 without a release; again after 40 to 49 s (17 times).
   Learned from all bosses together, because one boss alone has too few. The hit "Barrage: Subtunarian Salvo" was in the log after only 11 of the 43, so count to the release and not to the hit.
   Others by number of bosses, of 57: Defensive Breach 47, Crushing Strata 25, Vacant Plague 17, Tantrum 4.
   Trap: the game writes the name plainly in one line and as `\aNPC 123 Name:Name\/a` in the next.
3. **Zones fold.** The zone one is in opens by itself and the others close; one opened by hand stays open until the next zone.

## How the others file triggers and timers (looked up 23 Dec 2026, in the programs themselves)

The author was not happy with page A and does not know yet what to choose, so **the choice of A is open again**. Picture: `mockups/70_how_the_others_group.png` (`part18.py`, own drawing).
Sources: ACT's own types and page texts (`private/act/triggers.ps1`, `strings.py`), the newer parser's help pages, EQ2Parser's source on GitHub.

- **ACT**: one level, a free "category". Triggers and timers in two windows, tied together by the timer's name. "Restrict to Category Zone" makes the category's name the zone it works in.
  Trigger: pattern, category, on/off, only in that zone, sound (none, beep, file, voice), start a timer, own results tab. Timer: length, warning at, remove at, category, only that zone or mob, only me, no restart
  while running, adjustable by recast changes, bar or dial, window A or B, colour, tooltip, sound at start and at warning.
- **The newer parser**: guides that always run, per zone, per class, imported, shared. A zone's guide gets a part per boss and version by itself after a fight; Untold gets a guide of its own. What works here comes first
  with a green dot, the rest is folded. Trigger and timer are one thing. Fires on a log line, a boss emote, raid or group chat, an ability used or hitting (by me or anybody). Say, show, sound, timer, notes.
- **EQ2Parser**: zone, boss, trigger; the same tree again for timers on a second page. ACT's fields plus a pause between sounds, damage type and control effect on the bar, and a ready-made pack from EQ2 Lexicon that
  can only be switched on or off. Counts "2/3 on" at each group, drag to move, a list of what fired last. "8 players stunned" is called out with no setup.
- None of the three shows a learned list to tick from. The newer parser comes closest: it drafts a boss's timeline from saved pulls, as text to edit.

## The triggers page (23 Dec 2026)

The author asked for it: **triggers and timers are one thing**. `mockups/part19.py` draws 71 to 74 (1: a trigger picked, 2: a boss picked, 3: more options, 4: a new one).
- Left: search, **+ New**, then General (Barrage), Class, Zones (the one you are in first and open, the others folded with "1 on"; Untold and later raids are zones of their own), From others. Under a zone its bosses, under a boss
  only what is switched on, with a green dot. Right: whatever is clicked.
- A trigger: one plain sentence, then When, Show, Say, Timer, Where, each with a switch. Sound, colour, warn again, comes again, only for me and a note stay folded under More options. The preview shows the big text and the bar.
- A boss: the learned list, one switch a line. This would take the place of the Warnings tab's rows of buttons, so there is one place to choose.
- New: group or raid chat, an ability, a line of the log, by hand; tried on past fights while typing. The example in the picture is a line the group really types, with its seconds in it. A number in the message can be the timer's length.
- Would be built first: list, boss page, trigger form, General, timer window. Buffs of the class, sharing and ACT text come later (drawn dimmed).

### Second round: Class and sharing (23 Dec 2026, the author's changes; mocked up, then built)

He wants "General" and "Class" as the names, buffs that others cast on you, things that happen to other classes (a death save on the tank, above all when you play a healer), and sharing. `mockups/part20.py` draws 75 to 78.

**In other parsers a class guide is something else**: it holds your own triggers and runs only while *you* play that class. Here Class is sorted by **who casts it**, the people in the group now first. "When I play" on the trigger does the other job.

**What the log knows about buffs from others** (measured in the four real logs with `private/buffs.py`, `buffs2.py`, `calls.py`, `pairs.py`):
- Some are written by the game with their name. "X is protected from death by Redemption!" and "X protects your life with Redemption!": 7 times. Malevolent Diatribe has a start and an end line, 148 starts by one mercenary; the usual length is 30 s, as Census says. Only Redemption was seen saving anybody; that other death saves use the same words is a guess.
- Some have a line of their own that does not name the spell: "You feel inspired by the Jester.", 9 times.
- Many leave nothing, but players call them in group chat with the time in the message: about 300 such calls in one log (tank saves, area protection, bard songs). Some calls come from a macro even when the cast fails, so a call is not proof.
- Census has class, length, recast and target (one person or the group) for 92 class buffs on others, level 90 and up; 29 of those names appear somewhere in that log. So the list is made from Census and the log, nothing typed in by hand, and shows only what was seen.
- The tank is whoever in the group is of a fighter class; two fighters means both. Not built or tested.

**On the trigger**: "On whom" (me, tank, healers, anybody, one name) and "When I play" (any class, healers, one class).

**Sharing**: one trigger goes through game chat in ACT's own words, one line for the trigger and one for its timer, both below the 256 characters ACT names for a pasted line. More than one goes as a small file or as text for Discord. ACT puts a file into the EQ2 folder for long shares; we do not, because we never write there.
**Getting**: seen in the chat of the log, shown under From others with a plain sentence, does nothing before Add. Already there: keep mine or use theirs. Always add or never add from a name. It is only ever words and numbers: no sound files, no programs, and a pattern that is too slow is refused.

## The triggers page as built (0.15.0, 23 Dec 2026)

Pictures 71 to 78 are what it should look like, and does. A trigger is one thing with one switch, whatever it listens for.

| Part | Where | What it does |
|---|---|---|
| What a trigger is, and hearing it | `crates/parser/src/trigger.rs` | boss (`Cue`), group chat, any line, an ability, by hand, a death save, a buff. Patterns run in the regex crate, which cannot be made to hang |
| Buffs and saves in the log | `crates/parser/src/buffs.rs` | `LOG-RULES.md`, "Buffs of the others" |
| What any boss does | `boss::general` | seen with at least three different bosses. The name of the boss is replaced, so "Barrage" is one line |
| Showing, saying, timer bars | `app/src-tauri/src/warn.rs` | windows `warning` and `timers`. A running timer survives a change of the list |
| The page | `triggers.rs`, `ui/src/triggers.ts` | opened by the bell on the meter, the tray, Settings, and any line of the Warnings tab |
| The list at the left | `tree` in `ui/src/triggers.ts` | since 24 Dec 2026, see below. `mockups/part24.py` draws 98 to 100 |

**The list, changed on 24 Dec 2026.** "What many bosses do" with Ready Up below it read as if a boss did that, and 24 zones made it long.

- Five headings that fold, stay in sight while scrolling and tell how many are on: You are here, General, Class, Zones, From others. Which are folded is remembered. In a zone with bosses, that zone comes first and open, and General and Class are folded.
- General: **Any boss** (what was found with many bosses, and Shielded). What the player made for everywhere stands apart, under Everywhere. The app tells them apart by what a trigger listens for.
- Class: **Any class** (`"class": ""`) holds what is not a boss's doing and belongs to no single class. Ready Up is in the logs of three characters of different classes, a bulwark comes from whichever fighter is there.
- Zones: buttons for All, Overland, Solo, Heroic, and whatever else stands in brackets behind a zone's name. More than one can be pressed. The versions of a zone stand next to each other, so a part of the name finds Solo and Heroic together.
  Hiding must not look like losing: "Also in Heroic, 5 on" stands below, and a click adds that kind.
- "Overland" is every zone without brackets, so also cities. **How a raid zone is called is not known**: no log has one. If it has no brackets, it will be under Overland.
- "Only what is on" shows just that, whatever buttons are pressed, and has folds of its own.
| Sharing | `crates/parser/src/share.rs`, `app/src-tauri/src/share.rs` | ACT's words for the chat, our own for files and Discord, and what waits |

- **Kept in** `triggers.json` beside the exe, and `shared.json` in "Settings". (Until 24 Dec both were in the user's app data folder, and the choices of 0.14 were taken over from `warnings.json`. Both are gone.)
- **`triggers.json` can be given away as it is.** Each trigger holds `learned`: what the owner's fights say about its time. It is written after every fight and only used while one's own fights say nothing. Without it a friend had the words
  but no countdown before the first fights. Shields are not in it: HOLD needs one's own fights. Opened or dragged in on the Triggers page, the same file goes to the inbox: only what is switched on, without names of people.
- **A learned time is never written into the trigger.** It is looked up in the saved fights each time, so it gets better by itself. Only a time the player typed is kept.
- **General steps back**: if a boss has its own trigger for the same thing, the general one is quiet for that boss.
- **Several voices**: Windows lets normal voices of different programs wait for each other. With two copies talking, a call came 4 s late. The meter now speaks over other programs (`SPVPRI_OVER`); after that every call took 1.4 to 3 s, with both still talking.
- **Chat lines** are what ACT writes itself, found by calling the code of a private copy (`\\` becomes `&#92;&#92;`, `\s` becomes `&#92;s`, `#` becomes `&#35;`). ACT's own zone switch stays off, because EQ2 puts a number behind the zone's name when there are several. A time between two is written in front of the note ("13-18 s"), as ACT has no place for it.
- An attack that is known by the message before it is shared **as that message**. Who gets it may never have met the boss.
- **What comes in** is tried against what the bosses of that zone do. If it means exactly one of those, it becomes that; otherwise it stays a pattern for a line of the log. A pattern that only .NET knows (looking back or ahead) is shown with the reason and cannot be added.
- Sounds are only five of Windows. A trigger that names a file on somebody's PC gets the plain "Ding" instead.

**Measured**
- 650 things that 13 days of bosses did: 636 are in the log again, all 636 are heard by their own shared pattern, longest line 250 characters. ACT's own code read all 636 and heard the right line each time; 81 also hear another boss's, because those bosses do the same (`tools/check_act_share.ps1`).
- Four stretches of a real log at real speed: text and bars right in all, a buff that is cast again starts its bar over, "Redemption again" counts from 10:00.
- The page builds in 9 ms, looking through the last 48 MB of the log takes 81 ms.

**Not proven**
- Pasting a shared line into the real game's chat and what the game does to it. No shared trigger is in any of the logs.
- Dropping a file on the window. What happens with the file after that is tested, the drop itself is not.
- That other death saves than Redemption use the same words.
- Two fighters in the group: both count as the tank.

**Decided on 24 Dec 2026: no triggers for ACT.** We take them in from ACT, and people with eq2cc send them to each other. The chat lines keep ACT's form, because eq2cc reads it and it fits the game's chat, but the app no longer says that ACT can use them, and no work goes into making more kinds fit it.
A mark "eq2cc only" was drawn (`102_only_in_eq2cc.png`) and dropped with it: without a promise for ACT there is nothing to mark. **Wrong in that picture:** it marks Jester's Cap. The log has plain lines for it ("You feel inspired by the Jester."), only our chat lines cannot say it.
Not tried: a real settings file of ACT with many triggers of a player.

**Buffs by what they do, and every class met (24 Dec 2026).** The author missed the shadowknight and the brigand under All classes. The list knew only buffs with a sentence, a save or a call in chat. Now it also learns from what a buff does ("seen by what it does, 104 times"); how is in LOG-RULES. Its timer starts with the first thing it does. If the game writes when it begins, that counts instead.
Under them stands every class the player fought beside of which there is no buff to follow, with the number of fights, so that nobody takes them for forgotten. `private/class_test.py` checks both with the real logs.

**"Here" and "now" need the game (24 Dec 2026).** The log ends in the last zone long after the game was closed, and the page said "You are here" from it. Now `find.rs` looks every 3 seconds whether EverQuest2.exe runs from our folder, and the zone and the group count only if the log has a line from after its start. The game writes the zone in the same second a character logs in (all 112 logins in six logs, counted by the line "Logging to" after ten quiet minutes or more).
If the log grows although the game does not run on this PC, it is played on another one, and then ten quiet minutes are the end. With nobody playing, the page has no "You are here" and no "In your group now", and the title only says how many are on. Test copies see a running game through the file in `EQ2_RUNNING`: `<folder>|<since when>`.

**Who is in the group (0.1.1, 24 Dec 2026).** The page took everybody from the fight on the meter. In an open zone those are also strangers who hit the same mobs: the author stood alone and saw three classes "in your group". Now `Team` in `fight.rs` follows the log:
- in: "You form a group with", "has joined the group", whoever writes in the group chat, and whoever fights on our side in a zone with its kind behind the name ("[Heroic]"), because only one's own group gets in there. If one joins a group that was there before, the log does not name the others: then also who heals us or is healed.
- out: "left the group", "The group has disbanded", "You have left the group", and every login ("Logging to ... *ON*").
- Measured on two real logs with `cargo run --release -p eq2-parser --example group <log>`: it follows every join and leave the log writes. A first version counted a stranger who healed somebody in the guild hall. That is why heals do not count in a group one started oneself: there the log names everybody. A pet with a name of its own counts as a person, as everywhere.
- The warnings were not wrong: they always asked a stricter list.
"All classes" is now a row of its own under it, and "In your group now" is only there while somebody is. The window is drawn again when the group changes. `private/list_test.py` checks all of it with a stranger and with a friend.

**Two tabs (0.3.0, 25 Dec 2026).** This overturns the list of 24 Dec above: "Any boss", "Any class", "All classes" as rows between the triggers, "Everything / Only what is on", and Everywhere as a group of its own are gone.
The author underlined "Any boss" and "All classes": "its bit confusing whats going on here. those two i underline is what we auto learned?" They were, but nothing said so: triggers of one's own and pages of what was learned stood in one list and looked alike, and "Any class" and "All classes" mean different things. Of three drawings (two tabs, "Add from" rows, clearer names) they chose the tabs.
- **My triggers**: everything in `triggers.json`, on or off, under You are here, General, Class, Zones and From others. Names of bosses and classes lead to their page under Learned. In a zone where the player has nothing, it says so and leads to its bosses.
- **Learned**: What bosses do, Buffs by class (one's own, those of the group, six in all until more are asked for), Bosses by zone with the buttons for Solo and Heroic. No triggers stand in it, only how many are on. (Since 0.7.0 the second is "Buffs and debuffs by class", see "What weakens the enemy" at the end.)
- A page at the right belongs to a tab: opening what a boss does goes to Learned, and each tab remembers what was open. A trigger that is clicked on a page of Learned stays there, so the list does not jump. Its link "Everything <boss> does" leads back.
- A search looks in the open tab and says when the other one has something too.
- `leftover` in `warnings.ts`: a trigger that is switched off on a page of Learned (or on the Warnings tab) and is still as suggested is dropped, not kept switched off. Otherwise My triggers would fill up with what was only tried. Switched off in My triggers, it stays.
`private/list_test.py` was written anew for this.

## The library (0.5.0, 26 Dec 2026)

The author's words: "GitHub repository where people can contribute triggers ... people then pick and choose what they want and those will be added to their local triggers. Ideally people should point to other repos as well? default is ours. if more than one person uploads the same trigger(s), how will it be resolved?" Of three places and two lists they chose the tab of its own and the list with ticks (pictures 119 to 124).

- **One file.** `library.json` at the top of a project on GitHub, in the form of our trigger files, with `by`, `people` and `at` (last confirmed) for each: `{"eq2triggers":1,"name":"...","triggers":[{"t":{...},"secs":[6,6],"by":"...","people":5,"at":"2026-12-24"}]}`. A file from "Save as file" is a library as it is. One bad trigger in it does not spoil the others. Read from `raw.githubusercontent.com/<owner>/<project>/HEAD/library.json`, so the name of the branch does not matter.
- **The same trigger** listens for the same in the same place (`Trigger::same`). It is one entry: other words are other wordings, the one most people have comes first. Times that lie near each other become one range, one that is far off is left out. For buffs and death saves the middle one counts, because their length differs with the gear. Solo and Heroic stay two, unless somebody sent one that covers both.
- **In two libraries** the upper one of the list wins, whole: words, time and author.
- **Yours stays yours.** What the player has is never overwritten. The time of a boss comes along only as a beginning (`learned`), one's own fights count as soon as they say something.
- **Written anew**: `Settings/library.json` remembers whose words were taken. If the same author changes them, it asks ("Keep mine", "Use the new one"), or does it, if the player said "Just do it". Never over words of the player's own. Another wording of somebody else is no news.
- **Send in yours** goes through the player's own browser to a filled in page of GitHub, because the app has no account and must not have one. An address longer than 1900 characters is not safe everywhere, so then the text is on the clipboard and the player pastes it. Names of players: in what is listened for they become "somebody" or `*`, in words to be read or spoken it asks, and `send_in` refuses while one is left. It knows everybody of the group, the casters in the saved fights and the own character. **A name it never met, it cannot know**: the person who looks at it has to.
- **Off at first**, and while it is off nothing is asked, whatever the page does. On, it looks when the Triggers window opens, at most every six hours, and on "Look again". It sends nothing about the player but "eq2cc" as the name of the program. The last copies are in `Settings/Library`, so it works without a connection.
- Not in it: "Shielded" and triggers started by hand (each meter finds the first by itself, the second mean nothing to others), sounds from one's own disk, places on the screen.

`private/library_test.py` plays GitHub on this computer (`EQ2_LIBRARY`, only while testing) and counts what is asked, `private/library_more.py` does a send-in that is too long, the themes, and the real connection to GitHub.

**The project for it** is [DronaEQ2/eq2cc-triggers](https://github.com/DronaEQ2/eq2cc-triggers), public since 26 Dec 2026, with its working copy in a folder of its own beside this one. The real app has loaded it from there. The first real issue went the whole way the same evening: the list came within a minute, `add` put it in and closed the issue. What GitHub commits by itself starts no test run there; the program looks at the file before it saves it. In it:
- `library.json` with the ten starter triggers.
- `tools/library.py`, run by GitHub itself. Under a new issue it writes what is in it, in words, and what to look at twice. A comment `add`, or `add 1 3`, from the owner puts it in and closes the issue. Its rules for what a trigger may be are those of `share::safe`, `Trigger::tidy` and `Trigger::same`: **a new kind of trigger, or a new field, has to be added there too**, or it is refused or dropped.
- What was looked at is what goes in: each list carries a mark of the text it was made from. If the text was changed since, nothing is added and there is a new list.
- `TRIGGERS.md` is the library as a page to read, for people without eq2cc or an account. The program writes it with every `add`, and after every upload in case `library.json` was changed by hand. What strangers wrote stands there as it is only if nothing in it means something to GitHub, otherwise inside code marks.
- Nobody counts twice, and only the account that sent words in can change them. A nickname proves nothing, since anybody can type it.

`private/library_way.py` goes the whole way: the real app sends, the real program lists and adds, and a second player's app shows and takes it. Only GitHub is pretended.

## Shields as built (0.16.0, 24 Dec 2026)

Pictures 83, 84, 87 and 88. The author's words: "the issue is BIG text lasting too long on screen. Maybe big text and what you had in B?" So: a big text for 3 seconds and a bar until it is over.

- One trigger for all bosses, "Shielded" under General (`When::Shield`). It is always in the list and off until switched on; deleting it only switches it off. It is not shared: everybody's meter finds shields by itself.
- **HOLD** (blue) with "<boss> is shielded, 15% gets through", or **IMMUNE** if 2% or less does. Another word of the player's own is used for both.
- **The bar** counts down if the shield always lasts the same, and otherwise shows how long it has been.
- **HIT IT** (green) for 2 seconds, only after shields of 10 seconds and more.
- **If a text of the player's own is up**, or comes while HOLD is, only the bar is shown. So the author's BARRAGE stays as it was, and the line that ends Makoo's shield stands in the place of HIT IT.
- Unannounced: 5 seconds in which every hit does nothing. Can be switched off, and so can every shield in the list.
- After the fight the Summary has a lane "Shielded" and a line with what it cost the player.

**Not built**: `$1` and the like in ACT's words (they are left out), and triggers that hang on each other.
## What weakens the enemy (0.7.0, 31 Dec 2026, `mockups/part31.py`: 1A and 2B)

The author missed most of the assassin's debuffs under Learned. The list had been made for what people cast on each other.

| What | Where |
|---|---|
| Which spells weaken, by what, how long, cooldown, seconds between ticks | columns 8 to 11 of `data/spells.tsv`, from Census texts (`tools/fetch_debuffs.py`, `tools/make_spell_table.py`) |
| Casts in the log and in saved fights | `crates/parser/src/debuffs.rs`; the rules are in LOG-RULES, "What weakens the enemy" |
| The bar | `weaken` and `tick` in `app/src-tauri/src/warn.rs` |
| The page | `classPage` in `app/ui/src/triggers.ts` |

- One page for each class: "On the enemy" first, then "On themselves and others". All classes and My group have the same two parts under each class.
- **The bar stays only on a boss** (a name of its own), and only while there is a fight. It goes when the boss dies or the fight ends. On others it counts down and goes. Next to a boss the others do not count. One bar for each trigger, whoever cast it.
- Missing bars stand below the others and are the first to go when there are more than eight.
- The trigger is saved as `When::Buff`, like any buff, and `whom` is who **cast** it. A new kind would have made `triggers.json` unreadable for 0.6.0, which "Go back" must not do. That it weakens an enemy is looked up in the spell table each time.
- The bottom of the page names short buffs of the class that were never in the log. A spell nobody cast looks just like one the game does not write, so the page says both.
- Checks: `warn::tests` (six for the bar), `debuffs::tests`, and `private/class_test.py` with the real fights.

