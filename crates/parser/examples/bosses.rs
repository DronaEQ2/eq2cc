//! bosses <log file> [boss]: what the fights in a log teach about each boss. The last line is a test: every countdown made only from the fights before, and whether the thing then came in time.
use eq2_parser::{boss::{rows, words, Cue, Label, Lesson, Timing}, fight::{keep, Fight}, line, Spells, Tracker};
use std::{collections::BTreeMap, fs, path::Path};
fn name(c: &Cue) -> String { match c { Cue::Message { text } => format!("\"{text}\""), Cue::Says { who, text } => format!("{who} {text}"), Cue::Hit { from, name } => format!("[{name}] of {from}") }.replace('\u{1}', "SOMEBODY") }
fn main() {
    let a: Vec<String> = std::env::args().collect(); let me = Path::new(&a[1]).file_stem().unwrap().to_str().unwrap().trim_start_matches("eq2log_").to_string();
    let spells = Spells::load(&fs::read_to_string("data/spells.tsv").unwrap()); let raw = fs::read(&a[1]).unwrap(); let log = String::from_utf8_lossy(&raw);
    let (mut t, mut last, mut all) = (Tracker::new(&me).knowing(&spells), 0, Vec::<Fight>::new());
    for l in log.lines() { if let Some((at, s)) = line::split_time(l) { last = at; if let Some(f) = t.feed(at, s) { keep(&mut all, f) } } } if let Some(f) = t.tick(last + 99) { keep(&mut all, f) }
    let mut by: BTreeMap<(String, String), Vec<Lesson>> = BTreeMap::new(); for l in all.iter().filter_map(Lesson::of) { by.entry((l.boss.clone(), l.place.clone())).or_default().push(l); }
    let (mut n, mut score) = ([0; 4], BTreeMap::<String, [usize; 4]>::new());
    for ((boss, place), v) in &by {
        if a.get(2).is_some_and(|b| b != boss && b != "all") { continue; }
        let r = rows(&v.iter().collect::<Vec<_>>()); println!("\n{boss}, {place}: {} fights", v.len());
        for r in &r { n[r.label as usize] += 1; if r.cue.is_hit() && r.label == Label::Nothing && a.len() < 3 { continue; }
            println!("  {:?} | {} | {:?} | {} times in {}, died {}, up to {} people, {:.1}B | {}", r.label, name(&r.cue), r.timing, r.times, r.fights, r.died, r.people, r.most as f64 / 1e9, words(&r.cue, if let Timing::After { then, .. } = &r.timing { then.as_ref() } else { None })); }
        for i in 1..v.len() { for r in rows(&v[..i].iter().collect::<Vec<_>>()) {
            let (kind, lo, hi, from, to) = match &r.timing { Timing::After { lo, hi, then: Some(c) } => ("after", *lo, *hi, r.cue.clone(), Some(c.clone())), Timing::After { lo, hi, then: None } => ("death", *lo, *hi, r.cue.clone(), None), Timing::Every { lo, hi } => ("every", *lo, *hi, r.cue.clone(), Some(r.cue.clone())), _ => continue };
            let seen = v[..i].iter().map(|l| l.gaps(&from, to.as_ref()).len()).sum::<usize>();
            for d in v[i].gaps(&from, to.as_ref()) { if a.len() > 3 { println!("T {kind} {} {} {lo}-{hi} {d:?} from {seen} | {} | {}", if d.is_some_and(|d| (lo - 1..=hi + 1).contains(&d)) { "in" } else { "out" }, boss, name(&from), to.as_ref().map_or("death".into(), name)); } let s = score.entry(kind.into()).or_default(); s[match d { None => 3, Some(d) if d < lo - 1 => 0, Some(d) if d > hi + 1 => 2, _ => 1 }] += 1; }
        } }
    }
    println!("\nexact {}, range {}, message only {}, no pattern {}", n[0], n[1], n[2], n[3]); for (k, s) in score { println!("{k}: {} early, {} in time, {} late, {} did not come", s[0], s[1], s[2], s[3]); }
}
