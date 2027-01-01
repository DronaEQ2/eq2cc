//! Giving triggers to others, and what others give. Nothing that comes in does anything before the player adds it.
use crate::{triggers, warn::{self, Facts, Pic}};
use base64::{engine::general_purpose::STANDARD, Engine};
use eq2_parser::{boss::{Cue, Timing}, buffs::{chat, Book, Channel}, share::{self, Act}, trigger::{compile, Place, Trigger, When, Whom}, Spells};
use eq2_store::Store;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, io::{Read, Write}, path::{Path, PathBuf}, sync::Mutex};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::DialogExt;

/// The text for Discord begins with this.
const MARK: &str = "EQ2TRIGGERS1:";
/// More than this is no list of triggers.
const LARGEST: u64 = 2 << 20;
/// So many may wait. The oldest go first.
const WAITING: usize = 40;
/// A timer belongs to a trigger that the same person sent within this many seconds.
const TOGETHER: i64 = 120;

/// One trigger from somebody else.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Got { pub t: Trigger,
    /// The time it came with. Only used where the meter has not learned a better one.
    #[serde(default)] pub secs: Option<(i64, i64)>,
    /// It comes again and again in that time. Only the library asks.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")] pub every: bool,
    /// In ACT's words: what it listens for, in which zone, and the name of its timer, which comes separately.
    #[serde(default)] pattern: String, #[serde(default)] zone: String, #[serde(default)] timer: Option<String> }
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Item { id: u64, from: String,
    /// group, raid, guild, chat, file, text
    how: String, at: i64, list: Vec<Got> }
