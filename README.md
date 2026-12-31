<img src="app/src-tauri/icons/icon.png" width="96" alt="The icon of EQ2 Combat Companion">

# EQ2 Combat Companion

**Designed by DronaEQ2. Written by Claude Opus 5.6**, the AI model from Anthropic.

A small combat meter for EverQuest II. It reads the log the game writes and shows your group's **DPS, HPS and cures** over the game. After the fight you can look up everything, and it learns your bosses so that it can warn you.

<img src="docs/pictures/meter.png" width="440" alt="The meter">

*The pictures show real fights with real numbers. Only the names of the people are changed.*

Everybody in your group has a line, with the icon of their class. A pet with a name of its own has one too. The tabs at the bottom switch between DPS, HPS, cures, and all of it together.

**This is a test version.** It has only been tested on EQ2 Live servers. Its numbers were compared with ACT.

## Get it

1. Download the **zip** from [Releases](../../releases/latest). There is no installer.
2. Unzip it into a folder of its own, for example `C:\Games\eq2cc`. Everything is kept there and nowhere else.
3. Start `eq2cc.exe`. Windows will probably say **"Windows protected your PC"**, because the file is not signed. Click **More info**, then **Run anyway**.
4. In the game, type `/log` in the chat. That makes the game write its log.
5. Play in a window or borderless window. In full screen nothing can be drawn over the game.

The first start reads your old logs and saves the fights in them. That can take half a minute if you have many.

| In the folder | What it is |
|---|---|
| `eq2cc.exe` | The program |
| `starter_triggers` | Some warnings and timers to begin with. They do nothing until you add them |
| `triggers.json` | Your triggers and timers, with the times learned from your fights |
| `Saved fights` | Every fight |
| `Settings` | Everything else |
| `eq2cc_old.exe` | After an update: the version before, in case you want to go back |

**Starter triggers:** click the bell on the meter, open **From others** and **Waiting for you**, press **Open a file** and choose `starter_triggers.json` in the folder `starter_triggers`. You can also drag the file onto the meter. **Look inside** shows what they are, and **Add** adds them. What you have already stays as it is. One more is built in and switched off: **Shielded**, under General.

**A new version:** from 0.6.0 on eq2cc can do it itself. At the first start it asks once whether it may look on GitHub at each start. If there is something newer, a line on the meter says so, you see what is new and press **Update now**. It never happens by itself, and never in a fight. If the new version does not start on your PC, the old one comes back. You can also go back in Settings, About.

By hand: close the program and put the new `eq2cc.exe` over the old one. It is on the [Releases](../../releases/latest) page by itself too. Either way your triggers, fights and settings stay.

**A friend's triggers:** if you have none yet, close the program and put their `triggers.json` beside `eq2cc.exe`. If you have your own, drag their file onto the Triggers page and choose which ones to add.

### If something is wrong

| What you see | What to do |
|---|---|
| "Where is EverQuest II?" | Start the game and the app finds it, or choose the folder with `EverQuest2.exe` in it. In Steam: right-click the game, Manage, Browse local files |
| "No combat log yet" | Type `/log` in the game |
| Windows blocks it and there is no "Run anyway" | That is Smart App Control, on some Windows 11 PCs. It blocks every program that is not signed. This version cannot run there |
| It needs WebView2 | A free part of Windows from Microsoft that most PCs have. The app opens the download page for you |
| The meter is off the screen | Right-click its icon beside the clock, Move to the middle of the screen |
| "Windows does not let it write in this folder" | Move `eq2cc.exe` out of Program Files, to a folder of its own |
| "GitHub does not answer" | The meter works as before. Try again later. GitHub answers only so many questions an hour for one internet connection |
| Your friends do not see the meter when you share your screen | Share the whole screen, not only the window of the game. The meter is a window of its own |
| Anything else | Settings, About, **Report a problem**. It saves a file without names or chat. Open an [issue](../../issues) and add it |

## The four icons at the top right

<img src="docs/pictures/icon-triggers.svg" width="36" align="center" alt="Bell"> &nbsp;**Triggers.** What you want to be warned about: a big text, a voice or a bar that counts down. The app lists what the bosses said in your own fights and you switch on what you like, or you make your own. You can also share them with friends. The bell turns yellow when somebody has sent you one.

<img src="docs/pictures/icon-fights.svg" width="36" align="center" alt="Clock"> &nbsp;**History.** Every fight that was saved, sorted by zone. Show only bosses, everything, or only wipes. Click a fight to see it again with all its numbers.

<img src="docs/pictures/icon-settings.svg" width="36" align="center" alt="Gear"> &nbsp;**Settings.** Where the game is, where the log is and whether to split it, eight themes, light or dark like Windows if you want, size and see-through, whether it stays on top, what the meter shows, how loud the voice is, and where fights are saved. Under About: look for new versions, go back to the one before, and Report a problem.

