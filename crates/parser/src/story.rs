//! One finished fight second by second, for the Summary page, and as a list of what happened, for the Story page.
//! Nothing here knows any boss: it is all taken from what the log says.
use crate::boss::Cue;
use crate::fight::{same_place, Fight, Outcome};
use crate::shield::Shield;
use crate::spells::Spells;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};

/// Hits of the same attack no further apart than this many seconds are told as one.
const TOGETHER: i64 = 2;
/// An attack is told if it did this much of all damage on us.
const MATTERS: f64 = 0.03;
/// More often than this, it is told once, with how often.
const OFTEN: usize = 3;

#[derive(Debug, Clone, Serialize)]
pub struct Person { pub name: String, pub class: String, pub me: bool,
    /// Second by second, from 0 to the end.
    pub dealt: Vec<f64>, pub healed: Vec<f64>, pub taken: Vec<f64> }
#[derive(Debug, Clone, Serialize)]
pub struct Lane { pub name: String, pub from: String, pub total: f64, pub share: f64, pub at: Vec<i64> }
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum What {
    /// The boss said or did something. `who` is empty for a text on the screen. `times`: the same again until `until`.
    Warning { who: String, text: String, boss: bool, times: usize, until: i64 },
    /// An attack landed: on how many of us at once, and what it did in all.
    Attack { name: String, from: String, people: u8, sum: f64, times: usize, until: i64 },
    Died { who: Vec<String>, by: String },
    /// One of theirs with a name of its own died.
    Killed { who: String, times: usize },
    Cures { n: usize, until: i64 },
    Curse { name: String, on: Vec<String>, by: Vec<String> },
    Joined { who: String }, Froze { until: i64 }, GaveUp, End { outcome: Outcome, boss: String },
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Told { pub at: i64, #[serde(flatten)] pub what: What,
    /// What to listen for, if somebody wants to be warned of it next time.
    pub cue: Option<Cue> }
/// A kill to compare with.
#[derive(Debug, Clone, Serialize)]
pub struct Other { pub start: i64, pub secs: i64, pub dps: f64, /** It is the fastest one, and not simply the one before. */ pub fastest: bool }
#[derive(Debug, Clone, Serialize)]
pub struct Summary { pub people: Vec<Person>, pub attacks: Vec<Lane>, pub warnings: Vec<(i64, String)>, pub cures: Vec<(i64, usize)>, pub froze: Vec<(i64, i64)>, pub other: Option<Other>, pub story: Vec<Told>, pub shield: Option<Shielded> }
/// The times in which the boss took hardly any damage: from, to, how much got through in percent. And what that cost the player: how much of their damage, and how many hits.
#[derive(Debug, Clone, Serialize)]
pub struct Shielded { pub at: Vec<(i64, i64, i64)>, pub lost: f64, pub share: f64, pub hits: u32 }
fn shielded(f: &Fight, known: &[Shield]) -> Option<Shielded> {
    let at: Vec<(i64, i64, i64)> = f.shields(known).into_iter().map(|d| (d.from, d.to + 1, d.through)).collect(); if at.is_empty() { return None; }
    let (lost, hits) = f.lost.get(&f.me).into_iter().flatten().filter(|l| at.iter().any(|a| (a.0..a.1).contains(&l.0))).fold((0.0, 0), |(x, n), l| (x + l.1 as f64, n + u32::from(l.2)));
    let did = f.view(&Spells::default(), false).players.iter().find(|p| p.me).map_or(0.0, |p| p.damage); Some(Shielded { at, share: if did > 0.0 { lost / did } else { 0.0 }, lost, hits })
}

/// Seconds one by one. What the game wrote in one go after it had stopped is shared out over the seconds it stood for.
fn spread(v: &[(i64, u64)], secs: i64, froze: &[(i64, i64)]) -> Vec<f64> {
    let mut out = vec![0.0; secs as usize + 1]; for (t, x) in v { out[(*t).clamp(0, secs) as usize] += *x as f64; }
    for (a, b) in froze { let part = &mut out[(a + 1).clamp(0, secs) as usize..=(*b).clamp(0, secs) as usize]; let each = part.iter().sum::<f64>() / part.len() as f64; part.fill(each); }
    out
}
fn dps(f: &Fight) -> f64 { f.view(&Spells::default(), false).players.iter().map(|p| p.dps).sum() }

fn warnings(f: &Fight) -> Vec<(i64, String, String)> {
    let mut v: Vec<(i64, String, String)> = f.said.iter().map(|(t, _, who, text)| (t - f.start, who.to_string(), text.to_string())).chain(f.messages.iter().map(|(t, _, text)| (*t, String::new(), text.clone()))).filter(|x| (0..=f.secs()).contains(&x.0)).collect();
    v.sort_by_key(|x| x.0); v.dedup(); v
}

/// What happened, in order.
fn story(f: &Fight, spells: &Spells) -> Vec<Told> {
    let (boss, _) = f.title(); let secs = f.secs(); let mut v: Vec<Told> = vec![]; let names = f.players(); let mine: Vec<i64> = f.fallen().into_iter().filter(|x| x.1 == f.me).map(|x| x.0).collect();
    let mut tell = |at: i64, what: What| { let cue = match &what { What::Warning { who, text, .. } if !who.is_empty() => Some(Cue::says(who, text, &names)), What::Warning { text, .. } if !mine.iter().any(|t| (t - at).abs() <= 1) => Some(Cue::message(text, &names)), What::Attack { name, from, .. } => Some(Cue::hit(from, name)), _ => None }; v.push(Told { at, what, cue }) };
    // What the boss itself says is told every time. Everything else that comes again and again only once.
    let mut again: BTreeMap<(String, String), Vec<i64>> = BTreeMap::new();
    for (t, who, text) in warnings(f) { if who == boss { tell(t, What::Warning { who, text, boss: true, times: 1, until: t }); } else { again.entry((who, text)).or_default().push(t); } }
    for ((who, text), mut at) in again { at.dedup(); if at.len() > OFTEN { tell(at[0], What::Warning { who, text, boss: false, times: at.len(), until: at[at.len() - 1] }); } else { for t in at { tell(t, What::Warning { who: who.clone(), text: text.clone(), boss: false, times: 1, until: t }); } } }
    let all: u64 = f.lines.values().flat_map(|l| &l.taken).map(|x| x.1).sum();
    for a in &f.attacks {
        if (a.at.iter().map(|x| x.1).sum::<u64>() as f64) < all as f64 * MATTERS { continue; }
        // (from, until, sum, most people at once)
        let mut runs: Vec<(i64, i64, f64, u8)> = vec![]; for (t, x, n) in &a.at { match runs.last_mut() { Some(r) if t - r.1 <= TOGETHER => { r.1 = *t; r.2 += *x as f64; r.3 = r.3.max(*n); } _ => runs.push((*t, *t, *x as f64, *n)) } }
        let one = |t: i64, until: i64, sum: f64, people: u8, times: usize| (t, What::Attack { name: a.name.to_string(), from: a.from.to_string(), people, sum, times, until });
        if runs.len() > OFTEN { let (t, w) = one(runs[0].0, runs[runs.len() - 1].1, runs.iter().map(|r| r.2).sum(), runs.iter().map(|r| r.3).max().unwrap_or(0), runs.len()); tell(t, w); }
        else { for r in runs { let (t, w) = one(r.0, r.1, r.2, r.3, 1); tell(t, w); } }
    }
    let mut dead: BTreeMap<(i64, &str), Vec<String>> = BTreeMap::new(); for (t, who, by) in f.fallen_by() { dead.entry((t, by)).or_default().push(who.into()); }
    for ((t, by), who) in dead { tell(t, What::Died { who, by: by.into() }); }
    let mut felled: BTreeMap<(i64, &str), usize> = BTreeMap::new(); for (t, who) in &f.felled { if **who != *boss && who.starts_with(char::is_uppercase) && !who.starts_with("A ") && !who.starts_with("An ") && !who.contains("'s ") { *felled.entry((t - f.start, who)).or_default() += 1; } }
    for ((t, who), times) in felled { tell(t, What::Killed { who: who.into(), times }); }
    let mut runs: Vec<(i64, i64, usize)> = vec![]; for c in f.cured.iter().filter(|c| !c.4) { match runs.last_mut() { Some(r) if c.0 - r.1 <= TOGETHER => { r.1 = c.0; r.2 += 1; } _ => runs.push((c.0, c.0, 1)) } }
    for (t, until, n) in runs { if n > 2 { tell(t, What::Cures { n, until }); } }
    let mut curses: BTreeMap<(i64, &str), (Vec<String>, Vec<String>)> = BTreeMap::new();
    for c in f.cured.iter().filter(|c| c.4) { let x = curses.entry((c.0, &c.2)).or_default(); for (list, who) in [(&mut x.0, &c.3), (&mut x.1, &c.1)] { if !list.iter().any(|y| **y == **who) { list.push(who.to_string()); } } }
    for ((t, name), (on, by)) in curses { tell(t, What::Curse { name: name.into(), on, by }); }
    for p in f.view(spells, false).players { if let Some(t) = p.joined { tell(t, What::Joined { who: p.name }); } }
    for (a, b) in &f.froze { tell(*a, What::Froze { until: *b }); }
    if let Some(t) = f.gave_up { tell(t - f.start, What::GaveUp); }
    v.retain(|t| (0..=secs).contains(&t.at)); v.sort_by_key(|t| t.at); v.push(Told { at: secs, what: What::End { outcome: f.outcome(), boss }, cue: None }); v
}

/// `kills`: other kills of the same boss.
pub fn summary(f: &Fight, kills: &[Fight], spells: &Spells, known: &[Shield]) -> Summary {
    let secs = f.secs(); let empty = crate::fight::Line::default();
    let people: Vec<Person> = f.view(spells, false).players.into_iter().map(|p| { let l = f.lines.get(p.name.as_str()).unwrap_or(&empty); let s = |v: &[(i64, u64)]| spread(v, secs, &f.froze); Person { dealt: s(&l.dealt), healed: s(&l.healed), taken: s(&l.taken), name: p.name, class: p.class, me: p.me } }).collect();
    let all: f64 = people.iter().flat_map(|p| &p.taken).sum::<f64>().max(1.0);
    let attacks = f.attacks.iter().filter(|a| !a.at.is_empty()).take(5).map(|a| { let total = a.at.iter().map(|x| x.1).sum::<u64>() as f64; Lane { name: a.name.to_string(), from: a.from.to_string(), total, share: total / all, at: a.at.iter().map(|x| x.0).collect() } }).collect();
    let mut said: Vec<(i64, String)> = vec![]; for (t, _, text) in warnings(f) { match said.last_mut() { Some(x) if x.0 == t => if !x.1.contains(&text) { x.1 = format!("{}\n{text}", x.1); }, _ => said.push((t, text)) } }
    let mut cures: HashMap<i64, usize> = HashMap::new(); for c in &f.cured { *cures.entry(c.0).or_default() += 1; } let mut cures: Vec<_> = cures.into_iter().collect(); cures.sort_unstable();
    // A kill is compared with the one before it, a lost fight with the best there is.
    let kills = || kills.iter().filter(|k| k.start != f.start && same_place(&k.zone, &f.zone));
    let other = if f.outcome() == Outcome::Kill { kills().filter(|k| k.start < f.start).max_by_key(|k| k.start).map(|k| (k, false)) } else { kills().min_by_key(|k| k.secs()).map(|k| (k, true)) };
    Summary { people, attacks, warnings: said, cures, froze: f.froze.clone(), story: story(f, spells), shield: shielded(f, known), other: other.map(|(k, fastest)| Other { start: k.start, secs: k.secs(), dps: dps(k), fastest }) }
}