#[derive(Serialize, Deserialize)]
struct Kept { group: bool, raid: bool, guild: bool, everywhere: bool, always: Vec<String>, never: Vec<String>, next: u64, items: Vec<Item> }
impl Default for Kept { fn default() -> Self { Kept { group: true, raid: true, guild: true, everywhere: false, always: vec![], never: vec![], next: 1, items: vec![] } } }
/// Triggers in our own words, for a file or for Discord.
#[derive(Serialize, Deserialize)]
struct Pack { eq2triggers: u8, triggers: Vec<Got>, /** For the library: who made them. */ #[serde(default, skip_serializing_if = "String::is_empty")] by: String }

#[derive(Default)]
pub struct Post { file: Option<PathBuf>, kept: Kept,
    /// Timers whose trigger has not come yet: from whom, when.
    loose: Vec<(String, i64, Act)>,
    /// What went wrong with the last file or text.
    notice: String,
    /// Something came during a fight and was not told yet.
    untold: bool }
pub type Shared = Mutex<Post>;

fn is_name(n: &str) -> bool { (2..=20).contains(&n.chars().count()) && n.chars().all(char::is_alphabetic) }
impl Post {
    pub fn new(file: Option<PathBuf>) -> Post { Post { kept: file.as_deref().and_then(warn::read).unwrap_or_default(), file, ..Post::default() } }
    fn save(&self) { if let Some(p) = &self.file { warn::write(p, &self.kept); } }
    pub fn waiting(&self) -> usize { self.kept.items.len() }
    fn put(&mut self, from: &str, how: &str, at: i64, list: Vec<Got>) {
        if list.is_empty() { return; } let k = &mut self.kept;
        // The same one twice, for example in the group and in the guild: the newer counts.
        if let [one] = &list[..] { k.items.retain(|i| !(i.from == from && i.list.len() == 1 && i.list[0].pattern == one.pattern && i.list[0].t.when == one.t.when)); }
        k.items.push(Item { id: k.next, from: from.into(), how: how.into(), at, list }); k.next += 1; if k.items.len() > WAITING { k.items.remove(0); }
    }
    fn takes(&self, who: &str, c: Channel) -> bool { let k = &self.kept; !k.never.iter().any(|n| n.eq_ignore_ascii_case(who)) && (k.everywhere || match c { Channel::Group => k.group, Channel::Raid => k.raid, Channel::Guild => k.guild, Channel::Other => false }) }
    /// New lines of the log. True if something came.
    fn hear(&mut self, lines: &[String], me: &str) -> bool {
        let mut news = false;
        for l in lines { if !l.contains("<Trigger ") && !l.contains("<Spell ") { continue; }
            let Some((t, s)) = eq2_parser::line::split_time(l) else { continue }; let Some((who, c, said)) = chat(s, me) else { continue }; if who == me || !self.takes(who, c) { continue; }
            let how = match c { Channel::Group => "group", Channel::Raid => "raid", Channel::Guild => "guild", Channel::Other => "chat" }; for a in share::read(said) { news |= self.act(who, how, t, a); } }
        if news { self.save(); } news
    }
    /// One line of ACT. The trigger and its timer find each other by the name, whichever comes first.
    fn act(&mut self, who: &str, how: &str, at: i64, a: Act) -> bool {
        self.loose.retain(|l| at - l.1 <= TOGETHER);
        if let Act::Timer { name, .. } = &a {
            let to = self.kept.items.iter_mut().rev().filter(|i| i.from == who && at - i.at <= TOGETHER).flat_map(|i| &mut i.list).find(|g| g.timer.as_ref().is_some_and(|n| n.eq_ignore_ascii_case(name)));
            match to { Some(g) => { join(g, &a); return true; } None => { self.loose.push((who.into(), at, a)); if self.loose.len() > 50 { self.loose.remove(0); } return false; } }
        }
        let Some(mut g) = got(&a) else { return false }; if let Some(i) = self.loose.iter().position(|l| l.0 == who && matches!(&l.2, Act::Timer { name, .. } if g.timer.as_ref().is_some_and(|n| n.eq_ignore_ascii_case(name)))) { join(&mut g, &self.loose.remove(i).2); }
        self.put(who, how, at, vec![g]); true
    }
}
fn got(a: &Act) -> Option<Got> { let Act::Trigger { pattern, said, sound, zone, timer } = a else { return None }; Some(Got { t: share::trigger(pattern, said, *sound, timer.as_deref()).tidy(), secs: None, every: false, pattern: pattern.clone(), zone: zone.clone(), timer: timer.clone() }) }
fn join(g: &mut Got, a: &Act) {
    let Act::Timer { secs, early, colour, note, .. } = a else { return }; let (range, note) = share::between(note); g.secs = Some(range.unwrap_or((*secs, *secs))); g.t.colour = *colour; g.t.note = note.into(); g.timer = None;
    if *early > 0 { (g.t.early, g.t.early_secs) = (true, *early); }
}
/// Everything in a text: our own words, those of ACT, or its settings file.
fn read(text: &str) -> Result<Vec<Got>, String> {
    let text = text.trim_start_matches('\u{feff}').trim(); let none = || "There is no trigger in that.".to_string();
    // Somebody's own `triggers.json`: what they learned goes along, names of people do not.
    #[derive(Deserialize)] struct Whole { triggers: Vec<Trigger> }
    let whole = |b: &[u8]| Some(serde_json::from_slice::<Whole>(b).ok()?.triggers.into_iter().filter(|t| t.on).map(|t| { let k = t.learned.clone().unwrap_or(Timing::Unknown); let secs = t.secs.or(match k { Timing::After { lo, hi, .. } | Timing::Every { lo, hi } => Some((lo, hi)), _ => None }); give(&t, &k, secs) }).take(share::MANY).filter_map(safe).collect::<Vec<_>>());
    let pack = |b: &[u8]| -> Result<Vec<Got>, String> { let Ok(p) = serde_json::from_slice::<Pack>(b) else { return whole(b).ok_or_else(none); }; Ok(p.triggers.into_iter().take(share::MANY).filter_map(safe).collect()) };
    let list = if let Some((_, r)) = text.split_once(MARK) {
        let r: String = r.chars().filter(|c| !c.is_whitespace()).take_while(|c| c.is_ascii_alphanumeric() || "+/=".contains(*c)).collect(); let b = STANDARD.decode(r).map_err(|_| "A part of that text is missing.")?;
        let mut out = vec![]; flate2::read::DeflateDecoder::new(&b[..]).take(LARGEST).read_to_end(&mut out).map_err(|_| "A part of that text is missing.")?; pack(&out)?
    } else if text.starts_with('{') { pack(text.as_bytes())? } else {
        let all = share::read(text); let mut v: Vec<Got> = all.iter().filter_map(got).collect();
        for a in &all { if let Act::Timer { name, .. } = a { for g in v.iter_mut().filter(|g| g.timer.as_ref().is_some_and(|n| n.eq_ignore_ascii_case(name))) { join(g, a); } } } v
    };
    if list.is_empty() { Err(none()) } else { Ok(list) }
}
/// Whatever somebody wrote into a file is made to fit. None: it makes no sense at all.
pub fn safe(g: Got) -> Option<Got> {
    let short = |s: &str| !s.is_empty() && s.chars().count() <= 200; let text = |s: &str| !s.is_empty() && s.len() <= 1000;
    let fine = match &g.t.when { When::Cue { cue: Cue::Message { text: x } } => text(x), When::Cue { cue: Cue::Says { who, text: x } } => short(who) && text(x), When::Cue { cue: Cue::Hit { from, name } } => short(from) && short(name), When::Chat { text: x, .. } | When::Line { text: x, .. } | When::Hand { text: x } => text(x), When::Ability { name, by } => short(name) && by.len() <= 60, When::Save { spell } => spell.len() <= 200, When::Buff { spell } => short(spell), When::Shield { .. } => false }
        && match &g.t.place { Place::General => true, Place::Class { class } => class.len() <= 20, Place::Zone { zone } => short(zone), Place::Boss { boss, zones } => short(boss) && (1..=8).contains(&zones.len()) && zones.iter().all(|z| short(z)) };
    let sound = if ["Ding", "Chimes", "Chord", "Notify", "Alarm"].contains(&g.t.sound.as_str()) { g.t.sound.clone() } else { String::new() };
    let span = |s: Option<(i64, i64)>| s.filter(|(a, b)| 1 <= *a && a <= b && *b <= 3600);
    fine.then(|| Got { secs: span(g.secs), every: g.every, pattern: String::new(), zone: String::new(), timer: None, t: Trigger { id: 0, on: true, sound, secs: span(g.t.secs), from: String::new(), learned: None, ..g.t }.tidy() })
}

/// What a trigger is for others: without names of people, and with the time this meter has learned.
/// An attack that is known by the message before it is given as that message. Who gets it may never have met the boss.
fn give(t: &Trigger, timing: &Timing, secs: Option<(i64, i64)>) -> Got {
    let mut t = Trigger { id: 0, on: true, from: String::new(), learned: None, ..t.clone() }; let mut secs = secs; if matches!(t.whom, Whom::One(_)) { t.whom = Whom::Anybody; } if let When::Ability { by, .. } = &mut t.when { if by != "me" { by.clear(); } }
    if let (When::Cue { cue }, Timing::Told { by, lo, hi }) = (&mut t.when, timing) { *cue = by.clone(); secs = t.secs.or(Some((*lo, *hi)).filter(|s| s.1 > 1)); }
    Got { every: matches!(timing, Timing::Every { .. }), t, secs, pattern: String::new(), zone: String::new(), timer: None }
}
pub fn mine(app: &AppHandle, ids: &[u64]) -> Vec<Got> {
    let spells = triggers::spells(app); let book = Book::new(&spells); let list: Vec<Trigger> = { let s = app.state::<warn::Shared>(); let w = s.lock().unwrap(); w.list().iter().filter(|t| ids.contains(&t.id)).cloned().collect() };
    triggers::store(app, |s| list.iter().map(|t| { let a = Facts::of(s, &triggers::home(t), &[t], &spells).arm(t, &book, &spells); give(t, &a.timing, triggers::span(&a)) }).collect())
}
fn pack(list: Vec<Got>) -> String { serde_json::to_string_pretty(&Pack { eq2triggers: 1, triggers: list, by: String::new() }).unwrap_or_default() }
pub fn squeezed(list: Vec<Got>, by: &str) -> String { let mut e = flate2::write::DeflateEncoder::new(vec![], flate2::Compression::best()); let _ = e.write_all(serde_json::to_string(&Pack { eq2triggers: 1, triggers: list, by: by.into() }).unwrap_or_default().as_bytes()); format!("{MARK}{}", STANDARD.encode(e.finish().unwrap_or_default())) }

/// `chat`: the lines for the game, or why there are none. `text`: for Discord.
#[derive(Serialize)]
pub struct Out { chat: Vec<String>, problem: String, text: String }
#[tauri::command]
pub async fn share_page(app: AppHandle, ids: Vec<u64>) -> Out {
    let list = mine(&app, &ids); let (chat, problem) = match &list[..] { [one] => share::write(&one.t, one.t.secs.or(one.secs)).map_or_else(|e| (vec![], e.to_string()), |l| (l, String::new())), _ => (vec![], String::new()) };
    Out { chat, problem, text: squeezed(list, "") }
}
#[tauri::command(async)]
pub fn share_file(app: AppHandle, ids: Vec<u64>, name: String) {
    let text = pack(mine(&app, &ids)); let name: String = name.chars().map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { ' ' } else { c }).take(80).collect();
    app.clone().dialog().file().set_directory(crate::home::windows_way(&crate::home::beside())).set_title("Save the triggers").set_file_name(format!("{} triggers.json", name.trim())).add_filter("Triggers", &["json"]).save_file(move |p| if let Some(p) = p.and_then(|p| p.into_path().ok()) { let _ = std::fs::write(p, text); });
}