<img src="docs/pictures/icon-lock.svg" width="36" align="center" alt="Padlock"> &nbsp;**Lock.** Drag the meter where you want it, then press the padlock: it can no longer be moved or resized. The other icons hide until the mouse is on the meter. Press it again to unlock.

A small blue arrow to the left of the bell means that there is a new version. Click it to see what is new.

**Size.** Pull a window by a side or a corner. A double click on a corner gives the normal size back.

The meter is on top of the game while you play. When you use another program, a browser for example, it goes behind that one, and it comes back with the game. If you want it on top of everything: Settings, Look, Keep on top, Always.

For a fight from a few minutes ago, click the ▾ beside the boss's name. The button at the bottom right copies the numbers, one line for each person, to paste into chat.

## What it does

**One person's DPS, ability by ability.** Click a name on the meter. For each ability: total, share, DPS, hits, average, smallest and biggest hit, how often it hit, crits, and double casts (ADC). Damage taken, heals and cures are one click away. Click the name of a column to sort by it, once more to turn it round.

![The breakdown of one person](docs/pictures/breakdown.png)

**Every fight, second by second.** Who did damage when, what the boss did, who cured, and how it compares with your last kill. On the left are your saved fights.

![Saved fights](docs/pictures/fights.png)

**After a wipe: what was different from your kills.**

![A wipe](docs/pictures/wipe.png)

**Triggers and timers.** The list has three tabs. **My triggers** holds what you have: for every boss, for a class, or for one zone and boss. **Learned** holds what the app found in your own fights: what bosses announce and do, and the buffs and debuffs of each class. Nothing there does anything until you switch it on, and then it is in My triggers.

![Triggers](docs/pictures/triggers.png)

**HOLD and HIT IT.** On bosses where the app has seen a shield a few times, it tells you when your hits stop doing damage and when they count again.

**Buffs and debuffs.** What each class puts on the enemy, and casts on the group, on one person or on themselves, and how long it lasts, learned from your own fights. Switch one on and it gets a bar that counts down. What weakens a boss keeps its bar when it has run out: it turns red and says "missing" until somebody casts it again. Many buffs leave nothing in the log, so not every class has some.

![Buffs and debuffs by class](docs/pictures/classes.png)

**[The library](https://github.com/DronaEQ2/eq2cc-triggers).** The third tab holds triggers that other players made. Pick a zone or a class, tick what you want and press Add: it is copied to your own, where you can change it. What you have already is marked and never overwritten. With **Send in yours** you give your own to everybody. The library is off until you switch it on. It is a list on GitHub, which you can also [read there](https://github.com/DronaEQ2/eq2cc-triggers/blob/master/TRIGGERS.md), and somebody looks at everything before it goes in. Your guild can have a library of its own: add its address in Settings, Library. Those are not checked by us.

![The library](docs/pictures/library.png)

**Share them.** Send one trigger to friends in the chat, or give them a file with all of yours. Triggers made for ACT can be read too. Making triggers for ACT is not supported.

## What it does not do

- It changes nothing in the game. In the game's folder it touches only the log, and only if you switch on **Split the log**: a log that has grown too big is then renamed. Nothing is deleted.
- It sends nothing anywhere. It goes online for two things, each only if you say yes: to look for a new version, and for the library of triggers. Both only download from GitHub, which sees your internet address, as every website does. If you send in a trigger, your own browser opens and you see everything that goes along.
- It keeps nothing outside its own folder.

To remove it, delete its folder.

## For programmers

Rust, [Tauri 2](https://tauri.app) and TypeScript. With Rust and Node installed: `cd app`, `npm ci`, `npx tauri build --no-bundle`. The program is then `target/release/eq2cc.exe`.

| Read | For |
|---|---|
| [CHANGELOG.md](CHANGELOG.md) | What is new, and what the version numbers mean |
| [docs/DESIGN.md](docs/DESIGN.md) | What it does and how it looks |
| [docs/LOG-RULES.md](docs/LOG-RULES.md) | How to read the EQ2 log correctly, and the traps |
| [docs/FIGHT-RULES.md](docs/FIGHT-RULES.md) | When a fight starts and ends, and how DPS is counted |
| [docs/SAVED-FIGHTS.md](docs/SAVED-FIGHTS.md) | How fights are saved, and how the wipe report finds its reasons |
| [docs/PART-2.md](docs/PART-2.md) | Boss warnings, triggers, timers, sharing |
| [docs/BUILD-PLAN.md](docs/BUILD-PLAN.md) | Layout of the project, and every check |

MIT licence. Fan-made, not affiliated with or endorsed by Daybreak Game Company. EverQuest II is their trademark.
