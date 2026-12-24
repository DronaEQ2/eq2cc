//! Why a fight was lost: what the log shows, compared with kills of the same boss.
//! Everything is learned from the fights themselves, there is no list of bosses. What cannot be shown safely is left out.
use crate::fight::{DeathHit, Fight, Outcome};
use crate::spells::Spells;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// A curse not cured this many seconds after the boss calls it was missed. The slowest cure on record took 9.
const CURE_IN: i64 = 12;
/// A death this soon after a missed curse is put down to it.
const DIES_IN: i64 = 20;
/// With the shield on, the boss takes less than this share of the usual damage. In every fight, or it is not called a shield.
const SHIELD: f64 = 0.35;
/// The first seconds of a fight, for comparing damage. Shorter if somebody died before that, but not shorter than half of it.
const OPENING: i64 = 30;
/// Less than this share of what the group did in the slowest of the kills is much less.
const SLOW: f64 = 0.75;
/// Somebody had an effect while others were freed of it, if it did something to them so many seconds before and after that.
const HAS: i64 = 6;
/// Cures closer together than this are one and the same moment.
const APART: i64 = 5;
/// So often it has to happen, for "the cures missed somebody" and for "the game did not let you cast".
const OFTEN: usize = 3;

#[derive(Debug, Clone, Serialize)]
pub struct Missed { pub at: i64, pub died: Option<i64>, pub who: Option<String> }
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Reason {
    /// One attack did much of the damage, and hardly ever lands in a kill. `share`: of all damage on the group. `deaths`: how often it was the biggest hit before a death.
    /// `hits_kill`: the most often it landed in one kill.
    Attack { name: String, from: String, share: f64, hits: u32, hits_kill: u32, deaths: usize },
    /// Helpers of the boss lived too long. `wave`: how many come how often, if that is regular. `alive`: how many there were at the moment `at`. `alive_kill`: the most there ever were in the kill.
    Adds { name: String, wave: Option<(usize, i64)>, life: i64, life_kill: i64, at: i64, alive: i64, alive_kill: i64 },
    /// `left`: the share of damage that still gets through. `share`: how much of the fight it was on, and in the kills.
    Shield { on: String, off: String, left: f64, share: f64, kills: Vec<f64> },
    /// `of`: how often the boss cast it.
    Curse { name: String, missed: Vec<Missed>, of: usize },
    /// The group did much less damage per second in the first `secs` seconds than in every kill. `kills`: the least and the most it did there.
    Slow { secs: i64, dps: f64, kills: (f64, f64) },
    /// Adds came and were hardly killed at all. Each kind: name, how many came, how many died. `most_kill`: the most that had come and not been killed in any kill.
    /// How many were alive at once is not claimed: what leaves without dying is not in the log.
    Crowd { kinds: Vec<(String, usize, usize)>, most_kill: i64 },
    /// An effect was taken off others again and again, and somebody kept it.
    Passed { name: String, who: Vec<Passed> },
    /// The game did not let you use anything, so many times from `from` to `to`.
    Refused { why: String, times: usize, from: i64, to: i64 },
}
/// `times`: how often others were freed while this one was not. `from` and `to`: the first and the last of those.
#[derive(Debug, Clone, Serialize)]
pub struct Passed { pub who: String, pub times: usize, pub from: i64, pub to: i64 }
/// How many of one kind of add were alive, second by second. Without a name: all kinds together, and only how many had come and not been killed.
#[derive(Debug, Clone, Serialize)]
pub struct Chart { pub name: Option<String>, pub this: Vec<i64>, pub kill: Vec<i64>, pub kill_start: i64 }
#[derive(Debug, Clone, Serialize)]
pub struct Row { pub at: i64, pub who: String, pub class: String, pub by: String, pub big: Option<DeathHit>, pub through: f64, pub stopped: f64, pub healed: f64,
    /// When the curse was called that nobody cured in time.
    pub curse: Option<i64>, pub late: bool }
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    /// What did the most damage on the group, if that is much, and how many times as much per second as in the usual kill. For when no reason was found.
    pub most: Option<Most>, pub reasons: Vec<Reason>, pub chart: Option<Chart>, pub rows: Vec<Row>, pub gave_up: Option<i64>, pub kills: usize }

#[derive(Debug, Clone, Serialize)]
pub struct Most { pub name: String, pub from: String, pub share: f64, pub times: Option<f64> }

fn middle(v: &mut [f64]) -> f64 { v.sort_by(f64::total_cmp); if v.is_empty() { 0.0 } else { v[v.len() / 2] } }

