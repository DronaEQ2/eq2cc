//! Where everything is kept: in the folder of the program and nowhere else, so that it can be moved, copied and deleted as a whole.
//! `triggers.json` and "Saved fights" lie right beside the program, because people give those to others. The rest is in "Settings": what somebody set, what others sent, errors, and what WebView2 keeps for our pages.
use std::{fs, path::{Path, PathBuf}};

pub fn beside() -> PathBuf {
    if crate::testing() { return std::env::var_os("EQ2_HOME").map_or_else(|| std::env::temp_dir().join("eq2cc-test"), PathBuf::from); }
    std::env::current_exe().ok().and_then(|p| Some(p.parent()?.to_path_buf())).unwrap_or_default()
}
pub fn settings() -> PathBuf { beside().join("Settings") }
pub fn triggers() -> PathBuf { beside().join("triggers.json") }
/// EQ2_SAVED: other fights, while trying things out.
pub fn fights() -> PathBuf { std::env::var_os("EQ2_SAVED").map_or_else(|| beside().join("Saved fights"), PathBuf::from) }

fn can_write(d: &Path) -> bool { let t = d.join("can write"); fs::create_dir_all(d).is_ok() && fs::write(&t, "").is_ok() && fs::remove_file(t).is_ok() }
/// False, after telling the player: we may not write here, as in "Program Files". Without this the windows would simply never come up.
pub fn ready() -> bool {
    if can_write(&settings()) { return true; }
    #[cfg(windows)]
    {
        use windows::{core::{w, HSTRING}, Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION, MB_OK}};
        let text = HSTRING::from(format!("EQ2 Combat Companion keeps its settings, triggers and fights beside eq2cc.exe, and Windows does not let it write in this folder:\n\n{}\n\nMove eq2cc.exe to a folder of its own, for example C:\\Games\\eq2cc, and start it again.", beside().display()));
        // Only shows this text.
        unsafe { MessageBoxW(None, &text, w!("EQ2 Combat Companion"), MB_OK | MB_ICONINFORMATION) };
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    /// WebView2 and Tauri each have a place of their own in the player's Windows folders. They take it whenever a window does not say otherwise.
    #[test] fn nothing_is_kept_outside_our_folder() {
        let all = [include_str!("main.rs"), include_str!("triggers.rs"), include_str!("warn.rs"), include_str!("find.rs"), include_str!("front.rs"), include_str!("share.rs"), include_str!("saved.rs"), include_str!("problem.rs"), include_str!("voice.rs"), include_str!("library.rs"), include_str!("web.rs"), include_str!("update.rs")].concat();
        let n = |what: &str| all.matches(what).count(); let windows = n("WebviewWindowBuilder::new(") + n("WebviewWindowBuilder::from_config("); assert!(windows >= 6, "{windows}"); assert_eq!(n(".data_directory(crate::home::settings())"), windows);
        let conf: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap(); assert!(conf["app"]["windows"].as_array().unwrap().iter().all(|w| w["create"] == false), "or it is made before we can say where");
        for bad in ["app_config_dir", "app_data_dir", "app_local_data_dir", "app_cache_dir", "APPDATA"] { assert_eq!(n(bad), 0, "{bad}"); }
    }
    #[test] fn a_folder_we_may_not_write_in_is_noticed() {
        let d = std::env::temp_dir().join(format!("eq2home-{}", std::process::id())); assert!(can_write(&d)); assert_eq!(fs::read_dir(&d).unwrap().count(), 0, "nothing is left behind");
        fs::write(d.join("a file"), "").unwrap(); assert!(!can_write(&d.join("a file"))); let _ = fs::remove_dir_all(d);
    }
}
