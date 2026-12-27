# Design

What the app does, how it looks, and what was decided. All decisions are the author's unless marked *proposed*. Dates are 2026.

## The idea

A fairly simple meter with the feel of the Aion 2 meters. ACT is powerful but dated, and others show their main screen as a web page. None was
installed or run; that view comes from their docs. The app only reads a text file: no packet capture, no admin rights, nothing injected into the game.

**Part 1:** overlay, breakdown, past fights. **Part 2:** boss timers, warnings, buffs, triggers (see `PART-2.md`).

## Screens

### 1. Overlay (chosen 22 Dec: option A) `mockups/8_option_a_final.png`, `9_in_game_a.png`
- Boss name and fight time on top. One row per group member: class icon, name, one number, its % of the group.
- Tabs at the bottom: **DPS / HPS / Cures**. Cures shows det cures and curse cures as two columns. Group total at bottom right.
- Bar length = share of the top player. Gold outline = you. The window stays the same size on every tab.
- Resizable (asked for 22 Dec): sideways makes it wider, down makes everything bigger, the corner does both. Double-click the corner for the normal size. Since 0.4.0 also by its left side; the right one then stays where it is.
- Rejected: B (DPS, HPS and cures in one row). Liked at first, but with % added there were too many numbers.

### 2. Breakdown (chosen 22 Dec: tabs) `mockups/2_breakdown_tabs.png`, `4_other_tabs.png`
- Opens when you click a player. Tabs: **outgoing damage, incoming damage, outgoing heals, incoming heals, cures**.
- Columns: icon and name, total, %, per second, hits, average, min, max, to hit (or landed), crit %, **ADC** (ability double cast, outgoing damage only, asked for
  22 Dec) and L / F / M (Legendary, Fabled, Mythical crits). Outgoing damage starts with a line for all abilities together.
- Making the window wider makes the text bigger, so every column always fits. Making it taller shows more rows.
- **Sorting** (chosen 26 Dec: B of `mockups/111_sort_the_breakdown.png`, made by `mockups/part26.py`): a click on a column sorts by it, the next one turns it round. Its name gets an arrow and the whole column is softly lit, except for the total from big to small, which is how
  it always was. A bare dash is last either way. Two with the same ADC: the one with more casts first. L / F / M goes by Mythical, then Fabled, then Legendary. Kept while the window lives, for the next person too, and never on disk: next time it is the total again. The same for cures.
  Rejected: A, only the arrow, and C, arrows on every column.
- **Four sides and four corners** (chosen 26 Dec: A of `mockups/113_resize_from_every_side.png`, and sideways 1 of `114_what_each_side_does.png`), for this window and Triggers: only the pointer changes. Double-click a corner for the normal size. Rejected: a side that lights up, and
  sideways without bigger text, which only moves the columns apart.
- Rejected: four panels at once.

**Added in 0.4.0** (chosen 22 Dec: the recommended one of each; `mockups/19_death_recap.png` to `22_copy_button.png`, made by `mockups/part3.py`)
- **Death recap:** a sixth tab, "Deaths". On that tab the left list shows everybody's deaths in order. Killer and last hits on top, then a bar per second for the last
  10 seconds (got through, absorbed, healed), then what hit and who helped. A red skull beside the name, on the overlay and in the list, opens it.
  No health is shown, because the log never says it. Rejected: a plain list per second, and a small card.
- **Cure Curse tracker:** a third column on the Cures tab, only while following the game and only once somebody was seen curing a curse. Counts down 60 s (50 s for a
  Templar), then "Ready". "Dead" while the healer is down. Someone never seen curing a curse stays empty. Rejected: a strip on every tab, and its own window.
- **Copy button:** (**overturned in 0.6.0:** it now gives one line for each person, see below) beside the group total. Copies the tab on show as one line of at most 250 characters or so. Rejected: in the title bar (too close to the ✕), and a menu.

**Added in 0.5.0: settings** (chosen 22 Dec: button 1 with page 2; `mockups/23_settings_button.png` to `25_settings_in_game.png`, made by `mockups/part4.py`)
- **Gear in the title bar**, beside the ✕. It opens and closes a window of its own, placed next to the meter so that you see what you change. Every change works at once,
  there is no Save button. "Settings" is also in the menu of the tray icon.
- **Sections on the left:** Game (folder, which character, is the log being written), Look (theme, see-through, size, back to the middle), Meter (% column, skulls, Cure Curse
  countdown), About (version, reset, which asks once more). Saved fights (since 0.7.0: where they are). "Boss timers" is shown in grey until it exists.
