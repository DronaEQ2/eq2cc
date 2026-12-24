//! Where is EverQuest II? Looks in the usual places and at the running game. If it is nowhere, or there more than once, a window asks.
use crate::follow::{self, is_game};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::{fs, thread, time::Duration};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;

/// How often it looks whether the game was started.
const LOOK: Duration = Duration::from_secs(3);

/// One EverQuest II on this PC, and who played there last.
#[derive(Clone, Debug, Serialize)]
pub struct Place { pub path: PathBuf, kind: &'static str, who: Option<String>, when: Option<i64>, characters: usize, running: bool }
#[derive(Default)]
pub struct Search { pub places: Vec<Place>,
    /// The folder that was shown and is not the game.
    wrong: Option<PathBuf>,
    /// The game was started from here, and it was asked about.
    asked: Vec<PathBuf> }
pub type Shared = Mutex<Search>;
#[derive(Serialize)]
pub struct Ask { places: Vec<Place>, wrong: Option<PathBuf>, folder: Option<PathBuf> }

/// The same folder can be written in more than one way.
fn key(p: &Path) -> String { fs::canonicalize(p).unwrap_or_else(|_| p.into()).to_string_lossy().to_lowercase() }
fn kind(p: &Path) -> &'static str {
    let p = p.to_string_lossy().to_lowercase();
    if p.contains("steamapps") { "Steam" } else if p.contains("daybreak game company") || p.contains(r"\sony") { "Daybreak launcher" } else { "Another folder" }
}
/// The game's folder, from what somebody pointed at: itself, its logs, a server in them, or the folder around it.
pub fn meant(p: &Path) -> Option<PathBuf> {
    if let Some(g) = p.ancestors().take(3).find(|p| is_game(p)) { return Some(g.into()); }
    let mut inside = fs::read_dir(p).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir() && is_game(p));
    let one = inside.next()?; inside.next().is_none().then_some(one)
}
/// Every folder once, the one that runs or was played last first.
fn sorted(paths: impl IntoIterator<Item = PathBuf>, running: &[PathBuf]) -> Vec<Place> {
    let run: Vec<String> = running.iter().map(|p| key(p)).collect(); let mut seen = vec![]; let mut out = vec![];
    for path in paths {
        // As Windows writes it itself: Steam says "c:/games/steam".
        let path = fs::canonicalize(&path).ok().and_then(|p| Some(PathBuf::from(p.to_str()?.strip_prefix(r"\\?\").filter(|p| !p.starts_with("UNC"))?))).unwrap_or(path);
        let k = key(&path); if seen.contains(&k) || !is_game(&path) { continue; }
        let (last, characters) = follow::last_played(&path); let (who, when) = last.unzip();
        out.push(Place { kind: kind(&path), who, when, characters, running: run.contains(&k), path }); seen.push(k);
    }
    out.sort_by_key(|p| (!p.running, std::cmp::Reverse(p.when))); out
}
/// All of them, and the one we follow, which may be somewhere unusual. While trying things out: only the folders in EQ2_PLACES, or "usual" for the real search.
pub fn places(running: &[PathBuf], ours: Option<PathBuf>) -> Vec<Place> {
    let usual = if trying() { std::env::var_os("EQ2_PLACES").map(|v| std::env::split_paths(&v).collect()).unwrap_or_default() } else { usual() };
    sorted(ours.into_iter().chain(usual).chain(running.iter().cloned()), running)
}

/// Steam's libraries, Daybreak's launcher, and what Windows lists as installed.
#[cfg(windows)]
fn usual() -> Vec<PathBuf> {
    use winreg::{enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE}, RegKey};
    let (me, all) = (RegKey::predef(HKEY_CURRENT_USER), RegKey::predef(HKEY_LOCAL_MACHINE)); let mut steam = vec![];
    for (root, at, name) in [(&me, r"Software\Valve\Steam", "SteamPath"), (&all, r"SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath")] { if let Ok(p) = root.open_subkey(at).and_then(|k| k.get_value::<String, _>(name)) { steam.push(PathBuf::from(p)); } }
    steam.push(r"C:\Program Files (x86)\Steam".into());
    let libraries: Vec<PathBuf> = steam.iter().filter_map(|r| fs::read_to_string(r.join("steamapps/libraryfolders.vdf")).ok()).flat_map(|t| steam_libraries(&t)).collect();
    let mut out: Vec<PathBuf> = steam.into_iter().chain(libraries).map(|r| r.join("steamapps").join("common").join("EverQuest 2")).collect();
    let public = std::env::var_os("PUBLIC").map_or_else(|| r"C:\Users\Public".into(), PathBuf::from);
    out.extend([public.join(r"Daybreak Game Company\Installed Games\EverQuest II"), public.join(r"Sony Online Entertainment\Installed Games\EverQuest II"), r"C:\Program Files (x86)\Sony\EverQuest II".into()]);
    for (root, at) in [(&all, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"), (&all, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"), (&me, r"Software\Microsoft\Windows\CurrentVersion\Uninstall")] {
        let Ok(list) = root.open_subkey(at) else { continue };
        for k in list.enum_keys().flatten().filter_map(|n| list.open_subkey(n).ok()) {
            let text = |n: &str| k.get_value::<String, _>(n).unwrap_or_default(); if !text("DisplayName").starts_with("EverQuest II") { continue; }
            let (at, bye) = (text("InstallLocation"), text("UninstallString"));
            if !at.is_empty() { out.push(at.trim_matches('"').into()); }
            if let Some(p) = Path::new(bye.trim_matches('"')).parent() { out.push(p.into()); }
        }
    }
    out
}
#[cfg(not(windows))]
fn usual() -> Vec<PathBuf> { vec![] }
fn steam_libraries(vdf: &str) -> Vec<PathBuf> {
    vdf.lines().filter_map(|l| { let mut q = l.split('"'); (q.nth(1)? == "path").then(|| q.nth(1).map(|p| p.replace("\\\\", "\\").into()))? }).collect()
}

fn trying() -> bool { crate::testing() && std::env::var_os("EQ2_PLACES").is_none_or(|v| v != "usual") }
/// The folders the game runs from right now. Only asks Windows where the program is, nothing else of the game is touched.
/// While trying things out: what is written in the file EQ2_RUNNING.
pub fn running() -> Vec<PathBuf> {
    let list = if trying() { std::env::var_os("EQ2_RUNNING").and_then(|f| fs::read_to_string(f).ok()).map(|t| t.lines().map(PathBuf::from).collect()).unwrap_or_default() } else { programs("EverQuest2.exe") };
    let mut out: Vec<PathBuf> = vec![]; for p in list { if is_game(&p) && !out.iter().any(|o| key(o) == key(&p)) { out.push(p); } } out
}
#[cfg(windows)]
fn programs(name: &str) -> Vec<PathBuf> {
    use windows::{core::PWSTR, Win32::{Foundation::CloseHandle, System::{Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS}, Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION}}}};
    let mut out = vec![];
    // Both handles are closed again, and the text is as long as Windows says.
    unsafe {
        let Ok(all) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() }; let mut more = Process32FirstW(all, &mut e).is_ok();
        while more {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            if String::from_utf16_lossy(&e.szExeFile[..n]).eq_ignore_ascii_case(name) {
                if let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, e.th32ProcessID) {
                    let mut buf = [0u16; 1024]; let mut len = buf.len() as u32;
                    if QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok() { if let Some(d) = Path::new(&String::from_utf16_lossy(&buf[..len as usize])).parent() { out.push(d.into()); } }
                    let _ = CloseHandle(p);
                }
            }
            more = Process32NextW(all, &mut e).is_ok();
        }
        let _ = CloseHandle(all);
    }
    out
}
#[cfg(not(windows))]
fn programs(_: &str) -> Vec<PathBuf> { vec![] }

