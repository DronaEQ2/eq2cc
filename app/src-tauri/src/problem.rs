//! "Report a problem": a file to send, with what is needed to find a fault and nothing about people. Also the message when WebView2 is missing.
use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::{fmt::Write as _, fs};
use tauri::{AppHandle, Manager};

/// Errors kept in the file beside the settings.
const KEEP: usize = 60;
const NAME: &str = "eq2cc problem report.txt";

fn errors() -> PathBuf { crate::home::settings().join("errors.txt") }
/// An error text can hold a piece of the log, and with it names or chat: whatever stands in quotes goes, and only the start is kept.
fn bare(s: &str) -> String {
    let (mut out, mut inside) = (String::new(), None);
    for c in s.lines().next().unwrap_or("").chars() { match inside { Some(q) if c == q => { inside = None; out.push('…'); out.push(c); } Some(_) => {} None => { if matches!(c, '`' | '"') { inside = Some(c); } out.push(c); } } }
    out.chars().take(200).collect()
}
pub fn note(what: &str) {
    let p = errors(); let old = fs::read_to_string(&p).unwrap_or_default(); let mut l: Vec<&str> = old.lines().collect(); let new = format!("{} {what}", crate::now()); l.push(&new);
    let _ = p.parent().map(fs::create_dir_all); let _ = fs::File::create(&p).and_then(|mut f| f.write_all((l[l.len().saturating_sub(KEEP)..].join("\n") + "\n").as_bytes()));
}
/// From now on a crash leaves a line in the file.
pub fn listen() {
    std::panic::set_hook(Box::new(|i| {
        let text = i.payload().downcast_ref::<String>().map(String::as_str).or_else(|| i.payload().downcast_ref::<&str>().copied()).unwrap_or("");
        note(&format!("crash {} {}", i.location().map_or(String::new(), |l| format!("{}:{}", l.file().rsplit(['/', '\\']).next().unwrap_or(""), l.line())), bare(text)));
    }));
}
/// Something went wrong in one of the pages.
#[tauri::command(async)]
pub fn page_error(page: String, text: String) { note(&format!("page {} {}", bare(&page), bare(&text))); }

