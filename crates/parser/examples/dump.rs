//! dump <log file> [all [lists <folder>]]: every fight as one JSON line, for checking with outside tools. With "all", every person's abilities too,
//! judged by what the log itself teaches, or by can_double.tsv and ticks.tsv in a folder.
use eq2_parser::{fight::{keep, Fight}, learn::{day, Book, Rules}, line, Spells, Tracker};
use std::{collections::HashMap, fs, path::Path, sync::Arc};
fn main() {
    let a: Vec<String> = std::env::args().collect(); let text = |p: String| fs::read_to_string(p).unwrap();
    let me = Path::new(&a[1]).file_stem().unwrap().to_str().unwrap().trim_start_matches("eq2log_").to_string();
    let spells = Spells::load(&text("data/spells.tsv".into())); let details = a.get(2).is_some_and(|x| x == "all");
    let lists = a.get(4).map(|d| Arc::new(Rules::from_lists(&text(format!("{d}/can_double.tsv")), &text(format!("{d}/ticks.tsv")))));
    let raw = fs::read(&a[1]).unwrap(); let log = String::from_utf8_lossy(&raw); let mut t = Tracker::new(&me).knowing(&spells); let mut last = 0; let mut all: Vec<Fight> = vec![];
    for l in log.lines() { if let Some((at, s)) = line::split_time(l) { last = at; if let Some(f) = t.feed(at, s) { keep(&mut all, f) } } }
    if let Some(f) = t.tick(last + 99) { keep(&mut all, f) }
    let mut book = Book::default(); if details { all.iter().for_each(|f| book.add(f)); } let mut known: HashMap<i64, Spells> = HashMap::new();
    for f in &all {
        let v = f.view(&spells, false); let mut j = serde_json::to_value(&v).unwrap();
        if details { let s = known.entry(day(f.start)).or_insert_with(|| spells.with(lists.clone().unwrap_or_else(|| book.rules(f.start, &spells)))); j["details"] = v.players.iter().map(|p| serde_json::to_value(f.breakdown(&p.name, s)).unwrap()).collect(); }
        if details { let (_, over, wrong) = known[&day(f.start)].rules.list(); j["over"] = serde_json::json!(over); j["wrong"] = serde_json::json!(wrong); }
        println!("{j}");
    }
}