/// What to do about it. `Ask`: with a window.
#[derive(Debug, PartialEq)]
pub enum Do { Use(PathBuf), Ask, Nothing }
/// At the start: what was chosen before, else the one that is running, else the only one there is.
pub fn first(chosen: Option<&Path>, running: &[PathBuf], places: &[Place]) -> Do {
    match (chosen.filter(|p| is_game(p)), running, places) { (Some(p), ..) => Do::Use(p.into()), (_, [one], _) => Do::Use(one.clone()), (_, _, [one]) => Do::Use(one.path.clone()), _ => Do::Ask }
}
/// Later: the game was started. From another folder than ours is asked about once.
fn started(folder: Option<&Path>, running: &[PathBuf], asked: &[PathBuf]) -> Do {
    match (folder, running) {
        (_, []) => Do::Nothing, (None, [one]) => Do::Use(one.clone()), (None, more) => if more.iter().all(|r| asked.contains(r)) { Do::Nothing } else { Do::Ask },
        (Some(f), more) => { let f = key(f); if more.iter().any(|r| key(r) == f) || more.iter().all(|r| asked.contains(r)) { Do::Nothing } else { Do::Ask } }
    }
}

/// Looks everywhere and settles it, or asks. Called at the start and after "Reset all settings".
pub fn look(app: &AppHandle) {
    let run = running(); let chosen = app.state::<crate::Shared>().lock().unwrap().settings.folder.clone(); let all = places(&run, chosen.clone()); let what = first(chosen.as_deref(), &run, &all);
    { let s = app.state::<Shared>(); let mut s = s.lock().unwrap(); s.places = all; s.wrong = None; s.asked.clear(); if what == Do::Ask { s.asked = run; } }
    match what { Do::Use(p) => crate::go_to(app, p, false), _ => ask(app) }
}
/// Waits for the game to be started, which tells where it is.
pub fn watch(app: AppHandle) {
    loop {
        thread::sleep(LOOK);
        let run = running(); if run.is_empty() { continue; }
        let folder = app.state::<crate::Shared>().lock().unwrap().folder.clone(); let what = { let s = app.state::<Shared>(); let s = s.lock().unwrap(); started(folder.as_deref(), &run, &s.asked) };
        match what { Do::Nothing => {} Do::Use(p) => { crate::go_to(&app, p, true); close_find(app.clone()); } Do::Ask => { let all = places(&run, folder); { let s = app.state::<Shared>(); let mut s = s.lock().unwrap(); s.places = all; s.wrong = None; s.asked.extend(run); } ask(&app); } }
    }
}
/// The window has to be made on a thread of its own.
fn ask(app: &AppHandle) { let _ = app.emit("changed", ()); let app = app.clone(); tauri::async_runtime::spawn(async move { let _ = open_find(app).await; }); }

