#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod curse;
mod front;
mod home;
mod library;
mod one;
mod icon;
mod art;
mod find;
mod follow;
mod problem;
mod saved;
mod share;
mod split;
mod triggers;
mod update;
mod voice;
mod warn;
mod web;

use eq2_parser::{fight::{self, Fight, GAP}, line::split_time, story, why, Breakdown, FightView, Outcome, Spells, Tracker};
use eq2_store::{Key, Show, Visit};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{atomic::Ordering::Relaxed, mpsc::{self, Sender}, Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{fs, thread};
use tauri::{menu::{Menu, MenuItem}, tray::TrayIconBuilder, AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalSize, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, Window, WindowEvent, DragDropEvent};

/// Fights kept in memory, for the list on the meter. All of them are on disk (`saved.rs`).
const KEEP: usize = 300;
/// The clock closes a fight only after this long, in case the game writes its log late. Until then it is simply shown as over.
const CLOSE: i64 = 30;
/// How often to look whether a log has grown too big.
const SPLIT: Duration = Duration::from_secs(10);

#[derive(Default, Serialize, Deserialize)]
struct Settings { folder: Option<PathBuf>, x: Option<i32>, y: Option<i32>,
    /// The details window: left, top, width, height.
    #[serde(default)] details: Option<(i32, i32, u32, u32)>,
    /// The same for the triggers window.
    #[serde(default)] triggers: Option<(i32, i32, u32, u32)>,
    /// "Keep on top: Always". Usually only on top of the game.
    #[serde(default)] always: bool,
    /// It shows the list of past fights at the left.
    #[serde(default)] list: bool,
    /// The big text of warnings: the middle of its upper edge, and how big. And how loud the voice is, 0 to 100.
    #[serde(default)] text_at: Option<(i32, i32)>, #[serde(default)] bars_at: Option<(i32, i32)>, #[serde(default)] text_size: Option<f64>, #[serde(default)] loud: Option<u8>,
    /// Put a log aside once it is over so many MB. Off, unless switched on.
    #[serde(default)] split: bool, #[serde(default)] split_mb: Option<u32> }
impl Settings { fn split_mb(&self) -> u32 { self.split_mb.unwrap_or(split::USUAL).clamp(1, split::MOST) } }

struct App { settings: Settings, folder: Option<PathBuf>, folder_changed: bool, tracker: Option<Tracker>, who: Option<(String, String)>, done: Vec<Fight>, spells: Arc<Spells>,
    /// The same, with what the saved fights teach about the time of the fight that is shown.
    known: Spells,
    /// What the details window shows: a player, and the fight by its start time.
    details: Option<(String, i64)>,
    /// A fight from the "Saved fights" folder that the details window shows, or a whole zone. None for a whole zone's key.
    picked: Option<(Option<Key>, Fight)>,
    jobs: Sender<saved::Job>,
    /// How soon each healer can cure the next curse.
    healers: curse::Healers,
    /// The skull was clicked: the details window should go to the deaths.
    show_deaths: bool,
    /// A fight was picked and not a person: a wipe should open on its report.
    show_fight: bool,
    /// The log that is followed, and why one could not be put aside.
    log: Option<PathBuf>, split_error: Option<String>,
    /// When the newest line of the log was written.
    last_line: Option<i64>,
    /// Left and top of the meter, if it had to make room: its own place, and where it was put.
    pushed: [Option<(i32, i32)>; 2] }
type Shared = Mutex<App>;

#[derive(Serialize)]
struct Past { title: String, outcome: Outcome, start: i64, secs: i64, dps: f64 }
#[derive(Serialize)]
struct Screen { folder: bool,
    /// So many were found, if the folder is not known.
    places: usize,  character: Option<String>, fight: Option<FightView>, live: Option<i64>, past: Vec<Past> }
/// For the settings window.
#[derive(Serialize)]
struct Game { folder: Option<PathBuf>, character: Option<String>, class: String, last_line: Option<i64>, log: Option<PathBuf>, log_size: u64, split: bool, split_mb: u32, split_error: Option<String> }
#[derive(Serialize)]
struct Details { fight: FightView, breakdown: Breakdown, show_deaths: bool, show_fight: bool, list: bool,
    /// The saved fight this is, for the list. None for a whole zone.
    key: Option<Key>, whole: bool }
#[derive(Serialize)]
struct History { visits: Vec<Visit>, more: bool, busy: bool, error: Option<String>, folder: PathBuf }

pub fn now() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) }

impl App {
    /// Another game folder: what was read from the old one no longer counts. Choosing the same one again changes nothing.
    fn go_to(&mut self, folder: Option<PathBuf>) {
        if self.folder == folder { return; }
        self.folder = folder; self.folder_changed = true;
        (self.tracker, self.who, self.last_line, self.log, self.split_error) = (None, None, None, None, None); if self.picked.is_none() { self.details = None; } self.done.clear(); self.read_logs();
    }
    /// Brings in the fights from the logs that are already there.
    fn read_logs(&self) { if let Some(f) = &self.folder { let _ = self.jobs.send(saved::Job::Import(f.clone())); } }
    fn keep(&mut self, f: Fight) { fight::keep(&mut self.done, f); if self.done.len() > KEEP { self.done.remove(0); } }

