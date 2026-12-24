//! replay <log file> [title filter]: runs a whole log through the parser and prints the boss fights. For checking against other counts.
use eq2_parser::{fight::keep, line, Spells, Tracker};
use std::{collections::HashMap, fs, path::Path, time::Instant};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let me = Path::new(&a[1]).file_stem().unwrap().to_str().unwrap().trim_start_matches("eq2log_").to_string();
    let spells = Spells::load(&fs::read_to_string("data/spells.tsv").unwrap());
    let t0 = Instant::now(); let raw = fs::read(&a[1]).unwrap(); let text = String::from_utf8_lossy(&raw);
    let (mut t, mut fights, mut lines, mut last) = (Tracker::new(&me), vec![], 0, 0);
    let mut missed: HashMap<String, (u32, String)> = HashMap::new();
    for l in text.lines() {
        let Some((at, s)) = line::split_time(l) else { continue };
        lines += 1; last = at; if let Some(f) = t.feed(at, s) { keep(&mut fights, f) }
        if a.get(2).is_some_and(|x| x == "missed") && !s.starts_with('\\') && ["damage", "heal", "absorb", "relieves", "killed", ", but "].iter().any(|w| s.contains(w)) && line_unread(s, &me) {
            let k: String = s.split(' ').filter(|w| w.chars().all(|c| c.is_ascii_lowercase())).collect::<Vec<_>>().join(" ");
            let e = missed.entry(k).or_insert((0, s.into())); e.0 += 1;
        }
    }
    if let Some(f) = t.tick(last + 99) { keep(&mut fights, f) }
    println!("{lines} lines, {} fights, {:.1}s", fights.len(), t0.elapsed().as_secs_f32());
    let mut m: Vec<_> = missed.into_values().collect(); m.sort_by(|a, b| b.0.cmp(&a.0));
    for (n, s) in m.iter().take(40) { println!("{n:7} {s}"); }
    for f in &fights {
        let v = f.view(&spells, false);
        if !a.get(2).is_some_and(|x| v.title.contains(x.as_str())) { continue; }
        println!("\n{} {:?} start {} secs {} [{}]", v.title, v.outcome, v.start, v.secs, v.zone);
        for p in &v.players { println!("   {:22} {:12} dmg {:12.1}T dps {:7.2}T hps {:7.2}B det {:3} curse {} deaths {} taken {:.0}B", p.name, p.class, p.damage / 1e12, p.dps / 1e12, p.hps / 1e9, p.det, p.curse, p.deaths, p.taken / 1e9); }
    }
}
fn line_unread(s: &str, me: &str) -> bool { eq2_parser::parse_line(s, me).is_none() }
