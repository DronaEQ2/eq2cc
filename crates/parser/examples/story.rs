//! story <log file> [title]: the Summary and Story of every fight as JSON lines, for checking with outside tools. Each is compared with the kills in the same log.
use eq2_parser::{boss::Lesson, shield::learn, fight::{keep, Fight}, line, story::summary, Outcome, Spells, Tracker};
use std::{fs, path::Path};
fn main() {
    let a: Vec<String> = std::env::args().collect(); let me = Path::new(&a[1]).file_stem().unwrap().to_str().unwrap().trim_start_matches("eq2log_").to_string();
    let spells = Spells::load(&fs::read_to_string("data/spells.tsv").unwrap()); let raw = fs::read(&a[1]).unwrap(); let log = String::from_utf8_lossy(&raw);
    let (mut t, mut last, mut all) = (Tracker::new(&me).knowing(&spells), 0, Vec::<Fight>::new());
    for l in log.lines() { if let Some((at, s)) = line::split_time(l) { last = at; if let Some(f) = t.feed(at, s) { keep(&mut all, f) } } }
    if let Some(f) = t.tick(last + 99) { keep(&mut all, f) }
    let lessons: Vec<Lesson> = all.iter().filter_map(Lesson::of).collect(); let known = learn(&lessons.iter().collect::<Vec<_>>());
    for f in &all {
        let v = f.view(&spells, false); if a.get(2).is_some_and(|x| *x != v.title) { continue; }
        let kills: Vec<Fight> = if v.named { all.iter().filter(|k| k.outcome() == Outcome::Kill && k.title().0 == v.title).cloned().collect() } else { vec![] };
        println!("{}", serde_json::json!({ "title": v.title, "start": f.start, "secs": v.secs, "outcome": v.outcome, "died": v.died, "players": v.players, "summary": summary(f, &kills, &spells, &known) }));
    }
}