/// All damage on the group by attack: (from, with) -> total, hits. And how many we were.
fn taken(f: &Fight) -> (HashMap<(&str, &str), (f64, u32)>, f64) {
    let mut m: HashMap<(&str, &str), (f64, u32)> = HashMap::new(); let people = f.players();
    for (from, with, to, sum, hits) in f.hits_on_us() { if people.contains(&to) { let x = m.entry((from, with)).or_default(); x.0 += sum; x.1 += hits; } }
    (m, people.len().max(1) as f64)
}
/// An attack that should not have landed: a fifth of the damage or more, and in every kill it never landed or did less than a fifth as much.
/// It must be what the first ones died of, or half of all the damage before that. Bosses have attacks that only come when a fight is already lost ("Mortal Coil", on those who died before),
/// and those hit so hard that by damage alone they always look like the reason.
fn attacks(f: &Fight, kills: &[Fight], rows: &[Row]) -> Vec<Reason> {
    if kills.len() < 2 { return vec![]; }
    let Some(first) = rows.first().map(|r| r.at) else { return vec![] };
    let late = |a: &(&str, &str)| f.casts.iter().find(|(k, _)| (&*k.0, &*k.1) == *a).is_some_and(|(_, t)| t.first().is_some_and(|t| *t > first + 3));
    let (here, n) = taken(f); let all: f64 = here.iter().filter(|(a, _)| !late(a)).map(|x| x.1.0).sum(); let there: Vec<_> = kills.iter().map(taken).collect();
    let mut v: Vec<(f64, Reason)> = here.iter().filter_map(|(a, (sum, hits))| {
        let (share, rate) = (sum / all.max(1.0), sum / n / f.secs() as f64); if share < 0.2 { return None; }
        let worst = there.iter().zip(kills).map(|((m, n), k)| m.get(a).map_or(0.0, |x| x.0) / n / k.secs() as f64).fold(0.0, f64::max); if rate < worst * 5.0 { return None; }
        let by_it = |r: &&Row| r.big.as_ref().is_some_and(|b| b.name == a.1 && b.from.as_deref() == Some(a.0));
        if late(a) || (share < 0.5 && !rows.iter().any(|r| r.at <= first + 3 && by_it(&r))) { return None; }
        let deaths = rows.iter().filter(by_it).count();
        Some((share, Reason::Attack { name: a.1.into(), from: a.0.into(), share, hits: *hits, hits_kill: there.iter().filter_map(|t| t.0.get(a)).map(|x| x.1).max().unwrap_or(0), deaths }))
    }).collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0)); v.into_iter().map(|x| x.1).collect()
}

fn most(f: &Fight, kills: &[Fight]) -> Option<Most> {
    let (here, n) = taken(f); let all: f64 = here.values().map(|x| x.0).sum();
    let (a, sum) = here.iter().map(|(a, x)| (*a, x.0)).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0))).filter(|x| x.1 >= all * 0.3 && x.1 > 0.0)?;
    let mut usual: Vec<f64> = kills.iter().map(|k| { let (m, n) = taken(k); m.get(&a).map_or(0.0, |x| x.0) / n / k.secs() as f64 }).collect(); let usual = middle(&mut usual);
    Some(Most { name: a.1.into(), from: a.0.into(), share: sum / all, times: (usual > 0.0).then(|| sum / n / f.secs() as f64 / usual) })
}

/// Something said or shown on the screen, without what changes from fight to fight. When, and its place among all that was said, for lines of the same second.
fn cues(f: &Fight) -> BTreeMap<String, Vec<(i64, usize)>> {
    let people = f.players(); let mut m: BTreeMap<String, Vec<(i64, usize)>> = BTreeMap::new();
    let plain = |s: &str| { let mut s: String = s.chars().map(|c| if c.is_ascii_digit() { '#' } else { c }).collect(); for p in &people { if s.contains(p) { s = s.replace(p, "<who>"); } } s };
    for (i, (t, _, who, text)) in f.said.iter().enumerate() { m.entry(format!("{who}\t{}", plain(text))).or_default().push((t - f.start, i)); }
    for (t, _, text) in &f.messages { m.entry(format!("\t{}", plain(text))).or_default().push((*t, 0)); }
    for v in m.values_mut() { v.sort_unstable(); v.dedup_by_key(|x| x.0); } m
}
/// The words themselves: `Grak\tsays, "Join me."` -> `Join me.`
fn words(cue: &str) -> String { let s = cue.split_once('\t').map_or(cue, |x| x.1); s.split_once('"').map_or(s, |x| x.1.trim_end_matches('"')).into() }