#[tauri::command]
pub async fn open_find(app: AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("find") { let _ = app.emit("find", ()); crate::front::show(&w); return Ok(()); }
    // Shown by the page itself, once it knows how tall it is.
    WebviewWindowBuilder::new(&app, "find", WebviewUrl::App("find.html".into())).title("Where is EverQuest II?").inner_size(760.0, 420.0).resizable(false).maximizable(false)
        .data_directory(crate::home::settings()).decorations(false).transparent(true).shadow(false).always_on_top(crate::front::top()).focusable(false).focused(false).visible(false).center().build().map(|_| ()).map_err(|e| e.to_string())
}
#[tauri::command]
pub fn fit_find(app: AppHandle, width: f64, height: f64) {
    let Some(w) = app.get_webview_window("find") else { return }; let _ = w.set_size(LogicalSize::new(width, height.clamp(100.0, 1400.0)));
    let _ = if crate::testing() { w.set_position(PhysicalPosition::new(-9000, 4000)) } else { w.center() }; crate::front::show(&w);
}
#[tauri::command]
pub fn close_find(app: AppHandle) { if let Some(w) = app.get_webview_window("find") { let _ = w.hide(); } }
#[tauri::command]
pub fn places_found(app: State<crate::Shared>, search: State<Shared>) -> Ask { let folder = app.lock().unwrap().folder.clone(); let s = search.lock().unwrap(); Ask { places: s.places.clone(), wrong: s.wrong.clone(), folder } }
/// One from the list.
#[tauri::command]
pub fn use_place(app: AppHandle, path: PathBuf) { shown(&app, path); }

