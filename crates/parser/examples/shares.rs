//! shares <log file>: for everything the bosses in a log do, the lines for the game's chat and one line of the log that the shared pattern must hear, with tabs between. What it does not hear itself goes to stderr.
use eq2_parser::{boss::{self, words, Cue, Lesson, Timing}, fight::keep, line::{self, Event}, parse_line, share::{self, Act}, trigger::{compile, Place, Trigger, When}, Tracker};
use std::{collections::{BTreeMap, HashMap}, fs, path::Path};
fn main() {
    let a: Vec<String> = std::env::args().collect(); let me = Path::new(&a[1]).file_stem().unwrap().to_str().unwrap().trim_start_matches("eq2log_").to_string(); let raw = fs::read(&a[1]).unwrap(); let log = String::from_utf8_lossy(&raw);
    let (mut t, mut last, mut all) = (Tracker::new(&me), 0, vec![]); for l in log.lines() { if let Some((at, s)) = line::split_time(l) { last = at; if let Some(f) = t.feed(at, s) { keep(&mut all, f) } } } if let Some(f) = t.tick(last + 99) { keep(&mut all, f) }
    let l: Vec<Lesson> = all.iter().filter_map(Lesson::of).collect(); let mut by: BTreeMap<(String, String), Vec<&Lesson>> = BTreeMap::new(); for x in &l { by.entry((x.boss.clone(), x.place.clone())).or_default().push(x); }
    let mut cues: BTreeMap<Cue, (Trigger, Timing)> = BTreeMap::new(); let mut add = |b: &str, z: &str, r: boss::Row| { let place = if b.is_empty() { Place::General } else { Place::Boss { boss: b.into(), zones: vec![z.into()] } }; cues.entry(r.cue.clone()).or_insert((Trigger { timer: true, ..Trigger::new(When::Cue { cue: r.cue.clone() }, place, &words(&r.cue, None)) }, r.timing)); };
    for r in boss::general(&l.iter().collect::<Vec<_>>()) { add("", "", r); } for ((b, z), l) in &by { for r in boss::rows(l) { add(b, z, r); } }
    let made: Vec<(Cue, Result<Vec<String>, &str>)> = cues.into_iter().map(|(c, (t, w))| { let s = match w { Timing::After { lo, hi, .. } | Timing::Every { lo, hi } | Timing::Told { lo, hi, .. } => Some((lo, hi)), _ => None }; let l = share::write(&t, s); (c, l) }).collect();
    let mut hits: HashMap<(&str, &str), Vec<usize>> = HashMap::new(); let mut texts = vec![]; for (i, (c, _)) in made.iter().enumerate() { if let Cue::Hit { from, name } = c { hits.entry((from, name)).or_default().push(i); } else { texts.push(i); } }
    let pats: Vec<_> = made.iter().map(|(_, l)| l.as_ref().ok().map(|l| match &share::read(&l[0])[..] { [Act::Trigger { pattern, .. }] => compile(pattern, true).unwrap(), x => panic!("{x:?}") })).collect();
    let mut found: Vec<(usize, usize, String)> = vec![(0, 0, String::new()); made.len()];
    for l in log.lines() { let Some((_, s)) = line::split_time(l) else { continue }; let Some(e) = parse_line(s, &me) else { continue };
        let which: Vec<usize> = match &e { Event::Message { .. } | Event::Say { .. } => texts.iter().copied().filter(|i| made[*i].0.heard(&e).is_some()).collect(), Event::Damage { src, .. } => src.ability.and_then(|a| hits.get(&(src.name, a))).into_iter().flatten().copied().filter(|i| found[*i].0 < 20).collect(), _ => continue };
        for i in which { let f = &mut found[i]; f.0 += 1; if let Some(p) = &pats[i] { if p.is_match(l) { f.1 += 1; if f.2.is_empty() { f.2 = l.into(); } } else if f.0 - f.1 < 3 { eprintln!("NOT HEARD {:?} in {l}", p.as_str()); } } } }
    let (mut n, mut ok, mut long, mut none) = (0, 0, 0, 0);
    for ((c, l), f) in made.iter().zip(&found) { match l { Err(e) => { long += 1; eprintln!("NO LINE {e} {c:?}"); } Ok(_) if f.0 == 0 => none += 1, Ok(l) => { n += 1; if f.0 == f.1 { ok += 1; println!("{}\t{}\t{}", l[0], l.get(1).map_or("", |x| x), f.2); } } } }
    eprintln!("{} things, {n} seen again in the log, {ok} of them always heard by the shared pattern, {long} without a line, {none} not seen; longest line {}", made.len(), made.iter().filter_map(|m| m.1.as_ref().ok()).flatten().map(|l| l.chars().count()).max().unwrap_or(0));
}
