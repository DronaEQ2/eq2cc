# What's new

Versions are a.b.c: **a** is a big release, **b** something new or changed, **c** a fault put right. As long as it starts with 0, this is still being tested.

## 0.7.2

- Put right: "Show" beside the log file opened Documents if there is a space in the name of the game's folder, as in "EverQuest 2". "Report a problem" did the same with its file.
- Put right: "Change" starts in the folder of the game, and no longer where a file was last chosen for something else. Opening and saving triggers start beside the program.
- Put right: under Properties, Details, Windows named "github" as the company that made the program. It is DronaEQ2.

## 0.7.1

- **Put right: the big text, the timer bars or the meter could turn into ordinary windows with a title bar for a while**, and closing one of them ended eq2cc. Windows does that to a program that has not answered for 5 seconds, and ours waited while old fights were being saved. Now the windows never wait for that.
- Put right: after "Change folder" the meter could start at another place the next time.
- "Report a problem" also says whether the windows stood still, and for how long.

New since 0.6.0 (0.7.0 was never published):

- **What weakens the enemy**, such as an assassin's Tracing Wound or a brigand's Dispatch, is now learned from your fights too. Triggers, Learned has one page for each class: first what they put on the enemy, then what they cast on themselves and others.
- Switch one on and it gets a bar. **On a boss that bar stays when it has run out, turns red and says "missing"** until somebody casts it again. For those that tick, the bar also sees when it is gone early. "Cast by" in the form says whose: anybody's, only yours, or that of one player.
- Companions that fight for a while, such as an assassin's Shadow, are in the list too.
- At the bottom of each class page stand the short buffs that your log has never shown. The game does not write all of them.
- After this update your logs are read again once, so that all of this is there from the start.

## 0.6.0

- **eq2cc can update itself.** At each start it looks on GitHub whether there is a new version, if you say yes to that once. Then a line on the meter tells you, you see what is new, and one click does the rest. Your triggers, fights and settings stay. It never happens by itself, and never in a fight.
- If a new version does not start on your PC, the old one comes back by itself. You can also go back in Settings, About.
- Put right: since 0.5.0 the boss's name at the top of the meter had a thin frame around it.

## 0.5.0

- The countdown for Cure Curse starts when the spell is cast, not when it cures, so a cast that cured nothing counts too, and an interrupted one does not.
- It also learns how long each healer needs. It begins with 60 seconds, 50 for a Templar. Whoever casts it again sooner several times gets their own time.
- Three new themes: Sepia, Slate and Granite.
- "Like Windows" in Settings, Look: a light theme while Windows is light, and a dark one while it is dark. You choose both.
- **A library of triggers**, the third tab on the Triggers page. Tick what other players made and add it to your own. The same trigger from several people is one entry, and you choose the words. What you have already stays as it is. "Send in yours" gives your own to everybody, without names of players. Other libraries, of a guild for example, can be added in Settings, Library. It is off until you switch it on, and only downloads.
- "Split the log" in Settings, Game. The game never starts a new log, so it only grows. Switched on, a log over 64 MB, or another size you choose, is put aside with the date behind its name once the game is closed, just as ACT does it. It is off at first, and nothing is deleted.
- Settings, Game shows where the log is and how big.
- Put right: after ACT had split a log, all its fights were saved a second time, under a name like "Hero.2026.12.26". Such pairs are cleared up at the first start.
- Put right: when the log was moved away while the meter was running, the meter stood still until a restart.

## 0.4.0

- One person's abilities can be sorted by any column: click its name, and once more to turn it round. The cures too. It stays that way for the next person you click, and starts with the total again after a restart. What has only a dash is always last, and the bars keep showing the total.
- Fight details and Triggers can be resized from all four sides and corners. Sideways makes the text bigger, up and down shows more or less. A double click on a corner gives the normal size back.
- The meter can be pulled by its left side as well.

## 0.3.1

- "My group" on the page of the classes listed the buffs of "Any class" while nobody was in the group. It says again that nobody is there, or that the game is not running.

## 0.3.0

- The list on the Triggers page has two tabs. **My triggers** is what you have, and nothing else. **Learned** is what the app found in your fights: what many bosses do, the buffs of each class, and every boss by zone. Before, both stood in one list and looked alike.
- From a trigger, a link leads to everything that is known about the same boss or class.
- Many more buffs of the classes: also those that people cast on themselves, like a berserker's Adrenaline, and those the spell list gives to no class, like a shadowknight's Crusader's Faith. A buff is listed from the first time it was seen; until its length is sure, the page says so. Your old fights are read again for this at the first start.
- The bar of a buff on somebody else has their name, and two people with the same buff have a bar each.
- Something switched on under Learned and off again without changes leaves nothing behind in your list. What you switch off in My triggers stays there.

## 0.2.1

- If eq2cc is started while a copy in another folder is running, a message says so, and where that one is. Before, the running one just came to the front, and it looked as if the new copy had its triggers.
- After "Test" on the Triggers page, that window stays where it is. It went behind the window of another program. The same goes for closing one of our windows while another one is open.

## 0.2.0

- A zip with everything: the program, a read-me, the licence and the folder `starter_triggers` with some warnings and timers to begin with. They do nothing until you add them on the Triggers page, and they never write over your own.
- To update, `eq2cc.exe` alone is enough: put it over the old one.
- The Triggers page tells how to add the starter triggers, and "Open a file" begins in their folder.

## 0.1.1

- "In your group now" on the Triggers page only shows people who really are in your group. It took everybody from the last fight, so in an open zone strangers who fought nearby stood there too.
- "All classes" stays in the list while you play, and leads to every buff that is known. Before, the row for your group took its place.
- The list follows when somebody joins or leaves.

## 0.1.0

The first version for friends to test. It has only been tested on EQ2 Live servers.

- A small meter over the game: DPS, HPS and cures of your group, with a countdown for Cure Curse.
- Click a person for every ability: hits, average, biggest, crits, double casts, ticks, and what was avoided.
- Every fight is saved. A Summary and a Story for each one, and for a wipe what was different from your kills.
- Triggers and timers: what a boss announces, buffs of others, your own words. The app learns the bosses from your fights, and the buffs of each class from what the log says and from what they do. The list puts the zone you are in first, has buttons for Solo, Heroic and the other kinds of zones, and can show only what is switched on.
- HOLD, IMMUNE and HIT IT when a boss is shielded, on bosses where it saw that a few times.
- Five themes.
- A padlock keeps the meter in its place.
- On top only while you play. Other programs come in front of it, and the fight details, triggers and settings have a button on the taskbar. Settings, Look has "Always" for on top of everything.
- If EverQuest II is not found or is there more than once, a window helps.
- Everything is kept beside `eq2cc.exe`. Give a friend your `triggers.json` and they have your triggers, with the times.
- Settings, About, Report a problem saves a file you can send. It has no names and no chat in it.
