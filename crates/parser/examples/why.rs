//! why <log file> [json]: every wipe on a boss with what the meter says about it, and any fault it finds in the kills. For checking that it claims nothing false.
use eq2_parser::{fight::{keep, same_place, Fight}, line, why::report, Outcome, Spells, Tracker};
use std::{fs, path::Path};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let me = Path::new(&a[1]).file_stem().unwrap().to_str().unwrap().trim_start_matches("eq2log_").to_string();
    let spells = Spells::load(&fs::read_to_string("data/spells.tsv").unwrap());
    let raw = fs::read(&a[1]).unwrap(); let text = String::from_utf8_lossy(&raw); let (mut t, mut all, mut last) = (Tracker::new(&me), vec![], 0);
    for l in text.lines() { if let Some((at, s)) = line::split_time(l) { last = at; if let Some(f) = t.feed(at, s) { keep(&mut all, f) } } }
    if let Some(f) = t.tick(last + 99) { keep(&mut all, f) }
    for want in [Outcome::Wipe, Outcome::Kill] { let (mut n, mut found) = (0, 0);
        for f in all.iter().filter(|f| f.title().1 && f.outcome() == want) {
            let mut k: Vec<Fight> = all.iter().filter(|g| g.start != f.start && g.title() == f.title() && same_place(&g.zone, &f.zone) && g.outcome() == Outcome::Kill).cloned().collect();
            k.sort_by_key(|g| (g.start - f.start).abs()); k.truncate(6); let r = report(f, &k, &spells); n += 1; found += usize::from(!r.reasons.is_empty());
            if a.get(2).is_some() { if want == Outcome::Wipe { println!("{}", serde_json::json!({ "title": f.title().0, "secs": f.secs(), "report": r })); } continue; }
            if want == Outcome::Wipe || !r.reasons.is_empty() { println!("{:?} {} {} {}s kills {} gave up {:?} deaths {} | {}", want, f.start, f.title().0, f.secs(), k.len(), r.gave_up, r.rows.len(), f.zone); for x in &r.reasons { println!("     {x:?}"); } }
        }
        if a.get(2).is_none() { println!("== {want:?}: {found} of {n} with a reason"); }
    }
}
