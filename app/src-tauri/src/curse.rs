//! How soon each healer casts Cure Curse again. Kept beside the program, never shared, and not touched by "Reset all settings".
use eq2_parser::curse::{learn, Quick, DAYS};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};

#[derive(Default, Serialize, Deserialize)]
struct Kept { v: u8, healers: BTreeMap<String, Vec<Quick>> }
/// A healer has at most so many entries, the newest ones. A boss that resets it all the time would fill the file.
const MOST: usize = 60;

pub struct Healers { file: PathBuf, kept: Kept }
fn key(server: &str, who: &str) -> String { format!("{server} {who}") }
impl Healers {
    pub fn open(file: PathBuf) -> Self { Healers { kept: crate::warn::read(&file).unwrap_or_default(), file } }
    /// The log is read more than once: once for saving the fights, and again by the meter. The same cast counts once.
    pub fn add(&mut self, server: &str, new: Vec<Quick>, now: i64) {
        let mut news = false;
        for mut q in new {
            if now - q.at > DAYS * 86400 { continue; }
            let v = self.kept.healers.entry(key(server, &q.who)).or_default(); if v.iter().any(|x| x.at == q.at) { continue; }
            q.who = String::new(); v.retain(|x| now - x.at <= DAYS * 86400); v.push(q); v.sort_by_key(|x| x.at); let n = v.len().saturating_sub(MOST); v.drain(..n); news = true;
        }
        if news { self.kept.v = 1; crate::warn::write(&self.file, &self.kept); }
    }
    pub fn secs(&self, server: &str, who: &str, class: &str, now: i64) -> i64 { learn(self.kept.healers.get(&key(server, who)).map_or(&[], Vec::as_slice), class, now) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_each_cast_once() {
        let d = std::env::temp_dir().join(format!("eq2curse-{}", std::process::id())); let f = d.join("cure curse.json"); let q = |at: i64, secs: i64, foe: &str| Quick { who: "Frida".into(), at, secs, foe: foe.into(), after: vec!["3 s Grak: Stomp".into()] };
        let mut h = Healers::open(f.clone()); assert_eq!(h.secs("Here", "Frida", "templar", 2000), 50); assert!(!f.exists());
        for _ in 0..3 { h.add("Here", vec![q(1000, 45, "Grak")], 2000); } assert_eq!(h.secs("Here", "Frida", "templar", 2000), 50, "one cast read three times is one");
        h.add("Here", vec![q(1100, 46, "Mog"), q(1200, 45, "Mog")], 2000);
        let mut h = Healers::open(f.clone()); assert_eq!(h.secs("Here", "Frida", "templar", 2000), 45); assert_eq!((h.secs("There", "Frida", "templar", 2000), h.secs("Here", "Bob", "templar", 2000)), (50, 50));
        h.add("Here", (0..99).map(|i| q(3000 + i, 45, "Grak")).collect(), 4000); assert_eq!(h.kept.healers["Here Frida"].len(), MOST);
        let _ = std::fs::remove_dir_all(d);
    }
}