/// What fits in the list at home: a boss that does or says this, in the zone it came with.
struct Homes { cues: Vec<(Cue, Place)>, zones: Vec<String> }
fn bare(z: &str) -> &str { z.split(" [").next().unwrap_or(z).trim() }
impl Homes {
    fn of(s: &Store, items: &[Item], own: &[Trigger]) -> Homes {
        let named: Vec<&str> = items.iter().flat_map(|i| &i.list).filter(|g| !g.pattern.is_empty()).map(|g| g.zone.trim()).collect(); let all = s.zones(); let mut cues = vec![];
        if !named.is_empty() { cues.extend(s.general().into_iter().map(|r| (r.cue, Place::General))); }
        for z in &all { if named.iter().any(|n| n.eq_ignore_ascii_case(&z.zone) || n.eq_ignore_ascii_case(bare(&z.zone))) { for b in &z.bosses { cues.extend(s.boss(&b.boss, &z.zone).into_iter().map(|r| (r.cue, Place::Boss { boss: b.boss.clone(), zones: vec![z.zone.clone()] }))); } } }
        for t in own { if let When::Cue { cue } = &t.when { if !cues.iter().any(|(c, p)| c == cue && (Trigger { place: p.clone(), ..t.clone() }).same(t)) { cues.push((cue.clone(), t.place.clone())); } } }
        Homes { cues, zones: all.into_iter().map(|z| z.zone).collect() }
    }
    /// ACT's words as ours, if there is one thing here that they mean. Otherwise it stays a pattern for a line of the log.
    fn settle(&self, g: &Got) -> Trigger {
        let mut t = g.t.clone(); if g.pattern.is_empty() { return t; } let zone = g.zone.trim();
        if let Ok(r) = compile(&g.pattern, true) {
            let near = |p: &Place| match p { Place::Boss { zones, .. } => zones.iter().any(|z| z.eq_ignore_ascii_case(zone)), _ => zone.eq_ignore_ascii_case("general") }; let close = |p: &Place| match p { Place::Boss { zones, .. } => zones.iter().any(|z| bare(z).eq_ignore_ascii_case(zone)), _ => false };
            for is in [&near as &dyn Fn(&Place) -> bool, &close] { let mut hits: Vec<(&Cue, &Place)> = vec![]; for (c, p) in self.cues.iter().filter(|x| is(&x.1)) { if share::fits(&r, c) && !hits.iter().any(|h| h.0 == c) { hits.push((c, p)); } }
                if let [(c, p)] = hits[..] { t.when = When::Cue { cue: c.clone() }; t.place = p.clone(); t.anybody = true; return t; } }
        }
        let known = self.zones.iter().find(|z| z.eq_ignore_ascii_case(zone)).or_else(|| self.zones.iter().find(|z| bare(z).eq_ignore_ascii_case(zone)));
        t.place = match known { Some(z) => Place::Zone { zone: z.clone() }, None if zone.contains(": ") || zone.contains(" [") => Place::Zone { zone: zone.into() }, None => Place::General }; t
    }
}

