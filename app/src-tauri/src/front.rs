//! Which windows are in front. While the game is played ours are on top of it. As soon as another program is used they go behind that one, but stay above the game.
use std::sync::{atomic::{AtomicBool, Ordering::Relaxed}, mpsc, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, WebviewWindow};

/// "Keep on top: Always" in the settings, as it was before 24 December.
pub static ALWAYS: AtomicBool = AtomicBool::new(false);
/// Ours are ordinary windows now, because another program is used.
static LOOSE: AtomicBool = AtomicBool::new(false);

/// The thread of the windows must never wait for anything: not for what other threads hold, not for the disk. After 5 seconds without an answer Windows puts a stand-in with a title bar
/// over each window, and closing one of those ends the program. So what a window tells us is done here, one thing after another.
enum Task { Moved(Spot), Do(Box<dyn FnOnce(&AppHandle) + Send>) }
/// Where a window is now, as it was told.
pub struct Spot { pub label: String, pub x: i32, pub y: i32, pub wide: u32, pub high: u32, pub seen: bool }
static TASKS: OnceLock<mpsc::Sender<Task>> = OnceLock::new();
pub fn later(f: impl FnOnce(&AppHandle) + Send + 'static) { if let Some(t) = TASKS.get() { let _ = t.send(Task::Do(Box::new(f))); } }
pub fn moved(s: Spot) { if let Some(t) = TASKS.get() { let _ = t.send(Task::Moved(s)); } }
/// While a window is dragged it says so all the time. Only the last place of each counts.
pub fn work(app: AppHandle, place: impl Fn(&AppHandle, Spot) + Send + 'static) {
    let (send, tasks) = mpsc::channel(); let _ = TASKS.set(send);
    std::thread::spawn(move || while let Ok(t) = tasks.recv() {
        let all: Vec<Task> = std::iter::once(t).chain(tasks.try_iter()).collect(); let last: std::collections::HashMap<String, usize> = all.iter().enumerate().filter_map(|(i, t)| if let Task::Moved(s) = t { Some((s.label.clone(), i)) } else { None }).collect();
        for (i, t) in all.into_iter().enumerate() { match t { Task::Do(f) => f(&app), Task::Moved(s) => if last[&s.label] == i { place(&app, s) } } }
    });
}
/// Should they stop answering after all, they stand still instead of turning into ordinary windows.
pub fn no_stand_ins() { #[cfg(windows)] unsafe { windows::Win32::UI::WindowsAndMessaging::DisableProcessWindowsGhosting() } }
/// Asks that thread once a second whether it still answers. If not for 2 seconds, that goes into the problem report.
pub fn answering(app: AppHandle) {
    const LONG: Duration = Duration::from_secs(2); let mut left = 10;
    while left > 0 {
        let (send, back) = mpsc::channel(); let t = Instant::now(); if app.run_on_main_thread(move || { let _ = send.send(()); }).is_err() { return; }
        if back.recv_timeout(LONG) == Err(mpsc::RecvTimeoutError::Timeout) { if back.recv().is_err() { return; } left -= 1; crate::problem::note(&format!("the windows did not answer for {:.1} s", t.elapsed().as_secs_f32())); }
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// Whose window is used. `Nobody`: the taskbar, the desktop, switching with Alt and Tab. Those are on the way to something else, so they change nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Who { Game, Ours, Nobody, Other }
#[derive(Debug, PartialEq)]
enum Do { Nothing, Top, Behind }
fn next(always: bool, loose: bool, who: Who) -> Do {
    match who { _ if always => if loose { Do::Top } else { Do::Nothing }, Who::Game if loose => Do::Top, Who::Other if !loose => Do::Behind, _ => Do::Nothing }
}

/// A silent copy for trying things out leaves the other windows alone. With EQ2_FRONT it takes part: the window that is "used", and the name of the game's program, are then read from that file.
pub fn quiet() -> bool { crate::testing() && std::env::var_os("EQ2_FRONT").is_none() }
/// Is a new window made on top of everything?
pub fn top() -> bool { !quiet() && !LOOSE.load(Relaxed) }

#[cfg(windows)]
mod win {
    use super::Who;
    use std::sync::Mutex;
    use windows::{core::BOOL, Win32::{Foundation::{CloseHandle, HWND, LPARAM}, System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS},
        UI::WindowsAndMessaging::{EnumWindows, GetClassNameW, GetForegroundWindow, GetWindowLongW, GetWindowThreadProcessId, SetForegroundWindow, SetWindowPos, GWL_EXSTYLE, HWND_NOTOPMOST, HWND_TOPMOST, IsIconic, IsWindowVisible, ShowWindow, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST}, Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED}}};

    /// What Windows itself shows: the taskbars, the desktop, the window switcher, the start menu.
    const SHELL: [&str; 9] = ["Shell_TrayWnd", "Shell_SecondaryTrayWnd", "Progman", "WorkerW", "XamlExplorerHostIslandWindow", "MultitaskingViewFrame", "ForegroundStaging", "Windows.UI.Core.CoreWindow", "TopLevelWindowForOverflowXamlIsland"];

    fn told() -> Option<String> { if crate::testing() { std::env::var_os("EQ2_FRONT").and_then(|f| std::fs::read_to_string(f).ok()) } else { None } }
    fn used() -> (HWND, String) {
        match told().as_deref().and_then(|t| t.trim().split_once(' ')).and_then(|(h, n)| Some((h.parse::<isize>().ok()?, n))) { Some((h, n)) => (HWND(h as *mut _), n.into()), None => (unsafe { GetForegroundWindow() }, "EverQuest2.exe".into()) }
    }
    pub fn who() -> Who {
        let (h, game) = used(); if h.is_invalid() { return Who::Nobody; }
        let mut pid = 0; unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) }; if pid == 0 { return Who::Nobody; } if pid == std::process::id() { return Who::Ours; }
        let mut class = [0u16; 128]; let n = unsafe { GetClassNameW(h, &mut class) }.max(0) as usize; if SHELL.contains(&String::from_utf16_lossy(&class[..n]).as_str()) { return Who::Nobody; }
        // Asking for the name takes a moment, and it is nearly always the same program as last time.
        static LAST: Mutex<(u32, String)> = Mutex::new((0, String::new())); let mut last = LAST.lock().unwrap(); if last.0 != pid { *last = (pid, name(pid)); }
        if last.1.eq_ignore_ascii_case(&game) { Who::Game } else { Who::Other }
    }
    /// The name of a program. From the list of all of them, because this also works for one that was started as administrator.
    pub fn name(pid: u32) -> String {
        // The handle is closed again, and the text ends where Windows ended it.
        unsafe {
            let Ok(all) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return String::new() }; let mut out = String::new();
            let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() }; let mut more = Process32FirstW(all, &mut e).is_ok();
            while more { if e.th32ProcessID == pid { let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len()); out = String::from_utf16_lossy(&e.szExeFile[..n]); break; } more = Process32NextW(all, &mut e).is_ok(); }
            let _ = CloseHandle(all); out
        }
    }
    /// Every window there is, the one in front first.
    pub fn order() -> Vec<isize> {
        extern "system" fn each(h: HWND, list: LPARAM) -> BOOL { unsafe { (*(list.0 as *mut Vec<isize>)).push(h.0 as isize) }; true.into() }
        let mut out: Vec<isize> = vec![]; let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut out as *mut _ as isize)) }; out
    }
    /// Right behind the window that is used. If that one is itself on top of everything, any ordinary place is behind it.
    pub fn behind(w: HWND) {
        let h = used().0; if h.is_invalid() || h == w { return; }
        let after = if unsafe { GetWindowLongW(h, GWL_EXSTYLE) } as u32 & WS_EX_TOPMOST.0 != 0 { HWND_NOTOPMOST } else { h };
        let _ = unsafe { SetWindowPos(w, Some(after), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
    }
    /// On top of everything, or in front of the ordinary windows. Straight to Windows: the window library first compares with what it did last itself, and it did not do `behind`.
    pub fn lift(w: HWND, top: bool) { let _ = unsafe { SetWindowPos(w, Some(if top { HWND_TOPMOST } else { HWND_NOTOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) }; }
    /// Without becoming the window that is used, which the window library cannot do a second time.
    pub fn plain(w: HWND, on: bool) { let _ = unsafe { ShowWindow(w, if on { SW_SHOWNOACTIVATE } else { SW_HIDE }) }; }
    pub fn is_used(w: HWND) -> bool { unsafe { GetForegroundWindow() == w } }
    /// Can somebody see it? Windows keeps some that count as visible and are not.
    pub fn there(h: isize) -> bool {
        let h = HWND(h as *mut _); let mut cloaked = 0u32;
        unsafe { let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4); IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() && cloaked == 0 && GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 == 0 }
    }
    pub fn activate(w: HWND) { if told().is_none() && unsafe { GetForegroundWindow() } != w { let _ = unsafe { SetForegroundWindow(w) }; } }
}

/// Ours, the one furthest back first.
#[cfg(windows)]
fn ours(app: &AppHandle) -> Vec<WebviewWindow> {
    let order = win::order(); let mut v: Vec<(usize, WebviewWindow)> = app.webview_windows().into_values().filter_map(|w| { let h = w.hwnd().ok()?.0 as isize; Some((order.iter().position(|o| *o == h)?, w)) }).collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.0)); v.into_iter().map(|x| x.1).collect()
}
#[cfg(windows)]
fn look(app: &AppHandle, first: bool) {
    let what = next(ALWAYS.load(Relaxed), LOOSE.load(Relaxed), win::who()); if what == Do::Nothing { return; }
    LOOSE.store(what == Do::Behind, Relaxed);
    let all = ours(app);
    for w in &all {
        let Ok(h) = w.hwnd() else { continue }; win::lift(h, what == Do::Top);
        // Somebody just started this app from the Explorer: the meter should not begin its life hidden behind that.
        if what == Do::Behind && !first { win::behind(h); }
    }
    // The one that was in front of the others sometimes ends up below them, measured. Once all of them are on top, asking again puts them in order.
    if what == Do::Top { for w in &all { if let Ok(h) = w.hwnd() { win::lift(h, true); } } }
}
/// Looks ten times a second whose window is used. That is one cheap question to Windows, and the thread of the windows only hears of it if there is something to do.
pub fn watch(app: AppHandle) {
    #[cfg(windows)] if !quiet() { let mut first = true; loop { let f = std::mem::take(&mut first); if next(ALWAYS.load(Relaxed), LOOSE.load(Relaxed), win::who()) != Do::Nothing { let a = app.clone(); if app.run_on_main_thread(move || look(&a, f)).is_err() { return; } } std::thread::sleep(Duration::from_millis(100)); } }
    let _ = app;
}