    /// The running fight, once someone has done damage in it.
    fn running(&self) -> Option<(Fight, FightView)> {
        let f = self.tracker.as_ref()?.snapshot()?;
        let v = f.view(&self.spells, now() - f.last <= GAP);
        v.players.iter().any(|p| p.damage > 0.0).then_some((f, v))
    }
    /// A fight is known by when it started.
    fn screen(&self, start: Option<i64>) -> Screen {
        let run = self.running().map(|r| r.1);
        let live = run.as_ref().filter(|v| v.live).map(|v| v.start);
        let picked = start.and_then(|s| self.done.iter().find(|f| f.start == s)).map(|f| f.view(&self.spells, false));
        let last = || self.done.iter().rev().find(|f| f.title().1).or(self.done.last()).map(|f| f.view(&self.spells, false));
        let past = self.done.iter().rev().filter(|f| f.title().1).take(12).map(|f| {
            let v = f.view(&self.spells, false);
            Past { dps: v.players.iter().find(|p| p.me).map_or(0.0, |p| p.dps), title: v.title, outcome: v.outcome, start: v.start, secs: v.secs }
        }).collect();
        let looking_back = picked.is_some();
        let mut fight = picked.or(run).or_else(last);
        if let (false, Some(f), Some(t)) = (looking_back, fight.as_mut(), self.tracker.as_ref()) {
            let server = self.who.as_ref().map_or("", |w| &w.0);
            for p in &mut f.players { p.curse_secs = self.healers.secs(server, &p.name, &p.class, now()); p.curse_ready = t.last_curse(&p.name).map(|c| c + p.curse_secs); p.down = t.is_down(&p.name); }
        }
        Screen { folder: self.folder.is_some(), places: 0, character: self.who.as_ref().map(|w| w.1.clone()), fight, live, past }
    }
    fn details(&self) -> Option<Details> {
        let (player, start) = self.details.as_ref()?;
        let (f, v) = if let Some((_, f)) = &self.picked { (f.clone(), f.view(&self.spells, false)) } else { self.done.iter().find(|f| f.start == *start).map(|f| (f.clone(), f.view(&self.spells, false))).or_else(|| self.running().filter(|r| r.0.start == *start))? };
        // Whoever was looked at in the last fight may not have been in this one.
        let p = v.players.iter().find(|p| p.name == *player).or_else(|| v.players.iter().find(|p| p.me)).or(v.players.first())?;
        let key = match &self.picked { Some((k, _)) => k.clone(), None => self.who.as_ref().map(|w| Key { server: w.0.clone(), me: w.1.clone(), start: f.start }) };
        Some(Details { show_deaths: false, show_fight: false, list: self.settings.list, whole: self.picked.as_ref().is_some_and(|p| p.0.is_none()), key, breakdown: f.breakdown(&p.name, &self.known), fight: v })
    }
    /// In a fight right now.
    fn live(&self) -> bool { self.tracker.as_ref().and_then(Tracker::current).is_some_and(|c| now() - c.last <= GAP) }
    /// Who is in the group now, with their classes. In the first fight with somebody only that fight knows the class.
    fn group(&self) -> Vec<(String, String)> {
        let mut v = self.tracker.as_ref().map(Tracker::group).unwrap_or_default();
        if v.iter().any(|p| p.1.is_empty()) { if let Some((_, f)) = self.running() { for p in v.iter_mut().filter(|p| p.1.is_empty()) { if let Some(x) = f.players.iter().find(|x| x.name == p.0) { p.1 = x.class.clone(); } } } }
        v
    }
    /// The fight in the details window, if it is over.
    fn looked_at(&self) -> Option<Fight> { match &self.picked { Some((_, f)) => Some(f.clone()), None => { let s = self.details.as_ref()?.1; self.done.iter().find(|f| f.start == s).cloned() } } }
}

/// For trying the app out while another copy is in use: own settings, windows off the screen, and no "already running" check.
pub fn testing() -> bool { std::env::var_os("EQ2_METER_TEST").is_some() }

fn save(s: &Settings) { if let Ok(t) = serde_json::to_string_pretty(s) { let _ = fs::write(home::settings().join("settings.json"), t); } }

#[tauri::command(async)]
fn screen(app: State<Shared>, search: State<find::Shared>, start: Option<i64>) -> Screen { let places = search.lock().unwrap().places.len(); Screen { places, ..app.lock().unwrap().screen(start) } }

#[tauri::command(async)]
fn details(app: State<Shared>, shelf: State<saved::Shared>) -> Option<Details> {
    // While old logs are being saved the shelf can be taken for a while. Then what was known a moment ago will do.
    let (at, spells) = { let a = app.lock().unwrap(); (a.picked.as_ref().map(|p| p.1.start).or(a.details.as_ref().map(|d| d.1)).unwrap_or(0), a.spells.clone()) };
    let rules = shelf.try_lock().ok().and_then(|mut s| Some(s.store.as_mut()?.rules(at, &spells)));
    let mut a = app.lock().unwrap(); if let Some(r) = rules { a.known = spells.with(r); }
    let mut d = a.details()?; d.show_deaths = std::mem::take(&mut a.show_deaths); d.show_fight = std::mem::take(&mut a.show_fight); Some(d) }

/// The overlay never takes the keyboard from the game, and a page without it may not copy. So the app does it.
#[tauri::command(async)]
fn copy(text: String) -> Result<(), String> { arboard::Clipboard::new().and_then(|mut c| c.set_text(text)).map_err(|e| e.to_string()) }

#[tauri::command(async)]
fn class_icon(app: State<Shared>, class: String) -> Option<String> { let g = app.lock().unwrap().folder.clone()?; art::class_icon(&g, &class) }

#[tauri::command(async)]
fn spell_icon(app: State<Shared>, icon: i32, backdrop: i32) -> Option<String> { let g = app.lock().unwrap().folder.clone()?; art::spell_icon(&g, icon, backdrop) }

/// Shows a player in the details window, making the window the first time. Async, because Windows locks up if a window is made in a plain command.
#[tauri::command]
async fn open_details(app: AppHandle, player: String, start: i64, deaths: bool) -> Result<(), String> {
    { let s = app.state::<Shared>(); let mut a = s.lock().unwrap(); a.details = Some((player, start)); a.show_deaths = deaths; a.show_fight = false; a.picked = a.picked.take().filter(|p| p.1.start == start); }
    show_details(&app, true)
}
/// Another player of the same fight, from inside the details window.
#[tauri::command(async)]
fn look_at(app: State<Shared>, player: String) { if let Some(d) = app.lock().unwrap().details.as_mut() { d.0 = player; } }

