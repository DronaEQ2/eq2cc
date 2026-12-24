//! learned <log file> <folder with can_double.tsv and ticks.tsv> [cut <seconds>]: what the log teaches on each of its days, beside lists made by hand, and how long it takes.
use eq2_parser::{fight::{keep, Fight}, learn::Book, line, Spells, Tracker};
use std::{collections::HashMap, fs, path::Path, time::Instant};
fn main() {
    let a: Vec<String> = std::env::args().collect(); let me = Path::new(&a[1]).file_stem().unwrap().to_str().unwrap().trim_start_matches("eq2log_").to_string(); let text = |p: String| fs::read_to_string(p).unwrap();
    let spells = Spells::load(&text("data/spells.tsv".into())); let (can, ticks) = (text(format!("{}/can_double.tsv", a[2])), text(format!("{}/ticks.tsv", a[2])));
    let can: Vec<&str> = can.lines().collect(); let ticks: HashMap<&str, (i64, u32)> = ticks.lines().filter(|l| l.split('\t').count() < 4).map(|l| { let f: Vec<&str> = l.split('\t').collect(); (f[0], (f[1].parse().unwrap(), f.get(2).map_or(0, |n| n.parse().unwrap()))) }).collect();
    let raw = fs::read(&a[1]).unwrap(); let log = String::from_utf8_lossy(&raw); let mut t = Tracker::new(&me); let (mut last, mut all) = (0, Vec::<Fight>::new());
    for l in log.lines() { if let Some((at, s)) = line::split_time(l) { last = at; if let Some(f) = t.feed(at, s) { keep(&mut all, f) } } } if let Some(f) = t.tick(last + 99) { keep(&mut all, f) }
    let mut book = Book::default(); let t0 = Instant::now(); all.iter().for_each(|f| book.add(f)); println!("{} fights learned from in {:.2} s", all.len(), t0.elapsed().as_secs_f32());
    println!("evidence as text: {} KB", serde_json::to_string(&book.days().map(|d| (d, book.of(d))).collect::<Vec<_>>()).unwrap().len() / 1024);
    for d in book.days().collect::<Vec<_>>() {
        let t0 = Instant::now(); let r = book.rules(d * 86400, &spells); let ms = t0.elapsed().as_millis(); let (c, o, w) = r.list();
        let extra: Vec<_> = c.iter().filter(|x| !can.contains(x)).collect(); let lost = can.iter().filter(|x| !c.contains(x)).count();
        let (mut same, mut off) = (0, vec![]); for (n, s, k) in &o { match ticks.get(n) { Some(&(s2, k2)) if (s - s2).abs() <= 1 && (*k == k2 || *k == 0 || k2 == 0) => same += 1, Some(x) => off.push((*n, *s, *k, *x)), None => off.push((*n, *s, *k, (0, 0))) } }
        println!("day {d}: {ms} ms | double: {} known, {lost} of the list not, extra {extra:?} | ticks: {same} same, {} of the list not, other {off:?} | wrong {w:?}", c.len(), ticks.keys().filter(|n| !o.iter().any(|x| x.0 == **n)).count());
    }
}