/// When each one of this name appeared and when one died. Only works for those that say or do something with their own number.
struct Adds { came: Vec<i64>, died: Vec<i64> }
impl Adds {
    fn of(f: &Fight, name: &str) -> Adds {
        let mut first: HashMap<i64, i64> = HashMap::new();
        for (t, id, who, _) in &f.said { if &**who == name { let x = first.entry(*id).or_insert(*t); *x = (*x).min(*t); } }
        let mut came: Vec<i64> = first.into_values().map(|t| t - f.start).collect(); came.sort_unstable();
        Adds { came, died: f.felled.iter().filter(|x| &*x.1 == name).map(|x| x.0 - f.start).collect() }
    }
    fn alive(&self, t: i64) -> i64 { self.came.iter().filter(|x| **x <= t).count() as i64 - self.died.iter().filter(|x| **x <= t).count() as i64 }
    fn line(&self, secs: i64) -> Vec<i64> { (0..=secs).map(|t| self.alive(t).max(0)).collect() }
    /// First come, first dead: which one of several died, the log does not say.
    fn life(&self) -> i64 { let mut v: Vec<f64> = self.came.iter().zip(&self.died).map(|(a, b)| (b - a).max(0) as f64).collect(); middle(&mut v) as i64 }
    fn waves(&self) -> Option<(usize, i64)> {
        let mut w: Vec<(i64, usize)> = vec![];
        for t in &self.came { match w.last_mut() { Some(x) if t - x.0 <= 5 => x.1 += 1, _ => w.push((*t, 1)) } }
        let mut gaps: Vec<f64> = w.windows(2).map(|x| (x[1].0 - x[0].0) as f64).collect(); let mid = middle(&mut gaps);
        let n = w.first()?.1; let regular = gaps.len() >= 3 && gaps.iter().all(|g| (g - mid).abs() <= mid * 0.25) && w.iter().all(|x| x.1 == n);
        regular.then_some((n, mid as i64))
    }
}

fn adds(f: &Fight, until: i64, kill: &Fight) -> Option<(Reason, Chart)> {
    let names: BTreeSet<&str> = f.said.iter().map(|x| &*x.2).collect(); let boss = f.title().0;
    names.into_iter().filter(|n| *n != boss).filter_map(|name| {
        let (a, k) = (Adds::of(f, name), Adds::of(kill, name));
        // The count has to add up: more dead than ever seen, or many that never died in a kill, means that the numbers do not tell who is alive.
        if a.came.len() < 4 || k.died.len() < 3 || a.died.len() > a.came.len() || k.died.len() > k.came.len() || k.came.len() - k.died.len() > 2 { return None; }
        let (this, that) = (a.line(f.secs()), k.line(kill.secs())); let most = |v: &[i64]| v.iter().copied().max().unwrap_or(0);
        let (top, top_kill) = (most(&this[..=(until.clamp(0, f.secs()) as usize)]), most(&that));
        if top < top_kill * 2 || top < top_kill + 3 { return None; }
        let both = until.min(kill.secs() - 30); let at = (1..=both / 30).map(|i| i * 30).max_by_key(|t| (a.alive(*t), *t)).unwrap_or(both);
        Some((top, Reason::Adds { name: name.into(), wave: a.waves(), life: a.life(), life_kill: k.life(), at, alive: a.alive(at).max(0), alive_kill: top_kill }, Chart { name: Some(name.into()), this, kill: that, kill_start: kill.start }))
    }).max_by_key(|x| x.0).map(|x| (x.1, x.2))
}

