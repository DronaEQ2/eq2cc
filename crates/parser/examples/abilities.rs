//! abilities <log file> <fight start> <player>: one player's outgoing damage and healing in one fight.
use eq2_parser::{fight::keep, line, Spells, Tracker};
use std::{fs, path::Path};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let me = Path::new(&a[1]).file_stem().unwrap().to_str().unwrap().trim_start_matches("eq2log_").to_string();
    let raw = fs::read(&a[1]).unwrap(); let text = String::from_utf8_lossy(&raw); let mut t = Tracker::new(&me); let mut all = vec![]; let want: i64 = a[2].parse().unwrap();
    for l in text.lines() { if let Some((at, s)) = line::split_time(l) { if let Some(f) = t.feed(at, s) { keep(&mut all, f) } } }
    for f in &all { if f.start == want {
        let b = f.breakdown(&a[3], &Spells::default());
        println!("{} {:?}", a[3], b.totals);
        for r in b.damage_out.iter().take(200) { println!("  {:24} {:9.2}T hits {:4} hit {:3.0}% crit {:3.0}% doubles {:3} adc {}", r.name, r.total / 1e12, r.hits, r.to_hit, r.crit, r.doubles, r.adc.map_or("-".into(), |x| format!("{x:.0}%"))); }
        println!("healing {:.4}B", b.player.healing / 1e9);
        for r in b.heal_out.iter().take(200) { println!("  {:24} {:12.4}B hits {:4}", r.name, r.total / 1e9, r.hits); }
        return;
    } }
}
