//! A newer eq2cc: looks once at each start whether there is one, if the player said so, and puts it in place of this one when they press the button.
//!
//! The running program cannot be written over, but Windows lets it be renamed. So the new one is downloaded beside it, this one becomes `eq2cc_old.exe`, the new one gets its name, and this one ends.
//! `eq2cc_old.exe` is started once without windows (`helper`): it waits for this one to end, starts the new one, and if that one does not show its meter it puts everything back. It stays there for "Go back".
use crate::web::{self, Why};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fs, io, path::{Path, PathBuf}, process::Command, sync::Mutex, thread, time::{Duration, Instant}};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, WebviewUrl, WebviewWindowBuilder};

const OLD: &str = "eq2cc_old.exe"; const NEW: &str = "eq2cc_new.exe";
/// Written once the meter is drawn, so that the helper knows the new one works. Every version has to do that.
const RUNS: &str = "running.txt";
/// How long a new version may take until its meter is there. A virus scanner looks at a new program first.
const PATIENCE: Duration = Duration::from_secs(90);
/// The program is about 10 MB, so this is plenty.
const LARGEST: usize = 80 << 20;

type Version = (u32, u32, u32);
/// "v0.7.0" or "0.7.0", and nothing else: this becomes part of an address.
fn version(s: &str) -> Option<Version> { let s = s.strip_prefix('v').unwrap_or(s); let p: Vec<&str> = s.split('.').collect(); if p.len() != 3 || p.iter().any(|x| x.is_empty() || x.len() > 5 || !x.bytes().all(|b| b.is_ascii_digit())) { return None; } Some((p[0].parse().ok()?, p[1].parse().ok()?, p[2].parse().ok()?)) }
fn text((a, b, c): Version) -> String { format!("{a}.{b}.{c}") }
const OURS: &str = env!("CARGO_PKG_VERSION");
fn ours() -> Version { version(OURS).expect("our own version") }

/// What GitHub says about the newest published version.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Newer { version: String, news: Vec<String>, size: u64 }
fn read(b: &[u8]) -> Option<(Version, Newer)> {
    let v: serde_json::Value = serde_json::from_slice(b).ok()?; if v["draft"] == true || v["prerelease"] == true { return None; }
    let n = version(v["tag_name"].as_str()?)?; let has = |name: &str| v["assets"].as_array()?.iter().find(|a| a["name"] == name)?["size"].as_u64();
    has("eq2cc.exe.sha256")?; Some((n, Newer { version: text(n), news: points(v["body"].as_str().unwrap_or("")), size: has("eq2cc.exe")? }))
}
/// The points of a list as in CHANGELOG.md, each in one piece.
fn points(s: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![]; let mut inside = false;
    for l in s.lines() { let l = l.trim_end(); if let Some(p) = l.strip_prefix("- ").or(l.strip_prefix("* ")) { out.push(p.trim().into()); inside = true; } else if l.starts_with(' ') && inside { if let Some(x) = out.last_mut() { x.push(' '); x.push_str(l.trim()); } } else { inside = false; } }
    out.truncate(40); for p in &mut out { if p.chars().count() > 700 { *p = p.chars().take(699).chain(['…']).collect(); } } out
}
/// What is new in this very version, from the file the text on GitHub is made of.
fn own_news() -> Vec<String> { section(include_str!("../../../CHANGELOG.md"), OURS) }
fn section(all: &str, v: &str) -> Vec<String> { points(all.split("\n## ").find(|s| s.lines().next().is_some_and(|l| l.split_whitespace().next() == Some(v))).unwrap_or("")) }

/// What the player chose, and what happened before. In `Settings/update.json`.
#[derive(Default, Serialize, Deserialize)]
struct Kept {
    /// None: not asked yet.
    #[serde(default)] look: Option<bool>,
    #[serde(default)] looked: i64,
    /// Not wanted, or it did not start here.
    #[serde(default)] skip: Option<String>,
    /// The version of `eq2cc_old.exe`.
    #[serde(default)] was: Option<String> }
#[derive(Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Stage { Idle, Looking, Getting { done: usize, all: usize }, Checking,
    /// Downloaded, and the player is in a fight.
    Waiting, Starting, Failed { why: Trouble, more: String } }
