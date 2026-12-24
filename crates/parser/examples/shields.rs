//! shields <log file> [boss]: which lines announce that a boss takes hardly any damage. The last lines are a test: what the fights before each one had taught, heard live in it.
use eq2_parser::{boss::Lesson, fight::{keep, Fight}, line, parse_line, shield::{self, Guard, News}, Spells, Tracker};
use std::{collections::HashSet, fs, path::Path};
fn main() {
    let a: Vec<String> = std::env::args().collect(); let me = Path::new(&a[1]).file_stem().unwrap().to_str().unwrap().trim_start_matches("eq2log_").to_string();
    let spells = Spells::load(&fs::read_to_string("data/spells.tsv").unwrap()); let raw = fs::read(&a[1]).unwrap(); let log = String::from_utf8_lossy(&raw); let lines: Vec<(i64, &str)> = log.lines().filter_map(line::split_time).collect();
    let (mut t, mut all) = (Tracker::new(&me).knowing(&spells), Vec::<Fight>::new()); let mut last = 0;
    for (at, s) in &lines { last = *at; if let Some(f) = t.feed(*at, s) { keep(&mut all, f) } } if let Some(f) = t.tick(last + 99) { keep(&mut all, f) }
    let lessons: Vec<Lesson> = all.iter().filter_map(Lesson::of).collect(); let known = shield::learn(&lessons.iter().collect::<Vec<_>>());
    if let Some(b) = a.get(3) { for f in all.iter().filter(|f| f.title().0 == *b) { println!("{} {}s {:?}", f.start, f.secs(), f.felt().iter().take(30).collect::<Vec<_>>()); } }
    println!("{} fights, {} shields known", lessons.len(), known.len());
    for s in &known { println!("{} | {} | {} of {} in {} fights | {}% through | {} s ({}-{}){} | ends: {}", if s.boss.is_empty() { "ANY BOSS" } else { &s.boss }, s.cue.as_ref().map_or("from the pull".into(), shield::plain), s.times, s.of, s.fights, s.through, s.usual, s.lo, s.hi, if s.exact { " exact" } else { "" }, s.end.as_ref().map_or("-".into(), shield::plain)); }
    // Every fight with only what was known before it.
    let (mut guard, mut i, mut calls, mut wrong, mut dark, mut ends) = (Guard::default(), 0, 0, 0, 0, vec![]); let mut by: Vec<&Fight> = all.iter().filter(|f| f.title().1 && f.secs() >= 25).collect(); by.sort_by_key(|f| f.start);
    for f in by {
        let before: Vec<&Lesson> = lessons.iter().filter(|l| l.start < f.start).collect(); guard.over(); guard.set(shield::learn(&before), true); let ours: HashSet<&str> = f.players().into_iter().collect(); let is = |n: &str| ours.contains(n); let boss = f.title().0;
        while i < lines.len() && lines[i].0 < f.start { if let Some(e) = parse_line(lines[i].1, &me) { guard.learn(&e, &|n| n == me || ours.contains(n)); } i += 1; }
        let truth = f.shields(&known); let mut out = vec![];
        while i < lines.len() && lines[i].0 <= f.last { let (t, s) = lines[i]; i += 1; if let Some(e) = parse_line(s, &me) { for n in guard.hear(t, &e, &is) { out.push((t - f.start, n)); } } }
        for (t, n) in &out { if let News::Up { boss: b, .. } = n { calls += 1; let good = *b == boss && truth.iter().any(|d| d.from <= t + 5 && d.to >= *t); let hits = f.felt().iter().filter(|x| (t + 1..=t + 8).contains(&x.0)).filter_map(|x| x.1); if good {} else if hits.clone().count() < 4 || hits.clone().any(|x| x < 45) { dark += 1; } else { wrong += 1; println!("  no shield: {boss} {} at {t}, {:?}", f.start, hits.collect::<Vec<_>>()); } } if let News::Down { after, .. } = n { if let Some(d) = truth.iter().find(|d| !d.open && d.from <= t - after + 5 && d.to >= t - after) { ends.push(t - d.to - 1); } } }
        if a.get(2).is_some_and(|b| b == "all" || *b == boss) && (!out.is_empty() || !truth.is_empty()) { println!("\n{boss} {} {}s\n  really: {}", f.start, f.secs(), truth.iter().map(|d| format!("{}-{} {}%{}", d.from, d.to, d.through, if d.open { "+" } else { "" })).collect::<Vec<_>>().join(", ")); for (t, n) in out { println!("  {t}: {n:?}"); } }
    }
    ends.sort_unstable(); let near = |n: i64| ends.iter().filter(|e| e.abs() <= n).count();
    println!("\nlive: {calls} calls, {wrong} of them with no shield, {dark} with too few hits to tell or only a short one. {} ends: {} within a second, {} within 3, {} more than 3 too soon, {} too late", ends.len(), near(1), near(3), ends.iter().filter(|e| **e < -3).count(), ends.iter().filter(|e| **e > 3).count());
}