fn show_details(app: &AppHandle, person: bool) -> Result<(), String> {
    let (place, list) = { let s = app.state::<Shared>(); let a = s.lock().unwrap(); (a.settings.details, a.settings.list) };
    if let Some(w) = app.get_webview_window("details") { front::show(&w); let _ = app.emit("opened", person); return Ok(()); }
    let w = WebviewWindowBuilder::new(app, "details", WebviewUrl::App("details.html".into())).title("Fight details, EQ2 Combat Companion").inner_size(usual(list).0, usual(list).1).min_inner_size(640.0, 320.0)
        .data_directory(crate::home::settings()).decorations(false).transparent(true).shadow(false).always_on_top(front::top()).skip_taskbar(front::quiet()).focusable(false).focused(false).visible(false).center().build().map_err(|e| e.to_string())?;
    if let Some((x, y, cx, cy)) = place { if on_screen(&w, x, y) { let _ = w.set_position(PhysicalPosition::new(x, y)); let _ = w.set_size(PhysicalSize::new(cx, cy)); } }
    if testing() { let _ = w.set_position(PhysicalPosition::new(-9000, 0)); }
    front::show(&w); Ok(())
}

/// How big the details window is as long as nobody has changed it.
fn usual(list: bool) -> (f64, f64) { (if list { 1180.0 * LIST } else { 1180.0 }, 740.0) }
/// A double click on a corner: the window is as big as it was at first. Near the edge of the screen it moves aside for it.
#[tauri::command(async)]
fn normal_size(window: WebviewWindow, app: State<Shared>) {
    let (w, h) = match window.label() { "details" => usual(app.lock().unwrap().settings.list), "triggers" => triggers::usual(window.app_handle()), _ => return };
    let (Ok(at), Ok(old), Ok(scale)) = (window.outer_position(), window.outer_size(), window.scale_factor()) else { return }; let new = LogicalSize::new(w, h).to_physical::<u32>(scale);
    if let (false, Ok(Some(m))) = (testing(), window.current_monitor()) {
        let (p, z) = (m.position(), m.size()); let place = |at: i32, old: u32, new: u32, low: i32, long: u32| settle(at, old as i32, new as i32, (low, low + long as i32), None).0;
        let _ = window.set_position(PhysicalPosition::new(place(at.x, old.width, new.width, p.x, z.width), place(at.y, old.height, new.height, p.y, z.height)));
    }
    let _ = window.set_size(new);
}

/// How much wider the details window is with the list of past fights in it. The page uses the same two widths, 1240 and 1570.
const LIST: f64 = 1570.0 / 1240.0;
/// Shows or hides the list. The window grows or shrinks for it, so that everything else keeps its size, and stays on the screen.
#[tauri::command]
async fn show_list(app: AppHandle, on: bool) {
    { let s = app.state::<Shared>(); let mut a = s.lock().unwrap(); if a.settings.list == on { return; } a.settings.list = on; save(&a.settings); }
    let Some(w) = app.get_webview_window("details") else { return };
    let (Ok(at), Ok(size)) = (w.outer_position(), w.inner_size()) else { return };
    let mut wide = (f64::from(size.width) * if on { LIST } else { 1.0 / LIST }).round() as i32; let mut x = at.x;
    if let (false, Ok(Some(m))) = (testing(), w.current_monitor()) { let (left, all) = (m.position().x, m.size().width as i32); wide = wide.min(all); if x + wide > left + all { x = (left + all - wide).max(left); } }
    let _ = w.set_position(PhysicalPosition::new(x, at.y)); let _ = w.set_size(PhysicalSize::new(wide as u32, size.height));
}