#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Trouble { /** GitHub does not answer. */ Offline, /** Not the file that was published. */ Changed, /** Windows did not let us. */ Files, /** The new one did not start, so this one is back. */ Undone }
pub struct State { kept: Kept, file: PathBuf, newer: Option<Newer>, stage: Stage, wrong: bool,
    /// Which version was here before this start.
    just: Option<String>,
    /// The line on the meter was closed.
    closed: bool,
    /// Goes up with every "Cancel": whoever began with an older number stops.
    turn: u64 }
pub type Shared = Mutex<State>;

/// What the pages show.
#[derive(Serialize)]
pub struct View { version: &'static str, look: Option<bool>, looked: i64, newer: Option<Newer>, skipped: bool, stage: Stage, wrong: bool, just: Option<String>, closed: bool, back: Option<String>, news: Vec<String> }

impl State {
    fn save(&self) { if let Ok(t) = serde_json::to_string_pretty(&self.kept) { let _ = fs::write(&self.file, t); } }
    /// The version one can go back to. Its file has to be there still.
    fn back(&self) -> Option<String> { let w = self.kept.was.clone()?; (version(&w)? != ours() && exe().is_some_and(|e| e.with_file_name(OLD).is_file())).then_some(w) }
}
/// Where this program is. None for `eq2cc_old.exe` itself: it cannot take its own place.
fn exe() -> Option<PathBuf> { std::env::current_exe().ok().filter(|p| p.file_name().is_some_and(|n| !n.eq_ignore_ascii_case(OLD) && !n.eq_ignore_ascii_case(NEW))) }

/// At the start. True: a new version did not start and this one is back, so the window should say so.
pub fn begin(app: &AppHandle) -> bool {
    let file = crate::home::settings().join("update.json"); let mut kept: Kept = fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    // Copies for trying things out never look, unless they are given a pretended GitHub.
    if crate::testing() && site().is_none() { kept.look = Some(false); }
    let (mut just, mut stage) = (None, Stage::Idle); let a: Vec<String> = std::env::args().collect();
    match (a.get(1).map(String::as_str), a.get(2).filter(|v| version(v).is_some())) {
        (Some("--updated"), Some(v)) => { just = Some(v.clone()); if version(v) > Some(ours()) { kept.skip = Some(v.clone()); } kept.was = Some(v.clone()); }
        (Some("--undone"), Some(v)) => { kept.skip = Some(v.clone()); kept.was = None; stage = Stage::Failed { why: Trouble::Undone, more: v.clone() }; }
        _ => {}
    }
    if let Some(e) = exe() { let _ = fs::remove_file(e.with_file_name(NEW)); }
    let undone = stage != Stage::Idle; let s = State { kept, file, newer: None, stage, wrong: false, just, closed: false, turn: 0 }; if a.len() > 1 { s.save(); } let on = s.kept.look == Some(true); app.manage(Mutex::new(s)); if on { look(app, false); } undone
}
/// "Reset all settings": asks again before it goes online.
pub fn reset(app: &AppHandle) { { let s = app.state::<Shared>(); let mut s = s.lock().unwrap(); (s.kept.look, s.kept.skip, s.newer, s.closed) = (None, None, None, false); s.save(); } tell(app); }
fn tell(app: &AppHandle) { let _ = app.emit("update", ()); }
fn set(app: &AppHandle, stage: Stage) { app.state::<Shared>().lock().unwrap().stage = stage; tell(app); }

/// EQ2_UPDATE: a pretended GitHub, while testing.
fn site() -> Option<String> { std::env::var("EQ2_UPDATE").ok().filter(|_| crate::testing()) }
fn newest() -> String { site().map_or_else(|| "https://api.github.com/repos/DronaEQ2/eq2cc/releases/latest".into(), |s| format!("{s}/latest")) }
fn file(v: &str, name: &str) -> String { format!("{}/v{v}/{name}", site().unwrap_or_else(|| "https://github.com/DronaEQ2/eq2cc/releases/download".into())) }

/// Asks GitHub for the newest version. `again`: the player pressed the button, so one that was not wanted counts too.
fn look(app: &AppHandle, again: bool) {
    { let s = app.state::<Shared>(); let mut s = s.lock().unwrap(); if !matches!(s.stage, Stage::Idle | Stage::Failed { .. }) { return; } if again || s.stage == Stage::Idle { s.stage = Stage::Looking; } } tell(app); let app = app.clone();
    thread::spawn(move || {
        let got = web::get(&newest(), 1 << 20).ok().and_then(|b| read(&b));
        { let s = app.state::<Shared>(); let mut s = s.lock().unwrap(); if s.stage == Stage::Looking { s.stage = Stage::Idle; } s.wrong = got.is_none();
            if let Some((v, n)) = got { s.kept.looked = crate::now(); if again { s.kept.skip = None; s.closed = false; } s.newer = (v > ours()).then_some(n); s.save(); } }
        tell(&app);
    });
}

/// Gets one file and says how far it is. None: cancelled.
fn fetch(app: &AppHandle, turn: u64, v: &str, all: usize) -> Option<Result<Vec<u8>, Trouble>> {
    let on = || app.state::<Shared>().lock().unwrap().turn == turn; let bad = |w: Why| if w == Why::Offline { Trouble::Offline } else { Trouble::Changed };
    let want = match web::get(&file(v, "eq2cc.exe.sha256"), 4096) { Ok(b) => String::from_utf8_lossy(&b).split_whitespace().next().unwrap_or("").to_lowercase(), Err(w) => return on().then_some(Err(bad(w))) };
    let mut last = Instant::now();
    let got = web::get_slowly(&file(v, "eq2cc.exe"), LARGEST, &mut |done| { if last.elapsed() > Duration::from_millis(120) { last = Instant::now(); if on() { set(app, Stage::Getting { done, all }); } } on() });
    if !on() { return None; } set(app, Stage::Checking);
    Some(match got { Ok(b) if good(&b, &want) => Ok(b), Ok(_) => Err(Trouble::Changed), Err(w) => Err(bad(w)) })
}
fn hash(b: &[u8]) -> String { Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect() }
/// A program, and exactly the one that was published.
fn good(b: &[u8], want: &str) -> bool { want.len() == 64 && b.starts_with(b"MZ") && hash(b) == want }

/// This one steps aside for `eq2cc_new.exe`. If the second step fails the first is taken back.
fn swap(exe: &Path) -> io::Result<()> {
    let (old, new) = (exe.with_file_name(OLD), exe.with_file_name(NEW)); if !new.is_file() { return Err(io::Error::new(io::ErrorKind::NotFound, "the new file is gone")); }
    if old.exists() { fs::remove_file(&old)?; } fs::rename(exe, &old)?; fs::rename(&new, exe).inspect_err(|_| { let _ = fs::rename(&old, exe); })
}
/// The new one did not work: back as it was. It may still be let go by Windows, so more than once.
fn undo(exe: &Path) -> bool { let old = exe.with_file_name(OLD); for _ in 0..40 { if exe.exists() { let _ = fs::remove_file(exe); } if !exe.exists() && fs::rename(&old, exe).is_ok() { return true; } thread::sleep(Duration::from_millis(250)); } false }

fn fighting(app: &AppHandle) -> bool { let s = app.state::<crate::Shared>(); let a = s.lock().unwrap(); a.live() }

/// From "Update now", or "Go back" with `back`.
fn go(app: &AppHandle, back: bool) {
    let (turn, n) = { let s = app.state::<Shared>(); let mut s = s.lock().unwrap(); if !matches!(s.stage, Stage::Idle | Stage::Failed { .. }) { return; }
        let n = if back { s.back().map(|v| (v, 0)) } else { s.newer.as_ref().map(|n| (n.version.clone(), n.size as usize)) }; let Some(n) = n else { return }; s.turn += 1; s.stage = if back { Stage::Checking } else { Stage::Getting { done: 0, all: n.1 } }; (s.turn, n) };
    tell(app); let app = app.clone();
    thread::spawn(move || {
        let on = || app.state::<Shared>().lock().unwrap().turn == turn; let fail = |why, more: String| { if on() { set(&app, Stage::Failed { why, more }); } };
        let Some(exe) = exe() else { return fail(Trouble::Files, format!("Start eq2cc.exe and not {OLD}.")) }; let new = exe.with_file_name(NEW);
        if back { if let Err(e) = fs::rename(exe.with_file_name(OLD), &new) { return fail(Trouble::Files, e.to_string()); } } else {
            let b = match fetch(&app, turn, &n.0, n.1) { None => return, Some(Ok(b)) => b, Some(Err(w)) => return fail(w, String::new()) };
            // Read back: a virus scanner may have taken it away.
            if let Err(e) = fs::write(&new, &b) { let _ = fs::remove_file(&new); return fail(Trouble::Files, e.to_string()); } if fs::read(&new).map_or(true, |x| x != b) { let _ = fs::remove_file(&new); return fail(Trouble::Files, "The file was changed or taken away right after it was written. A virus scanner does that.".into()); }
        }
        // `eq2cc_new.exe` is either thrown away or, when going back, still the old one.
        let drop = || { if back { let _ = fs::rename(&new, exe.with_file_name(OLD)); } else { let _ = fs::remove_file(&new); } };
        let mut told = false; while fighting(&app) { if !on() { return drop(); } if !told { told = true; set(&app, Stage::Waiting); } thread::sleep(Duration::from_millis(500)); }
        // Nobody can cancel from here on.
        { let s = app.state::<Shared>(); let mut s = s.lock().unwrap(); if s.turn != turn { std::mem::drop(s); return drop(); } s.stage = Stage::Starting; } tell(&app); thread::sleep(Duration::from_millis(500));
        if let Err(e) = swap(&exe) { drop(); return fail(Trouble::Files, e.to_string()); }
        let old = exe.with_file_name(OLD); if let Err(e) = Command::new(&old).arg("--helper").arg(std::process::id().to_string()).arg(exe.file_name().unwrap()).args([&n.0, OURS]).spawn() { undo(&exe); return fail(Trouble::Files, e.to_string()); }
        crate::leave();
    });
}

/// `eq2cc_old.exe --helper <process> <name of the program> <new version> <old version>`: true if this start is only that.
pub fn helper() -> bool {
    let a: Vec<String> = std::env::args().collect(); if a.get(1).map(String::as_str) != Some("--helper") { return false; }
    let (Some(pid), Some(name), Some(new), Some(old), Ok(me)) = (a.get(2).and_then(|p| p.parse().ok()), a.get(3), a.get(4), a.get(5), std::env::current_exe()) else { return true };
    // Only ever beside itself, and only what `swap` has left there.
    if me.file_name().is_none_or(|n| !n.eq_ignore_ascii_case(OLD)) || name.contains(['/', '\\', ':']) { return true; } let exe = me.with_file_name(name); let sign = crate::home::settings().join(RUNS);
    gone(pid); let _ = fs::remove_file(&sign);
    let works = Command::new(&exe).args(["--updated", old]).spawn().is_ok_and(|mut c| {
        let t = Instant::now(); let patience = std::env::var("EQ2_PATIENCE").ok().filter(|_| crate::testing()).and_then(|s| s.parse().ok()).map_or(PATIENCE, Duration::from_secs);
        loop { if fs::read_to_string(&sign).is_ok_and(|s| s.trim() == new) { return true; } if t.elapsed() > patience || !matches!(c.try_wait(), Ok(None)) { let _ = c.kill(); let _ = c.wait(); return false; } thread::sleep(Duration::from_millis(200)); }
    });
    if !works && undo(&exe) { let _ = Command::new(&exe).args(["--undone", new]).spawn(); } true
}
/// Waits until a program has ended. Ours needs a moment for its windows; if it hangs it is ended.
#[cfg(windows)]
fn gone(pid: u32) {
    use windows::Win32::{Foundation::{CloseHandle, WAIT_OBJECT_0}, System::Threading::{OpenProcess, TerminateProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE}};
    // The one that started us, by its number, right after it did. The handle is closed again.
    unsafe { if let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, pid) { if WaitForSingleObject(p, 20_000) != WAIT_OBJECT_0 { let _ = TerminateProcess(p, 1); let _ = WaitForSingleObject(p, 5000); } let _ = CloseHandle(p); } }
}
#[cfg(not(windows))]
fn gone(_: u32) {}

