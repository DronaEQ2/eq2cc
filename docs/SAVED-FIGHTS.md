# Saved fights

**Built in version 0.7.0 (2026-12-23), in `crates/store` and `app/src-tauri/src/saved.rs`. The folder sits next to the exe, not in Documents (the author, 22 Dec).**

## How it works

- `Saved fights/<yyyy-mm-dd>/<HH.MM> <boss>, kill, 4m32.eq2fight`: one zipped file per boss fight. Everything else of a zone visit goes in one file,
  `<HH.MM> <zone>, other fights.eq2fight`, so "Total" adds up a whole visit. Inside: one line of JSON per fight.
- `index.json` only makes the list fast. It is made again from the files if it is missing, and it follows files moved, copied or deleted by hand.
- `learned.gz`: what each file teaches about abilities (`LOG-RULES.md`). Like `index.json`, it is made again if it is missing. 0.5 MB for 13 days.
- A fight is saved when the meter calls it over (`FIGHT-RULES.md`), on a thread of its own. Then it stays until deleted.
- **A deleted fight stays away.** `index.json` remembers it (`gone`), or the next start would read it from the log again.
- At every start all logs are read from 8 MB before where the last start stopped. A fight that is there already is not added twice.
  A longer or newer version of a fight replaces the older one: raise `VERSION` in the store when the parser learns something, and all logs are read again once.
- No raw log lines, because they hold chat. Two things come from chat: **the time** somebody in the group gave up ("wipe pls"), never the words or who. What bosses say is kept.
- `serde_json` needs `float_roundtrip`: without it 299 of 1,507 fights came back changed in the 16th digit.

**Since 0.11.0** a fight also keeps what was seen second by second: 636 files, 7.6 MB for 1,554 fights.

**Measured on 13 days of log (1,507 fights, 472 of bosses), before that:** 599 files, 5.2 MB, the biggest 386 KB. Read in 1.5 s, written in 5 s, list opened in 0.03 s.
All 1,507 came back the same: `target/release/examples/import <log> <empty folder>`.

**Left out on purpose, not asked for yet:** stars, automatic clean-up after N days, an "Import log" button for logs outside the game folder, a button to share a fight (send its file).

## The wipe report

Rules in `crates/parser/src/why.rs`, words in `app/ui/src/report.ts`. It compares a wipe with up to 6 saved kills of the same boss in the same zone, and only says what was counted:

| Reason | Said when |
|---|---|
| An attack landed | half of the damage, or a fifth and it killed the first ones, and in at least 2 kills it never landed or did under a fifth as much |
| Adds lived too long | the same adds as in the kills, alive much longer, and piling up |
| Boss shielded longer | two boss lines between which it takes under 35% of your damage, in every fight looked at |
| Curses missed | no cure, and somebody died soon after |

- **An attack that only comes once people have died is no reason.** "Mortal Coil" hits those who died before, for thousands of T, so by damage alone it looked like the reason of 4 wipes. It was not.
- Checked on the same log: 5 of 31 wipes get a reason, and 5 of 428 kills (an attack that hit harder that time). The other wipes say that nothing stood out, or that there is no kill to compare with.
  The shield rule was tried on 76 pairs of lines of 8 bosses: only the real one passes.
- `examples/why <log> json > wipes.jsonl`, then `node tools/check_report.mjs wipes.jsonl` prints every report in words.

## How others do it

| | Saves by itself | Where | What |
|---|---|---|---|
| A newer parser | every fight as it ends, until deleted; optional "delete after N days", kept fights exempt | a folder next to its exe, a folder per run | per fight: the raw log lines zipped, and its totals zipped; an `index.json` per run |
| ACT | not stated on its pages | "History Database" finds an old fight and imports it again from the old log | `.act` export files (zipped XML), optional database |

Read from its folder and help pages; ACT from its website and version history. Neither was run.

## Measured on one real log (241 MB, 13 days)

- All 1,494 fights: 4 MB zipped. 468 with a named mob: 2.8 MB, 6 KB each on average, 44 KB the biggest. About 110 MB a year at that pace.
- Reading the whole log again and writing every fight takes 1.6 s, so everything already in the log can be brought in on the first start.
- The newer parser: 484 fights take 19 MB, of which 15 MB is raw log lines.

## The proposal of 22 Dec (what was built differs where the top of this page says so)

- `Saved fights\<day>\` next to the exe, one zipped file per boss fight, named so a person can read it: `20.50 Desecratia D'Ryil, kill, 4m32.eq2fight`.
- Trash goes into one file per zone visit, so "Whole zone" still adds up without thousands of tiny files.
- Saved the moment a fight ends. Kept until deleted. Optional clean-up after N days, off at first; starred fights never go.
- No raw log lines: they hold chat, and would make a shared fight file leak it. The cost: when the parser improves, old fights only improve if the log
  still exists and is imported again.
- A small index file makes the list fast. It can always be rebuilt from the folder, so files may be moved, copied or deleted by hand.
- First start imports the existing logs. Later, "Import log" for other files. A fight already there is not added twice.
- Sharing a fight = sending its file.
- Shown in the history window already agreed (`mockups/12_history_one_window.png`).