#[tauri::command(async)]
fn history(shelf: State<saved::Shared>, show: Show, limit: usize) -> History {
    let s = shelf.lock().unwrap(); let (visits, more) = s.store.as_ref().map_or((vec![], false), |x| x.visits(show, limit));
    History { visits, more, busy: s.busy || s.store.is_none(), error: s.error.clone(), folder: home::fights() }
}
/// From the meter: the details window with the list open, on the fight the meter shows. With `zone`, on everything in this zone visit.
#[tauri::command]
async fn open_history(app: AppHandle, start: Option<i64>, zone: bool) -> Result<(), String> {
    show_list(app.clone(), true).await;
    let visit = if zone { let who = app.state::<Shared>().lock().unwrap().who.clone(); let s = app.state::<saved::Shared>(); let s = s.lock().unwrap();
        s.store.as_ref().zip(who).and_then(|(s, w)| s.visits(Show::Everything, 200).0.into_iter().find(|v| (&v.server, &v.me) == (&w.0, &w.1))) } else { None };
    if let Some(v) = visit { return open_zone(app, v.server, v.me, v.start, v.last, v.zone).await; }
    let here = { let s = app.state::<Shared>(); let mut a = s.lock().unwrap(); let me = a.who.as_ref().map_or(String::new(), |w| w.1.clone()); a.details = Some((me, start.unwrap_or(0))); a.picked = None; a.show_fight = true; a.details().is_some() };
    // Nothing fought since the meter started: the newest one in the folder.
    if !here {
        let newest = { let s = app.state::<saved::Shared>(); let s = s.lock().unwrap(); s.store.as_ref().and_then(|s| [Show::Bosses, Show::Everything].into_iter().find_map(|w| s.visits(w, 1).0.first()?.fights.first().map(|f| Key { server: f.server.clone(), me: f.me.clone(), start: f.start }))) };
        if let Some(k) = newest { return open_fight(app, k).await; }
    }
    show_details(&app, false)
}
#[tauri::command]
async fn open_fight(app: AppHandle, key: Key) -> Result<(), String> {
    let f = app.state::<saved::Shared>().lock().unwrap().store.as_ref().and_then(|s| s.load(&key)).ok_or("That fight is no longer in the folder.")?;
    pick(&app, Some(key), f)
}
#[tauri::command]
async fn open_zone(app: AppHandle, server: String, me: String, start: i64, last: i64, zone: String) -> Result<(), String> {
    let all = app.state::<saved::Shared>().lock().unwrap().store.as_ref().map(|s| s.between(&server, &me, start, last)).unwrap_or_default();
    pick(&app, None, Fight::whole(if zone.is_empty() { "Whole zone" } else { &zone }, all).ok_or("Those fights are no longer in the folder.")?)
}
fn pick(app: &AppHandle, key: Option<Key>, f: Fight) -> Result<(), String> {
    { let s = app.state::<Shared>(); let mut a = s.lock().unwrap(); let who = a.details.take().map_or_else(|| f.me.clone(), |d| d.0); a.details = Some((who, f.start)); a.picked = Some((key, f)); a.show_deaths = false; a.show_fight = true; }
    show_details(app, false)
}
/// Why the fight in the details window was lost. Async: it reads the kills it is compared with from disk.
#[tauri::command]
async fn report(app: AppHandle) -> Option<why::Report> {
    let f = app.state::<Shared>().lock().unwrap().looked_at()?;
    let kills = app.state::<saved::Shared>().lock().unwrap().store.as_ref().map(|s| s.kills(&f, 6)).unwrap_or_default();
    let spells = app.state::<Shared>().lock().unwrap().spells.clone(); Some(why::report(&f, &kills, &spells))
}
/// The fight in the details window second by second, and what happened in it. Only of one that is over.
#[tauri::command]
async fn summary(app: AppHandle) -> Option<story::Summary> {
    let f = app.state::<Shared>().lock().unwrap().looked_at()?;
    let (kills, known) = app.state::<saved::Shared>().lock().unwrap().store.as_ref().map(|s| (s.kills(&f, 6), s.shields())).unwrap_or_default();
    let spells = app.state::<Shared>().lock().unwrap().spells.clone(); Some(story::summary(&f, &kills, &spells, &known))
}
#[tauri::command(async)]
fn set_warning(app: AppHandle, size: Option<f64>, loud: Option<u8>) {
    { let s = app.state::<Shared>(); let mut a = s.lock().unwrap(); if size.is_some() { a.settings.text_size = size; } if loud.is_some() { a.settings.loud = loud; } save(&a.settings); }
    if let Some(l) = loud { app.state::<warn::Shared>().lock().unwrap().loud = l; } if let Some(z) = size { warn::resize(&app, z.clamp(0.5, 2.0)); }
}
/// The windows never take the keyboard from the game, except while somebody writes in one of them. Afterwards the game gets it back.
#[tauri::command]
async fn typing(window: WebviewWindow, on: bool) {
    static BEFORE: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
    let w = window;
    #[cfg(windows)] use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow}};
    if on {
        #[cfg(windows)] { let h = unsafe { GetForegroundWindow() }; if w.hwnd().is_ok_and(|x| x != h) { BEFORE.store(h.0 as isize, Relaxed); } }
        let _ = w.set_focusable(true); let _ = w.set_focus();
    } else {
        #[cfg(windows)] { let h = BEFORE.swap(0, Relaxed); if h != 0 && w.hwnd().is_ok_and(|x| x == unsafe { GetForegroundWindow() }) { let _ = unsafe { SetForegroundWindow(HWND(h as *mut _)) }; } }
        let _ = w.set_focusable(false);
    }
}

#[tauri::command]
async fn delete_fight(app: AppHandle, key: Key) -> Result<(), String> {
    if let Some(s) = app.state::<saved::Shared>().lock().unwrap().store.as_mut() { s.delete(&key).map_err(|e| e.to_string())?; }
    { let s = app.state::<Shared>(); let mut a = s.lock().unwrap(); if a.who.as_ref().is_some_and(|w| (&w.0, &w.1) == (&key.server, &key.me)) { a.done.retain(|f| f.start != key.start); } }
    let _ = app.emit("saved", ()); let _ = app.emit("changed", ()); Ok(())
}
#[tauri::command(async)]
fn show_folder() { let f = home::fights(); if f.is_dir() { let _ = std::process::Command::new("explorer").arg(f).spawn(); } }

#[tauri::command(async)]
fn close_details(app: AppHandle, state: State<Shared>) { { let mut a = state.lock().unwrap(); a.details = None; a.picked = None; } if let Some(w) = app.get_webview_window("details") { front::hide(&w); } }