/// The meter is drawn.
#[tauri::command(async)]
pub fn drawn() { let _ = fs::write(crate::home::settings().join(RUNS), OURS); }
#[tauri::command(async)]
pub fn update(app: AppHandle) -> View {
    let s = app.state::<Shared>(); let s = s.lock().unwrap();
    View { version: OURS, look: s.kept.look, looked: s.kept.looked, skipped: s.newer.as_ref().is_some_and(|n| s.kept.skip.as_ref() == Some(&n.version)), newer: s.newer.clone(), stage: s.stage.clone(), wrong: s.wrong, just: s.just.clone(), closed: s.closed, back: s.back(), news: if s.just.is_some() { own_news() } else { vec![] } }
}
#[tauri::command]
pub async fn update_do(app: AppHandle, what: String) -> Result<(), String> {
    let mine = |f: &dyn Fn(&mut State)| { { let s = app.state::<Shared>(); let mut s = s.lock().unwrap(); f(&mut s); s.save(); } tell(&app); };
    match what.as_str() {
        "yes" => { mine(&|s| s.kept.look = Some(true)); look(&app, false); }
        "no" => mine(&|s| { s.kept.look = Some(false); s.newer = None; }),
        "look" => look(&app, true), "start" => go(&app, false), "back" => go(&app, true),
        "cancel" => mine(&|s| if s.stage != Stage::Starting { s.turn += 1; s.stage = Stage::Idle; }),
        // The line on the meter. The arrow stays.
        "close" => mine(&|s| { s.closed = true; s.just = None; }),
        "skip" => mine(&|s| s.kept.skip = s.newer.as_ref().map(|n| n.version.clone())),
        "seen" => mine(&|s| if matches!(s.stage, Stage::Failed { .. }) { s.stage = Stage::Idle; }),
        "page" => web::open("https://github.com/DronaEQ2/eq2cc/releases/latest"),
        _ => {}
    }
    Ok(())
}
#[tauri::command]
pub async fn open_update(app: AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("update") { let _ = app.emit("update", ()); crate::front::show(&w); return Ok(()); }
    // Shown by the page itself, once it knows how tall it is.
    WebviewWindowBuilder::new(&app, "update", WebviewUrl::App("update.html".into())).title("New version, EQ2 Combat Companion").inner_size(560.0, 420.0).resizable(false).maximizable(false)
        .data_directory(crate::home::settings()).decorations(false).transparent(true).shadow(false).always_on_top(crate::front::top()).skip_taskbar(crate::front::quiet()).focusable(false).focused(false).visible(false).build().map(|_| ()).map_err(|e| e.to_string())
}
/// `first`: it has just been opened, so it goes beside the meter.
#[tauri::command(async)]
pub fn fit_update(app: AppHandle, width: f64, height: f64, first: bool) {
    let Some(w) = app.get_webview_window("update") else { return }; let _ = w.set_size(LogicalSize::new(width, height.clamp(100.0, 1200.0))); if first { crate::beside_meter(&app, &w); crate::front::show(&w); }
}
#[tauri::command(async)]
pub fn close_update(app: AppHandle) { if let Some(w) = app.get_webview_window("update") { crate::front::hide(&w); } }