/// One trigger as the page shows it.
#[derive(Serialize)]
struct Seen { t: Trigger, lo: Option<i64>, hi: Option<i64>, problem: Option<String>,
    /// The timer that somebody still has to send.
    missing: bool,
    /// What the player has for the same thing already.
    have: Option<Trigger>, have_lo: Option<i64>, have_hi: Option<i64>, pic: Option<Pic> }
#[derive(Serialize)]
struct Shown { id: u64, from: String, how: String, at: i64, list: Vec<Seen> }
#[derive(Serialize)]
pub struct Inbox { items: Vec<Shown>, group: bool, raid: bool, guild: bool, everywhere: bool, always: Vec<String>, never: Vec<String>, notice: String }

fn look(s: &Store, items: &[Item], own: &[Trigger], spells: &Spells) -> Vec<Shown> {
    let homes = Homes::of(s, items, own); let book = Book::new(spells); let mut facts: HashMap<String, Facts> = HashMap::new();
    items.iter().map(|i| Shown { id: i.id, from: i.from.clone(), how: i.how.clone(), at: i.at, list: i.list.iter().map(|g| {
        let mut t = homes.settle(g); let f = facts.entry(triggers::home(&t)).or_insert_with(|| Facts::of(s, &triggers::home(&t), &[&t], spells)); if f.general.is_empty() && matches!((&t.when, &t.place), (When::Cue { .. }, Place::General)) { *f = Facts::of(s, "", &[&t], spells); }
        // The time it came with only counts where this meter knows none, or a clearly different one.
        let a = f.arm(&Trigger { secs: None, ..t.clone() }, &book, spells); let learned = triggers::span(&a); let secs = t.secs.or(g.secs); t.secs = secs.filter(|x| learned.is_none_or(|l| x.0 < l.0 || x.1 > l.1)); let shown = t.secs.or(learned).filter(|_| t.timer);
        let have = own.iter().find(|o| o.same(&t)).cloned(); let hs = have.as_ref().filter(|h| h.timer).and_then(|h| h.secs.or(learned));
        let problem = match &t.when { When::Line { text, regex } | When::Chat { text, regex } => compile(text, *regex).err().map(String::from), When::Hand { text } => compile(text, false).err().map(String::from), _ => None };
        Seen { lo: shown.map(|x| x.0), hi: shown.map(|x| x.1), problem, missing: g.timer.is_some(), have, have_lo: hs.map(|x| x.0), have_hi: hs.map(|x| x.1), pic: a.pic, t }
    }).collect() }).collect()
}
fn shown(app: &AppHandle, items: &[Item]) -> Vec<Shown> { let spells = triggers::spells(app); let own = app.state::<warn::Shared>().lock().unwrap().list().to_vec(); triggers::store(app, |s| look(s, items, &own, &spells)) }