/// The window is exactly as tall as what it shows, so it never blocks clicks meant for the game.
#[tauri::command(async)]
fn fit(window: WebviewWindow, app: State<Shared>, width: f64, height: f64, by_hand: bool, left: bool) {
    let size = LogicalSize::new(width, height.clamp(30.0, 2400.0));
    if let Some(p) = make_room(&window, &app, size, by_hand) { let _ = window.set_position(p); }
    // Pulled by its left side, the right one stays where it is.
    if let (true, Ok(at), Ok(old), Ok(scale)) = (left, window.outer_position(), window.outer_size(), window.scale_factor()) { let _ = window.set_position(PhysicalPosition::new(at.x + old.width as i32 - size.to_physical::<u32>(scale).width as i32, at.y)); }
    let _ = window.set_size(size); let _ = window.show();
}
/// The All tab is wider than the others. Near the edge of the screen the meter moves aside for it, and goes back afterwards.
fn make_room(window: &WebviewWindow, app: &Shared, size: LogicalSize<f64>, by_hand: bool) -> Option<PhysicalPosition<i32>> {
    if by_hand { app.lock().unwrap().pushed = [None; 2]; return None; }
    let (at, old, new) = (window.outer_position().ok()?, window.outer_size().ok()?, size.to_physical::<u32>(window.scale_factor().ok()?));
    let (from, screen) = if testing() { ((-9000, 0), (1920, 1080)) } else { let m = window.current_monitor().ok()??; ((m.position().x, m.position().y), (m.size().width as i32, m.size().height as i32)) };
    let mut a = app.lock().unwrap(); let was = a.pushed;
    let (x, px) = settle(at.x, old.width as i32, new.width as i32, (from.0, from.0 + screen.0), was[0]);
    let (y, py) = settle(at.y, old.height as i32, new.height as i32, (from.1, from.1 + screen.1), was[1]);
    a.pushed = [px, py];
    (x != at.x || y != at.y).then(|| PhysicalPosition::new(x, y))
}
/// One direction: where the window goes when its length changes from `old` to `new`, and if it had to move, (its own place, where it was put).
/// A window that somebody put half off the screen stays there.
fn settle(at: i32, old: i32, new: i32, (low, high): (i32, i32), pushed: Option<(i32, i32)>) -> (i32, Option<(i32, i32)>) {
    let home = match pushed { Some((home, put)) if put == at => home, _ if at + old > high => return (at, None), _ => at };
    if home + new <= high { return (home, None); }
    let put = (high - new).max(low); (put, Some((home, put)))
}

#[tauri::command(async)]
fn quit() { leave() }
/// The windows go at once. The list of fights may still have to wait for its turn.
fn leave() { front::later(|app| { front::away(app); saved::list(app); app.exit(0) }) }

#[tauri::command(async)]
fn game(app: State<Shared>) -> Game {
    let a = app.lock().unwrap(); let s = a.screen(None);
    let class = s.fight.and_then(|f| f.players.into_iter().find(|p| p.me)).map_or(String::new(), |p| p.class);
    // Asked through an open file: the folder's own list can be out of date while the game writes.
    let log_size = a.log.as_ref().and_then(|p| fs::File::open(p).ok()?.metadata().ok()).map_or(0, |m| m.len());
    Game { folder: a.folder.clone(), character: s.character, class, last_line: a.last_line, log: a.log.clone(), log_size, split: a.settings.split, split_mb: a.settings.split_mb(), split_error: a.split_error.clone() }
}
/// "Split the log": on or off, and over how many MB.
#[tauri::command(async)]
fn set_split(app: State<Shared>, on: Option<bool>, mb: Option<u32>) { let mut a = app.lock().unwrap(); if let Some(x) = on { a.settings.split = x; } if let Some(x) = mb { a.settings.split_mb = Some(x.clamp(1, split::MOST)); } a.split_error = None; save(&a.settings); }
/// The log in the Explorer.
#[tauri::command(async)]
fn show_log(app: State<Shared>) { if let Some(p) = app.lock().unwrap().log.clone().filter(|p| p.is_file()) { if !testing() { let mut x = std::ffi::OsString::from("/select,"); x.push(&p); let _ = std::process::Command::new("explorer").arg(x).spawn(); } } }

/// Follows this game from now on. `keep`: also the next time.
fn go_to(app: &AppHandle, p: PathBuf, keep: bool) {
    { let state = app.state::<Shared>(); let mut a = state.lock().unwrap(); if keep { a.settings.folder = Some(p.clone()); save(&a.settings); } a.go_to(Some(p)); }
    let _ = app.emit("changed", ());
}

/// The settings window opens beside the meter, so that you see what you change. The gear closes it again.
#[tauri::command]
async fn open_settings(app: AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("settings") {
        if front::seen(&w) { front::hide(&w); } else { beside_meter(&app, &w); front::show(&w); let _ = app.emit("look", ()); }
        return Ok(());
    }
    let w = WebviewWindowBuilder::new(&app, "settings", WebviewUrl::App("settings.html".into())).title("Settings, EQ2 Combat Companion").inner_size(620.0, 528.0).resizable(false).maximizable(false)
        .data_directory(crate::home::settings()).decorations(false).transparent(true).shadow(false).always_on_top(front::top()).skip_taskbar(front::quiet()).focusable(false).focused(false).visible(false).build().map_err(|e| e.to_string())?;
    beside_meter(&app, &w); front::show(&w); Ok(())
}
fn beside_meter(app: &AppHandle, w: &WebviewWindow) {
    let Some(m) = app.get_webview_window("overlay") else { return };
    let (Ok(at), Ok(size), Ok(own)) = (m.outer_position(), m.outer_size(), w.outer_size()) else { return };
    let screen = m.current_monitor().ok().flatten().map(|s| (*s.position(), *s.size()));
    let (x, y) = beside((at.x, at.y, size.width as i32, size.height as i32), (own.width as i32, own.height as i32), screen.map(|(p, z)| (p.x, p.y, z.width as i32, z.height as i32)));
    let _ = w.set_position(if testing() { PhysicalPosition::new(-9000, 1200) } else { PhysicalPosition::new(x, y) });
}
/// Left of the meter, or right of it if there is no room, and always on the same screen. Boxes are left, top, width, height.
fn beside(meter: (i32, i32, i32, i32), own: (i32, i32), screen: Option<(i32, i32, i32, i32)>) -> (i32, i32) {
    let (left, right) = (meter.0 - own.0 - 12, meter.0 + meter.2 + 12);
    let Some((x, y, w, h)) = screen else { return (left, meter.1) };
    let at = if left >= x { left } else if right + own.0 <= x + w { right } else { left };
    (at.min(x + w - own.0).max(x), meter.1.min(y + h - own.1).max(y))
}

