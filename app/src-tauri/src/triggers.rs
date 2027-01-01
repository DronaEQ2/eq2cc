//! The Triggers window: everything that can be switched on, by where it belongs. What happens with it in the game is `warn.rs`.
use crate::{follow, saved, warn::{self, Facts, Pic}};
use eq2_parser::{boss::{self, Cue, Row, Timing}, buffs::{Book, BuffRow}, line::split_time, parse_line, shield::Shield, trigger::{clean, compile, Ears, Place, Trigger, When}};
use eq2_store::Store;
use serde::Serialize;
use std::{collections::{BTreeMap, HashMap}, sync::Mutex};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};

/// So much of the end of the log is looked through while somebody writes a trigger. About a week of playing, and quick enough to do at every letter.
const LOOK: u64 = 48 << 20;

/// One trigger in the list, with the time it counts down.
#[derive(Serialize)]
struct Line { #[serde(flatten)] t: Trigger, lo: Option<i64>, hi: Option<i64>, here: bool, /** It weakens an enemy. */ debuff: bool }
#[derive(Serialize)]
struct Area { zone: String, here: bool, bosses: Vec<Foe> }
#[derive(Serialize)]
struct Foe { boss: String, fights: usize,
    /// How many things it does and says are known. Only counted for zones that are open in the list.
    found: Option<usize> }
#[derive(Serialize)]
pub struct Board { /** Somebody is in the game. Without that nobody is in a zone or a group. */ playing: bool, all: bool, on: usize, here: usize, me: String, class: String, list: Vec<Line>, zones: Vec<Area>, general: usize,
    /// Who is in the group now: name, class.
    group: Vec<(String, String)>,
    /// How many spells of each class are known.
    classes: BTreeMap<String, usize>, waiting: usize, busy: bool }

pub fn spells(app: &AppHandle) -> std::sync::Arc<eq2_parser::Spells> { app.state::<crate::Shared>().lock().unwrap().spells.clone() }
/// Works with the saved fights. Without them, as if there were none.
pub fn store<T: Default>(app: &AppHandle, f: impl FnOnce(&Store) -> T) -> T { app.state::<saved::Shared>().lock().unwrap().store.as_ref().map(f).unwrap_or_default() }
pub fn home(t: &Trigger) -> String { match &t.place { Place::Boss { zones, .. } => zones.first().cloned().unwrap_or_default(), _ => String::new() } }
/// Who is in the group now. Nobody, if the game does not run.
fn with_me(app: &AppHandle) -> Vec<(String, String)> { if crate::find::playing() { app.state::<crate::Shared>().lock().unwrap().group() } else { vec![] } }
/// The seconds it counts down, if that is known before it happens.
pub fn span(a: &warn::Armed) -> Option<(i64, i64)> { a.t.secs.or(match a.timing { Timing::After { lo, hi, .. } | Timing::Every { lo, hi } => Some((lo, hi)), Timing::Told { lo, hi, .. } if hi > 1 => Some((lo, hi)), _ => a.secs.map(|s| (s, s)) }) }

#[tauri::command]
pub async fn board(app: AppHandle, open: Vec<String>) -> Board {
    let spells = spells(&app); let playing = crate::find::playing(); let group = with_me(&app);
    let (list, place, me, class, all, here) = { let s = app.state::<warn::Shared>(); let w = s.lock().unwrap(); (w.list().to_vec(), if playing { w.place.clone() } else { String::new() }, w.me.clone(), w.class.clone(), w.all(), w.list().iter().map(|t| w.here(t)).collect::<Vec<_>>()) };
    let book = Book::new(&spells); let mut by: HashMap<String, Vec<&Trigger>> = HashMap::new(); for t in &list { by.entry(home(t)).or_default().push(t); }
    let (facts, zones, general, classes) = store(&app, |s| {
        let facts: HashMap<String, Facts> = by.iter().map(|(z, v)| (z.clone(), Facts::of(s, z, v, &spells))).collect(); let mut classes = BTreeMap::new(); for b in s.buffs(&spells) { *classes.entry(b.class).or_default() += 1; }
        let zones = s.zones().into_iter().filter(|z| !z.zone.is_empty()).map(|z| { let near = z.zone == place; let count = near || open.contains(&z.zone); Area { here: near, bosses: z.bosses.into_iter().map(|b| Foe { found: count.then(|| s.boss(&b.boss, &z.zone).len()), boss: b.boss, fights: b.fights }).collect(), zone: z.zone } }).collect::<Vec<_>>();
        (facts, zones, s.general().len(), classes) });
    let none = Facts::default(); let mut zones = zones; if !place.is_empty() && !zones.iter().any(|z| z.here) { zones.insert(0, Area { zone: place, here: true, bosses: vec![] }); } zones.sort_by_key(|z| !z.here);
    let list: Vec<Line> = list.iter().zip(here).map(|(t, here)| { let a = facts.get(&home(t)).unwrap_or(&none).arm(t, &book, &spells); let s = span(&a); Line { debuff: a.debuff, lo: s.map(|x| x.0), hi: s.map(|x| x.1), here, t: t.clone() } }).collect();
    let busy = app.state::<saved::Shared>().lock().unwrap().busy; Board { playing, all, on: list.iter().filter(|l| l.t.on).count(), here: list.iter().filter(|l| l.here).count(), me, class, list, zones, general, group, classes, waiting: app.state::<crate::share::Shared>().lock().unwrap().waiting(), busy }
}

/// One thing a boss does, with the player's trigger for it.
#[derive(Serialize)]
pub struct Item { #[serde(flatten)] row: Row, trigger: Option<Trigger>,
    /// The order, until the player writes another.
    suggested: String, pic: Option<Pic>,
    /// What the big text says below the order, and its picture.
    then: Option<Pic>, below: String,
    /// There is a trigger for any boss that does this, and it is on.
    any: bool }
#[derive(Serialize)]
pub struct Page { boss: String, place: String, items: Vec<Item>,
    /// The other zones it was met in, such as its Solo version.
    zones: Vec<String> }
fn page(app: &AppHandle, boss: &str, place: &str) -> Page {
    let spells = spells(app); let general = boss.is_empty(); let list = app.state::<warn::Shared>().lock().unwrap().list().to_vec();
    let (mut rows, zones) = store(app, |s| (if general { s.general() } else { s.boss(boss, place) }, if general { vec![] } else { s.zones().into_iter().filter(|z| z.bosses.iter().any(|b| b.boss == boss)).map(|z| z.zone).collect() }));
    let mine: Vec<&Trigger> = list.iter().filter(|t| matches!(t.when, When::Cue { .. }) && match &t.place { Place::Boss { boss: b, zones } => b == boss && zones.iter().any(|z| z == place), _ => general }).collect();
    // Its fights may have been deleted since.
    let of = rows.first().map_or(0, |r| r.of); for t in mine.iter().filter(|t| t.on) { if let When::Cue { cue } = &t.when { if !rows.iter().any(|r| r.cue == *cue) { rows.push(Row { cue: cue.clone(), timing: Timing::Unknown, label: if cue.is_hit() { boss::Label::Nothing } else { boss::Label::Message }, times: 0, fights: 0, of, died: 0, people: 0, most: 0, sum: 0, kind: String::new(), also: vec![] }); } } }
    // One call can announce two attacks. With a trigger, the page shows the time of the one it is about.
    for t in &mine { if let When::Cue { cue } = &t.when { if let Some(r) = rows.iter_mut().find(|r| r.cue == *cue) { let k = r.about(&t.words, t.learned.as_ref()); if k != r.timing { if let Timing::After { lo, hi, .. } = &k { r.label = if boss::exact(*lo, *hi) { boss::Label::Exact } else { boss::Label::Range }; } r.timing = k; } } } }
    let kinds: HashMap<Cue, String> = rows.iter().map(|r| (r.cue.clone(), r.kind.clone())).collect(); let any: Vec<&Cue> = if general { vec![] } else { list.iter().filter(|t| t.on).filter_map(|t| match &t.when { When::Cue { cue } if cue.is_general() => Some(cue), _ => None }).collect() };
    let items = rows.into_iter().map(|r| {
        let then = match &r.timing { Timing::After { then, .. } => then.clone(), _ => None }; let target = then.as_ref().unwrap_or(&r.cue); let draw = |c: &Cue| warn::pic(c, kinds.get(c).map_or("", |k| k), &spells);
        Item { trigger: mine.iter().find(|t| matches!(&t.when, When::Cue { cue } if *cue == r.cue)).map(|t| (*t).clone()), suggested: { let s = boss::words(&r.cue, then.as_ref()).replace(boss::BOSS, ""); let mut c = s.trim().chars(); c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str()) }, any: any.iter().any(|c| r.cue.is_one_of(c)), pic: draw(&r.cue), then: draw(target), below: warn::told(target, "you"), row: r }
    }).collect();
    Page { boss: boss.into(), place: place.into(), items, zones }
}
/// `boss` empty: what many bosses do.
#[tauri::command]
pub async fn boss_page(app: AppHandle, boss: String, zone: String) -> Page { page(&app, &boss, &zone) }
/// What the boss of the fight in the details window can be warned about.
#[tauri::command]
pub async fn warnings(app: AppHandle) -> Option<Page> { let f = app.state::<crate::Shared>().lock().unwrap().looked_at()?; let (boss, named) = f.title(); named.then(|| page(&app, &boss, boss::place(&f.zone))) }