/// Adds that hardly die in the kills either, because the boss is dead before there are many. Then there is no usual time to kill one, but their number can be compared.
fn crowd(f: &Fight, until: i64, kills: &[Fight]) -> Option<(Reason, Chart)> {
    let boss = f.title().0; let names: BTreeSet<&str> = f.said.iter().map(|x| &*x.2).filter(|n| *n != boss).collect();
    let mut kinds: Vec<(&str, usize, usize)> = names.into_iter().map(|n| { let a = Adds::of(f, n); (n, a.came.len(), a.died.len()) }).filter(|k| k.1 >= 4 && k.2 <= k.1).collect(); kinds.sort_by_key(|k| (std::cmp::Reverse(k.1), k.0));
    let line = |f: &Fight| { let mut v = vec![0; f.secs() as usize + 1]; for (n, ..) in &kinds { for (x, y) in v.iter_mut().zip(Adds::of(f, n).line(f.secs())) { *x += y; } } v }; let most = |v: &[i64]| v.iter().copied().max().unwrap_or(0);
    let this = line(f); let (that, kill) = kills.iter().map(|k| (line(k), k)).rev().max_by_key(|x| most(&x.0))?; let (top, top_kill) = (most(&this[..=until as usize]), most(&that));
    if kinds.is_empty() || top * 2 < top_kill * 3 || top < top_kill + 4 { return None; }
    Some((Reason::Crowd { kinds: kinds.iter().map(|k| (k.0.into(), k.1, k.2)).collect(), most_kill: top_kill }, Chart { name: None, this, kill: that, kill_start: kill.start }))
}

/// Damage per second of all of us in the first seconds. A shorter fight counts as a whole.
fn opening(f: &Fight, secs: i64) -> f64 { let n = secs.min(f.secs()); f.lines.values().flat_map(|l| &l.dealt).filter(|x| x.0 <= n).map(|x| x.1 as f64).sum::<f64>() / n as f64 }
fn slow(f: &Fight, until: i64, kills: &[Fight]) -> Option<Reason> {
    let secs = OPENING.min(until).min(f.fallen().first().map_or(i64::MAX, |d| d.0)); if secs * 2 < OPENING || kills.len() < 3 { return None; }
    let mut v: Vec<f64> = kills.iter().map(|k| opening(k, secs)).collect(); v.sort_by(f64::total_cmp); let dps = opening(f, secs);
    (dps < v[0] * SLOW).then(|| Reason::Slow { secs, dps, kills: (v[0], v[v.len() - 1]) })
}

/// The longest row of cures of this effect that took it off others while this one had it before and after: when they were.
fn passed(f: &Fight, until: i64, effect: &str, who: &str) -> Vec<i64> {
    let had = f.suffered(effect, who); if had.is_empty() { return vec![]; }
    let mut cures: BTreeMap<i64, bool> = BTreeMap::new(); for c in f.cured.iter().filter(|c| !c.4 && &*c.2 == effect && c.0 <= until) { *cures.entry(c.0).or_default() |= &*c.3 == who; }
    let (mut row, mut best): (Vec<i64>, Vec<i64>) = (vec![], vec![]);
    for (t, freed) in cures {
        if freed { row.clear(); } else if had.iter().any(|s| (1..=HAS).contains(&(t - s))) && had.iter().any(|s| (1..=HAS).contains(&(s - t))) && row.last().is_none_or(|l| t - l >= APART) { row.push(t); }
        if row.len() > best.len() { best.clone_from(&row); }
    }
    best
}
fn missed_by_cures(f: &Fight, until: i64, kills: &[Fight]) -> Vec<Reason> {
    let effects: BTreeSet<&str> = f.cured.iter().filter(|c| !c.4).map(|c| &*c.2).collect();
    effects.into_iter().filter_map(|e| {
        let usual = kills.iter().flat_map(|k| k.players().into_iter().map(|p| passed(k, k.secs(), e, p).len())).max().unwrap_or(0);
        let mut who: Vec<Passed> = f.players().into_iter().filter_map(|p| { let v = passed(f, until, e, p); (v.len() >= OFTEN && v.len() > usual).then(|| Passed { who: p.into(), times: v.len(), from: v[0], to: v[v.len() - 1] }) }).collect();
        who.sort_by(|a, b| b.times.cmp(&a.times).then(a.from.cmp(&b.from))); (!who.is_empty()).then(|| Reason::Passed { name: e.into(), who })
    }).collect()
}

fn refused(f: &Fight, until: i64, kills: &[Fight]) -> Option<Reason> {
    let of = |f: &Fight, why: &str, until: i64| f.refused.iter().filter(|x| &*x.1 == why).map(|x| x.0 - f.start).filter(|t| *t <= until).collect::<Vec<_>>();
    let kinds: BTreeSet<&str> = f.refused.iter().map(|x| &*x.1).collect();
    let (why, v) = kinds.into_iter().map(|w| (w, of(f, w, until))).max_by_key(|x| x.1.len())?;
    (v.len() >= OFTEN && kills.iter().all(|k| of(k, why, k.secs()).len() < v.len())).then(|| Reason::Refused { why: why.into(), times: v.len(), from: v[0], to: v[v.len() - 1] })
}