#[tauri::command]
pub async fn inbox(app: AppHandle) -> Inbox {
    let (items, k, notice) = { let s = app.state::<Shared>(); let mut b = s.lock().unwrap(); let n = std::mem::take(&mut b.notice); (b.kept.items.clone(), Kept { always: b.kept.always.clone(), never: b.kept.never.clone(), items: vec![], ..b.kept }, n) };
    let mut items = shown(&app, &items); items.reverse(); Inbox { items, group: k.group, raid: k.raid, guild: k.guild, everywhere: k.everywhere, always: k.always, never: k.never, notice }
}
/// Adds what waits. `theirs`: also instead of what the player has. `only`: one of several.
fn add(app: &AppHandle, id: u64, theirs: bool, only: Option<usize>) {
    let Some(item) = app.state::<Shared>().lock().unwrap().kept.items.iter().find(|i| i.id == id).cloned() else { return }; let seen = shown(app, &[item]).remove(0);
    let from = match seen.how.as_str() { "file" => "a file".to_string(), "text" => "a text".into(), _ => seen.from.clone() };
    { let s = app.state::<warn::Shared>(); let mut w = s.lock().unwrap(); for (_, x) in seen.list.into_iter().enumerate().filter(|(i, x)| x.problem.is_none() && only.is_none_or(|o| o == *i) && (theirs || x.have.is_none())) { let id = x.have.map_or(0, |h| h.id); w.keep(Trigger { id, on: true, from: from.clone(), ..x.t }); } }
    drop_item(app, id, only);
}
fn drop_item(app: &AppHandle, id: u64, only: Option<usize>) {
    let s = app.state::<Shared>(); let mut b = s.lock().unwrap(); match only { Some(o) => { if let Some(i) = b.kept.items.iter_mut().find(|i| i.id == id) { if o < i.list.len() { i.list.remove(o); } } b.kept.items.retain(|i| !i.list.is_empty()); } None => b.kept.items.retain(|i| i.id != id) } b.save();
}
/// `what`: "add", "theirs" or "no".
#[tauri::command]
pub async fn answer(app: AppHandle, id: u64, what: String, only: Option<usize>) { match what.as_str() { "add" => add(&app, id, false, only), "theirs" => add(&app, id, true, only), _ => drop_item(&app, id, only) } news(&app); triggers::remember(&app); }
#[tauri::command(async)]
pub fn listen_in(app: AppHandle, what: String, on: bool) {
    { let s = app.state::<Shared>(); let mut b = s.lock().unwrap(); let k = &mut b.kept; match what.as_str() { "group" => k.group = on, "raid" => k.raid = on, "guild" => k.guild = on, _ => k.everywhere = on } b.save(); } news(&app);
}
/// `list`: "always" or "never". A name is only in one of them.
#[tauri::command(async)]
pub fn person(app: AppHandle, list: String, name: String, on: bool) {
    { let s = app.state::<Shared>(); let mut b = s.lock().unwrap(); let k = &mut b.kept; let mut c = name.trim().chars(); let name: String = c.next().map(|f| f.to_uppercase().chain(c.flat_map(char::to_lowercase)).collect()).unwrap_or_default();
        k.always.retain(|n| *n != name); k.never.retain(|n| *n != name); if on && is_name(&name) { let l = if list == "always" { &mut k.always } else { &mut k.never }; if l.len() < 100 { l.push(name); l.sort(); } } b.save(); } news(&app);
}
fn news(app: &AppHandle) { triggers::changed(app); let n = app.state::<Shared>().lock().unwrap().waiting(); let _ = app.emit("waiting", n); }
#[tauri::command(async)]
pub fn waiting(state: tauri::State<Shared>) -> usize { state.lock().unwrap().waiting() }

