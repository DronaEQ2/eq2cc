//! Only one copy runs at a time. Whoever starts another one, from another folder, is told which one is running. Without that they would take the triggers and settings of that one for those of the new copy.
use std::path::{Path, PathBuf};

/// The name under which a running copy is found. Copies for trying things out only meet each other, and only if they are given a name.
pub fn name() -> Option<String> { if crate::testing() { std::env::var("EQ2_ONE").ok() } else { Some("io.github.dronaeq2.eq2cc".into()) } }

/// What to say. `there`: the program that is running, if Windows tells. None: it is this very one, so its window coming to the front says it all.
fn words(here: &Path, there: Option<&Path>) -> Option<String> {
    let same = |a: &Path, b: &Path| a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase(); if there.is_some_and(|t| same(t, here)) { return None; }
    let folder = |p: &Path| p.parent().unwrap_or(p).display().to_string();
    let first = match there { Some(t) => format!("eq2cc is already running, from another folder:\n\n{}", folder(t)), None => "eq2cc is already running.".into() };
    Some(format!("{first}\n\nOnly one copy can run at a time, so that one comes to the front now, with its own triggers, settings and fights.\n\nTo use the copy in this folder, close the other one first and then start this one again:\n\n{}", folder(here)))
}

/// Before anything is written, so that a copy that does not start leaves nothing behind.
#[cfg(windows)]
pub fn tell() {
    use windows::{core::{w, HSTRING}, Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId, MessageBoxW, MB_ICONINFORMATION, MB_OK, MB_SETFOREGROUND, MB_TOPMOST}};
    let (Some(id), Ok(here)) = (name(), std::env::current_exe()) else { return }; let mut pid = 0;
    // This is the window by which the running copy hears of a second one.
    let Ok(h) = (unsafe { FindWindowW(&HSTRING::from(format!("{id}-sic")), &HSTRING::from(format!("{id}-siw"))) }) else { return }; unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    if let Some(t) = words(&here, program(pid).as_deref()) { unsafe { MessageBoxW(None, &HSTRING::from(t), w!("EQ2 Combat Companion"), MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND | MB_TOPMOST) }; }
}
#[cfg(not(windows))]
pub fn tell() {}
#[cfg(windows)]
fn program(pid: u32) -> Option<PathBuf> {
    use windows::{core::PWSTR, Win32::{Foundation::CloseHandle, System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION}}};
    // The handle is closed again, and the text ends where Windows ended it.
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?; let mut buf = [0u16; 1024]; let mut len = buf.len() as u32;
        let got = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok(); let _ = CloseHandle(p); got.then(|| PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn a_copy_in_another_folder_says_which_one_is_running() {
        let t = words(Path::new("D:/New/eq2cc.exe"), Some(Path::new("C:/Games/eq2cc/eq2cc.exe"))).unwrap(); let (a, b) = (t.find("C:/Games/eq2cc\n").unwrap(), t.find("D:/New").unwrap()); assert!(a < b, "{t}");
        assert_eq!(words(Path::new("D:/New/eq2cc.exe"), Some(Path::new("d:/new/EQ2CC.exe"))), None, "started twice by accident");
        assert!(words(Path::new("D:/New/eq2cc.exe"), None).unwrap().contains("already running"), "Windows does not tell where it is");
    }
    #[test] fn it_is_found_by_the_name_the_app_really_has() { let c: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap(); assert_eq!(c["identifier"], name().unwrap()); }
    #[cfg(windows)] #[test] fn the_folder_of_a_running_program_is_found() { assert_eq!(program(std::process::id()), std::env::current_exe().ok()); assert_eq!(program(u32::MAX), None); }
}