/// On and off, second by second.
fn switched(on: &[(i64, usize)], off: &[(i64, usize)], secs: i64) -> (Vec<bool>, Vec<i64>, usize, usize) {
    let mut ev: Vec<((i64, usize), bool)> = on.iter().map(|t| (*t, true)).chain(off.iter().map(|t| (*t, false))).collect(); ev.sort();
    let mut turns: Vec<(i64, bool)> = vec![]; for ((t, _), s) in ev { if turns.last().is_none_or(|x| x.1 != s) { turns.push((t, s)); } }
    let mut v = vec![false; secs as usize + 1]; for (i, (t, s)) in turns.iter().enumerate() { let end = turns.get(i + 1).map_or(secs + 1, |x| x.0); for x in *t..end { if let Some(c) = v.get_mut(x.max(0) as usize) { *c = *s; } } }
    let (a, b) = (turns.iter().filter(|x| x.1).count(), turns.iter().filter(|x| !x.1).count()); (v, turns.into_iter().map(|x| x.0).collect(), a, b)
}
/// Damage on the boss per second with the shield on, as a share of that with it off. None if it did not go on and off often enough to tell.
fn dimmed(dealt: &[f64], on: &[(i64, usize)], off: &[(i64, usize)]) -> Option<(f64, f64)> {
    let secs = dealt.len() as i64 - 1; let (state, turns, a, b) = switched(on, off, secs); if a < 3 || b < 2 { return None; }
    let (mut sum, mut n) = ([0.0; 2], [0; 2]);
    for (t, on) in state.iter().enumerate() { if turns.iter().any(|x| (x - t as i64).abs() <= 1) { continue; } sum[usize::from(*on)] += dealt[t]; n[usize::from(*on)] += 1; }
    if n[0] < 8 || n[1] < 8 || sum[0] <= 0.0 { return None; }
    Some(((sum[1] / f64::from(n[1])) / (sum[0] / f64::from(n[0])), state.iter().filter(|x| **x).count() as f64 / state.len() as f64))
}
fn shield(f: &Fight, until: i64, kills: &[Fight]) -> Option<Reason> {
    let all: Vec<&Fight> = std::iter::once(f).chain(kills).collect(); let boss = f.title().0;
    let said: Vec<_> = all.iter().map(|f| cues(f)).collect();
    let dealt: Vec<Vec<f64>> = all.iter().enumerate().map(|(i, f)| { let mut v = vec![0.0; (if i == 0 { until } else { f.secs() }) as usize + 1]; for (t, d) in f.on_boss.get(boss.as_str()).into_iter().flatten() { if let Some(x) = v.get_mut((t - f.start) as usize) { *x += d; } } v }).collect();
    let often = |n: usize| said[0].iter().filter(|(_, v)| v.len() >= n).map(|x| x.0).collect::<Vec<_>>();
    let mut best: Option<((usize, bool), f64, Reason)> = None;
    for on in often(3) { for off in often(2) {
        if on == off { continue; }
        let Some(here) = dimmed(&dealt[0], &said[0][on], &said[0][off]).filter(|x| x.0 < SHIELD) else { continue };
        let others: Vec<(f64, f64)> = (1..all.len()).filter_map(|i| dimmed(&dealt[i], said[i].get(on)?, said[i].get(off)?)).collect();
        if others.is_empty() || others.iter().any(|x| x.0 >= SHIELD) { continue; }
        let mut left: Vec<f64> = others.iter().chain([&here]).map(|x| x.0).collect(); let worst = left.iter().copied().fold(0.0, f64::max);
        // The pair that holds in the most kills. Then spoken words, which are easier to recognise than a growl. Then the clearest.
        let rank = (others.len(), on.contains('"') && off.contains('"'));
        if best.as_ref().is_none_or(|b| rank > b.0 || rank == b.0 && worst < b.1) { best = Some((rank, worst, Reason::Shield { on: words(on), off: words(off), left: middle(&mut left), share: here.1, kills: others.iter().map(|x| x.1).collect() })); }
    } }
    // It is only a reason if it was on for longer than in any of the kills.
    best.map(|b| b.2).filter(|r| matches!(r, Reason::Shield { share, kills, .. } if kills.iter().all(|k| share - k >= 0.05)))
}