#[derive(Serialize)]
struct Spell { #[serde(flatten)] row: BuffRow, pic: Option<Pic>, trigger: Option<Trigger> }
#[derive(Serialize)]
pub struct Classes { playing: bool, /** The classes of those the player fought beside, and in how many fights. */ met: BTreeMap<String, usize>, group: Vec<(String, String)>, me: String, spells: Vec<Spell>,
    /// Buffs of each class that never showed in the log.
    unseen: BTreeMap<String, Vec<String>> }
/// What others cast on the player and on each other.
#[tauri::command]
pub async fn class_page(app: AppHandle) -> Classes {
    let spells = spells(&app); let (list, me) = { let s = app.state::<warn::Shared>(); let w = s.lock().unwrap(); (w.list().to_vec(), w.me.clone()) }; let group = with_me(&app);
    let rows = store(&app, |s| s.buffs(&spells)).into_iter().map(|row| Spell { pic: warn::spell_pic(&row.spell, &spells), trigger: list.iter().find(|t| matches!(&t.when, When::Buff { spell } | When::Save { spell } if *spell == row.spell)).cloned(), row }).collect::<Vec<_>>(); let unseen = spells.unseen(&rows.iter().map(|s| s.row.spell.as_str()).collect()); Classes { playing: crate::find::playing(), met: store(&app, |s| s.company()), group, me, spells: rows, unseen }
}

/// A shield that was found in the fights, with what it is known by in the trigger.
#[derive(Serialize)]
pub struct Blocks { #[serde(flatten)] s: Shield, key: String }
#[tauri::command]
pub async fn shields(app: AppHandle) -> Vec<Blocks> { store(&app, |s| s.shields()).into_iter().map(|s| Blocks { key: s.key(), s }).collect() }

/// What the form of a trigger needs to know besides the trigger.
#[derive(Serialize)]
pub struct Form {
    /// The learned time, without what the player wrote over it.
    lo: Option<i64>, hi: Option<i64>, pic: Option<Pic>, below: String, row: Option<Row>, zones: Vec<String>, problem: Option<String>,
    /// What it does to an enemy that it weakens.
    does: Option<String> }
#[tauri::command]
pub async fn trigger_form(app: AppHandle, trigger: Trigger) -> Form {
    let spells = spells(&app); let plain = Trigger { secs: None, ..trigger.clone() }; let zone = home(&trigger);
    let (facts, zones) = store(&app, |s| (Facts::of(s, &zone, &[&plain], &spells), if let Place::Boss { boss, .. } = &trigger.place { s.zones().into_iter().filter(|z| z.bosses.iter().any(|b| b.boss == *boss)).map(|z| z.zone).collect() } else { vec![] }));
    let a = facts.arm(&plain, &Book::new(&spells), &spells); let s = span(&a); let row = if let When::Cue { cue } = &trigger.when { facts.rows.values().flatten().chain(&facts.general).find(|r| r.cue == *cue).cloned() } else { None };
    let below = match &trigger.when { When::Cue { cue } => if a.name.is_empty() { warn::told(cue, "you") } else { a.name.clone() }, When::Save { spell } => format!("{} on you", if spell.is_empty() { "Redemption" } else { spell }), When::Buff { spell } => spell.clone(), When::Ability { name, .. } => name.clone(), When::Shield { .. } => a.name.clone(), When::Chat { text, .. } | When::Line { text, .. } | When::Hand { text } => warn::short(text) };
    let problem = match &trigger.when { When::Chat { text, regex } | When::Line { text, regex } => compile(text, *regex).err(), When::Hand { text } => compile(text, false).err(), When::Ability { name, .. } if name.trim().is_empty() => Some("Write the name of the ability."), _ => None }.map(String::from);
    Form { lo: s.map(|x| x.0), hi: s.map(|x| x.1), pic: a.pic, below, row, zones, problem, does: if let When::Buff { spell } = &trigger.when { spells.weakening(spell).map(|w| w.1.does.clone()) } else { None } }
}

/// Goes through the end of the log of who plays now, or else of the one written last: the time, the line, and whose log it is.
pub fn read_end(app: &AppHandle, mut f: impl FnMut(i64, &str, &str)) {
    let (folder, who) = { let s = app.state::<crate::Shared>(); let a = s.lock().unwrap(); (a.folder.clone(), a.who.clone()) }; let logs = folder.map(|f| follow::logs(&f)).unwrap_or_default();
    let Some(log) = logs.iter().find(|l| who.is_some() && follow::owner(l) == who).or_else(|| logs.iter().max_by_key(|l| l.metadata().and_then(|m| m.modified()).ok())) else { return }; let me = follow::owner(log).map_or(String::new(), |o| o.1);
    follow::recent(log, LOOK, |l| if let Some((t, s)) = split_time(l) { f(t, s, &me) });
}
/// What a trigger would have heard lately.
#[derive(Default, Serialize)]
pub struct Found { times: usize,
    /// The last few lines, the newest first, and a time that one of them names.
    lines: Vec<String>, secs: Option<i64>, since: Option<i64> }
#[tauri::command]
pub async fn look_for(app: AppHandle, trigger: Trigger) -> Found {
    let (spells, people) = { let s = app.state::<crate::Shared>(); let a = s.lock().unwrap(); (a.spells.clone(), a.tracker.as_ref().map(|t| t.people()).unwrap_or_default()) };
    tauri::async_runtime::spawn_blocking(move || {
        let mut f = Found::default(); let mut ears = Ears::new([(0, &trigger)].into_iter()); if ears.is_empty() { return f; }
        let people: HashMap<String, String> = people.into_iter().collect(); let class = |n: &str| people.get(n).cloned().unwrap_or_default();
        let buffs = matches!(trigger.when, When::Buff { .. } | When::Save { .. }); let mut book = Book::new(&spells); let ability = matches!(trigger.when, When::Ability { .. });
        read_end(&app, |t, s, me| {
            f.since.get_or_insert(t); let e = if ability || buffs { parse_line(s, me) } else { None }; let b = if buffs { book.hear(t, s, e.as_ref(), me, &|n| people.contains_key(n)).0 } else { None };
            for h in ears.hear(t, s, e.as_ref(), b.as_ref(), me, &class) { if h.over { continue; } f.times += 1; f.secs = h.secs.or(f.secs); let x: String = eq2_parser::buffs::chat(s, me).map_or(clean(s), |c| c.2.into()).chars().take(120).collect(); f.lines.retain(|y| *y != x); f.lines.insert(0, x); f.lines.truncate(4); }
        }); f
    }).await.unwrap_or_default()
}
/// The last lines of the log, for picking one to make a trigger from. `chat`: only what was written in the group and the raid.
#[tauri::command]
pub async fn last_lines(app: AppHandle, words: String, chat: bool) -> Vec<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let words = words.to_lowercase(); let mut v: Vec<String> = vec![];
        read_end(&app, |_, s, me| {
            use eq2_parser::buffs::Channel::{Group, Raid}; let x: String = match eq2_parser::buffs::chat(s, me) { Some((_, Group | Raid, t)) if chat => clean(t).into(), None if !chat && parse_line(s, me).is_none_or(|e| matches!(e, eq2_parser::line::Event::Message { .. } | eq2_parser::line::Event::Say { .. })) => clean(s).into(), _ => return };
            if x.len() > 300 || !words.is_empty() && !x.to_lowercase().contains(&words) { return; } if let Some(i) = v.iter().position(|y| *y == x) { v.remove(i); } v.push(x); if v.len() > 60 { v.remove(0); }
        }); v.reverse(); v
    }).await.unwrap_or_default()
}

