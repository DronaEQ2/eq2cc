//! group <log file> [last N MB]: who the app thinks is in the group, each time that changes.
use eq2_parser::{line, Spells, Tracker};
use std::{collections::BTreeSet, fs, path::Path};
fn main() {
    let a: Vec<String> = std::env::args().collect(); let me = Path::new(&a[1]).file_stem().unwrap().to_str().unwrap().trim_start_matches("eq2log_").to_string();
    let raw = fs::read(&a[1]).unwrap(); let from = a.get(2).map_or(0, |n| raw.len().saturating_sub(n.parse::<usize>().unwrap() << 20)); let log = String::from_utf8_lossy(&raw[from..]);
    let spells = Spells::load(&fs::read_to_string("data/spells.tsv").unwrap()); let (mut t, mut old) = (Tracker::new(&me).knowing(&spells), BTreeSet::new());
    for l in log.lines() { let Some((at, s)) = line::split_time(l) else { continue }; t.feed(at, s);
        let now: BTreeSet<String> = t.group().into_iter().skip(1).map(|p| p.0).collect(); if now != old { println!("{} {:40} +{:?} -{:?} = {} | {}", &l[12..37], t.zone(), now.difference(&old).collect::<Vec<_>>(), old.difference(&now).collect::<Vec<_>>(), now.len(), s.chars().take(80).collect::<String>()); old = now; } }
}