fn curses(f: &Fight, until: i64, kills: &[Fight]) -> Vec<Reason> {
    let all: Vec<&Fight> = std::iter::once(f).chain(kills).collect(); let said: Vec<_> = all.iter().map(|f| cues(f)).collect();
    let names: BTreeSet<&str> = f.uncursed.iter().chain(kills.iter().flat_map(|k| &k.uncursed)).map(|x| &*x.1).collect();
    names.into_iter().filter_map(|name| {
        let cured: Vec<Vec<i64>> = all.iter().map(|f| f.uncursed.iter().filter(|x| &*x.1 == name).map(|x| x.0 - f.start).collect()).collect();
        let total: usize = cured.iter().map(Vec::len).sum(); if total < 3 { return None; }
        let answered = |i: usize, call: i64| cured[i].iter().any(|c| (0..=CURE_IN).contains(&(c - call)));
        // The line that comes before nearly every cure, and is nearly always followed by one.
        let mut best: Option<(bool, f64, &String)> = None;
        for cue in said[0].keys() {
            let (mut calls, mut met, mut led) = (0, 0, 0);
            for (i, f) in all.iter().enumerate() { let Some(v) = said[i].get(cue) else { continue };
                let end = if i == 0 { until } else { f.secs() };
                for (c, _) in v.iter().filter(|c| c.0 + CURE_IN <= end) { calls += 1; met += usize::from(answered(i, *c)); }
                led += cured[i].iter().filter(|c| v.iter().any(|x| (0..=CURE_IN).contains(&(*c - x.0)))).count(); }
            if calls < 3 || (met as f64) < calls as f64 * 0.8 || (led as f64) < total as f64 * 0.9 { continue; }
            let (spoken, share) = (cue.contains('"'), met as f64 / calls as f64); if best.is_none_or(|b| (share, spoken) > (b.1, b.0)) { best = Some((spoken, share, cue)); }
        }
        let calls: Vec<i64> = said[0][best?.2].iter().map(|x| x.0).filter(|c| c + CURE_IN <= until).collect();
        let deaths = f.fallen(); let missed: Vec<Missed> = calls.iter().filter(|c| !answered(0, **c)).map(|c| { let d = deaths.iter().find(|d| (0..=DIES_IN).contains(&(d.0 - c))); Missed { at: *c, died: d.map(|d| d.0), who: d.map(|d| d.1.to_string()) } }).collect();
        (!missed.is_empty()).then(|| Reason::Curse { name: name.into(), missed, of: calls.len() })
    }).collect()
}

/// `kills`: earlier or later kills of the same boss in the same kind of zone, the closest in time first.
pub fn report(f: &Fight, kills: &[Fight], spells: &Spells) -> Report {
    let gave_up = f.gave_up.map(|t| t - f.start).filter(|_| f.outcome() == Outcome::Wipe);
    let until = gave_up.unwrap_or(f.secs()).clamp(0, f.secs());
    let mut reasons = vec![]; let mut chart = None;
    if let Some((r, c)) = kills.first().and_then(|k| adds(f, until, k)).or_else(|| crowd(f, until, kills)) { reasons.push(r); chart = Some(c); }
    reasons.extend(shield(f, until, kills)); reasons.extend(curses(f, until, kills));
    reasons.extend(missed_by_cures(f, until, kills)); reasons.extend(refused(f, until, kills));
    let uncured = |at: i64, who: &str| reasons.iter().find_map(|r| if let Reason::Curse { missed, .. } = r { missed.iter().find(|m| m.died == Some(at) && m.who.as_deref() == Some(who)).map(|m| m.at) } else { None });
    let mut rows: Vec<Row> = f.players().into_iter().flat_map(|p| {
        let class = f.class(p, spells);
        f.recaps(p, spells).into_iter().map(move |r| Row { at: r.at, who: p.into(), class: class.clone(), by: r.by, through: r.seconds.iter().map(|s| s.through).sum(), stopped: r.seconds.iter().map(|s| s.stopped).sum(), healed: r.seconds.iter().map(|s| s.healed).sum(),
            big: r.hits.into_iter().filter(|h| h.max > 0.0).max_by(|a, b| a.max.total_cmp(&b.max)), curse: None, late: gave_up.is_some_and(|g| r.at > g) }).collect::<Vec<_>>()
    }).collect();
    for r in &mut rows { r.curse = uncured(r.at, &r.who); }
    let mut first = attacks(f, kills, &rows); first.extend(slow(f, until, kills)); first.append(&mut reasons); let reasons = first;
    rows.sort_by(|a, b| a.at.cmp(&b.at).then(a.who.cmp(&b.who)));
    Report { most: most(f, kills), reasons, chart, rows, gave_up, kills: kills.len() }
}