#[cfg(test)]
mod tests {
    use super::*;
    fn at(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("eq2update-{}-{name}", std::process::id())); let _ = fs::remove_dir_all(&d); fs::create_dir_all(&d).unwrap(); d }
    const ANSWER: &str = r#"{"tag_name":"v0.7.0","draft":false,"prerelease":false,"body":"- **One**: new\n  and more\n- Two\n\nThank you\n","assets":[{"name":"eq2cc-0.7.0.zip","size":4},{"name":"eq2cc.exe","size":10},{"name":"eq2cc.exe.sha256","size":77}]}"#;
    #[test] fn versions_are_numbers_and_not_text() {
        assert!(version("v0.10.0") > version("0.9.9")); assert!(version("1.0.0") > version("0.99.99")); for bad in ["", "0.7", "0.7.0.1", "0.7.x", "v", "0.7.0/../../x", "0.7.-1", "+1.2.3", "0.7.0-beta", "0..1", "999999.0.0"] { assert_eq!(version(bad), None, "{bad}"); } assert_eq!(text(ours()), OURS);
    }
    #[test] fn the_answer_of_github() {
        let (v, n) = read(ANSWER.as_bytes()).unwrap(); assert_eq!((v, n.version.as_str(), n.size), ((0, 7, 0), "0.7.0", 10)); assert_eq!(n.news, ["**One**: new and more", "Two"]);
        // Not published yet, not finished, without its checksum, or something else altogether.
        for (a, b) in [("\"draft\":false", "\"draft\":true"), ("\"prerelease\":false", "\"prerelease\":true"), ("eq2cc.exe.sha256", "else"), ("\"eq2cc.exe\"", "\"other.exe\""), ("v0.7.0", "newest")] { assert_eq!(read(ANSWER.replacen(a, b, 1).as_bytes()), None, "{b}"); } assert_eq!(read(b"<html>"), None);
    }
    #[test] fn what_is_new_here_is_written_down() { assert!(!own_news().is_empty(), "CHANGELOG.md, {OURS}"); assert_eq!(section("# x\n\n## 0.7.0\n\n- a\n\n## 0.6.0\n\n- b\n- c\n", "0.6.0"), ["b", "c"]); assert!(section("## 0.6.0\n- b", "0.6").is_empty()); }
    #[test] fn only_the_published_file_is_good() { let b = b"MZ program"; let h = hash(b); assert!(good(b, &h)); assert!(!good(b"MZ Program", &h)); assert!(!good(b, "")); assert!(!good(b"<html>", &hash(b"<html>")), "a page and not a program"); assert_eq!(hash(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"); }
    #[test] fn swapping_and_going_back() {
        let d = at("swap"); let e = d.join("my meter.exe"); let has = |n: &str| fs::read_to_string(d.join(n)).ok(); let put = |n: &str, t: &str| fs::write(d.join(n), t).unwrap();
        put("my meter.exe", "1"); assert!(swap(&e).is_err()); assert_eq!(has("my meter.exe").unwrap(), "1", "no new file: nothing is touched");
        put(NEW, "2"); swap(&e).unwrap(); assert_eq!((has("my meter.exe").unwrap(), has(OLD).unwrap(), has(NEW)), ("2".into(), "1".into(), None));
        put(NEW, "3"); swap(&e).unwrap(); assert_eq!((has("my meter.exe").unwrap(), has(OLD).unwrap()), ("3".into(), "2".into()), "the one before the last goes");
        assert!(undo(&e)); assert_eq!((has("my meter.exe").unwrap(), has(OLD)), ("2".into(), None)); let _ = fs::remove_dir_all(d);
    }
}