fn take(app: &AppHandle, how: &str, from: &str, text: &str) {
    let r = read(text); { let s = app.state::<Shared>(); let mut b = s.lock().unwrap(); match r { Ok(l) => { b.put(from, how, warn::ms() / 1000, l); b.notice.clear(); b.save(); } Err(e) => b.notice = e } } news(app);
}
/// `text` None: what was copied last.
#[tauri::command]
pub async fn paste_triggers(app: AppHandle, text: Option<String>) { let text = text.unwrap_or_else(|| arboard::Clipboard::new().and_then(|mut c| c.get_text()).unwrap_or_default()); take(&app, "text", "", &text.chars().take(LARGEST as usize).collect::<String>()); }
/// A file that was dropped on the meter, or chosen.
pub fn take_file(app: &AppHandle, p: &Path) {
    let name = p.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned()); let small = p.metadata().is_ok_and(|m| m.is_file() && m.len() <= LARGEST);
    // Only looked at if it can be one of these, and never run.
    let text = if small && ["json", "xml", "txt"].iter().any(|e| p.extension().is_some_and(|x| x.eq_ignore_ascii_case(e))) { std::fs::read(p).ok().map(|b| String::from_utf8_lossy(&b).into_owned()) } else { None };
    take(app, "file", &name, &text.unwrap_or_default());
}
#[tauri::command(async)]
pub fn open_triggers_file(app: AppHandle) { 
    // The starter triggers of the zip lie beside the program.
    let starter = crate::home::beside().join("starter_triggers"); let at = if starter.is_dir() { starter } else { crate::home::beside() };
    app.clone().dialog().file().set_directory(crate::home::windows_way(&at)).set_title("Triggers from somebody").add_filter("Triggers", &["json", "xml", "txt"]).pick_file(move |p| if let Some(p) = p.and_then(|p| p.into_path().ok()) { take_file(&app, &p); }); }
pub fn dropped(app: &AppHandle, files: &[PathBuf]) { for p in files.iter().take(5) { take_file(app, p); } let app = app.clone(); tauri::async_runtime::spawn(async move { let _ = triggers::open_triggers(app, Some("inbox".into())).await; }); }