/// Shows a window that somebody asked for, in front of whatever they are using. In the game it does not take the keyboard.
pub fn show(w: &WebviewWindow) {
    if w.is_minimized().unwrap_or(false) { let _ = w.unminimize(); }
    let _ = w.show(); raise(w);
}
/// Clicks go through these two, so nobody ever uses them.
fn untouched(w: &WebviewWindow) -> bool { matches!(w.label(), "warning" | "timers") }
/// The big text or the bars, without taking anything from the window that is used. If that is one of ours, they come in front of it.
pub fn appear(w: &WebviewWindow) {
    #[cfg(windows)] { let x = w.clone(); let _ = w.run_on_main_thread(move || { let Ok(h) = x.hwnd() else { return }; if win::there(h.0 as isize) { return; } win::plain(h, true); if !quiet() && LOOSE.load(Relaxed) && win::who() == Who::Ours { win::lift(h, true); win::lift(h, false); } }); }
    #[cfg(not(windows))] let _ = w.show();
}
/// Puts a window away. Windows then goes on to the next one, but it passes over ours, because they do not take the keyboard by themselves: another program came in front of them. So if the next one is ours, we go there ourselves.
pub fn hide(w: &WebviewWindow) {
    #[cfg(windows)] { let x = w.clone(); let _ = w.run_on_main_thread(move || {
        let Ok(h) = x.hwnd() else { return };
        if (quiet() || LOOSE.load(Relaxed)) && win::is_used(h) {
            let all = x.app_handle().webview_windows(); let own: Vec<(isize, &WebviewWindow)> = all.values().filter_map(|w| Some((w.hwnd().ok()?.0 as isize, w))).collect(); let mine = |o: isize| own.iter().find(|m| m.0 == o).map(|m| m.1);
            if let Some(n) = win::order().into_iter().skip_while(|o| *o != h.0 as isize).skip(1).find(|o| win::there(*o) && !mine(*o).is_some_and(untouched)).and_then(mine) { if let Ok(n) = n.hwnd() { win::activate(n); } }
        }
        if untouched(&x) { win::plain(h, false); } else { let _ = x.hide(); }
    }); }
    #[cfg(not(windows))] let _ = w.hide();
}
/// All of them, because the app is about to end.
pub fn away(app: &AppHandle) {
    #[cfg(windows)] { let a = app.clone(); let _ = app.run_on_main_thread(move || for w in a.webview_windows().into_values() { if let Ok(h) = w.hwnd() { win::plain(h, false); } }); }
    #[cfg(not(windows))] let _ = app;
}
/// Is it there to be seen? A minimised one counts as visible for Windows.
pub fn seen(w: &WebviewWindow) -> bool { w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false) }
fn raise(w: &WebviewWindow) {
    #[cfg(windows)] { let x = w.clone(); let _ = w.run_on_main_thread(move || {
        if quiet() || !LOOSE.load(Relaxed) || win::who() == Who::Game { return; }
        // Windows does not always let a program come to the front by itself. On top and down again always works.
        if let Ok(h) = x.hwnd() { win::lift(h, true); win::lift(h, false); win::activate(h); }
    }); }
    #[cfg(not(windows))] let _ = w;
}
/// The big text and the bars are made whenever they are first needed. Nobody clicked for them, so they start behind the program that is used.
pub fn settle(w: &WebviewWindow) {
    #[cfg(windows)] { let x = w.clone(); let _ = w.run_on_main_thread(move || if !quiet() && LOOSE.load(Relaxed) && win::who() == Who::Other { if let Ok(h) = x.hwnd() { win::behind(h); } }); }
    #[cfg(not(windows))] let _ = w;
}
/// Somebody clicked in one of our windows. Ours never come forward by themselves, so without this one that is half behind the browser would stay there.
#[tauri::command(async)]
pub fn touched(window: WebviewWindow) { raise(&window); }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn another_program_sends_ours_back_and_the_game_brings_them_up_again() {
        assert_eq!(next(false, false, Who::Other), Do::Behind, "the browser was opened");
        assert_eq!(next(false, true, Who::Other), Do::Nothing, "once is enough: from then on they are windows like any other");
        assert_eq!(next(false, true, Who::Game), Do::Top); assert_eq!(next(false, false, Who::Game), Do::Nothing);
    }
    #[test] fn our_own_windows_and_the_taskbar_change_nothing() { for loose in [true, false] { for who in [Who::Ours, Who::Nobody] { assert_eq!(next(false, loose, who), Do::Nothing); } } }
    #[test] fn windows_are_only_shown_and_hidden_here() {
        for f in std::fs::read_dir("src").unwrap().map(|f| f.unwrap().path()).filter(|f| !f.ends_with("front.rs")) { for (i, l) in std::fs::read_to_string(&f).unwrap().lines().enumerate() {
            assert!(!l.contains(".hide()"), "{}:{}: front::hide, or another program comes in front of ours", f.display(), i + 1); assert!(!l.contains(".show()") || l.contains("window.set_size(size)"), "{}:{}: front::show or front::appear", f.display(), i + 1);
        } }
    }
    /// A friend's windows got a title bar on 1 January 2027: a plain command runs on the thread of the windows, and waited there for what the saving of old logs held.
    #[test] fn nothing_waits_on_the_thread_of_the_windows() {
        let bad = |l: &str| l.contains(".lock()") || l.contains("fs::") || l.contains("state::<");
        for f in std::fs::read_dir("src").unwrap().map(|f| f.unwrap().path()) { let text = std::fs::read_to_string(&f).unwrap(); let text = text.split("#[cfg(test)]\nmod tests").next().unwrap(); let all: Vec<&str> = text.lines().collect();
            for (i, l) in all.iter().enumerate() {
                let at = format!("{}:{}", f.display(), i + 1); if l.starts_with("#[tauri::command]") { assert!(all[i + 1].contains("async fn "), "{at}: #[tauri::command(async)], or the windows wait for it"); }
                if l.contains("run_on_main_thread(") { assert!(!bad(l), "{at}: no waiting in here"); } if l.contains(".on_window_event(") || l.contains(".on_menu_event(") { assert!(!bad(l), "{at}: front::later"); }
            }
            if f.ends_with("main.rs") { assert!(text.contains("fn leave() { front::later("), "ending waits for the list of fights"); }
            for name in ["fn moved(w: &Window)", "fn closed(w: &Window)"] { if let Some(p) = text.find(name) { let body = &text[p..p + text[p..].find("\n}").unwrap()]; assert!(!bad(body), "{name}"); } }
        }
    }
    #[test] fn always_means_always() { for who in [Who::Game, Who::Ours, Who::Nobody, Who::Other] { assert_eq!(next(true, false, who), Do::Nothing); assert_eq!(next(true, true, who), Do::Top, "and it counts at once"); } }
    #[cfg(windows)] #[test] fn a_program_is_known_by_its_name() { let me = std::env::current_exe().unwrap(); assert_eq!(win::name(std::process::id()), me.file_name().unwrap().to_string_lossy()); assert_eq!(win::name(u32::MAX), ""); }
    #[cfg(windows)] #[test] fn all_windows_are_listed_in_their_order() { let v = win::order(); assert!(v.len() > 5, "{}", v.len()); }
}
