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

/// The way Windows writes it. Others, such as Steam, also write `c:/games/x`, and the Explorer does not know that.
pub fn windows_way(p: &Path) -> PathBuf { PathBuf::from(p.to_string_lossy().replace('/', "\\")) }
/// What the Explorer is called with. Only the path may stand in quotes: with quotes around `/select,` as well, which is what Rust makes of a path with a space in it, it opens Documents.
fn asked(p: &Path, select: bool) -> String { format!("{}\"{}\"", if select { "/select," } else { "" }, windows_way(p).display()) }
/// Shows a file in the Explorer, or opens a folder. Never while testing: then what it would be called with is written into a file.
pub fn show(p: &Path) {
    let line = asked(p, p.is_file()); if !p.exists() { return; }
    if crate::testing() { let _ = fs::write(beside().join("shown.txt"), line); return; }
    #[cfg(windows)] { use std::os::windows::process::CommandExt; let _ = std::process::Command::new("explorer").raw_arg(line).spawn(); }
}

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
    /// "Show" opened Documents for everybody whose game is in a folder with a space in its name, and "Change" the folder that was used last for anything.
    #[test] fn the_explorer_and_every_choice_of_a_file_start_in_the_right_folder() {
        assert_eq!(asked(Path::new("C:/Games/EverQuest 2/logs/x.txt"), true), r#"/select,"C:\Games\EverQuest 2\logs\x.txt""#); assert_eq!(asked(Path::new(r"F:\a b"), false), r#""F:\a b""#);
        for f in fs::read_dir("src").unwrap().map(|f| f.unwrap().path()) { let text = fs::read_to_string(&f).unwrap(); let text = text.split("#[cfg(test)]\nmod tests").next().unwrap();
            if !f.ends_with("home.rs") { assert!(!text.contains("Command::new(\"explorer\")"), "{}: home::show", f.display()); }
            for l in text.lines().filter(|l| l.contains("dialog().file()")) { assert!(l.contains("dialog().file().set_directory("), "{}: where does it start? {l}", f.display()); }
        }
    }
    #[test] fn a_folder_we_may_not_write_in_is_noticed() {
        let d = std::env::temp_dir().join(format!("eq2home-{}", std::process::id())); assert!(can_write(&d)); assert_eq!(fs::read_dir(&d).unwrap().count(), 0, "nothing is left behind");
        fs::write(d.join("a file"), "").unwrap(); assert!(!can_write(&d.join("a file"))); let _ = fs::remove_dir_all(d);
    }
}