- **Split the log** (since 0.5.0, asked for by the author, off by default; `split.rs`, `Follower::split`): the same pattern as ACT, read in its own program (`private/`, never copied): `eq2log_Name.txt` becomes `eq2log_Name.2026.12.26.txt` in the same folder, and a new one with only a line break takes its place.
  ACT looks when it opens or closes a log. Here it is looked at the start and every 10 s, so that it also happens when the game is closed while the meter stays. Never while somebody has the log open, never the one being played, never over a file that is there: a second one on the same day waits.
  The size goes from 16 to 1024 MB, 64 is what ACT's wizard sets for EverQuest II. This is the only thing the program ever does in the game's folder.
- See-through changes the background of the meter only, never the text or the bars. Size is the same number as dragging the corner.
- **Not settings, on purpose:** when a fight starts and ends, and how DPS is counted. Two people in one group must see the same numbers.
- **Padlock** (chosen 24 Dec: C of `mockups/93_lock.png`): beside the gear. Locked, the meter cannot be dragged or resized by hand, and only the padlock is left at the top until the mouse is on the meter. The padlock itself never
  changes its place, or a second click would hit the ✕. The bell stays when triggers from others wait. Only the meter is locked. The Size slider and "Move to the middle" still work, and the All tab may still push the meter away from the edge.
- **Keep on top** (chosen 24 Dec, `mockups/94_on_top_with_the_game.png`; `front.rs`): "With the game" or "Always". Ten times a second the app asks Windows whose window is used. The game: ours are on top of everything. Another program:
  ours go right behind it, still above the game, and are ordinary windows from then on. Our own windows, the taskbar, the desktop and Alt+Tab change nothing. A page that somebody asks for or clicks comes forward. Pages have a taskbar button,
  and closing one there only puts it away.
  Wrong turn: with the window library's own "always on top", Settings sometimes stayed behind. It compares with what it did last itself and does not know what was moved past it. So Windows is asked directly, and twice, for the order.
- Rejected: a gear at the bottom (easy to mix up with copy), one menu (two clicks for everything), all settings on one page, and settings inside the meter.
- Where it is kept: beside the program and nowhere else (asked for on 24 Dec; `home.rs`, and a test that fails if a window or a file goes elsewhere). `triggers.json` and "Saved fights" lie right beside the exe, because people give those away.
  In "Settings": `settings.json` with the folder and window places, `shared.json` with what others sent, `errors.txt`, and what WebView2 keeps. Look, size and the padlock are in the pages' own storage there (`common.ts`), shared by all windows, with a "look" event on every change.

**Added in 0.6.0: the All tab and copying line by line** (chosen 22 Dec: detail 1, switch 1, timer 1; `mockups/26_detail_view.png` to `29_all_with_curse.png`, made by `mockups/part5.py`)
- **All** is a fourth tab: DPS, %, HPS, Det, Curse and the Cure Curse countdown side by side, with the group's total below. A click on a column name sorts by it, and the bars follow.
  The three small tabs stay the usual view.
- All has **its own width** (600 instead of 420). Near the edge of the screen the meter moves aside for it and goes back afterwards (`settle` in `main.rs`); its own place is what gets saved.
- **The copy button gives one line for each person** (this replaces the single line of 0.4.0). Tried in the game on 22 Dec: EQ2 posts every pasted line as a message of its own.
  A paste is kept to 250 characters. What goes first: on All the smallest numbers, on the other tabs the %, and only in raids whole people ("+3 more"). `tools/check_chat.mjs` checks it.
- **Since 0.5.0 (26 Dec) it starts with the cast**, not with the cure (`crates/parser/src/curse.rs`): 60 s and 50 s are only what it begins with. Whoever casts it again sooner three times, all within 5 s of each other, against at least two different enemies, and hardly ever sooner
  still, gets that time (`learn`). One fast cast changes nothing: the author knows bosses of older expansions that reset it, which no line shows, so the app only notes the boss and what it did, in `Settings/cure curse.json`, for finding out later. Ready Up does not reset it (the author).
  Not built, for want of a log: a "Resets Cure Curse" tick on a trigger, and suggesting it.
- **Mercenaries and Cure Curse:** a countdown starts when somebody is first seen using that spell. In the logs so far no mercenary ever did, and a plain "Cure" of one never
  removed a curse in a heroic zone. "Ready" is never shown for somebody who was not seen using it: a group could wait for a cure that does not come.
- Rejected: two lines for each person (healing hard to read), three lists below each other (very tall), a switch in the title bar or in the settings, a table for Discord (crooked in the game).

