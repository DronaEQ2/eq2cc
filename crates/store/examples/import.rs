//! import <log file> <folder>: saves every fight of a log, then checks each one against what was read. For checking size, speed and that nothing changes on the way.
use eq2_parser::{fight::{keep, Fight}, line, Spells, Tracker};
use eq2_store::{Key, Show, Store};
use std::{fs, path::Path, time::Instant};
/// Amounts are added up in no fixed order, which can move the 16th digit.
fn same(a: &serde_json::Value, b: &serde_json::Value) -> bool {
    use serde_json::Value::*;
    match (a, b) { (Number(x), Number(y)) => { let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap()); (x - y).abs() <= 1e-12 * x.abs().max(y.abs()) }
        (Array(x), Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(x, y)| same(x, y)), (Object(x), Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w))), _ => a == b }
}
fn main() {
    let a: Vec<String> = std::env::args().collect(); let me = Path::new(&a[1]).file_stem().unwrap().to_str().unwrap().trim_start_matches("eq2log_").to_string();
    let raw = fs::read(&a[1]).unwrap(); let text = String::from_utf8_lossy(&raw); let (mut t, mut all, mut last) = (Tracker::new(&me), Vec::<Fight>::new(), 0); let t0 = Instant::now();
    for l in text.lines() { if let Some((at, s)) = line::split_time(l) { last = at; if let Some(f) = t.feed(at, s) { keep(&mut all, f) } } } if let Some(f) = t.tick(last + 99) { keep(&mut all, f) }
    println!("read {} fights in {:.1} s", all.len(), t0.elapsed().as_secs_f32());
    let d = Path::new(&a[2]); let mut s = Store::open(d); let t1 = Instant::now(); let n = s.save("Server", all.clone()).unwrap(); s.flush().unwrap(); println!("saved {n} in {:.1} s", t1.elapsed().as_secs_f32());
    let t2 = Instant::now(); let mut s = Store::open(d); println!("opened again in {:.2} s", t2.elapsed().as_secs_f32()); println!("saved a second time: {}", s.save("Server", all.clone()).unwrap());
    let (mut files, mut size, mut big) = (0, 0, 0); let mut todo = vec![d.to_path_buf()]; while let Some(x) = todo.pop() { for e in fs::read_dir(x).unwrap().flatten() { if e.path().is_dir() { todo.push(e.path()) } else { let z = e.metadata().unwrap().len(); files += 1; size += z; big = big.max(z); } } }
    println!("{files} files, {:.1} MB, biggest {:.0} KB, {} boss fights", size as f64 / 1e6, big as f64 / 1e3, s.visits(Show::Bosses, usize::MAX).0.iter().map(|v| v.fights.len()).sum::<usize>());
    let spells = Spells::load(&fs::read_to_string("data/spells.tsv").unwrap()); let t3 = Instant::now(); let mut bad = 0;
    let known: std::collections::HashMap<i64, Spells> = all.iter().map(|f| (f.start, spells.with(s.rules(f.start, &spells)))).collect(); println!("rules for every fight in {:.2} s", t3.elapsed().as_secs_f32());
    for f in &all { let spells = &known[&f.start]; let g = s.load(&Key { server: "Server".into(), me: me.clone(), start: f.start }); let show = |f: &Fight| { let v = f.view(spells, false); let b: Vec<_> = v.players.iter().map(|p| f.breakdown(&p.name, spells)).collect(); serde_json::to_value(&(v, b)).unwrap() }; let (x, y) = (show(f), g.as_ref().map(show).unwrap_or_default()); if !same(&x, &y) { bad += 1; let (x, y) = (x.to_string(), y.to_string()); if bad <= 4 { let i = x.bytes().zip(y.bytes()).position(|(a, b)| a != b).unwrap_or(0); let cut = |s: &str| s.bytes().skip(i.saturating_sub(60)).take(110).map(char::from).collect::<String>(); println!("  {}\n  {}", cut(&x), cut(&y)); } } }
    println!("{} {bad} of {} came back different ({:.1} s)", if bad == 0 && s.len() == all.len() { "PASS" } else { "FAIL" }, all.len(), t3.elapsed().as_secs_f32());
}