#[tauri::command(async)]
fn close_settings(app: AppHandle) { if let Some(w) = app.get_webview_window("settings") { front::hide(&w); } }

#[tauri::command(async)]
fn on_top() -> bool { front::ALWAYS.load(Relaxed) }
#[tauri::command(async)]
fn set_on_top(app: AppHandle, always: bool) { let s = app.state::<Shared>(); let mut a = s.lock().unwrap(); a.settings.always = always; front::ALWAYS.store(always, Relaxed); save(&a.settings); }

#[tauri::command(async)]
fn middle(app: AppHandle) {
    let Some(m) = app.get_webview_window("overlay") else { return };
    let _ = if testing() { m.set_position(PhysicalPosition::new(-9000, 500)) } else { m.center() }; front::show(&m);
    if let Some(w) = app.get_webview_window("settings").filter(|w| w.is_visible().unwrap_or(false)) { beside_meter(&app, &w); }
}

/// Everything as if just installed: the game is looked for again and the windows go back to their first places. The page forgets its own part.
#[tauri::command(async)]
fn reset_settings(app: AppHandle) {
    { let s = app.state::<warn::Shared>(); let mut w = s.lock().unwrap(); (w.at, w.bars_at, w.loud) = (None, None, LOUD); } warn::resize(&app, 1.0);
    app.state::<library::Shared>().lock().unwrap().reset(); let _ = app.emit("library", ()); update::reset(&app);
    { let state = app.state::<Shared>(); let mut a = state.lock().unwrap(); a.settings = Settings::default(); front::ALWAYS.store(false, Relaxed); save(&a.settings); a.go_to(None); }
    find::look(&app); middle(app.clone()); let _ = app.emit("changed", ());
}

/// How loud the voice is to begin with.
const LOUD: u8 = 80;

