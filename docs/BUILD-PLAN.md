# Build plan

> **Versions started again on 24 Dec 2026.** The numbers 0.1 to 0.16 in these notes are private builds from before the first public version. What people get is counted from **0.1.0** in `CHANGELOG.md`.
> The program was called "EQ2 Group Meter" then. It is now **EQ2 Combat Companion**, short **eq2cc**, and the file is `eq2cc.exe`.
> The folders `private/`, `mockups/`, `prototype/` and `gamedata/` named in these notes are not public: they hold real names and pictures of the game.

## Language: Rust, with Tauri for the windows

- **Rust** reads the log and does the maths. Fast, and it compiles to one Windows program that needs nothing else installed.
- **Tauri 2** draws the windows with HTML and CSS, so the mockups can become the real screens almost as they are.
- **TypeScript** for the screens, with no big framework. Saved fights are plain zipped files (`SAVED-FIGHTS.md`; this replaced SQLite).
- Why not the others: Electron ships a whole browser (about 100 MB or more, from memory). C# is a fair choice, but its tools are not on this PC and
  the screens would have to be redrawn. Python is slow to start and awkward as one exe.

**Checked on this PC:** Rust 1.99.1 compiles and links a program, Node 24, Visual Studio 2026, WebView2 159, Git 2.55. `gh` is not installed.

## One exe