/// The new lines of the log. In a fight nothing is added and nothing blinks, not even from somebody the player always takes them from.
pub fn listen(app: &AppHandle, lines: &[String], me: &str, fighting: bool) {
    let ready: Vec<u64> = { let s = app.state::<Shared>(); let mut b = s.lock().unwrap(); b.untold |= b.hear(lines, me); if fighting { return; } let came = std::mem::take(&mut b.untold); let now = warn::ms() / 1000;
        // Its timer comes in the next line of the chat.
        let v: Vec<u64> = b.kept.items.iter().filter(|i| b.kept.always.contains(&i.from) && (now - i.at > 10 || i.list.iter().all(|g| g.timer.is_none()))).map(|i| i.id).collect(); if v.is_empty() && !came { return; } v };
    for id in ready { add(app, id, false, None); } news(app);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn all_starter_triggers_of_the_zip_can_be_read() {
        let text = include_str!("../../../package/starter_triggers/starter_triggers.json"); let all = serde_json::from_str::<serde_json::Value>(text).unwrap()["triggers"].as_array().unwrap().len();
        assert!(all >= 5); assert_eq!(read(text).unwrap().len(), all);
    }
    fn line(who: &str, to: &str, said: &str) -> String { format!("(1798027600)[Wed Dec 23 12:06:40 2026] \\aPC 5 {who}:{who}\\/a says to the {to}, \"{said}\"") }
    fn duck() -> Trigger { Trigger { timer: true, note: "Hide".into(), ..Trigger::new(When::Cue { cue: Cue::Message { text: "Grak's tail will soon destroy you! Duck!".into() } }, Place::Boss { boss: "Grak".into(), zones: vec!["Pit: Deep Hole [Heroic]".into()] }, "Duck") } }
    #[test] fn a_trigger_and_its_timer_come_in_two_lines_of_chat() {
        let l = share::write(&duck(), Some((13, 18))).unwrap(); let (a, b) = (line("Scout1", "group", &l[0]), line("Scout1", "group", &l[1]));
        for order in [[a.clone(), b.clone()], [b.clone(), a.clone()]] { let mut x = Post::default(); assert!(x.hear(&order, "Hero")); assert_eq!(x.waiting(), 1); let g = &x.kept.items[0].list[0]; assert_eq!((g.secs, g.timer.is_none(), g.t.note.as_str(), g.t.words.as_str()), (Some((13, 18)), true, "Hide", "Duck")); }
        // Somebody else's timer of the same name is not its timer, and one's own lines are not news.
        let mut x = Post::default(); x.hear(&[a.clone(), line("Bob", "group", &l[1])], "Hero"); assert_eq!(x.kept.items[0].list[0].secs, None); x.hear(std::slice::from_ref(&a), "Hero"); assert_eq!(x.waiting(), 1); assert!(!Post::default().hear(&["(1798027600)[Wed Dec 23 12:06:40 2026] You say to the group, \"".to_string() + &l[0] + "\""], "Hero"));
    }
    #[test] fn only_from_where_and_whom_the_player_wants() {
        let l = share::write(&duck(), None).unwrap(); let mut x = Post::default(); assert!(!x.hear(&[line("Scout1", "nobody", &l[0])], "Hero")); x.kept.everywhere = true; assert!(x.hear(&[line("Scout1", "nobody", &l[0])], "Hero"));
        x.kept.never.push("Scout1".into()); assert!(!x.hear(&[line("Scout1", "raid", &l[0])], "Hero")); x.kept.everywhere = false; x.kept.guild = false; assert!(!x.hear(&[line("Bob", "guild", &l[0])], "Hero")); assert!(x.hear(&[line("Bob", "raid", &l[0])], "Hero"));
        for i in 0..60 { x.hear(&[line("Bob", "raid", &format!("<Trigger R=\"number {}\" />", "x".repeat(i + 1)))], "Hero"); } assert_eq!(x.waiting(), WAITING);
    }
    #[test] fn somebodys_own_triggers_file_can_be_opened_as_it_is() {
        let m = Cue::Message { text: "Grak rears up!".into() }; let hit = Trigger { id: 4, whom: Whom::One("Bob".into()), from: "Bob".into(), when: When::Cue { cue: Cue::hit("Grak", "Stomp") }, learned: Some(Timing::Told { by: m.clone(), lo: 5, hi: 6 }), words: "Run".into(), ..duck() };
        let list = [Trigger { id: 1, learned: Some(Timing::After { lo: 13, hi: 18, then: None }), ..duck() }, hit, Trigger { id: 5, on: false, ..duck() }, Trigger { id: 6, on: true, ..Trigger::shield() }];
        let l = read(&serde_json::json!({ "all": true, "next": 7, "triggers": list }).to_string()).unwrap(); assert_eq!(l.iter().map(|g| (g.t.id, g.t.words.as_str(), g.secs)).collect::<Vec<_>>(), [(0, "Duck", Some((13, 18))), (0, "Run", Some((5, 6)))], "what is switched off stays with its owner, and everybody has the one for shields");
        assert_eq!(l[1].t.when, When::Cue { cue: m }, "known by the message before it"); assert!(!serde_json::to_string(&l).unwrap().contains("Bob")); assert!(read("{}").is_err()); assert!(read("{\"triggers\": 5}").is_err());
    }
    #[test] fn a_text_for_discord_and_a_file_come_back() {
        let t = Trigger { whom: Whom::One("Bob".into()), id: 7, on: false, from: "Bob".into(), ..duck() }; let g = give(&t, &Timing::Unknown, Some((13, 18))); assert!(!serde_json::to_string(&g).unwrap().contains("Bob"));
        let text = squeezed(vec![g.clone(), g.clone()], ""); for x in [text.clone(), format!("here: {text}\n"), pack(vec![g.clone(), g.clone()])] { let l = read(&x).unwrap(); assert_eq!(l.len(), 2); assert_eq!((l[0].t.id, l[0].t.on, l[0].secs, l[0].t.words.as_str()), (0, true, Some((13, 18)), "Duck")); }
        for bad in ["", "hello", "{}", "{\"eq2triggers\":1,\"triggers\":[]}", "EQ2TRIGGERS1:", "EQ2TRIGGERS1:abcd", &text[..text.len() / 2]] { assert!(read(bad).is_err(), "{bad}"); }
        // What was put into a file by hand cannot name a file or run for days.
        let mut g = g; g.t.sound = "C:\\x.wav".into(); g.secs = Some((5, 99999)); g.t.colour = 200; let l = read(&pack(vec![g])).unwrap(); assert_eq!((l[0].t.sound.as_str(), l[0].secs, l[0].t.colour), ("", None, 4));
    }
    #[test] fn it_finds_the_boss_it_is_about() {
        let t = duck(); let When::Cue { cue } = t.when.clone() else { panic!() }; let other = Cue::Message { text: "Grak readies a kick!".into() }; let h = Homes { cues: vec![(cue.clone(), t.place.clone()), (other, t.place.clone())], zones: vec!["Pit: Deep Hole [Heroic]".into()] };
        let g = |l: &str| read(l).unwrap().remove(0); let mine = g(&share::write(&t, None).unwrap()[0]); let s = h.settle(&mine); assert_eq!((&s.when, &s.place), (&t.when, &t.place)); assert!(s.same(&t));
        // Without the brackets, as ACT knows the zone in older logs, and with words that fit two things.
        let s = h.settle(&g("<Trigger R=\"tail will soon\" SD=\"Down\" ST=\"3\" C=\"Pit: Deep Hole\" T=\"F\" TN=\"\" />")); assert_eq!((s.when, s.words.as_str()), (When::Cue { cue }, "Down"));
        let s = h.settle(&g("<Trigger R=\"Grak\" SD=\"x\" ST=\"3\" C=\"Pit: Deep Hole [Heroic]\" />")); assert_eq!((s.when, s.place), (When::Line { text: "Grak".into(), regex: false }, Place::Zone { zone: "Pit: Deep Hole [Heroic]".into() }));
        assert_eq!(h.settle(&g("<Trigger R=\"Grak's tail will\" C=\"General\" />")).place, Place::General);
    }
    #[test] fn an_attack_is_given_as_the_message_before_it() {
        let by = Cue::Message { text: "Grak draws breath!".into() }; let t = Trigger { when: When::Cue { cue: Cue::Hit { from: "Grak".into(), name: "Fire".into() } }, ..duck() };
        let g = give(&t, &Timing::Told { by: by.clone(), lo: 6, hi: 7 }, Some((6, 7))); assert_eq!((g.t.when, g.secs), (When::Cue { cue: by }, Some((6, 7))));
    }
}
