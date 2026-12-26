//! cargo run --release --example curses -- <log...>   Every Cure Curse that cured something: what the countdown said when that cast began, and what was learned. Names only on your own screen.
use eq2_parser::{curse::{learn, usual}, line::split_time, Tracker};
use std::{collections::BTreeMap, io::{BufRead, BufReader}};
fn main() {
    let mut all: BTreeMap<String, Vec<_>> = BTreeMap::new(); let (mut casts, mut early) = (0, 0);
    for p in std::env::args().skip(1) {
        let me = std::path::Path::new(&p).file_stem().unwrap().to_string_lossy().trim_start_matches("eq2log_").to_string(); let mut t = Tracker::new(&me); let mut r = BufReader::new(std::fs::File::open(&p).unwrap()); let (mut b, mut n) = (vec![], 0);
        while { b.clear(); r.read_until(b'\n', &mut b).unwrap() > 0 } {
            n += b.len(); let l = String::from_utf8_lossy(&b); let Some((at, s)) = split_time(l.trim_end()) else { continue };
            if let Some(w) = s.strip_prefix("Divine energies begin to coalesce about ").map(|w| w.trim_end_matches('.')) { casts += 1; if let Some(x) = t.last_curse(w).filter(|x| at - x < usual("")) { early += 1; println!("{me}: {w} began again {} s after the last one", at - x); } }
            t.feed(at, s); for q in t.quick_curses() { println!("   it cured, so it is kept: {} {} s, {:?}, {} things since then, the last ones {:?}", q.who, q.secs, q.foe, q.after.len(), q.after.iter().rev().take(4).collect::<Vec<_>>()); all.entry(q.who.clone()).or_default().push(q); }
        }
        eprintln!("{me} {} MB", n >> 20);
    }
    println!("{casts} casts, {early} sooner than 60 s"); for (w, q) in all { println!("{w}: {:?} -> {} s", q.iter().map(|q| q.secs).collect::<Vec<_>>(), learn(&q, "", q[0].at)); }
}
