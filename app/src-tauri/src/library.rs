//! The library: triggers that others made, from one or more projects on GitHub. The player looks through them and picks, and what is picked becomes a trigger of their own.
//! Off until somebody switches it on. It only gets one file per library, `library.json`, and keeps the last copy, so it works without a connection too.
//! Nothing is sent from here. "Send in" opens a page of GitHub in the browser, where the player presses the button.
use crate::{share::{self, Got}, triggers, warn::{self, Facts, Pic}, web::{self, Why}};
use eq2_parser::{boss::{Cue, Timing, SOMEBODY}, buffs::Book, parse_line, trigger::{compile, Ears, Place, Trigger, When, Whom}, Spells};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::PathBuf, sync::{Arc, Mutex}};
use tauri::{AppHandle, Emitter, Manager};

/// The one that comes with the app. Everything in it is looked at by a person before it is there.
pub const OURS: &str = "DronaEQ2/eq2cc-triggers";
/// More than this is no library.
const LARGEST: usize = 8 << 20; const MOST: usize = 5000; const LIBRARIES: usize = 12;
/// How old the last copy gets before a new one is fetched by itself, in seconds. Only when the page is opened.
const AGAIN: i64 = 6 * 3600;
/// Longer addresses are cut by Windows or by browsers. Then the player pastes the text.
const ADDRESS: usize = 1900;

/// One trigger as somebody sent it in. The file has the shape of our own trigger files, so one of those is a library too.
#[derive(Clone, Deserialize)]
struct Rec { #[serde(flatten)] g: Got, #[serde(default)] by: String,
    /// How many people sent the same, and when the last one did.
    #[serde(default = "one")] people: u32, #[serde(default)] at: String }
fn one() -> u32 { 1 }
#[derive(Default, Clone)]
/// `count`: how many are left when the same ones are one.
struct Shelf { name: String, by: String, list: Vec<Rec>, count: usize }
fn line(s: &str, n: usize) -> String { s.chars().filter(|c| !c.is_control()).take(n).collect::<String>().trim().into() }
/// None: that is no library. One bad trigger in it does not spoil the others.
fn shelf(b: &[u8]) -> Option<Shelf> {
    #[derive(Deserialize)] struct Whole { eq2triggers: u8, #[serde(default)] name: String, #[serde(default)] by: String, triggers: Vec<serde_json::Value> }
    let w: Whole = serde_json::from_slice(b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(b)).ok()?; if w.eq2triggers != 1 { return None; } let today = chrono::Local::now().date_naive() + chrono::Days::new(1);
    let list = w.triggers.into_iter().take(MOST).filter_map(|v| { let mut r: Rec = serde_json::from_value(v).ok()?; r.g = share::safe(r.g)?; if matches!(r.g.t.whom, Whom::One(_)) { r.g.t.whom = Whom::Anybody; }
        let by = if r.by.is_empty() { &w.by } else { &r.by }; r.by = line(by, 24); r.people = r.people.clamp(1, 100_000); if !r.at.parse::<chrono::NaiveDate>().is_ok_and(|d| d <= today) { r.at.clear(); } Some(r) }).collect();
    let mut s = Shelf { name: line(&w.name, 40), by: line(&w.by, 24), list, count: 0 }; s.count = merge(&[("", &s)]).len(); Some(s)
}

/// One way to be told of it: words, voice, whom it is about.
#[derive(Debug, Clone, Serialize)]
struct Way { t: Trigger, by: String, people: u32, at: String }
/// One thing to be told of, from everybody who sent it.
#[derive(Debug, Clone)]
struct Entry { ways: Vec<Way>, people: u32, at: String, lib: String, secs: Option<(i64, i64)>, /** Everybody after the first. */ with: Vec<String> }
fn told_alike(a: &Trigger, b: &Trigger) -> bool { let f = |s: &str| s.trim().to_lowercase(); f(&a.words) == f(&b.words) && f(a.spoken()) == f(b.spoken()) && (a.show, a.say, a.timer) == (b.show, b.say, b.timer) && a.whom == b.whom && a.play == b.play }
/// The time that most of them agree on. What comes from the game differs a little from fight to fight, so ranges that touch are put together; one that is far off is left out.
/// How long a buff lasts differs with the gear of whoever casts it: there the middle one counts.
fn together(when: &When, v: &[((i64, i64), u32)]) -> Option<(i64, i64)> {
    let all: u64 = v.iter().map(|x| u64::from(x.1)).sum(); let mut s = v.to_vec(); s.sort_by_key(|x| x.0); let mut n = 0; let mid = s.iter().find(|x| { n += u64::from(x.1); n * 2 >= all })?.0; if matches!(when, When::Buff { .. } | When::Save { .. }) { return Some(mid); }
    let near = |(a, b): (i64, i64)| { let room = 1 + mid.1 / 5; a <= mid.1 + room && b >= mid.0 - room }; Some(s.iter().filter(|x| near(x.0)).fold(mid, |m, x| (m.0.min(x.0.0), m.1.max(x.0.1))))
}
/// `v`: the libraries that are switched on, the most important first. What two of them have comes from the first.
fn merge(v: &[(&str, &Shelf)]) -> Vec<Entry> {
    let (mut out, mut times): (Vec<Entry>, Vec<Vec<((i64, i64), u32, bool)>>) = (vec![], vec![]); let mut by: HashMap<String, Vec<usize>> = HashMap::new();
    for (lib, s) in v { for r in &s.list {
        let t = &r.g.t; let near = by.entry(serde_json::to_string(&t.when).unwrap_or_default()).or_default(); let secs = t.secs.or(r.g.secs);
        let i = match near.iter().copied().find(|i| out[*i].ways[0].t.same(t)) { Some(i) => i, None => { near.push(out.len()); out.push(Entry { ways: vec![], people: 0, at: String::new(), lib: (*lib).into(), secs: None, with: vec![] }); times.push(vec![]); out.len() - 1 } };
        let e = &mut out[i]; if e.lib != *lib { continue; } e.people += r.people; if r.at > e.at { e.at = r.at.clone(); } if let Some(x) = secs { times[i].push((x, r.people, r.g.every)); }
        if let Some(w) = e.ways.iter_mut().find(|w| told_alike(&w.t, t)) { w.people += r.people; if r.at > w.at { w.at = r.at.clone(); } if w.by.is_empty() { w.by = r.by.clone(); } } else { e.ways.push(Way { t: t.clone(), by: r.by.clone(), people: r.people, at: r.at.clone() }); }
        if !r.by.is_empty() && !e.with.contains(&r.by) { e.with.push(r.by.clone()); }
        // Somebody met it in the Solo version, somebody else in both.
        let mut all: Vec<String> = vec![]; for w in &e.ways { if let Place::Boss { zones, .. } = &w.t.place { for z in zones { if !all.contains(z) { all.push(z.clone()); } } } } if let Place::Boss { zones, .. } = &t.place { for z in zones { if !all.contains(z) { all.push(z.clone()); } } } for w in &mut e.ways { if let Place::Boss { zones, .. } = &mut w.t.place { zones.clone_from(&all); } }
    } }
    for (e, v) in out.iter_mut().zip(times) {
        e.secs = together(&e.ways[0].t.when, &v.iter().map(|x| (x.0, x.1)).collect::<Vec<_>>()); let every = v.iter().filter(|x| x.2).count() * 2 > v.len(); e.ways.sort_by_key(|w| std::cmp::Reverse(w.people)); for w in &mut e.ways { ready(&mut w.t, e.secs, every); } let first = e.ways[0].by.clone(); e.with.retain(|n| *n != first);
    }
    out
}
/// The time as the meter wants it. What it can learn itself is only a beginning: its own fights count as soon as they say something.
fn ready(t: &mut Trigger, secs: Option<(i64, i64)>, every: bool) {
    if matches!(t.when, When::Cue { .. } | When::Buff { .. } | When::Save { .. }) { if t.secs.is_none() { t.learned = secs.map(|(lo, hi)| if every { Timing::Every { lo, hi } } else { Timing::After { lo, hi, then: None } }); } } else { t.secs = secs; }
}
/// Always the same for the same thing, also after a restart: the page remembers by it what was looked at.
fn key(t: &Trigger) -> String {
    let place = match &t.place { Place::Boss { boss, zones } => format!("b{boss}|{}", zones.iter().min().map_or("", |z| z)), p => serde_json::to_string(p).unwrap_or_default() };
    let h = format!("{}{place}", serde_json::to_string(&t.when).unwrap_or_default()).bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)); format!("{h:016x}")
}