/// From Settings: the list if there is more than one, otherwise straight to choosing a folder.
#[tauri::command]
pub async fn change_folder(app: AppHandle) -> Result<(), String> {
    let run = running(); let all = places(&run, app.state::<crate::Shared>().lock().unwrap().folder.clone()); let many = all.len() > 1; { let s = app.state::<Shared>(); let mut s = s.lock().unwrap(); s.places = all; s.wrong = None; }
    if many { open_find(app).await } else { choose_folder(app, None); Ok(()) }
}
/// `path` skips the question, for trying it out. It only works in test mode.
#[tauri::command]
pub fn choose_folder(app: AppHandle, path: Option<PathBuf>) {
    if let (true, Some(p)) = (crate::testing(), path) { return shown(&app, p); }
    let mut ask = app.dialog().file().set_title("Choose the EverQuest II folder");
    // Or it could open behind the window that asks, which is always on top.
    if let Some(w) = app.get_webview_window("find").filter(|w| w.is_visible().unwrap_or(false)) { ask = ask.set_parent(&w); }
    ask.pick_folder(move |p| if let Some(p) = p.and_then(|p| p.into_path().ok()) { shown(&app, p); });
}
fn shown(app: &AppHandle, p: PathBuf) {
    let good = meant(&p); app.state::<Shared>().lock().unwrap().wrong = if good.is_none() { Some(p) } else { None };
    let _ = app.emit("folder_chosen", good.is_some()); if let Some(p) = good { crate::go_to(app, p, true); close_find(app.clone()); } else { let _ = app.emit("find", ()); }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("eq2find-{}-{name}", std::process::id())); let _ = fs::remove_dir_all(&d); fs::create_dir_all(&d).unwrap(); d }
    fn game(d: &Path, name: &str) -> PathBuf { let g = d.join(name); fs::create_dir_all(g.join("logs/Server")).unwrap(); fs::write(g.join("EverQuest2.exe"), "").unwrap(); g }
    fn log(g: &Path, who: &str, days: u64) { let f = fs::File::create(g.join(format!("logs/Server/eq2log_{who}.txt"))).unwrap(); f.set_modified(std::time::SystemTime::now() - Duration::from_secs(days * 86400)).unwrap(); }

    #[test] fn any_folder_with_logs_in_it_is_not_the_game() {
        let d = at("logs"); fs::create_dir_all(d.join("Windows/logs/CBS")).unwrap(); assert!(!is_game(&d.join("Windows")), "C:\\Windows has one"); assert_eq!(meant(&d.join("Windows")), None);
        fs::create_dir_all(d.join("copy/logs/Server")).unwrap(); assert!(!is_game(&d.join("copy"))); log(&d.join("copy"), "Hero", 0); assert!(is_game(&d.join("copy")), "logs of the game without the game, as on a second PC");
    }
    #[test] fn pointing_near_it_is_good_enough() {
        let d = at("near"); let g = game(&d, "Games/EverQuest II");
        for p in ["Games/EverQuest II", "Games/EverQuest II/logs", "Games/EverQuest II/logs/Server", "Games"] { assert_eq!(meant(&d.join(p)).map(|p| key(&p)), Some(key(&g)), "{p}"); }
        game(&d, "Games/Second"); assert_eq!(meant(&d.join("Games")), None, "two in it: which one?"); assert_eq!(meant(&d.join("nowhere")), None);
    }
    #[test] fn the_one_played_last_comes_first_and_none_comes_twice() {
        let d = at("list"); let (a, b, c) = (game(&d, "a"), game(&d, "b"), game(&d, "c")); log(&a, "Old", 400); log(&b, "Bob", 9); log(&b, "Hero", 1);
        let l = sorted([a.clone(), c.clone(), b.to_str().unwrap().replace('\\', "/").to_uppercase().into(), d.join("B/../b"), d.join("missing")], &[]); assert_eq!(l.iter().map(|p| (p.path.clone(), p.who.as_deref(), p.characters)).collect::<Vec<_>>(), [(b.clone(), Some("Hero"), 2), (a.clone(), Some("Old"), 1), (c.clone(), None, 0)]);
        assert_eq!(sorted([a, b, c.clone()], &[c.clone()])[0].path, c, "but the one that runs is before all");
    }
    #[test] fn it_only_asks_when_it_cannot_know() {
        let d = at("first"); let (a, b) = (game(&d, "a"), game(&d, "b")); let two = sorted([a.clone(), b.clone()], &[]);
        assert_eq!(first(None, &[], &[]), Do::Ask, "nowhere"); assert_eq!(first(None, &[], &two), Do::Ask, "twice"); assert_eq!(first(None, &[], &two[..1]), Do::Use(two[0].path.clone()));
        assert_eq!(first(None, &[b.clone()], &two), Do::Use(b.clone()), "it is running"); assert_eq!(first(Some(&a), &[b.clone()], &two), Do::Use(a.clone()), "chosen before"); assert_eq!(first(Some(&d.join("gone")), &[], &two), Do::Ask, "what was chosen is not there any more");
    }
    #[test] fn starting_the_game_tells_where_it_is() {
        let d = at("started"); let (a, b) = (game(&d, "a"), game(&d, "b"));
        assert_eq!(started(None, &[], &[]), Do::Nothing); assert_eq!(started(None, &[a.clone()], &[]), Do::Use(a.clone())); assert_eq!(started(Some(&a), &[a.clone()], &[]), Do::Nothing);
        assert_eq!(started(Some(&a), &[b.clone()], &[]), Do::Ask, "another one than ours"); assert_eq!(started(Some(&a), &[b.clone()], &[b.clone()]), Do::Nothing, "asked once is enough"); assert_eq!(started(Some(&a), &[b.clone(), a.clone()], &[]), Do::Nothing, "both run, ours is one of them");
    }
    #[test] fn steam_library_list() { assert_eq!(steam_libraries("\"0\"\n{\n\t\t\"path\"\t\t\"D:\\\\Games\\\\Steam\"\n\t\t\"label\"\t\t\"\"\n}"), [PathBuf::from(r"D:\Games\Steam")]); }
}