fn follow_log(app: AppHandle) {
    // The meter is redrawn about three times a second. A warning cannot wait that long, so the log is read more often.
    let (mut news, mut drawn) = (false, std::time::Instant::now());
    let mut follower: Option<follow::Follower> = None;
    let mut looked: Option<std::time::Instant> = None;
    let (mut was_live, mut with) = (false, vec![]);
    loop {
        let state = app.state::<Shared>();
        {
            let mut a = state.lock().unwrap();
            if std::mem::take(&mut a.folder_changed) || follower.is_none() { follower = a.folder.clone().map(follow::Follower::new); looked = None; }
        }
        // At the start, before anything is read, and then now and then: when another character plays, or the game was closed.
        if let (Some(f), true) = (follower.as_mut(), looked.is_none_or(|t| t.elapsed() >= SPLIT)) {
            looked = Some(std::time::Instant::now()); let mb = { let a = state.lock().unwrap(); a.settings.split.then(|| a.settings.split_mb()) };
            if let Some(mb) = mb { let (moved, wrong) = f.split(mb, || !find::running().is_empty()); let mut a = state.lock().unwrap(); a.split_error = wrong; for (from, to) in moved { let _ = a.jobs.send(saved::Job::Moved(from, to)); } }
        }
        if let Some(f) = follower.as_mut() {
            let (switched, lines) = f.poll();
            let mut a = state.lock().unwrap();
            if a.folder_changed { continue; }                                    // these lines are from the folder that was just left
            if switched {
                let l = f.log.as_ref().unwrap();
                a.done.clear(); a.tracker = Some(Tracker::new(&l.name).knowing(&a.spells)); a.who = Some((l.server.clone(), l.name.clone())); a.log = Some(l.path.clone());
            }
            let mut ended = vec![];
            if let Some((at, _)) = lines.iter().rev().find_map(|l| split_time(l)) { a.last_line = Some(at); }
            if let Some(t) = a.tracker.as_mut() {
                for l in &lines { if let Some((at, s)) = split_time(l) { ended.extend(t.feed(at, s)); } }
                if t.current().is_some_and(|c| now() - c.last > CLOSE) { ended.extend(t.tick(now())); }
                let quick = t.quick_curses(); if let (false, Some(w)) = (quick.is_empty(), a.who.clone()) { a.healers.add(&w.0, quick, now()); }
            }
            let over = !ended.is_empty();
            for x in ended { if let Some(w) = &a.who { let _ = a.jobs.send(saved::Job::Fight(w.0.clone(), x.clone())); } a.keep(x); }
            // The running fight may have turned out to include the one before it.
            if let Some(s) = a.tracker.as_ref().and_then(Tracker::current).map(|c| c.start) { a.done.retain(|f| f.last < s); }
            let live = a.live();
            let n = warn::Now { me: a.who.as_ref().map_or(String::new(), |w| w.1.clone()), zone: a.tracker.as_ref().map_or(String::new(), |t| t.zone().into()), people: a.tracker.as_ref().map(Tracker::people).unwrap_or_default() }; let spells = a.spells.clone();
            // The list of triggers shows who is in the group.
            let team = if lines.is_empty() && !switched && !over { None } else { a.tracker.as_ref().map(Tracker::group).filter(|g| *g != with) };
            drop(a); if let Some(g) = team { with = g; let _ = app.emit("triggers", ()); }
            let me = n.me.clone(); warn::listen(&app, &lines, !switched, live, n, &spells); if !switched { share::listen(&app, &lines, &me, live); }
            news |= live && !lines.is_empty();
            if switched || over || live != was_live || news && drawn.elapsed() >= Duration::from_millis(300) { (news, drawn) = (false, std::time::Instant::now()); let _ = app.emit("changed", ()); }
            was_live = live;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

/// Is that spot on a screen? If not, the window would be lost after unplugging a monitor.
fn on_screen(w: &WebviewWindow, x: i32, y: i32) -> bool {
    w.available_monitors().unwrap_or_default().iter().any(|m| { let (p, z) = (m.position(), m.size()); x >= p.x - 200 && x < p.x + z.width as i32 - 60 && y >= p.y - 10 && y < p.y + z.height as i32 - 40 })
}

/// Remembers where the windows are and how big the details window is.
fn moved(w: &Window) {
    let (Ok(p), Ok(z)) = (w.outer_position(), w.inner_size()) else { return };
    if p.x <= -30000 { return; }                                                    // what Windows reports for a minimised window
    front::moved(front::Spot { label: w.label().into(), x: p.x, y: p.y, wide: z.width, high: z.height, seen: w.is_visible().unwrap_or(false) });
}
fn placed(app: &AppHandle, s: front::Spot) {
    let front::Spot { label, x, y, wide, high, seen } = s; let label = label.as_str();
    let text = if matches!(label, "warning" | "timers") { match warn::moved(app, label, x, y, wide) { Some(at) => Some(at), None => return } } else { None };
    let state = app.state::<Shared>(); let mut a = state.lock().unwrap();
    if text.is_some() { if label == "timers" { a.settings.bars_at = text; } else { a.settings.text_at = text; } save(&a.settings); return; }
    // Only what is remembered. The place of "Where is EverQuest II?" once became that of the meter.
    if !matches!(label, "overlay" | "details" | "triggers") { return; }
    if label == "triggers" { if !seen || y == 3000 && testing() { return; } a.settings.triggers = Some((x, y, wide, high)); save(&a.settings); return; }
    if label == "details" { if !seen { return; } a.settings.details = Some((x, y, wide, high)); } else {
        let own = |v: i32, pushed: Option<(i32, i32)>| Some(match pushed { Some((home, put)) if put == v => home, _ => v });
        (a.settings.x, a.settings.y) = (own(x, a.pushed[0]), own(y, a.pushed[1]));
    }
    save(&a.settings);
}

/// "Close window" on the taskbar, or Alt and F4. A page is only put away, like with its own ✕.
fn closed(w: &Window) {
    let app = w.app_handle(); match w.label() { "overlay" => leave(), "details" => front::later(|app| close_details(app.clone(), app.state())), "warning" | "timers" => {} l => if let Some(w) = app.get_webview_window(l) { front::hide(&w); } }
}

/// Only for trying things out: keeps everything that is shared for as many seconds as the file EQ2_HOLD says, as a slow disk or a long save would. The windows have to go on answering meanwhile. "stuck 8" stops the windows themselves.
fn hold(app: AppHandle, file: PathBuf) {
    loop {
        if let Some(n) = fs::read_to_string(&file).ok().and_then(|t| t.trim().strip_prefix("stuck ")?.parse::<u64>().ok()) { let _ = fs::write(&file, "held"); let (done, over) = mpsc::channel();
            let _ = app.run_on_main_thread(move || { thread::sleep(Duration::from_secs(n)); let _ = done.send(()); });
            let _ = over.recv(); let _ = fs::write(&file, "free");
        }
        if let Some(n) = fs::read_to_string(&file).ok().and_then(|t| t.trim().parse::<u64>().ok()) {
            let (a, b, c, d, e, f) = (app.state::<Shared>(), app.state::<saved::Shared>(), app.state::<warn::Shared>(), app.state::<find::Shared>(), app.state::<share::Shared>(), app.state::<library::Shared>());
            let all = (a.lock(), b.lock(), c.lock(), d.lock(), e.lock(), f.lock()); let _ = fs::write(&file, "held"); thread::sleep(Duration::from_secs(n)); drop(all); let _ = fs::write(&file, "free");
        }
        thread::sleep(Duration::from_millis(50));
    }
}

fn main() {
    if update::helper() { return; } front::no_stand_ins();
    problem::listen(); one::tell(); if !home::ready() || !problem::webview_there() { return; }
    let mut b = tauri::Builder::default();
    if one::name().is_some() { b = b.plugin(tauri_plugin_single_instance::init(|app, _, _| { if let Some(w) = app.get_webview_window("overlay") { front::show(&w); } })); }
    b
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![front::touched, on_top, set_on_top, triggers::shields, screen, details, class_icon, spell_icon, open_details, close_details, normal_size, fit, quit, find::choose_folder, find::change_folder, find::open_find, find::close_find, find::fit_find, find::places_found, find::use_place, problem::page_error, problem::save_report, copy, game, open_settings, close_settings, set_split, show_log, middle, reset_settings, look_at, show_list, history, open_history, open_fight, open_zone, report, delete_fight, show_folder, summary, set_warning, typing, warn::texts, warn::bars, warn::play_sound, warn::say, warn::try_out, warn::arrange, warn::setup, triggers::warnings, triggers::board, triggers::boss_page, triggers::class_page, triggers::trigger_form, triggers::look_for, triggers::last_lines, triggers::set_trigger, triggers::drop_trigger, triggers::all_on, triggers::go_to, triggers::open_triggers, triggers::close_triggers, share::share_page, share::share_file, share::inbox, share::answer, share::listen_in, share::person, share::waiting, share::paste_triggers, share::open_triggers_file, library::library, library::library_heard, library::library_look, library::library_set, library::library_take, library::library_news, library::library_wrong, library::library_try, library::library_change, library::send_page, library::send_in, update::drawn, update::update, update::update_do, update::open_update, update::fit_update, update::close_update])
        .setup(|app| {
            let h = app.handle().clone(); front::work(h.clone(), placed);
            let settings: Settings = fs::read_to_string(home::settings().join("settings.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            // Only for trying things out: this folder, and no questions.
            let folder = std::env::var_os("EQ2_FOLDER").map(PathBuf::from); let known = folder.is_some(); app.manage(find::Shared::default());
            let w = WebviewWindowBuilder::from_config(&h, &app.config().app.windows[0])?.data_directory(crate::home::settings()).build()?;
            if let (Some(x), Some(y)) = (settings.x, settings.y) { if on_screen(&w, x, y) { let _ = w.set_position(PhysicalPosition::new(x, y)); } }
            front::ALWAYS.store(settings.always, Relaxed); if front::quiet() { let _ = w.set_always_on_top(false); } if testing() { let _ = w.set_position(PhysicalPosition::new(-9000, 0)); }
            let (jobs, work) = mpsc::channel(); app.manage(saved::Shared::default());
            let warn = warn::Warn::new(Some(home::triggers()), voice::start(), settings.loud.unwrap_or(LOUD), settings.text_size.unwrap_or(1.0), settings.text_at, settings.bars_at); let any = warn.any(); app.manage(Mutex::new(warn)); app.manage(Mutex::new(share::Post::new(Some(home::settings().join("shared.json"))))); app.manage(Mutex::new(library::Library::open(Some(home::settings()))));
            let spells = Arc::new(Spells::built_in().clone());
            app.manage(Mutex::new(App { known: (*spells).clone(), picked: None, jobs, healers: curse::Healers::open(home::settings().join("cure curse.json")), settings, folder, folder_changed: false, tracker: None, who: None, done: vec![], details: None, show_deaths: false, show_fight: false, last_line: None, log: None, split_error: None, pushed: [None; 2], spells }));
            let (past, trig, set, reset, bye) = (MenuItem::with_id(app, "past", "Past fights", true, None::<&str>)?, MenuItem::with_id(app, "triggers", "Triggers", true, None::<&str>)?, MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?, MenuItem::with_id(app, "reset", "Move to the middle of the screen", true, None::<&str>)?, MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?);
            TrayIconBuilder::new().icon(icon::tray().unwrap_or_else(|| app.default_window_icon().unwrap().clone())).tooltip("EQ2 Combat Companion").menu(&Menu::with_items(app, &[&past, &trig, &set, &reset, &bye])?)
                .on_menu_event(|app, e| match e.id.as_ref() { "quit" => leave(), "past" => { let app = app.clone(); tauri::async_runtime::spawn(open_history(app, None, false)); } "triggers" => { let app = app.clone(); tauri::async_runtime::spawn(triggers::open_triggers(app, Some(String::new()))); } "settings" => { let app = app.clone(); tauri::async_runtime::spawn(open_settings(app)); } _ => front::later(|app| middle(app.clone())) }).build(app)?;
            if update::begin(&h) { let h = h.clone(); tauri::async_runtime::spawn(async move { let _ = update::open_update(h).await; }); }
            { let h = h.clone(); thread::spawn(move || saved::run(h, work)); } if !known { let h = h.clone(); thread::spawn(move || { find::look(&h); find::watch(h) }); } else { app.state::<Shared>().lock().unwrap().read_logs(); }
            if any { let h = h.clone(); thread::spawn(move || { warn::windows(&h); }); }
            if let (true, Some(f)) = (testing(), std::env::var_os("EQ2_HOLD")) { let h = h.clone(); thread::spawn(move || hold(h, f.into())); }
            { let h = h.clone(); thread::spawn(move || front::answering(h)); } { let h = h.clone(); thread::spawn(move || front::watch(h)); } { let h = h.clone(); thread::spawn(move || find::follow_game(h)); } thread::spawn(move || follow_log(h));
            Ok(())
        })
        .on_page_load(|w, _| if let Some(w) = w.app_handle().get_webview_window(w.label()) { icon::window(&w); })
        .on_window_event(|w, e| match e { WindowEvent::Moved(_) | WindowEvent::Resized(_) => moved(w), WindowEvent::CloseRequested { api, .. } => { api.prevent_close(); closed(w); } WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) => { let p = paths.clone(); front::later(move |app| share::dropped(app, &p)) }, _ => {} })
        .run({ let mut c = tauri::generate_context!(); if let Some(n) = one::name() { c.config_mut().identifier = n; } c }).expect("could not start");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn the_meter_makes_room_and_goes_back() {
        let screen = (0, 1920);
        assert_eq!(settle(900, 420, 600, screen, None), (900, None), "enough room");
        let (at, pushed) = settle(1450, 420, 600, screen, None);
        assert_eq!((at, pushed), (1320, Some((1450, 1320))), "moves aside");
        assert_eq!(settle(at, 600, 600, screen, pushed), (1320, pushed), "and stays there while nothing changes");
        assert_eq!(settle(at, 600, 420, screen, pushed), (1450, None), "and goes back");
        assert_eq!(settle(1000, 600, 420, screen, pushed), (1000, None), "unless it was dragged somewhere else");
        assert_eq!(settle(1700, 420, 600, screen, None), (1700, None), "half off the screen on purpose");
        assert_eq!(settle(100, 420, 2500, screen, None), (0, Some((100, 0))), "bigger than the screen: the start of it shows");
        assert_eq!(settle(-500, 420, 600, (-1920, 0), None), (-600, Some((-500, -600))), "a second screen on the left");
    }
    #[test] fn settings_open_beside_the_meter() {
        let (own, screen) = ((620, 382), Some((0, 0, 1920, 1080)));
        assert_eq!(beside((1400, 100, 420, 360), own, screen), (768, 100), "left of it");
        assert_eq!(beside((20, 100, 420, 360), own, screen), (452, 100), "no room on the left");
        assert_eq!(beside((1400, 900, 420, 360), own, screen), (768, 698), "not below the screen");
        assert_eq!(beside((300, 50, 1400, 360), own, screen), (0, 50), "no room on either side: on the screen, over the meter");
        assert_eq!(beside((-500, 100, 420, 360), own, Some((-1920, 0, 1920, 1080))), (-1132, 100), "a second screen on the left");
    }
}