#[derive(Clone, Serialize, Deserialize)]
struct Lib { at: String, #[serde(default = "yes")] on: bool, #[serde(default)] name: String }
fn yes() -> bool { true }
/// What was picked, as it was then. So the player can be told when whoever made it writes it anew.
#[derive(Clone, Serialize, Deserialize)]
struct Taken { id: u64, by: String, words: String, voice: String }
#[derive(Default, Serialize, Deserialize)]
struct Kept { #[serde(default)] on: bool, #[serde(default)] auto: bool, #[serde(default)] nick: String, #[serde(default)] looked: i64, #[serde(default)] libs: Vec<Lib>, #[serde(default)] taken: Vec<Taken> }
#[derive(Default)]
pub struct Library { dir: Option<PathBuf>, kept: Kept, shelves: HashMap<String, Shelf>, wrong: HashMap<String, String>, busy: bool, all: Arc<Vec<Entry>> }
pub type Shared = Mutex<Library>;
impl Library {
    /// `dir`: the "Settings" folder.
    pub fn open(dir: Option<PathBuf>) -> Library {
        let mut l = Library { kept: dir.as_ref().and_then(|d| warn::read(&d.join("library.json"))).unwrap_or_default(), dir, ..Library::default() }; l.kept.libs.retain(|x| address(&x.at).as_deref() == Some(&x.at)); if !l.kept.libs.iter().any(|x| x.at == OURS) { l.kept.libs.insert(0, Lib { at: OURS.into(), on: true, name: String::new() }); }
        for x in l.kept.libs.clone() { if let Some(s) = l.copy(&x.at).and_then(|p| std::fs::read(p).ok()).and_then(|b| shelf(&b)) { l.shelves.insert(x.at, s); } } l.sort(); l
    }
    fn copy(&self, at: &str) -> Option<PathBuf> { Some(self.dir.as_ref()?.join("Library").join(format!("{}.json", at.replace('/', " ")))) }
    fn save(&self) { if let Some(d) = &self.dir { warn::write(&d.join("library.json"), &self.kept); } }
    fn sort(&mut self) { let v: Vec<(&str, &Shelf)> = self.kept.libs.iter().filter(|x| x.on).filter_map(|x| Some((x.at.as_str(), self.shelves.get(&x.at)?))).collect(); self.all = Arc::new(merge(&v)); }
    fn name(&self, at: &str) -> String { if at == OURS { return "eq2cc".into(); } self.shelves.get(at).map(|s| s.name.clone()).or_else(|| self.kept.libs.iter().find(|x| x.at == at).map(|x| x.name.clone())).filter(|n| !n.is_empty()).unwrap_or_else(|| at.into()) }
    fn put(&mut self, at: &str, bytes: &[u8]) -> bool {
        let Some(s) = shelf(bytes) else { return false }; if let Some(p) = self.copy(at) { let _ = p.parent().map(std::fs::create_dir_all); let _ = std::fs::write(p, bytes); } if let Some(x) = self.kept.libs.iter_mut().find(|x| x.at == at) { x.name = s.name.clone(); } self.shelves.insert(at.into(), s); true
    }
    /// "Reset all settings": it does not go online any more before somebody says so again.
    pub fn reset(&mut self) { self.kept.on = false; self.kept.auto = false; self.save(); }
}
/// What somebody typed or pasted, as "owner/project". None: that is no address of GitHub.
fn address(s: &str) -> Option<String> {
    let s = s.trim(); let s = s.strip_prefix("https://").or(s.strip_prefix("http://")).unwrap_or(s); let s = s.strip_prefix("www.").unwrap_or(s); let s = s.strip_prefix("github.com/").unwrap_or(s); let mut p = s.split(['/', '?', '#']); let (a, b) = (p.next()?, p.next()?); let b = b.strip_suffix(".git").unwrap_or(b);
    let fine = |s: &str, more: &str, n: usize| (1..=n).contains(&s.len()) && s.chars().all(|c| c.is_ascii_alphanumeric() || more.contains(c)); (fine(a, "-", 39) && fine(b, "-_.", 100) && b != "." && b != "..").then(|| format!("{a}/{b}"))
}
/// Where the files are. EQ2_LIBRARY: a pretended GitHub, while testing.
fn fetch(at: &str) -> Result<Vec<u8>, Why> { let site = std::env::var("EQ2_LIBRARY").ok().filter(|_| crate::testing()).unwrap_or_else(|| "https://raw.githubusercontent.com".into()); web::get(&format!("{site}/{at}/HEAD/library.json"), LARGEST) }
fn why(w: Why) -> &'static str { match w { Why::Missing => "There is no library at this address.", Why::Offline | Why::Stopped => "GitHub cannot be reached.", Why::TooBig => "That is too big for a library." } }

/// Gets all libraries anew, beside everything else.
fn look(app: &AppHandle, force: bool) {
    let list: Vec<String> = { let s = app.state::<Shared>(); let mut l = s.lock().unwrap(); if !l.kept.on || l.busy || !force && (0..AGAIN).contains(&(crate::now() - l.kept.looked)) { return; } l.busy = true; l.kept.libs.iter().filter(|x| x.on).map(|x| x.at.clone()).collect() };
    let _ = app.emit("library", ()); let app = app.clone();
    std::thread::spawn(move || {
        let got: Vec<_> = list.into_iter().map(|at| { let r = fetch(&at); (at, r) }).collect();
        { let s = app.state::<Shared>(); let mut l = s.lock().unwrap(); l.busy = false; for (at, r) in got { let wrong = match r { Ok(b) => { if l.put(&at, &b) { l.kept.looked = crate::now(); None } else { Some("That is no library of triggers.") } } Err(w) => Some(why(w)) }; match wrong { Some(w) => { l.wrong.insert(at, w.into()); } None => { l.wrong.remove(&at); } } } l.sort(); l.save(); }
        if app.state::<Shared>().lock().unwrap().kept.auto { for (id, w) in changes(&app) { let own = app.state::<warn::Shared>().lock().unwrap().list().iter().find(|t| t.id == id).cloned(); let s = app.state::<Shared>(); let same = s.lock().unwrap().kept.taken.iter().any(|x| x.id == id && own.as_ref().is_some_and(|o| o.words == x.words && o.voice == x.voice)); if same { renew(&app, id, &w, true); } } }
        let _ = app.emit("library", ());
    });
}

/// Which of the player's triggers were written anew by whoever made them.
fn changes(app: &AppHandle) -> Vec<(u64, Way)> {
    let (all, taken) = { let s = app.state::<Shared>(); let l = s.lock().unwrap(); (l.all.clone(), l.kept.taken.clone()) }; let own = app.state::<warn::Shared>().lock().unwrap().list().to_vec();
    taken.iter().filter_map(|x| { let o = own.iter().find(|t| t.id == x.id)?; let e = all.iter().find(|e| e.ways[0].t.same(o))?; Some((x.id, anew(e, x)?.clone())) }).collect()
}
fn anew<'a>(e: &'a Entry, x: &Taken) -> Option<&'a Way> { if e.ways.iter().any(|w| w.t.words == x.words && w.t.voice == x.voice) { return None; } e.ways.iter().find(|w| !x.by.is_empty() && w.by == x.by).or_else(|| e.ways.first().filter(|_| e.ways.len() == 1)) }
/// `take`: the new words. Otherwise the player keeps theirs, and is not asked about these again.
fn renew(app: &AppHandle, id: u64, w: &Way, take: bool) {
    if take { let s = app.state::<warn::Shared>(); let mut x = s.lock().unwrap(); if let Some(o) = x.list().iter().find(|t| t.id == id).cloned() { x.keep(Trigger { id, on: o.on, place: o.place, from: o.from, learned: o.learned.or(w.t.learned.clone()), ..w.t.clone() }); } }
    { let s = app.state::<Shared>(); let mut l = s.lock().unwrap(); if let Some(x) = l.kept.taken.iter_mut().find(|x| x.id == id) { (x.words, x.voice) = (w.t.words.clone(), w.t.voice.clone()); } l.save(); } triggers::changed(app);
}

/// One entry as the page shows it.
#[derive(Serialize)]
struct Shown { key: String, place: Place, ways: Vec<Way>, lo: Option<i64>, hi: Option<i64>, with: Vec<String>, people: u32, at: String, lib: String, ours: bool,
    /// How often it was in the player's own fights. None: nobody has looked, see `library_heard`.
    times: Option<usize>, pic: Option<Pic>, problem: Option<String>,
    /// The player's own trigger for the same thing, and which way is new since it was picked.
    have: Option<u64>, news: Option<usize>, /** It weakens an enemy. */ debuff: bool }
#[derive(Serialize)]
struct Place1 { at: String, name: String, on: bool, ours: bool, count: usize, wrong: Option<String> }
#[derive(Serialize)]
pub struct View { on: bool, auto: bool, nick: String, busy: bool, looked: i64, libs: Vec<Place1>, list: Vec<Shown> }
fn libs(l: &Library) -> Vec<Place1> { l.kept.libs.iter().map(|x| Place1 { at: x.at.clone(), name: l.name(&x.at), on: x.on, ours: x.at == OURS, count: l.shelves.get(&x.at).map_or(0, |s| s.count), wrong: l.wrong.get(&x.at).cloned() }).collect() }
/// `list`: with everything in it, and not only which libraries there are.
#[tauri::command]
pub async fn library(app: AppHandle, list: bool) -> View {
    let (mut v, all, names, taken) = { let s = app.state::<Shared>(); let l = s.lock().unwrap(); (View { on: l.kept.on, auto: l.kept.auto, nick: l.kept.nick.clone(), busy: l.busy, looked: l.kept.looked, libs: libs(&l), list: vec![] }, l.all.clone(), l.kept.libs.iter().map(|x| (x.at.clone(), l.name(&x.at))).collect::<HashMap<_, _>>(), l.kept.taken.clone()) }; if !v.on || !list { return v; }
    let own = app.state::<warn::Shared>().lock().unwrap().list().to_vec(); let spells = triggers::spells(&app); v.list = triggers::store(&app, |s| show(s, &all, &own, &taken, &spells, &names)); v
}
fn show(s: &eq2_store::Store, all: &[Entry], own: &[Trigger], taken: &[Taken], spells: &Spells, names: &HashMap<String, String>) -> Vec<Shown> {
    let book = Book::new(spells); let general = s.general(); let buffs = s.buffs(spells); let mut met: HashMap<(String, String), Vec<eq2_parser::boss::Row>> = HashMap::new();
    all.iter().map(|e| {
        let t = &e.ways[0].t; let have = own.iter().find(|o| o.same(t));
        let times = match (&t.when, &t.place) {
            (When::Cue { cue }, Place::Boss { boss, zones }) => Some(zones.iter().map(|z| met.entry((boss.clone(), z.clone())).or_insert_with(|| s.boss(boss, z)).iter().filter(|r| r.cue == *cue || r.cue.is_one_of(cue)).map(|r| r.times).sum::<usize>()).sum()),
            (When::Cue { cue }, _) => Some(general.iter().filter(|r| r.cue == *cue).map(|r| r.times).sum()), (When::Buff { spell } | When::Save { spell }, _) if !spell.is_empty() => Some(buffs.iter().filter(|b| b.spell == *spell).map(|b| b.works.max(b.on_me + b.on_group + b.on_others) + b.saves).sum()), _ => None };
        let problem = match &t.when { When::Line { text, regex } | When::Chat { text, regex } => compile(text, *regex).err(), When::Hand { text } => compile(text, false).err(), _ => None }.map(String::from);
        let news = have.and_then(|h| taken.iter().find(|x| x.id == h.id)).and_then(|x| { let w = anew(e, x)?; e.ways.iter().position(|y| std::ptr::eq(y, w)) }); let armed = Facts::default().arm(t, &book, spells); let (pic, debuff) = (armed.pic, armed.debuff);
        Shown { key: key(t), place: t.place.clone(), lo: e.secs.map(|x| x.0), hi: e.secs.map(|x| x.1), with: e.with.clone(), people: e.people, at: e.at.clone(), lib: names.get(&e.lib).cloned().unwrap_or_default(), ours: e.lib == OURS, times, pic, problem, have: have.map(|h| h.id), news, debuff, ways: e.ways.clone() }
    }).collect()
}
/// How often each of these was in the end of the log. For what the saved fights do not know: lines, chat, abilities.
#[tauri::command]
pub async fn library_heard(app: AppHandle, keys: Vec<String>) -> HashMap<String, usize> {
    let all = app.state::<Shared>().lock().unwrap().all.clone(); let list: Vec<(String, Trigger)> = all.iter().map(|e| (key(&e.ways[0].t), Trigger { whom: Whom::Anybody, ..e.ways[0].t.clone() })).filter(|x| keys.contains(&x.0)).collect(); if list.is_empty() { return HashMap::new(); }
    tauri::async_runtime::spawn_blocking(move || { let mut n = vec![0; list.len()]; let mut ears = Ears::new(list.iter().map(|x| &x.1).enumerate()); triggers::read_end(&app, |t, s, me| { let e = parse_line(s, me); for h in ears.hear(t, s, e.as_ref(), None, me, &|_| String::new()) { if !h.over { n[h.i] += 1; } } }); list.into_iter().map(|x| x.0).zip(n).collect() }).await.unwrap_or_default()
}

/// `force`: also if the last copy is new.
#[tauri::command]
pub async fn library_look(app: AppHandle, force: bool) { look(&app, force); }
/// Going online at all, changing what was picked without asking, and the name that goes along.
#[tauri::command]
pub async fn library_set(app: AppHandle, on: Option<bool>, auto: Option<bool>, nick: Option<String>) {
    { let s = app.state::<Shared>(); let mut l = s.lock().unwrap(); if let Some(x) = on { l.kept.on = x; } if let Some(x) = auto { l.kept.auto = x; } if let Some(x) = nick { l.kept.nick = line(&x, 24); } l.save(); } let _ = app.emit("library", ()); if on == Some(true) { look(&app, true); }
}
#[derive(Deserialize)]
pub struct Pick { key: String, way: usize }
/// Makes them the player's own. What they have already stays as it is. Returns how many.
#[tauri::command]
pub async fn library_take(app: AppHandle, picks: Vec<Pick>) -> usize {
    let (all, names) = { let s = app.state::<Shared>(); let l = s.lock().unwrap(); (l.all.clone(), l.kept.libs.iter().map(|x| (x.at.clone(), l.name(&x.at))).collect::<HashMap<_, _>>()) }; let mut new = vec![];
    { let s = app.state::<warn::Shared>(); let mut w = s.lock().unwrap(); for p in picks { let Some(e) = all.iter().find(|e| key(&e.ways[0].t) == p.key) else { continue }; let Some(x) = e.ways.get(p.way) else { continue }; if w.list().iter().any(|o| o.same(&x.t)) { continue; }
        let lib = names.get(&e.lib).map_or("", |n| n); let id = w.keep(Trigger { id: 0, on: true, from: if e.lib == OURS { "the library".into() } else { lib.to_string() }, ..x.t.clone() }); let kept = w.list().iter().find(|t| t.id == id).unwrap_or(&x.t); new.push(Taken { id, by: x.by.clone(), words: kept.words.clone(), voice: kept.voice.clone() }); } }
    let n = new.len(); { let own: Vec<u64> = app.state::<warn::Shared>().lock().unwrap().list().iter().map(|t| t.id).collect(); let s = app.state::<Shared>(); let mut l = s.lock().unwrap(); l.kept.taken.retain(|x| own.contains(&x.id) && new.iter().all(|y| y.id != x.id)); l.kept.taken.extend(new); l.save(); }
    triggers::changed(&app); triggers::remember(&app); n
}
/// The new words of whoever made it, or the player's own from now on.
#[tauri::command]
pub async fn library_news(app: AppHandle, id: u64, take: bool) { if let Some((_, w)) = changes(&app).into_iter().find(|x| x.0 == id) { renew(&app, id, &w, take); } let _ = app.emit("library", ()); }

fn page(at: &str, title: &str, body: &str) -> String { format!("https://github.com/{at}/issues/new?title={}&body={}", web::escaped(title), web::escaped(body)) }
/// "Something is wrong with it": the page of GitHub for that, in the browser.
#[tauri::command]
pub async fn library_wrong(app: AppHandle, key: String) {
    let all = app.state::<Shared>().lock().unwrap().all.clone(); let Some(e) = all.iter().find(|e| self::key(&e.ways[0].t) == key) else { return }; let t = &e.ways[0].t; let place = match &t.place { Place::Boss { boss, .. } => boss.clone(), Place::Zone { zone } => zone.clone(), Place::Class { class } => class.clone(), Place::General => "General".into() };
    web::open(&page(&e.lib, &format!("Something is wrong: {} ({place})", t.words), &format!("What is wrong with it?\n\n\n\nTrigger: {} ({place}), number {key}", t.words)));
}

/// What is at an address, before it is added.
#[derive(Serialize)]
pub struct Tried { at: String, name: String, by: String, count: usize, zones: usize, wrong: String }
#[tauri::command]
pub async fn library_try(app: AppHandle, address: String) -> Tried {
    let no = |at: String, w: &str| Tried { at, name: String::new(), by: String::new(), count: 0, zones: 0, wrong: w.into() }; let Some(at) = self::address(&address) else { return no(String::new(), "That is no address of a project on GitHub, like github.com/name/project.") };
    if app.state::<Shared>().lock().unwrap().kept.libs.iter().any(|x| x.at.eq_ignore_ascii_case(&at)) { return no(at, "You have this library already."); }
    let a = at.clone(); match tauri::async_runtime::spawn_blocking(move || fetch(&a)).await.unwrap_or(Err(Why::Offline)).map(|b| shelf(&b)) {
        Ok(Some(s)) => { let mut z: Vec<&str> = s.list.iter().filter_map(|r| match &r.g.t.place { Place::Boss { zones, .. } => zones.first().map(String::as_str), Place::Zone { zone } => Some(zone), _ => None }).collect(); z.sort_unstable(); z.dedup(); Tried { name: if s.name.is_empty() { at.clone() } else { s.name.clone() }, by: s.by.clone(), count: s.count, zones: z.len(), at, wrong: String::new() } }
        Ok(None) => no(at, "That is no library of triggers."), Err(w) => no(at, why(w)) }
}
/// `what`: "add", "drop", "on", "off" or "up".
#[tauri::command]
pub async fn library_change(app: AppHandle, at: String, what: String) {
    { let s = app.state::<Shared>(); let mut l = s.lock().unwrap(); let i = l.kept.libs.iter().position(|x| x.at == at);
        match (what.as_str(), i) {
            ("add", None) if l.kept.libs.len() < LIBRARIES && address(&at).as_deref() == Some(&at) => l.kept.libs.push(Lib { at: at.clone(), on: true, name: String::new() }), ("drop", Some(i)) if at != OURS => { l.kept.libs.remove(i); l.shelves.remove(&at); l.wrong.remove(&at); if let Some(p) = l.copy(&at) { let _ = std::fs::remove_file(p); } }
            ("on" | "off", Some(i)) => l.kept.libs[i].on = what == "on", ("up", Some(i)) if i > 0 => l.kept.libs.swap(i, i - 1), _ => {} } l.sort(); l.save(); }
    let _ = app.emit("library", ()); if what == "add" || what == "on" { look(&app, true); }
}

/// Other words for a name, only in what is sent.
#[derive(Clone, Deserialize)]
pub struct Swap { id: u64, name: String, to: String }
/// One of the player's own, as it would go along.
#[derive(Serialize)]
struct Mine { id: u64, t: Trigger, lo: Option<i64>, hi: Option<i64>, pic: Option<Pic>,
    /// "new", "words" if it is there with other words, or "there". `words`: those that are there.
    state: &'static str, words: String,
    /// A name of a player in it: the name, the text it is in, and what could stand there.
    name: Option<(String, String, String)> }
#[derive(Serialize)]
pub struct Sending { nick: String, list: Vec<Mine>, libs: Vec<(String, String)> }

/// Where a whole word stands, whatever its letters look like.
fn word(text: &str, name: &str) -> Option<(usize, usize)> {
    let mut from = 0; for w in text.split_inclusive(|c: char| !c.is_alphabetic()) { let bare = w.trim_end_matches(|c: char| !c.is_alphabetic()); if !bare.is_empty() && bare.to_lowercase() == name.to_lowercase() { return Some((from, from + bare.len())); } from += w.len(); } None
}
fn swapped(text: &str, name: &str, to: &str) -> String { let mut s = text.to_string(); while let Some((a, b)) = word(&s, name) { s.replace_range(a..b, to); if word(to, name).is_some() { break; } } s }
fn swap(t: &mut Trigger, name: &str, to: &str) { for x in [&mut t.words, &mut t.voice, &mut t.early_words, &mut t.note] { *x = swapped(x, name, to); } }
/// In what it listens for a name is no loss: anybody fits there.
fn anybody(when: &mut When, name: &str) {
    match when { When::Cue { cue: Cue::Message { text } | Cue::Says { text, .. } } => *text = swapped(text, name, &SOMEBODY.to_string()), When::Chat { text, regex } | When::Line { text, regex } => *text = swapped(text, name, if *regex { r"\w+" } else { "*" }), _ => {} }
}
/// Everybody the app has heard of: who is in the group, who plays here, and who cast something in the saved fights. With their class, if that is known.
fn people(app: &AppHandle) -> HashMap<String, String> {
    let spells = triggers::spells(app); let mut m: HashMap<String, String> = triggers::store(app, |s| s.buffs(&spells).into_iter().flat_map(|b| { let c = b.class; b.by.into_iter().map(move |n| (n, c.clone())) }).collect());
    let s = app.state::<crate::Shared>(); let a = s.lock().unwrap(); m.extend(a.group()); if let Some(t) = &a.tracker { m.extend(t.people()); } if let Some(w) = &a.who { m.entry(w.1.clone()).or_default(); }
    drop(a); for t in app.state::<warn::Shared>().lock().unwrap().list() { if let Whom::One(n) = &t.whom { m.entry(n.clone()).or_default(); } } m.remove(""); m
}
fn stands_for(class: &str) -> String { if Whom::Tank.is("", "", class) { "Tank".into() } else if Whom::Healers.is("", "", class) { "Healer".into() } else { let mut c = class.chars(); c.next().map_or("Somebody".into(), |f| f.to_uppercase().collect::<String>() + c.as_str()) } }
/// What of the player's own goes along, with the names taken out that are only listened for, and with the player's `swaps`.
fn going(app: &AppHandle, ids: &[u64], swaps: &[Swap], who: &HashMap<String, String>) -> Vec<(u64, Got)> {
    // One at a time, or it would not be known which is which.
    ids.iter().filter_map(|id| { let mut g = share::mine(app, &[*id]).pop()?; for n in who.keys() { anybody(&mut g.t.when, n); } for s in swaps.iter().filter(|s| s.id == *id && s.to != s.name) { swap(&mut g.t, &s.name, &s.to); } g.t = g.t.tidy(); Some((*id, g)) }).collect()
}
#[tauri::command]
pub async fn send_page(app: AppHandle, ids: Vec<u64>, swaps: Vec<Swap>) -> Sending {
    let who = people(&app); let spells = triggers::spells(&app); let book = Book::new(&spells); let (all, nick, libs) = { let s = app.state::<Shared>(); let l = s.lock().unwrap(); (l.all.clone(), l.kept.nick.clone(), l.kept.libs.iter().filter(|x| x.on).map(|x| (x.at.clone(), l.name(&x.at))).collect()) };
    let list = going(&app, &ids, &swaps, &who).into_iter().map(|(id, g)| {
        let e = all.iter().find(|e| e.ways[0].t.same(&g.t)); let (state, words) = match e { None => ("new", String::new()), Some(e) if e.ways.iter().any(|w| told_alike(&w.t, &g.t)) => ("there", String::new()), Some(e) => ("words", e.ways[0].t.words.clone()) };
        // A player can be called like something one shouts. Then they say so, and the name is "swapped" for itself.
        let mut names: Vec<&String> = who.keys().filter(|n| !swaps.iter().any(|s| s.id == id && s.name == **n)).collect(); names.sort(); let name = names.into_iter().find_map(|n| [&g.t.words, &g.t.voice, &g.t.early_words, &g.t.note].into_iter().find(|x| word(x, n).is_some()).map(|x| (n.clone(), x.clone(), stands_for(&who[n]))));
        let secs = g.t.secs.or(g.secs).filter(|_| g.t.timer); Mine { id, lo: secs.map(|x| x.0), hi: secs.map(|x| x.1), pic: Facts::default().arm(&g.t, &book, &spells).pic, state, words, name, t: g.t }
    }).collect(); Sending { nick, list, libs }
}
/// "browser": the page of GitHub is open with everything in it. "paste": it is too long for that, so the player pastes it. "copied": only that, for Discord. "name": there is still a name in it.
#[tauri::command]
pub async fn send_in(app: AppHandle, ids: Vec<u64>, swaps: Vec<Swap>, to: String, title: String, page: bool) -> &'static str {
    let who = people(&app); let list = going(&app, &ids, &swaps, &who); if list.is_empty() { return "nothing"; }
    if list.iter().any(|(id, g)| who.keys().any(|n| !swaps.iter().any(|s| s.id == *id && s.name == *n) && [&g.t.words, &g.t.voice, &g.t.early_words, &g.t.note].into_iter().any(|x| word(x, n).is_some()))) { return "name"; }
    let nick = app.state::<Shared>().lock().unwrap().kept.nick.clone(); let n = list.len(); let text = share::squeezed(list.into_iter().map(|x| x.1).collect(), &nick); if let Ok(mut c) = arboard::Clipboard::new() { let _ = c.set_text(text.clone()); } if !page { return "copied"; }
    let Some(to) = address(&to) else { return "nothing" }; let title = format!("{} ({n})", line(&title, 60)); let full = self::page(&to, &title, &text); let fits = full.len() <= ADDRESS;
    web::open(&if fits { full } else { self::page(&to, &title, "Paste the triggers here: press Ctrl and V.\n\n") }); if fits { "browser" } else { "paste" }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cue(x: &str) -> When { When::Cue { cue: Cue::Message { text: x.into() } } }
    fn t(x: &str, words: &str, zone: &str) -> serde_json::Value { serde_json::json!({ "when": cue(x), "place": { "in": "boss", "boss": "Grak", "zones": [zone] }, "words": words, "timer": true }) }
    fn lib(v: Vec<serde_json::Value>) -> Shelf { shelf(serde_json::json!({ "eq2triggers": 1, "name": "Test", "triggers": v }).to_string().as_bytes()).unwrap() }
    fn rec(t: serde_json::Value, by: &str, secs: Option<(i64, i64)>, people: u32, at: &str) -> serde_json::Value { serde_json::json!({ "t": t, "by": by, "secs": secs, "people": people, "at": at }) }
    const H: &str = "Pit [Heroic]"; const S: &str = "Pit [Solo]";

