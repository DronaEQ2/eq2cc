//! buffs <log file>: which helpful spells the log shows, and what any boss does.
use eq2_parser::{boss::{self, words, Lesson}, buffs::{rows, Book, Cast}, fight::keep, line, Spells, Tracker};
use std::{collections::{BTreeMap, HashSet}, fs, path::Path};
fn main() {
    let a: Vec<String> = std::env::args().collect(); let me = Path::new(&a[1]).file_stem().unwrap().to_str().unwrap().trim_start_matches("eq2log_").to_string();
    let spells = Spells::load(&fs::read_to_string("data/spells.tsv").unwrap()); let raw = fs::read(&a[1]).unwrap(); let log = String::from_utf8_lossy(&raw); let book = Book::new(&spells);
    let (mut t, mut last, mut all) = (Tracker::new(&me).knowing(&spells), 0, vec![]);
    for l in log.lines() { if let Some((at, s)) = line::split_time(l) { last = at; if let Some(f) = t.feed(at, s) { keep(&mut all, f) } } } if let Some(f) = t.tick(last + 99) { keep(&mut all, f) }
    let us: HashSet<String> = all.iter().flat_map(|f| f.players().into_iter().map(String::from).collect::<Vec<_>>()).collect();
    let mut text: BTreeMap<(String, String), (usize, String)> = BTreeMap::new(); let mut v = vec![]; let t0 = std::time::Instant::now();
    for l in log.lines() { if let Some((at, s)) = line::split_time(l) { if let Some(b) = book.read(at, s, &me, &|n| us.contains(n)) { let e = text.entry((b.spell.to_string(), format!("{:?}", b.how))).or_insert((0, s.chars().take(90).collect())); e.0 += 1; v.push(Cast { buff: b, class: String::new(), me: me.as_str().into() }); } } }
    println!("{:?} for {} lines", t0.elapsed(), log.lines().count()); for ((s, h), (n, x)) in text { println!("{n:6} {h:5} {s}: {x}"); }
    let kept: usize = all.iter().map(|f| f.buffs.len()).sum(); let one: HashSet<(usize, usize)> = all.iter().enumerate().flat_map(|(i, a)| all[i + 1..].iter().take(3).enumerate().filter(move |(_, b)| a.buffs.iter().any(|x| b.buffs.first().is_some_and(|y| y.at <= x.at))).map(move |(j, _)| (i, j))).collect(); println!("\n{} seen, {kept} kept with a fight, {} fights share some", v.len(), one.len());
    println!(); for r in rows(v.iter(), &spells) { println!("{:12} {} | {} s, again {} | saves {} calls {} me {} group {} others {} ends {}", r.class, r.spell, r.secs, r.again, r.saves, r.calls, r.on_me, r.on_group, r.on_others, r.ends); }
    println!("\nseen by what they do, as the fights keep them"); let kept: Vec<Cast> = all.iter().flat_map(|f| f.buffs.iter().map(|b| Cast { buff: b.clone(), class: b.by.as_ref().map_or(String::new(), |n| f.class_then(n).into()), me: me.as_str().into() })).collect(); let known: HashSet<String> = rows(kept.iter(), &spells).into_iter().filter(|r| r.works > 0).map(|r| { println!("  yes {:12} {} | {} s | {} times | {:?}", r.class, r.spell, r.secs, r.works, r.by); r.spell }).collect();
    let mut work: BTreeMap<&str, Vec<(i64, i64)>> = BTreeMap::new(); for c in kept.iter().filter(|c| format!("{:?}", c.buff.how) == "Work") { work.entry(&c.buff.spell).or_default().push((c.buff.at, c.buff.secs.unwrap_or(0))); }
    for (s, v) in work { let mut g: Vec<i64> = v.windows(2).map(|w| w[1].0 - w[0].0).filter(|g| *g < 1200).collect(); g.sort_unstable(); let mut l: Vec<i64> = v.iter().map(|x| x.1).collect(); l.sort_unstable(); let t = spells.get(s).unwrap(); println!("  {} {s}: {} times, worked {l:?}, table {} s, again {} s, apart {:?}", if known.contains(s) { "yes" } else { "NO " }, v.len(), t.duration, t.recast, &g[..g.len().min(12)]); }
    let l: Vec<Lesson> = all.iter().filter_map(Lesson::of).collect(); let t0 = std::time::Instant::now(); let g = boss::general(&l.iter().collect::<Vec<_>>()); println!("\nany boss, {:?}", t0.elapsed());
    for r in g { println!("  {:?} | {:?} | {:?} | {} times in {} | {}", r.label, r.cue, r.timing, r.times, r.fights, words(&r.cue, None)); }
}