### 3. Past fights (chosen 22 Dec: one window) `mockups/10_past_fight_picker.png`, `12_history_one_window.png`
- **On the overlay:** the boss name is a button that lists this zone's fights, newest first, with kill or wipe, length and your DPS. A past fight has a
  gold header and a "Back to live" button. When a new fight starts, the overlay returns to live by itself.
- **Full history:** same window as the breakdown. Fights at the left, then players, then abilities. Grouped by zone visit.
  Filters: Bosses (default), Everything, Wipes. "Whole zone" adds up a visit. The window stays on the fight you are reading.
- Every fight is saved until deleted. The game's old logs are read by themselves: `SAVED-FIGHTS.md`.
- Rejected: a separate history window.

**Built in 0.7.0.** The list opens from the clock with an arrow beside the gear (chosen 23 Dec, 0.7.2: icon 1 of `mockups/32_past_fights_icon.png`, instead of a button at the bottom), from the tray menu, or with "Fights" in the details window, which grows for it and shrinks back.
"Total" beside a zone adds up the visit. Delete asks once more.

**Summary and Story** (chosen 23 Dec: A of `mockups/45_summary_A_one_graph.png` as Summary, C of `48_summary_C_story.png` as a tab of its own; built in 0.12.0)
- Three buttons on every fight that is over: Summary, Story, Everyone's numbers. From the list it opens on Summary or Story, whichever was used last. A click on a person, in the meter or in the table, opens their numbers.
- Summary: five tiles, one graph with a line per person (damage, healing or damage taken), below it deaths, warnings, the five enemy attacks that did most, and cures on the same time line. On a wipe the wipe report's reasons come first and its deaths last.
- Lines are averages of 5 seconds, because single seconds jump too much. What the game wrote in one go after it froze is shared out over the frozen seconds, and these are shaded.
- A kill is compared with the kill before it, a lost fight with the fastest kill.
- Story: only what the log says, in order. The boss's own words every time; what others say, and attacks, are told once with a count if they come more than three times. Attacks under 3% of the damage on the group are left out.
  Nothing in it knows a boss. `crates/parser/src/story.rs`.
- **The mockups' healing was wrong:** "healed and absorbed" counted wards twice, because healing already includes them. "Got through" there was damage before wards. The app shows HPS and damage taken as everywhere else.
- ADC card (`49_adc_card.png`): how many casts doubled, did not, or are left out and why; up to eight casts one by one.

**Wipe report** (since 0.12.0 a part of the Summary; chosen 22 Dec: Wipe 1, then the reasons on top and the deaths below; `mockups/30_wipe_report.png`, `31_wipe_reasons.png`, made by `mockups/part6.py` and `part7.py`)
- Top: what was different from your kills. Middle: adds alive in this fight and in the kill, or, without adds, when the deaths came. Bottom: every death; a click shows its last 10 seconds.
- Deaths after somebody typed "wipe pls" are faded under "After you gave up". Nobody typed it: no such line.
- A lane "Shielded" on the Summary since 0.16.0, a faint band over the damage, and one line with what hitting it cost you (`PART-2.md`, "Shields as built").
- Four more reasons since 0.15.2, because the wipes on Rohden Aug (23 Dec) had none. Rules and measurements: `LOG-RULES.md`, "More reasons for a wipe".
  Much less damage at the start than in every kill; adds that kept coming and were not killed; cures that freed others and not you; the game refusing your spells ("stunned").
  For the adds the chart then says "came and were not killed", not "alive": what leaves without dying is not in the log.
- It says what was counted, never what to do. No reason found: it says so, and names the attack that did most, if that was 30% or more, with how that compares to a usual kill.

### 4. Icons `mockups/13_default_icons.png`
- Spells use the game's own icons. Class icons come from the game too.
- No icon known (accepted 22 Dec, option 1): **game art by damage type**. Crossed swords = your auto attack, jaws = a mob's auto attack, wolf = pet,
  shield = ward. A red edge with a small skull = boss.
- The pictures are read from the player's own game folder: see `BUILD-PLAN.md`.

## Look