- Everything goes inside a single `.exe`: screens, spell list, default icons. Copy it anywhere and run it. No installer.
- Windows needs **WebView2** to draw the windows. Tauri's docs say it comes with Windows 10 (1803 or later) and 11. If missing, show a link to it.
- Everything goes in the folder of the exe, so that it can be moved, copied and deleted as a whole. (Overturned on 24 Dec: settings went to the user's app data folder.)
- Size is not known until it is built. The spell list is tiny: 63 KB zipped (measured, all 167,325 spells, 6,001 names without their rank).

### The Windows warning
- An unsigned exe downloaded from a browser gets a "Windows protected your PC" warning. People can click past it.
- **Smart App Control**, on some Windows 11 PCs, blocks unsigned apps completely, with no way to allow just one.
- Fix: sign the exe. **SignPath Foundation** signs open-source projects for free. It needs a public repository, an approved open-source licence,
  builds made automatically from that repository, and **no proprietary parts inside**. They decide whether to accept a project.
- Even signed, a new app may show a warning until enough people have used it.

### Where the icons come from: agreed 2026-12-22
The pictures belong to Daybreak, which matters once this is public.
- **Read them from the player's own EQ2 folder on first run.** Everyone who uses the meter has the game. It looks the same, always matches
  the game, puts no Daybreak art on GitHub, and keeps free signing possible. `tools/pack_icons.py` already does the cutting: 1,224 icons, checked.
  If the folder is not found, ask for it once, and show simple symbols until then.
- The list saying which spell uses which icon ships inside the exe, so Census is not needed while playing.

## GitHub

- One repository: code, docs, tests. Releases hold the exe that people download.
- **GitHub Actions** builds and tests every push. Pushing a version tag builds the exe and puts it on a draft release, which the author looks at and publishes (`.github/workflows/build.yml`).
- **Licence: MIT.** No code is copied from A2Tools (GPL-3.0) or AlexRovere/eq2-parser (no licence). Ideas only.
- The app may check Releases and say "new version available". It does not update itself in part 1.
- **Versions are a.b.c**: a big release, something new, a fault put right. The only place is `[workspace.package]` in `Cargo.toml`; `tools/check_version.py` fails if another file has one or `CHANGELOG.md` is silent about it.
- An exe built at home holds the paths of the PC it was built on. The one people download is built by GitHub.

### Must never be published
- Real logs, or test samples with real names or chat. Test samples get made-up names first (`Tank1`, `Healer1`).
- The current mockup pictures and `mockups/*.json`: they show real player names, guild chat and game art. Make clean ones for the README.
- `gamedata/icons.png` and `mockups/icons/` (Daybreak art). The pictures in the README do show class and ability icons, as anybody sees them in the app: the author asked for that on 24 Dec. No icon file goes in.
- Any Census service ID.
- Real player names. `tools/check_private.py` runs before every commit and refuses them; the list is in `private/names.txt`. The hook lives in
  `.git/hooks/pre-commit`, which a fresh clone does not have: `python tools/check_private.py --staged`.

## Layout

```
crates/parser   log line -> event -> fight -> player numbers. No windows, no files. Most tests live here
crates/store    saved fights: the folder next to the exe
app/src-tauri   follows the live log, finds the game folder, opens the windows
app/ui          overlay, breakdown + history
data            spell list, made by tools/
tools           fetch_spells.py, pack_icons.py
tests/logs      small samples with made-up names
```

## Order of work. Each step ends with something to check

1. **Parser.** All lines and traps in `LOG-RULES.md`, each with a test that fails when the rule is missing.
   Done when: the Desecratia numbers match, and one fight has been compared with ACT.
2. **Live overlay.** Follow the log while playing. Always on top, click-through, movable. EQ2 in a window or borderless.
   Done when: The author has used it in a real dungeon. This is the biggest unknown, so a rough version comes early.
3. **Breakdown window.** Five tabs, icons, class from the spells used.
4. **Past fights.** Saving, the picker, the history list, importing old logs.
   Save boss messages and the time of every enemy ability from the first version, because part 2 learns from them.
5. **Share it.** GitHub, automatic builds, signing, a short guide with pictures.

Then part 2, see `PART-2.md`. Its warnings (0.14.0) and the triggers page with timer bars, buffs and sharing (0.15.0) are built.

## Where it stands (2026-12-22)

- Step 1 done. Checks are listed at the end of `LOG-RULES.md`.
- Step 2 done, version 0.2: live DPS, HPS and cures, picker for recent boss fights (memory only), resizable, remembers place and size, tray icon.
  the author used 0.1 in the game on 22 Dec: it works and is easy to move. Not done: click-through.
- Step 3 done, version 0.2: click a person for the details window, five tabs, spell pictures from the game folder, ADC.
  Tried on a replayed fight; **not yet used in the game**. Resizing was tried with simulated mouse moves only.
- Version 0.3: correct fight times, channeler healing, late joiners, checked against a second parser (`FIGHT-RULES.md`). **Not yet used in the game.** Saved fights wait (`SAVED-FIGHTS.md`).
- Version 0.3.1: run against ACT on 13 days of log, and what that turned up is fixed (`FIGHT-RULES.md`). ACT sits in `private/act/`, which git ignores.
- Version 0.4.0: death recap, Cure Curse tracker, copy button (`DESIGN.md`, `LOG-RULES.md`). Tried on a replayed fight; **not yet used in the game**.
- Version 0.4.1: ADC for direct attacks such as Gut and Assassinate, which write a double cast in another way (`LOG-RULES.md`).
- Version 0.5.0: settings window behind a gear (`DESIGN.md`). The folder question of Windows itself was not tried by a test, everything after it was.
- Version 0.6.0: the All tab, and copying one line for each person (`DESIGN.md`). Check of the copied text: `node tools/check_chat.mjs [fights.jsonl]`.
- Version 0.7.0: step 4 done. Saved fights, history in the details window, wipe report (`SAVED-FIGHTS.md`, `DESIGN.md`). Tried on a replay of a real wipe and on 13 days of log; **not yet used in the game**.
- Version 0.7.1: past fights can be opened before the first fight. The author had started the meter in the game and found no way in.
- Version 0.7.2: a clock icon beside the gear opens the past fights, at any time. Fixed: a past fight picked on the meter had a broken title bar since 0.7.0, because one style name was used for two things.
- Version 0.7.3: ADC counts what did not double as well, and leaves out what cannot be known (`LOG-RULES.md`). Saved fights are read again from the logs once, 32 s in the background.
- Version 0.8.0: a line above the damage tables says what became of every attack, and pointing at a To hit number shows it for one ability (`mockups/part9`, picked: B). ADC counts a cast that works over time once.
- Version 0.9.0: ticks and casts under the name of what works over time, and a card on its Hits number (`mockups/part10`, picked: B; `LOG-RULES.md`). Saved fights are read again from the logs once.
- Version 0.10.0: ticks and casts for heals over time (`LOG-RULES.md`). The cards on Hits and To hit also open with a click, and then stay; numbers with ticks have a dotted line. The author had clicked a number, nothing came up and nothing said why.
- Version 0.10.1: a wizard's spells (64 short fights): five more names in `can_double.tsv`, and 30 spells of all classes that tick by the game's words alone. Every fight compared with ACT. The list of bosses said "No fights saved yet" beside 64 saved ones.
- Version 0.11.0: no more lists of what can double cast and of measured ticks. The meter learns both from the saved fights, again after every patch, and shows a dash where the logs contradict what is still built in
  (`LOG-RULES.md`, "What the meter learns by itself"). Redoing an old "Saved fights" folder takes 11 s instead of 34: a file with many small fights is written once and not once per fight.
- Version 0.11.1: deaths without a killer ("Alas, ... has died") are read, once per death (`LOG-RULES.md`). Found by reading another parser's list of line shapes.
- Version 0.11.2: the ADC column always shows a percentage with the casts it comes from under it, and says "target died" or "resisted" when none could be judged (`mockups/part11`, picked: A). A bare dash now only
  means that an ability does not double. The author had asked why three hits of Assassinate had a dash, and why some cells said "2 of 2" and others 100%.
- **Used in the game on 23 Dec:** four heroic zones with a full group, 0.11.2. What it saved live is the same as a fresh reading of the log, and all totals are the same as ACT's.
- Version 0.11.3: what that evening turned up. A boss's chest proves the kill, the game stopping does not end a fight, one death written three times counts once, and a class is remembered from
  earlier fights (`LOG-RULES.md`, `FIGHT-RULES.md`). Tried by replaying that stretch of log at real speed. Saved fights are read again from the logs once.
- Version 0.12.0: every finished fight has a **Summary** and a **Story** (`DESIGN.md`), and pointing at an ADC number lists its casts. For that a saved fight also keeps what everybody did in each
  second (store version 10, 1.6 MB more for two weeks, all logs read again once in under 20 s). No number moved against 0.11.3 in 1,968 fights of three people's logs (`dump` before and after). Not used in the game yet.
- Version 0.13.0: five themes (`DESIGN.md`, Look). The default did not change: 18 pages photographed in 0.12.0 and 0.13.0 are the same to the pixel (`private/themes.mjs`; the pages Look and About differ on purpose).
  `private/theme_use.mjs` clicks through the setting, restarts and resets. Wrong turns: the calm themes first had no shadow behind names, which showed only at high see-through; and "absorbed" borrowed the
  accent colour, so it was gold in Bronze. Not used in the game yet.
- Version 0.14.0: step 1 of part 2. Big text over the game, the Windows voice, a bell on every line of the Story and a Warnings tab per boss, all learned from the saved fights
  (`PART-2.md`, "Step 1 as built"). The log is now read ten times a second instead of three. No number moved: 1,590 fights the same as in 0.13.0 but for the 15th digit of one sum, which 0.13.0
  itself changes from run to run. Not used in the game yet; the first evening should tell how late the game writes its log.
- Version 0.15.0: the triggers page (`PART-2.md`, "The triggers page as built"): timer bars, General, zones, Class, sharing. Store version 11, because saved fights now also keep the buffs of the others:
  all logs are read again once (279 MB in about 10 s). Not used in the game yet.
- **Played on 23 Dec, 18:17 to 18:54, still with 0.14.0** (0.15.0 went in at 18:55): Inhumed Gardens [Heroic], five bosses, two wipes. Nothing was called, rightly: the only warning switched on was for another zone.
  The game writes its log at once: over 1,236 seconds of fighting a new second was read 0.12 s after it began, nine times in ten within 0.38 s (`log-delay.json`).
  The seven boss fights were then played through 0.15.0, which knew only the fights before each of them. Repeating timers over that evening: 52 of 59 in time, 4 early, 3 late. With everything switched on, more than three texts
  at once push each other out, so a few messages were not seen; that is the limit of three and not a fault in the hearing.
- Version 0.15.1: a wipe is a wipe when you go to a revive point, even if the log misses some of the deaths (`LOG-RULES.md`, "A wipe of which the log misses deaths"). Store version 12, so the old fights
  are read again and put right.
- Version 0.15.2: four more reasons in the wipe report (`LOG-RULES.md`, "More reasons for a wipe"). 18 of 41 wipes have one now, before it was 7. Store version 13, because saved fights now also keep power drains
  of what was cured, and when the game refused a spell. No number of 2,030 fights moved. Not used in the game yet.
- Version 0.16.0: shields. The meter learns by itself when a boss takes hardly any damage and says HOLD, IMMUNE and HIT IT (`PART-2.md`, "Shields as built"; rules and measurements in `LOG-RULES.md`).
  Store version 14, because saved fights now also keep how big hits were in each second. No number moved: `dump` of 1,681 fights is the same but for the 16th digit of one sum, which changes from run to run. Rohden Aug and Makoo were played through a test copy at real speed.
  Not used in the game yet.
- **0.1.0** (24 Dec): ready for friends, not uploaded yet. The window that asks where the game is (`app/src-tauri/src/find.rs`), "Report a problem" and the message without WebView2 (`problem.rs`), the new name, README with clean pictures.
- **0.1.0 is public** since 24 Dec, 23:09: https://github.com/DronaEQ2/eq2cc/releases. "Not uploaded yet" above was true when it was written.
- **0.1.1** (24 Dec): who is in the group, and All classes back in the list. See "Who is in the group" in PART-2. Public since 25 Dec.
- **0.2.0** (25 Dec): a zip on the release, made by `tools/make_zip.py`: `eq2cc.exe`, `Read me.txt`, `LICENSE.txt` and `starter_triggers/starter_triggers.json` (both texts are in `package/`).
  The author wanted the triggers in a folder of their own, so that unzipping a new version never writes over somebody's `triggers.json`. The script fails if anything in the zip has the name of something the program keeps.
  They are added on the Triggers page like any file from others. Left out of the file, because reading a file drops them: what is switched off, and the one for shields, which every copy has. A test in `share.rs` reads the real file and fails if one gets lost.
  "Open a file" begins in that folder if it is there. The dialog itself was not tried by a script. Its tag is on GitHub and its draft was built, but it was never published: 0.2.1 took its place.
- **0.2.1** (25 Dec): two faults the author found while trying 0.2.0.
  *A second copy.* They started a copy in a new folder while their own was running. Only one can run, so their own came forward, and the new copy seemed to have triggers without a file. `one.rs` now says which one is running, before anything is written. A message was asked for; two copies at once were left for later.
  *Windows went behind other programs.* `focusable(false)` makes windows that Windows passes over when it looks for the next one to use. The window library shows a window without using it only the first time (it forgets `focused(false)`), so the big text became the used window, and when it went away another program came forward. `front::appear` and `front::hide` are now the only places that show and hide, and a test reads the sources for others.
  Measured with a silent copy: 0.2.0 lost the front as soon as the text showed, 0.2.1 never did.
- **0.3.0** (25 Dec): the list of the Triggers page in two tabs, My triggers and Learned. See "Two tabs" in PART-2. Also buffs that people cast on themselves and those the spell table gives to no class: see "Overturned on 25 Dec" in LOG-RULES. Saved fights are version 16, so the logs are read again once.
- **0.3.1** (25 Dec): "My group" without a group is empty again and says why. The buffs of no class, new in 0.3.0, stood there for somebody alone. It was found on the draft of 0.3.0, which was not published: the test had used fights saved before there were such buffs. Public since 25 Dec, the first release with a zip.
- **0.4.0** (26 Dec): sorting by any column (`app/ui/src/sort.ts`) and resizing from every side (`edges.ts`). See DESIGN, 2. Two things that were wrong at first: the next column hid half of the arrow, and a side pressed shortly before a corner counted as a double click. While Windows resizes a window its page hears nothing of the mouse, so there is no `dblclick`: a second press within 0.45 s counts as one. Public since 26 Dec.
- **0.5.0** (published 27 Dec): Cure Curse from the cast and learned for each healer, three themes, "Like Windows", splitting the log, and old logs that count for the same character. See DESIGN, 2 and Look, and LOG-RULES, The file. Tried on all logs: neither of the two odd casts changes anybody's time. That Windows really changes from light to dark was only pretended to the pages; that it is light now was read from Windows itself.
  The same version has the library of triggers (PART-2, "The library"). Its project `DronaEQ2/eq2cc-triggers` is on GitHub since 26 Dec. The README pictures of the Triggers page were taken again with it on 27 Dec, and there is one of the library.
- **0.6.0** (published 27 Dec): it can update itself (DESIGN, "Updating itself"). Also a fault of 0.5.0: the boss's name on the meter had a frame, because the library page brought a second style named `.pick`. `tools/check_styles.py` now finds a plain rule that comes after one for the same name inside something.
  Tried against a pretended GitHub with real programs: a new version, one that ends at once, one that hangs, a wrong checksum, no program, no answer, no right to write, cancelled, in a fight, back and forward again. The real GitHub was asked too: it says 0.5.0 and the program understands it, and its checksum file comes through the redirect. Not tried: a whole update from there, because there is no version after this one yet. GitHub answers 60 unsigned questions an hour for one internet connection. The program needs one per start, but a script that asks every half minute uses them up, and then the meter says "GitHub does not answer".
  **Windows Defender** called one test build "Trojan:Win32/Bearfoos.B!ml" (a guess by machine learning) while it swapped programs in the Temp folder, one of them a tiny made-up one named eq2cc.exe. Builds with the same source, one comment apart, stayed clean through the same test in a normal folder. Why that one was picked is not known. So every build that is to be published is looked at with Defender after the update test.
  Settings, theme and size of the old name come along once (`bring_all` in `main.rs`). Tried in test copies: not found, a wrong folder, three found, the game started from a second folder (a stand-in program named EverQuest2.exe).
  Found on the way: any folder with "logs" in it was taken for the game, even `C:\Windows`; and the list of player names that keeps them out of git had 100 of about 360.
  Measured: 390 MB of memory with the meter alone, 520 MB with three more windows open, under 1% of one processor core while nothing happens.
- **0.7.0** (31 Dec, never published): what weakens the enemy, one page for each class, and a bar that says "missing". See PART-2 and LOG-RULES, "What weakens the enemy".
- **Windows Defender and 0.7.1** (1 Jan 2027, open): on a friend's PC Defender stopped the zip of 0.7.1 while Edge was still downloading it, as "Trojan:Win32/Bearfoos.A!ml". It never ran there, so it was the file itself, not anything the program does.
  **Measured:** GitHub serves the very file that was tested (`675ef111401f`). On the PC of the author Defender finds nothing in it, in the zip, in 0.6.0 or in 0.7.2, also when the file is marked as downloaded, with its cloud switched on. So a clean scan here does not promise a quiet one elsewhere.
  **Likely:** a false alarm. "!ml" is a guess by machine learning, and test builds of ours got nearly the same name on 27 Dec (see 0.6.0). Only an answer from Microsoft would settle it.
  **Found on the way:** the file details give the company as "github". Nothing sets `bundle.publisher`, so Tauri takes the second word of `io.github.dronaeq2.eq2cc`. Put right in 0.7.2; `tools/check_details.py` reads the finished exe, and a release stops if it is wrong. Whether that had to do with the alarm is not known.
  **For each release from now on:** send the exe of the draft to Microsoft as a software developer (https://www.microsoft.com/en-us/wdsi/filesubmission) before it is published. Signing would help more: SignPath signs open source for free, but asks for a project that is known.
- **0.7.1** (1 Jan 2027): a friend's timer bars got a Windows title bar over the game for a while, and closing that ended the program.
  **Cause:** a plain `#[tauri::command]` runs on the thread of the windows. 45 of them did, and some waited for what the saving of old fights held. After 5 s without an answer Windows puts a stand-in (class "Ghost") with a title bar over each window.
  **Measured:** 0.6.0 stood still for up to 1.4 s, 5.6 s in all, while 178 MB of logs were read on a fast PC; with everything shared held for 8 s it stood still for 7.9 s and the stand-in came. Now 0.00 s in both. That it was this on the friend's PC is likely, not seen.
  **Now:** every command is `async` or `#[tauri::command(async)]`; what a window tells us (moved, closed, something dropped) goes to `front::work`, one after another; the game folder is looked for on a thread of its own. Windows is told never to put stand-ins (`front::no_stand_ins`), and `front::answering` writes into the problem report when the windows do not answer for 2 s.
  **Checks:** `nothing_waits_on_the_thread_of_the_windows` in `front.rs` reads the source and fails on a plain command or a lock there.
  Found on the way: the window "Where is EverQuest II?" stored its place as that of the meter.
  Published on 1 Jan 2027. The first update from the real GitHub, 0.6.0 to 0.7.1, was tried in a test copy right after: it took 1 s and was byte for byte the published file. When trying that, leave `EQ2_UPDATE` unset: it also changes the address of the download.
- **0.7.2** (1 Jan 2027): the buttons that open a folder open the right one. The Explorer wants quotes around the path only. Rust puts them around `/select,` too when there is a space, and then Documents opens, measured. Steam's way of writing a path, with `/`, is not understood either.
  A choice of a file or folder starts where the last one was, for anything, unless it is told. All go through `home::show` and `set_directory` now, and a test reads the source for it.

### Build and test

```
cargo test                          rules, fights, log following
python -I tools/check_version.py     one version everywhere, and what is new is written down
python -I tools/check_details.py <exe>   the name, version and maker that Windows shows
python -I tools/compare_act.py <ACT's fights> <the same log>   our fights against ACT's own. How to get them out: top of tools/ActDump.cs
python -I tools/find_double_hits.py <log> --write    which abilities write a double cast as plain hits
target/release/examples/import <log> <empty folder>   saves every fight of a log and checks that each comes back the same
target/release/examples/shields <log> all       which shields are learned, and every call it would have made live, knowing only the fights before
target/release/examples/why <log> json > wipes.jsonl; node tools/check_report.mjs wipes.jsonl    every wipe report in words
target/release/examples/learned <log> <folder>       what the meter learns from a log, day by day, beside lists in a folder (can_double.tsv, ticks.tsv)
python -I tools/check_deaths.py <log>        every death recap against a second reading of the log
target/release/examples/dump <log> all > d.jsonl; python -I tools/check_casts.py d.jsonl    the casts in the ADC card against the ADC number
target/release/examples/story <log> [title]          Summary and Story of each fight as JSON
python -I tools/check_adc_why.py <log>       every "target died" and "resisted" in the ADC column against the raw log
python -I tools/make_tick_table.py                   what works over time by the game's own words (gamedata/dots.json)
python -I tools/find_heal_ticks.py <logs> --write    the same for heals, from the game's own words (gamedata/heals.json)
python -I tools/check_ticks.py <log>         ticks and casts against a second reading of the log
cd app && npx tauri build --no-bundle    -> target/release/eq2cc.exe (one file)
EQ2_FOLDER=<folder>                 use this game folder instead of the real one
target/release/examples/bosses <log> all test       what is learned about each boss, and its countdowns tried on later fights
target/release/examples/shares <log> > shares.tsv    a shared line for everything the bosses did, each tried on the log
powershell -File tools/check_act_share.ps1 <ACT.exe> shares.tsv result.txt    ACT's own code reads those lines (ACT is not started)
target/release/examples/buffs <log>         buffs and death saves found in a log, and what any boss does
python -I tools/check_styles.py     no style name is used for two things
python -I tools/check_themes.py     every colour is in themes.css, every theme has them all, and text can be read
EQ2_SAVED=<folder>                  keep the saved fights there
EQ2_METER_TEST=1                    silent, off the screen, own settings, may run beside a copy in use. Also set WEBVIEW2_USER_DATA_FOLDER
target/release/examples/replay.exe <log> <boss>   print a boss's fights from a log
```

## Not proven yet

- Pasting a copied line into the game's chat. Chat lines of up to 376 characters were seen in the log.
- Fights shorter than 30 s against ACT, and logs of other characters than the main one.
- Raids (24 players) and mercenaries.
- Reading classes from spells beyond one fight.

- An unsigned exe on a PC with Smart App Control: read about, not tried.
- EverQuest II from Daybreak's own launcher: its folder is known from others, only the Steam version was here to try.