    #[test] fn the_same_from_several_people_is_one() {
        let a = lib(vec![rec(t("Duck!", "Duck", H), "Ann", Some((6, 6)), 1, "2026-12-01"), rec(t("Duck!", "duck", H), "Ben", Some((6, 7)), 4, "2026-12-20"), rec(t("Duck!", "Get down", H), "Cat", Some((5, 6)), 2, ""), rec(t("Duck!", "Duck", S), "Dan", None, 1, ""), rec(t("Jump!", "Jump", H), "Ann", None, 1, "")]);
        let m = merge(&[("x/a", &a)]); assert_eq!(a.count, 3); assert_eq!(m.len(), 3, "Solo is another one, as long as nobody met it in both"); let e = &m[0];
        assert_eq!((e.people, e.at.as_str(), e.secs, e.with.clone()), (7, "2026-12-20", Some((5, 7)), vec!["Ben".to_string(), "Cat".into()])); assert_eq!(e.ways.iter().map(|w| (w.t.words.as_str(), w.by.as_str(), w.people)).collect::<Vec<_>>(), [("Duck", "Ann", 5), ("Get down", "Cat", 2)], "big and small letters are the same words");
        assert_eq!((e.ways[1].t.learned.clone(), e.ways[1].t.secs), (Some(Timing::After { lo: 5, hi: 7, then: None }), None), "only until the own fights know better");
        let mut both = t("Duck!", "Duck", H); both["place"]["zones"] = serde_json::json!([S, H]); let m = merge(&[("x/a", &lib(vec![rec(t("Duck!", "Duck", H), "", None, 1, ""), rec(both, "Eve", None, 1, "")]))]); assert_eq!(m.len(), 1); assert!(matches!(&m[0].ways[0].t.place, Place::Boss { zones, .. } if zones == &[H, S])); assert_eq!(m[0].ways[0].by, "Eve", "the first said no name");
    }
    #[test] fn of_two_libraries_the_upper_one_counts() {
        let (a, b) = (lib(vec![rec(t("Duck!", "Duck", H), "Ann", None, 1, "")]), lib(vec![rec(t("Duck!", "Quack", H), "Ben", Some((9, 9)), 50, ""), rec(t("Jump!", "Jump", H), "Ben", None, 1, "")]));
        let m = merge(&[("x/a", &a), ("x/b", &b)]); assert_eq!(m.iter().map(|e| (e.lib.as_str(), e.ways.len(), e.ways[0].t.words.as_str(), e.secs)).collect::<Vec<_>>(), [("x/a", 1, "Duck", None), ("x/b", 1, "Jump", None)]); assert_eq!(merge(&[("x/b", &b), ("x/a", &a)])[0].ways[0].t.words, "Quack");
    }
    #[test] fn times_of_many() {
        let c = cue("x"); assert_eq!(together(&c, &[]), None); assert_eq!(together(&c, &[((34, 40), 1), ((36, 41), 1), ((300, 300), 1)]), Some((34, 41)), "one that is far off is left out"); assert_eq!(together(&c, &[((300, 300), 1), ((6, 6), 9)]), Some((6, 6)));
        assert_eq!(together(&When::Buff { spell: "J".into() }, &[((24, 24), 1), ((30, 30), 3), ((36, 36), 1)]), Some((30, 30)), "the length of a buff differs with the gear: the middle one, and no range");
    }
    #[test] fn what_can_be_in_the_file() {
        for bad in ["", "hello", "[]", "{}", r#"{"eq2triggers":2,"triggers":[]}"#, r#"{"eq2triggers":1}"#, "<html>404</html>"] { assert!(shelf(bad.as_bytes()).is_none(), "{bad}"); }
        let mut one_name = t("Duck!", "Duck", H); one_name["whom"] = serde_json::json!({ "who": "one", "name": "Bob" }); one_name["sound"] = "C:\\x.wav".into();
        let s = lib(vec![serde_json::json!(5), serde_json::json!({ "t": { "when": { "kind": "shield" }, "place": { "in": "general" }, "words": "x" } }), rec(one_name, "A\nvery long name that nobody would want to read", Some((5, 99_999)), 4_000_000, "3026-01-01")]);
        assert_eq!(s.list.len(), 1, "what makes no sense does not spoil the rest"); let r = &s.list[0]; assert_eq!((r.g.secs, r.people, r.at.as_str(), r.by.chars().count(), r.g.t.sound.as_str(), &r.g.t.whom), (None, 100_000, "", 24, "", &Whom::Anybody));
        // A file from "Save as file" is a library as it is, and so is the starter file of the zip that has been given on that way.
        let v = serde_json::json!({ "eq2triggers": 1, "triggers": [{ "t": t("Duck!", "Duck", H), "secs": [34, 40], "every": true, "pattern": "", "zone": "", "timer": null }] }); let m = merge(&[("x/a", &shelf(v.to_string().as_bytes()).unwrap())]); assert_eq!((m[0].ways[0].t.learned.clone(), m[0].people), (Some(Timing::Every { lo: 34, hi: 40 }), 1), "again and again stays that");
        let many: Vec<_> = (0..MOST + 9).map(|i| rec(t(&format!("Number {}", "x".repeat(i % 900 + 1)), &format!("w{i}"), H), "", None, 1, "")).collect(); let s = lib(many); assert_eq!(s.list.len(), MOST); let at = std::time::Instant::now(); merge(&[("x/a", &s)]); assert!(at.elapsed().as_secs() < 3, "{:?}", at.elapsed());
    }
    #[test] fn addresses_of_projects() {
        for good in ["DronaEQ2/eq2cc-triggers", "github.com/DronaEQ2/eq2cc-triggers", "https://github.com/DronaEQ2/eq2cc-triggers/", " https://www.github.com/DronaEQ2/eq2cc-triggers.git", "https://github.com/DronaEQ2/eq2cc-triggers/blob/main/library.json", "github.com/DronaEQ2/eq2cc-triggers?tab=readme"] { assert_eq!(address(good).as_deref(), Some(OURS), "{good}"); }
        for bad in ["", "x", "https://example.com/a/b/c", "a/..", "../b", "a b/c", "a/b%2f", "https://github.com/", "a\\b/c"] { let a = address(bad); assert!(a.is_none() || a.as_deref() == Some("example.com/a"), "{bad} {a:?}"); } assert_eq!(address("https://example.com/a/b"), None, "a point cannot be in the name of an owner");
    }
    #[test] fn names_of_players() {
        assert_eq!(word("Bob, taunt now", "bob"), Some((0, 3))); assert_eq!(word("Bobby taunts", "Bob"), None); assert_eq!(word("heal BOB!", "Bob"), Some((5, 8))); assert_eq!(swapped("Bob and bob", "Bob", "Tank"), "Tank and Tank"); assert_eq!(swapped("Tank", "tank", "Tank 1"), "Tank 1", "and not for ever");
        let mut w = When::Line { text: "Bob falls".into(), regex: false }; anybody(&mut w, "Bob"); assert_eq!(w, When::Line { text: "* falls".into(), regex: false }); let mut w = cue("leap at Bob's location"); anybody(&mut w, "Bob"); assert_eq!(w, cue("leap at \u{1}'s location"));
        assert_eq!(["guardian", "fury", "wizard", ""].map(stands_for), ["Tank", "Healer", "Wizard", "Somebody"]);
    }
    #[test] fn told_when_it_was_written_anew() {
        let e = |v: Vec<serde_json::Value>| merge(&[("x/a", &lib(v))]).remove(0); let x = Taken { id: 1, by: "Ann".into(), words: "Duck".into(), voice: String::new() };
        assert!(anew(&e(vec![rec(t("Duck!", "Duck", H), "Ann", None, 1, "")]), &x).is_none()); assert_eq!(anew(&e(vec![rec(t("Duck!", "Quack", H), "Ben", None, 9, ""), rec(t("Duck!", "Duck low", H), "Ann", None, 1, "")]), &x).unwrap().t.words, "Duck low"); assert!(anew(&e(vec![rec(t("Duck!", "Quack", H), "Ben", None, 9, ""), rec(t("Duck!", "Down", H), "Cat", None, 1, "")]), &x).is_none(), "somebody else's words are no news");
    }
    #[test] fn it_is_off_and_ours_is_there() {
        let d = std::env::temp_dir().join(format!("eq2lib-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); let mut l = Library::open(Some(d.clone())); assert!(!l.kept.on && !l.kept.auto); assert_eq!(l.kept.libs.iter().map(|x| x.at.as_str()).collect::<Vec<_>>(), [OURS]); assert!(l.all.is_empty());
        let text = serde_json::json!({ "eq2triggers": 1, "name": "Not ours", "triggers": [rec(t("Duck!", "Duck", H), "Ann", None, 1, "")] }).to_string(); assert!(!l.put(OURS, b"<html>")); assert!(l.put(OURS, text.as_bytes())); l.kept.on = true; l.kept.libs.push(Lib { at: "a/b/../c".into(), on: true, name: String::new() }); l.save();
        let l = Library::open(Some(d.clone())); assert_eq!((l.all.len(), l.kept.on, l.kept.libs.len()), (1, true, 1), "the last copy is there without a connection, and an address that somebody wrote into the file is not used"); assert_eq!(l.name(OURS), "eq2cc", "whatever the file says"); let _ = std::fs::remove_dir_all(d);
    }
}