- **Five themes** (the author, 23 Dec: "build them all", today's look stays the default; `mockups/50_themes_all_meters.png` to `54`). Settings > Look > Theme, five small meters in their own colours; a click changes all
  windows at once. **Midnight** is the default and the look below. **Graphite** has grey bars and only your own in blue, so class shows by its picture alone. **Daylight** is light. **Bronze** goes with the game's own
  windows. **Dusk** is a lighter dark. The last four are also calmer: no gold outline (a stripe instead), fewer boxes and lines.
- **Three more, and "Like Windows"** (26 Dec; a friend asked for sepia or slate and granite; `mockups/115` to `118`, made by `part27.py`): Sepia is light, Slate and Granite are dark, all three calm. Granite has a grain, but not from 20% see-through on, where it would hang in the air.
  "Like Windows" is a switch below the themes. On, two themes are chosen, one for a light Windows and one for a dark one, and a click on a theme changes the one of its kind. Off by default, for many have a light Windows and want a dark meter. Rejected for now: Windows' own accent colour,
  and making one's own theme. Windows gives programs nothing more than light or dark and that one colour.
- Every colour is in `app/ui/src/themes.css` and nowhere else. A new theme is a block there and a name in `theme.ts`. `tools/check_themes.py` fails on a colour anywhere else, on a colour no theme has, and on text that is hard to read.
- Graph lines, kinds of misses, and red, blue and green of the death chart keep their meaning in every theme. Only the graph lines have a second set, for Daylight, and since 0.5.0 a third for Sepia.
- From 20% see-through on, every word and picture button gets a rim in the window's colour, in all themes. Before that the tabs and the title could not be read over a bright scene.
- In Daylight the same see-through setting lets a little less through: dark letters on a dark game are harder to read than light ones on a bright game.
- Midnight: panel `#0d1420` at 93% opacity, light text, one accent blue. Font: Segoe UI with fixed-width digits.
- Role colours, checked for colour blindness: fighter `#3987e5`, scout `#d95926`, priest `#199e70`, mage `#9085e9`. You = gold outline `#e9c46a`.
- Numbers: K, M, B, T, Q with three figures (`10.1T`).

## How it behaves

- Group members come **from the log**, never from Census. Anyone who damages, heals, wards, cures or is hit counts, even with 0 damage.
- A pet's damage goes to its owner. A pet with its own name is shown as a separate person (the author, 22 Dec; replaces the right-click idea).
- After a fight ends, the overlay keeps showing it until the next one starts.
- The meter never waits for the internet. It works fully offline. Only two things go online, each after a yes: the library of triggers (`library.rs`, `web.rs`; "The library" in PART-2) and the look for a new version ("Updating itself" below).
- The class shown is the class **in that fight** (see `LOG-RULES.md`).

## Updating itself (since 0.6.0, `mockups/part30.py`: 1B, 2A, 4A)

- **Asked once**, on the meter: "Look for new versions?" Until then, and after a No, nothing goes online. Yes: once at each start `update.rs` reads `api.github.com/repos/DronaEQ2/eq2cc/releases/latest`. Drafts and test releases do not count.
- **Told** by a line under the meter until the first fight of this start begins, then only by a blue arrow beside the bell. A last fight from before the start does not count as one, or the line would never be seen in the middle of an evening.
- **The window** (`update.ts`) shows what is new, from the text of the release, which is our CHANGELOG. After the update the same comes from the program itself.
- **What happens:** `eq2cc.exe` and its `.sha256` are downloaded, compared, written as `eq2cc_new.exe` and read back. In a fight it waits. Then `eq2cc.exe` becomes `eq2cc_old.exe`, the new one gets its name, `eq2cc_old.exe --helper` is started and this one ends. The helper has no windows: it waits for the end, starts the new one, and waits up to 90 s for `Settings/running.txt`, which the meter page writes once it is drawn. **Every later version has to write that file**, or it would be taken for broken. If the new one ends or hangs, everything is put back and that version is not offered again.
- **Go back** in Settings, About is the same swap the other way round, so one can also go forward again.
- The checksum comes from the same place as the program. It finds a broken download, not somebody who has taken over the GitHub account. Against that: a two-step login there, or later a signature with a key that is not on GitHub.

## Not in part 1

Triggers, voice, timers, buffs, raid tools, uploads, accounts.

## Finding the game (0.1.0)

- Looked for in Steam's libraries, where Daybreak's launcher puts it, in Windows' list of installed programs, and where a running EverQuest2.exe is. Of the running game only the place of its file is asked for.
- Found once: used without a question. Chosen before: used as long as it is there. Running: that one.
- **Not found, or more than once: a window asks** (picked by the author on 24 Dec, `mockups/90` and `91`). It says two things to do, one of them being just to start the game, and lists what was found with who played there last. It never picks silently.
- Started later from another folder: asked once, then left alone.
- A folder is the game if EverQuest2.exe is in it, or logs of the game. Pointing at its logs, a server in them or the folder around it is good enough.

## Report a problem (0.1.0)

A text file beside the program: version, Windows, screens, where the game is, how big and how old the logs are, settings, and the last errors. **No names, no chat, no line of the log.** Whatever stands in quotes in an error is cut out, because it can be a piece of the log, and the Windows name in paths is replaced.