/// Something about a trigger changed: every window that shows it should know.
/// Keeps what the fights taught in the file of the triggers too, for whoever gets that file.
pub fn remember(app: &AppHandle) {
    let spells = spells(app); let list = app.state::<warn::Shared>().lock().unwrap().list().to_vec(); let mut by: HashMap<String, Vec<&Trigger>> = HashMap::new(); for t in &list { by.entry(home(t)).or_default().push(t); }
    let known = store(app, |s| by.iter().flat_map(|(z, v)| { let f = Facts::of(s, z, v, &spells); v.iter().filter_map(|t| Some((t.id, f.taught(t)?))).collect::<Vec<_>>() }).collect::<Vec<_>>());
    app.state::<warn::Shared>().lock().unwrap().teach(known);
}
pub fn changed(app: &AppHandle) { let _ = app.emit("triggers", ()); if app.state::<warn::Shared>().lock().unwrap().any() { warn::windows(app); } }
#[tauri::command]
pub async fn set_trigger(app: AppHandle, trigger: Trigger) -> u64 { let id = app.state::<warn::Shared>().lock().unwrap().keep(trigger); changed(&app); remember(&app); id }
#[tauri::command]
pub async fn drop_trigger(app: AppHandle, id: u64) { app.state::<warn::Shared>().lock().unwrap().forget(id); changed(&app); }
#[tauri::command]
pub async fn all_on(app: AppHandle, on: bool) { app.state::<warn::Shared>().lock().unwrap().set_all(on); changed(&app); }