/// Nobody's Windows name: it is in the path of their own folders.
fn hidden(p: &Path, user: &str) -> String { let p = p.to_string_lossy().into_owned(); if user.is_empty() { return p; } p.split(['\\', '/']).map(|x| if x.eq_ignore_ascii_case(user) { "<you>" } else { x }).collect::<Vec<_>>().join("\\") }
fn windows() -> String {
    #[cfg(windows)]
    if let Ok(k) = winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE).open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion") { let t = |n: &str| k.get_value::<String, _>(n).unwrap_or_default(); let build = t("CurrentBuild");
        // Windows 11 still calls itself 10 here.
        return format!("{} {} build {build}", if build.parse::<u32>().is_ok_and(|b| b >= 22000) { t("ProductName").replace("Windows 10", "Windows 11") } else { t("ProductName") }, t("DisplayVersion")); }
    String::new()
}
/// The whole text. No names of people or characters, no chat, no line of the log.
fn text(app: &AppHandle) -> String {
    let user = std::env::var("USERNAME").unwrap_or_default(); let mut o = String::new();
    let _ = writeln!(o, "EQ2 Combat Companion {}\n{}\nWebView2 {}\n", app.package_info().version, windows(), tauri::webview_version().unwrap_or_else(|_| "missing".into()));
    for m in app.get_webview_window("overlay").and_then(|w| w.available_monitors().ok()).unwrap_or_default() { let (z, p) = (m.size(), m.position()); let _ = writeln!(o, "Screen {} x {} at {},{} scale {}", z.width, z.height, p.x, p.y, m.scale_factor()); }
    let (folder, last, following, settings) = { let s = app.state::<crate::Shared>(); let a = s.lock().unwrap(); (a.folder.clone(), a.last_line, a.who.is_some(), serde_json::to_value(&a.settings).unwrap_or_default()) };
    let _ = writeln!(o, "\nGame folder {}", folder.as_ref().map_or("not found".into(), |f| hidden(f, &user)));
    if let Some(f) = &folder {
        let logs = crate::follow::logs(f); let _ = writeln!(o, "The game itself is in it: {}. Logs: {}, put aside: {}, following one: {following}", f.join("EverQuest2.exe").is_file(), logs.len(), crate::follow::old_logs(f).len());
        let mut size: Vec<(u64, i64)> = logs.iter().filter_map(|p| { let m = fs::metadata(p).ok()?; Some((m.len() >> 10, m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64)) }).collect(); size.sort_by_key(|x| -x.1);
        for (kb, at) in size.iter().take(12) { let _ = writeln!(o, "  a log of {kb} KB, written {} minutes ago", (crate::now() - at) / 60); }
    }
    let _ = writeln!(o, "Last line of the log: {}", last.map_or("none yet".into(), |t| format!("{} seconds ago", crate::now() - t)));
    { let s = app.state::<crate::saved::Shared>(); let s = s.lock().unwrap(); let _ = writeln!(o, "\nSaved fights in {}\n  still reading old logs: {}, trouble: {}", hidden(&crate::home::fights(), &user), s.busy, s.error.as_deref().map_or("none".into(), bare)); }
    if let Value::Object(mut m) = settings { m.remove("folder"); let _ = writeln!(o, "\nSettings {}", Value::Object(m)); }
    let _ = writeln!(o, "Triggers {}", app.state::<crate::warn::Shared>().lock().unwrap().count());
    let bad = fs::read_to_string(errors()).ok().unwrap_or_default(); let _ = writeln!(o, "\nErrors (time and what):\n{}", if bad.is_empty() { "none" } else { bad.trim_end() }); o
}
/// Writes it beside the program and shows it in the Explorer.
#[tauri::command(async)]
pub fn save_report(app: AppHandle) -> Result<(), String> {
    let p = crate::home::triggers().with_file_name(NAME); fs::write(&p, text(&app).replace('\n', "\r\n")).map_err(|e| e.to_string())?;
    if !crate::testing() { let mut a = std::ffi::OsString::from("/select,"); a.push(&p); let _ = std::process::Command::new("explorer").arg(a).spawn(); } Ok(())
}

/// Windows draws our pages with WebView2. Without it nothing would come up at all, so say what is missing. True if it is there.
pub fn webview_there() -> bool {
    if tauri::webview_version().is_ok() && !(crate::testing() && std::env::var_os("EQ2_NO_WEBVIEW").is_some()) { return true; }
    #[cfg(windows)]
    {
        use windows::{core::w, Win32::UI::WindowsAndMessaging::{MessageBoxW, IDYES, MB_ICONINFORMATION, MB_YESNO}};
        // Only shows two fixed texts.
        let yes = unsafe { MessageBoxW(None, w!("EQ2 Combat Companion needs Microsoft Edge WebView2 to draw its windows, and this PC does not have it.\n\nIt is free and comes from Microsoft. Open the download page now?\n\nChoose \"Evergreen Bootstrapper\" there, install it, and start this program again."), w!("EQ2 Combat Companion"), MB_YESNO | MB_ICONINFORMATION) } == IDYES;
        if yes { let _ = std::process::Command::new("explorer").arg("https://developer.microsoft.com/microsoft-edge/webview2/").spawn(); }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn an_error_never_carries_a_piece_of_the_log() {
        assert_eq!(bare("byte index 5 is not a char boundary; it is inside 'é' of `(1)[a b] Bob says, \"hello\"`\nmore"), "byte index 5 is not a char boundary; it is inside 'é' of `…`");
        assert_eq!(bare("called `Option::unwrap()` on a \"None\" value"), "called `…` on a \"…\" value"); assert_eq!(bare("half \"open Bob"), "half \"", "never closed: nothing after it");
    }
    #[test] fn the_windows_name_is_not_in_a_path() { assert_eq!(hidden(Path::new(r"C:\Users\Bob\Games\Bobsled"), "bob"), r"C:\Users\<you>\Games\Bobsled"); assert_eq!(hidden(Path::new(r"C:\a"), ""), r"C:\a"); }
}