/// Where the page should go when it opens: "t:7", "b:Name|Zone", "general", "class", "inbox".
static GO: Mutex<Option<String>> = Mutex::new(None);
#[tauri::command(async)]
pub fn go_to() -> Option<String> { GO.lock().unwrap().take() }
/// How big this window is as long as nobody has changed it.
pub fn usual(app: &AppHandle) -> (f64, f64) { let room = app.get_webview_window("overlay").and_then(|m| m.current_monitor().ok().flatten()).map_or(1920.0, |m| f64::from(m.size().width) / m.scale_factor()); (1400f64.min(room * 0.9), 780.0) }
/// Opens the window. The bell on the meter closes it again.
#[tauri::command]
pub async fn open_triggers(app: AppHandle, at: Option<String>) -> Result<(), String> {
    let place = app.state::<crate::Shared>().lock().unwrap().settings.triggers;
    if let Some(w) = app.get_webview_window("triggers") {
        if at.is_none() && crate::front::seen(&w) { crate::front::hide(&w); return Ok(()); }
        *GO.lock().unwrap() = at; crate::front::show(&w); let _ = app.emit("look", ()); let _ = app.emit("go", ()); return Ok(());
    }
    *GO.lock().unwrap() = at; let (wide, high) = usual(&app);
    let w = WebviewWindowBuilder::new(&app, "triggers", WebviewUrl::App("triggers.html".into())).title("Triggers and timers, EQ2 Combat Companion").inner_size(wide, high).min_inner_size(760.0, 420.0)
        .data_directory(crate::home::settings()).decorations(false).transparent(true).shadow(false).always_on_top(crate::front::top()).skip_taskbar(crate::front::quiet()).focusable(false).focused(false).visible(false).center().build().map_err(|e| e.to_string())?;
    if let Some((x, y, cx, cy)) = place { if crate::on_screen(&w, x, y) { let _ = w.set_position(PhysicalPosition::new(x, y)); let _ = w.set_size(PhysicalSize::new(cx, cy)); } }
    if crate::testing() { let _ = w.set_position(PhysicalPosition::new(-9000, 3000)); }
    crate::front::show(&w); Ok(())
}
#[tauri::command(async)]
pub fn close_triggers(app: AppHandle) { if let Some(w) = app.get_webview_window("triggers") { crate::front::hide(&w); } }
