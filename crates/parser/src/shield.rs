//! Moments in which a boss takes hardly any damage: found in fights, learned, and heard while they happen. Nothing about any boss is built in.
//! Measured on 417 boss fights (docs/LOG-RULES.md): a hit is compared with the usual size of the same ability by the same person, so a quiet second is not taken for a shield.
use crate::boss::{Cue, Lesson, BOSS};
use crate::fight::has_a_name;
use crate::line::{Event, Swing};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, VecDeque};

/// How much of the usual damage gets through at most, in percent, for it to be a shield. And from how much on it is over.
const LOW: i64 = 45; const NORMAL: i64 = 55;
/// So much or less is as good as nothing.
const NONE: i64 = 2;
/// It begins at most this many seconds after its announcement, and lasts at least this many more.
const SOON: i64 = 4; const SHORT: i64 = 2;
/// Two of the same line this close together are one.
const SAME: i64 = 8;
/// It must have come this often, and nearly every time.
const ENOUGH: usize = 3;
/// Only this many of the newest count, so that what a patch changed is forgotten.
const NEWEST: usize = 30;
/// A line said by this many bosses is about any boss.
const MANY: usize = 3;
/// If nearly all ends are this close to the usual one, in seconds, it can be counted down.
const EXACT: i64 = 2;
/// So many seconds in a row in which nothing did anything: immune, even if nobody said so. After 3, most calls were wrong.
const SUDDEN: usize = 5;
/// Looked for no longer than this.
const LONGEST: i64 = 300;
/// So many hits of an ability must be known before one of them can be called small.
const KNOWN: usize = 4;

fn middle(v: &mut [i64]) -> i64 { v.sort_unstable(); v[v.len() / 2] }
fn mostly(n: usize, of: usize) -> bool { n >= ENOUGH && n * 5 >= of * 4 }

/// One second in which we hit the boss: when, how big the hits were in percent of their usual size, how many hits there were, and how many of them did nothing.
/// No size if too little is known about them.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Felt(pub i64, pub Option<u16>, pub u16, pub u16);
/// All hits on one target while the fight runs: by whom, with what, whether it was an extra one, whether by a pet, and then when and how much.
pub(crate) type Strokes = HashMap<(std::sync::Arc<str>, std::sync::Arc<str>, bool, bool), Vec<(i64, f64)>>;
/// What somebody's own hits in one second fell short of their usual size, and how many they were. Only of seconds in which they were small.
pub type Lost = BTreeMap<String, Vec<(i64, u64, u16)>>;

/// Looks at a finished fight second by second. Twice: the first time shows in which seconds hits were small, and the second time those do not count for what is usual.
pub(crate) fn felt(s: &Strokes, start: i64) -> (Vec<Felt>, Lost) {
    let (first, _) = look(s, start, &[]); let small: Vec<i64> = first.iter().filter(|f| f.small()).map(|f| f.0).collect(); if small.is_empty() { return (first, Lost::new()); } look(s, start, &small)
}
impl Felt { fn small(&self) -> bool { self.1.is_some_and(|p| i64::from(p) < LOW) || self.3 * 5 >= self.2 * 4 } }
fn look(s: &Strokes, start: i64, without: &[i64]) -> (Vec<Felt>, Lost) {
    let (mut by, mut all): (BTreeMap<i64, Vec<i64>>, BTreeMap<i64, (u16, u16)>) = Default::default(); let mut short: Vec<(&str, i64, f64)> = vec![];
    for ((who, _, _, pet), v) in s {
        let sizes = |not: &[i64]| { let mut some: Vec<f64> = v.iter().filter(|x| x.1 > 0.0 && not.binary_search(&(x.0 - start)).is_err()).map(|x| x.1).collect(); some.sort_unstable_by(f64::total_cmp); (some.len() >= KNOWN).then(|| some[some.len() / 2]) };
        let usual = sizes(without).or_else(|| sizes(&[]));
        for (t, x) in v { let t = t - start; let a = all.entry(t).or_default(); a.0 = a.0.saturating_add(1); a.1 = a.1.saturating_add(u16::from(*x == 0.0)); if let Some(u) = usual { by.entry(t).or_default().push((x / u * 100.0).min(900.0) as i64); if !pet { short.push((who, t, (u - x).max(0.0))); } } }
    }
    let felt: Vec<Felt> = all.into_iter().map(|(t, (n, z))| Felt(t, by.get_mut(&t).filter(|v| v.len() > 1).map(|v| middle(v) as u16), n, z)).collect();
    let small: Vec<i64> = felt.iter().filter(|f| f.small()).map(|f| f.0).collect(); let mut lost: Lost = BTreeMap::new(); let mut sum: BTreeMap<(&str, i64), (f64, u16)> = BTreeMap::new();
    for (who, t, x) in short { if small.binary_search(&t).is_ok() { let e = sum.entry((who, t)).or_default(); e.0 += x; e.1 += 1; } }
    for ((who, t), (x, n)) in sum { lost.entry(who.into()).or_default().push((t, x.round() as u64, n)); } (felt, lost)
}

/// A time in which hits were small: from, the last second of it, and how much got through, in percent. If the fight was over before that was, `open`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Drop { pub from: i64, pub to: i64, pub through: i64, pub open: bool }
/// What happened after a line at `t`. None if there were too few hits to tell, or if the boss was shielded already.
fn after(f: &[Felt], t: i64) -> Option<Option<Drop>> {
    let some = |a: i64, b: i64| f.iter().filter(move |x| (a..=b).contains(&x.0)).filter_map(|x| Some((x.0, i64::from(x.1?))));
    let mut before: Vec<i64> = some(t - 6, t).map(|x| x.1).collect(); if before.len() < 3 { return None; } let before = middle(&mut before); if before < LOW { return None; }
    let next: Vec<(i64, i64)> = some(t + 1, t + LONGEST).map(|(u, p)| (u, p * 100 / before)).collect(); if next.iter().filter(|x| x.0 <= t + 8).count() < 4 { return None; }
    let Some(i) = next.iter().position(|x| x.1 < LOW && x.0 <= t + SOON) else { return Some(None) };
    let d = run(&next[i..]); Some((d.to - d.from >= SHORT).then_some(d))
}
/// From the first of these until hits are normal again, twice within two seconds.
fn run(v: &[(i64, i64)]) -> Drop {
    let (mut to, mut p, mut open) = (v[0].0, vec![], true);
    for (i, (t, x)) in v.iter().enumerate() { if *x >= NORMAL && v[i + 1..].iter().any(|y| y.0 - t <= 2 && y.1 >= NORMAL) { open = false; break; } to = *t; p.push(*x); }
    Drop { from: v[0].0, to, through: middle(&mut p), open }
}
/// Every stretch in which nothing did anything, for `SUDDEN` seconds with hits in them or more, no two of them further apart than two seconds. From the pull on, longer pauses are fine.
fn nothing(f: &[Felt]) -> Vec<Drop> {
    let (mut out, mut cur): (Vec<Drop>, Option<(i64, i64, usize)>) = (vec![], None); let first = f.first().map_or(0, |x| x.0);
    for x in f {
        let zero = x.3 * 5 >= x.2 * 4; let near = cur.is_some_and(|c| x.0 - c.1 <= 2 || c.0 == first);
        if let Some(c) = cur.filter(|_| !zero || !near) { if c.2 >= SUDDEN { out.push(Drop { from: c.0, to: c.1, through: 0, open: false }); } cur = None; }
        if zero { cur = Some(cur.map_or((x.0, x.0, 1), |c| (c.0, x.0, c.2 + 1))); }
    }
    if let Some(c) = cur.filter(|c| c.2 >= SUDDEN) { out.push(Drop { from: c.0, to: c.1, through: 0, open: true }); } out
}

/// A shield that is known.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Shield {
    /// "" if many bosses do it.
    pub boss: String,
    /// What announces it. None: it is there from the pull on.
    pub cue: Option<Cue>,
    /// What ends it, if something always does.
    pub end: Option<Cue>,
    /// How often it came after that, how often that was seen, and in how many fights.
    pub times: usize, pub of: usize, pub fights: usize,
    /// How long after the announcement hits are normal again, in seconds: most often, the soonest and the latest. Of one from the pull: after the pull.
    pub usual: i64, pub lo: i64, pub hi: i64,
    /// It lasts about the same nearly every time.
    pub exact: bool,
    /// How much gets through, in percent.
    pub through: i64 }
impl Shield {
    pub fn immune(&self) -> bool { self.through <= NONE }
    /// What one can switch off by itself.
    pub fn key(&self) -> String { format!("{}|{}", self.boss, match &self.cue { None => String::new(), Some(Cue::Message { text }) => text.clone(), Some(Cue::Says { who, text }) => format!("{who} {text}"), Some(Cue::Hit { from, name }) => format!("{from} {name}") }) }
}
/// One time a line came: the fight, when, and what followed.
type Seen<'a> = (&'a Lesson, i64, Option<Drop>);

/// Which lines announce a shield, and which bosses have one from the start.
pub fn learn(lessons: &[&Lesson]) -> Vec<Shield> {
    let mut l: Vec<&Lesson> = lessons.iter().filter(|l| !l.felt.is_empty()).copied().collect(); l.sort_by_key(|x| std::cmp::Reverse(x.start)); l.dedup_by_key(|x| x.start);
    let mut by: BTreeMap<Cue, Vec<Seen>> = BTreeMap::new();
    for x in &l { for (cue, at) in x.lines() {
        let mut last = i64::MIN / 2; let mut at: Vec<i64> = at.to_vec(); at.sort_unstable(); at.retain(|t| { let new = t - last > SAME; if new { last = *t; } new });
        let v = by.entry(cue).or_default(); for t in at.iter().rev() { if let Some(d) = after(&x.felt, *t) { v.push((x, *t, d)); } }
    } }
    let mut out: Vec<(Shield, Vec<(i64, i64)>)> = vec![];
    for (cue, mut v) in by {
        v.truncate(NEWEST); let good: Vec<&Seen> = v.iter().filter(|s| s.2.is_some()).collect(); if !mostly(good.len(), v.len()) { continue; }
        let mut who: Vec<&str> = v.iter().map(|s| s.0.boss.as_str()).collect(); who.sort_unstable(); who.dedup(); let any = who.len() >= MANY;
        // What a few bosses share, without being for all, belongs to the one it was seen with most.
        let boss = if any { String::new() } else { who.iter().max_by_key(|w| v.iter().filter(|s| s.0.boss == **w).count()).map_or(String::new(), |w| w.to_string()) };
        let len = |s: &&&Seen| s.2.map(|d| (d.to + 1 - s.1, d.open)); let mut ends: Vec<i64> = good.iter().filter_map(|s| len(&s)).filter(|x| !x.1).map(|x| x.0).collect(); if ends.is_empty() { ends = good.iter().filter_map(|s| len(&s)).map(|x| x.0).collect(); }
        let (mut through, usual) = (good.iter().filter_map(|s| s.2).map(|d| d.through).collect::<Vec<_>>(), middle(&mut ends)); let mut fights: Vec<i64> = v.iter().map(|s| s.0.start).collect(); fights.dedup();
        // One in ten at either end may be anything: the game stops, or the boss dies.
        let cut = ends.len() / 10; let (lo, hi) = (ends[cut], ends[ends.len() - 1 - cut]); let exact = mostly(ends.iter().filter(|e| (**e - usual).abs() <= EXACT).count(), ends.len()); let cue = if any || !cue.is_general() { cue } else { cue.with(&boss) };
        let s = Shield { end: if !exact { ending(&good.iter().filter_map(|s| s.2.filter(|d| !d.open).map(|d| (s.0, s.1, d.to))).collect::<Vec<_>>(), &boss) } else { None }, boss, cue: Some(cue), times: good.len(), of: v.len(), fights: fights.len(), usual, lo, hi, exact, through: middle(&mut through) };
        out.push((s, v.iter().map(|x| (x.0.start, x.1)).collect()));
    }
    // Two lines that come together are one announcement: "readies a barrage!" and "prepares to unleash a barrage of attacks!".
    out.sort_by_key(|(s, v)| (std::cmp::Reverse(s.times), !matches!(s.cue, Some(Cue::Message { .. })), v.len())); let mut kept: Vec<(Shield, Vec<(i64, i64)>)> = vec![];
    for x in out { if !kept.iter().any(|k| x.1.iter().filter(|a| k.1.iter().any(|b| a.0 == b.0 && (a.1 - b.1).abs() <= SOON)).count() * 5 >= x.1.len() * 4) { kept.push(x); } }
    let mut out: Vec<Shield> = kept.into_iter().map(|x| x.0).collect(); out.extend(pulls(&l));
    out.sort_by(|a, b| b.boss.is_empty().cmp(&a.boss.is_empty()).then(a.boss.cmp(&b.boss)).then(b.times.cmp(&a.times))); out
}
/// Bosses that nothing can hurt until something happens.
fn pulls(l: &[&Lesson]) -> Vec<Shield> {
    let mut by: BTreeMap<&str, Vec<(&Lesson, Option<Drop>)>> = BTreeMap::new();
    for x in l { let n = nothing(&x.felt).into_iter().next().filter(|d| d.from == x.felt[0].0); by.entry(&x.boss).or_default().push((x, n)); }
    by.into_iter().filter_map(|(boss, mut v)| {
        v.truncate(NEWEST); let good: Vec<(&Lesson, i64, i64)> = v.iter().filter_map(|(x, d)| Some((*x, x.felt[0].0, (*d)?.to))).collect(); if good.len() < ENOUGH { return None; } let end = ending(&good, boss);
        // It speaks against it if a hit did something before that end. Whoever begins to hit only afterwards says nothing.
        let against = v.iter().filter(|(x, d)| d.is_none() && x.felt[0].3 < x.felt[0].2 && !end.as_ref().is_some_and(|e| x.lines().any(|(c, at)| (c == *e || c.clone().with(boss) == *e) && at.iter().any(|t| *t <= x.felt[0].0 + 1)))).count();
        let of = good.len() + against; if !mostly(good.len(), of) { return None; }
        let mut ends: Vec<i64> = good.iter().map(|g| g.2 + 1 - g.1).collect(); let usual = middle(&mut ends);
        Some(Shield { boss: boss.into(), cue: None, end, times: good.len(), of, fights: of, usual, lo: ends[0], hi: ends[ends.len() - 1], exact: false, through: 0 })
    }).collect()
}
/// What is said or shown just when it ends, nearly every time, and hardly ever while it lasts. `all`: the fight, when it began, and its last second.
fn ending(all: &[(&Lesson, i64, i64)], boss: &str) -> Option<Cue> {
    let mut n: BTreeMap<Cue, (usize, usize)> = BTreeMap::new();
    for (l, from, to) in all { for (cue, at) in l.lines() { let e = n.entry(cue).or_default(); e.0 += usize::from(at.iter().any(|t| (to - 1..=to + 3).contains(t))); e.1 += usize::from(at.iter().any(|t| (from + 1..to - 1).contains(t))); } }
    n.into_iter().filter(|(_, (a, b))| mostly(*a, all.len()) && b * 5 <= all.len()).max_by_key(|(c, (a, b))| (*a, std::cmp::Reverse(*b), matches!(c, Cue::Says { .. }))).map(|x| if boss.is_empty() { x.0 } else { x.0.with(boss) })
}

/// The shields of one fight: those that a known line announced, and any in which nothing did anything.
pub fn found(l: &Lesson, known: &[Shield]) -> Vec<Drop> {
    if l.felt.is_empty() { return vec![]; } let mut v = nothing(&l.felt);
    for (cue, at) in l.lines() { if known.iter().any(|s| s.fits(&l.boss) && s.cue.as_ref().is_some_and(|c| *c == cue || c.is_one_of(&cue) || cue.is_one_of(c))) { v.extend(at.iter().filter_map(|t| after(&l.felt, *t)?)); } }
    v.sort_by_key(|d| (d.from, -d.to)); let mut out: Vec<Drop> = vec![]; for d in v { match out.last_mut() { Some(o) if d.from <= o.to + 1 => { o.to = o.to.max(d.to); o.open |= d.open; } _ => out.push(d) } } out
}
impl Shield { fn fits(&self, boss: &str) -> bool { self.boss.is_empty() || self.boss == boss } }

/// What `Guard` has to say.
#[derive(Debug, Clone, PartialEq)]
pub enum News {
    /// A boss is shielded now. `key`: of the shield, "" if it is a new one. `through` in percent. `until`: the clock time at which hits should be normal again, if that is known.
    Up { boss: String, through: i64, since: i64, until: Option<i64>, key: String },
    /// It is over. `after`: how many seconds it lasted.
    Down { boss: String, after: i64 } }
struct Now { boss: String, since: i64, until: Option<i64>, end: Option<Cue>,
    /// Longer than it ever was: then it is over, unless hits are still small. And the last second in which they were.
    most: Option<i64>, small: i64,
    /// How many seconds with small hits there were, and how many normal ones since the last of those.
    low: usize, high: usize }

/// Watches a running fight. No clock of its own: it goes by the time each line carries.
#[derive(Default)]
pub struct Guard { known: Vec<Shield>, sudden: bool,
    /// The usual size of what everybody does, from the last hits that did something. It outlives a fight: at a pull it is all there is.
    sizes: HashMap<(String, String, bool), VecDeque<f64>>,
    /// Of this fight: every named enemy that was hit, with its last second: when, the sizes in percent, hits, and those that did nothing.
    foes: HashMap<String, Foe>, now: Option<Now> }
#[derive(Default)]
struct Foe { t: i64, first: i64, sizes: Vec<i64>, hits: usize, zero: usize, all: usize, all_zero: bool,
    /// Seconds in a row in which nothing did anything, and the first and last of them.
    run: usize, from: i64, last: i64 }
impl Guard {
    pub fn set(&mut self, known: Vec<Shield>, sudden: bool) { (self.known, self.sudden) = (known, sudden); }
    pub fn over(&mut self) { self.foes.clear(); self.now = None; }
    /// Whoever was hit most lately, most often.
    fn boss(&self, t: i64) -> Option<String> { self.foes.iter().filter(|(_, f)| t - f.t <= 15).max_by_key(|(n, f)| (f.all, std::cmp::Reverse(n.as_str()))).map(|x| x.0.clone()) }
    fn up(&mut self, boss: String, through: i64, since: i64, until: Option<i64>, s: Option<&Shield>) -> News { let (key, end) = s.map_or_else(Default::default, |s| (s.key(), s.end.clone())); self.now = Some(Now { boss: boss.clone(), since, until, end, most: None, small: since, low: 0, high: 0 }); News::Up { boss, through, since, until, key } }
    fn down(&mut self, t: i64) -> Option<News> { for f in self.foes.values_mut() { (f.run, f.last) = (0, i64::MIN / 2); } self.now.take().map(|n| News::Down { after: t - n.since, boss: n.boss }) }

    /// Only learns how big hits are. For what was in the log before.
    pub fn learn(&mut self, e: &Event, ours: &dyn Fn(&str) -> bool) { self.stroke(e, ours); }
    /// A hit of ours on an enemy with a name: whom, and how big it was in percent of the usual. None as size if that is not known.
    fn stroke<'a>(&mut self, e: &Event<'a>, ours: &dyn Fn(&str) -> bool) -> Option<(&'a str, Option<i64>, bool)> {
        let Event::Damage { src, dst, amount, swing, .. } = e else { return None }; let ability = src.ability?; if !ours(src.name) || ours(dst) || !has_a_name(dst) { return None; }
        let k = (src.name.to_string(), ability.to_string(), *swing == Swing::Multi); let v = self.sizes.entry(k).or_default();
        let p = (v.len() >= KNOWN).then(|| { let mut s: Vec<f64> = v.iter().copied().collect(); s.sort_unstable_by(f64::total_cmp); (amount / s[s.len() / 2] * 100.0).min(900.0) as i64 });
        // Small hits of a shield must not become the usual ones.
        if *amount > 0.0 && self.now.is_none() { if v.len() == 40 { v.pop_front(); } v.push_back(*amount); } Some((dst, p, *amount == 0.0))
    }
    /// One line of a fight.
    pub fn hear(&mut self, t: i64, e: &Event, ours: &dyn Fn(&str) -> bool) -> Vec<News> {
        let mut out = self.tick(t);
        if let Event::Message { .. } | Event::Say { .. } = e {
            if self.now.as_ref().is_some_and(|n| n.end.as_ref().is_some_and(|c| c.heard(e).is_some()) && t > n.since + 1) { out.extend(self.down(t)); }
            if let Some(s) = self.known.iter().find(|s| s.cue.as_ref().is_some_and(|c| c.heard(e).is_some())).cloned() {
                // The same shield may be announced twice, and one announced while it lasts goes on.
                if self.now.as_ref().is_none_or(|n| t - n.since > SAME && n.until.is_some()) { let said = if let Event::Say { who, .. } = e { Some(who.to_string()).filter(|w| has_a_name(w)) } else { None }; if let Some(b) = if s.boss.is_empty() { said.or_else(|| self.boss(t)) } else { Some(s.boss.clone()) } { let until = s.exact.then_some(t + s.usual); out.push(self.up(b, s.through, t, until, Some(&s))); if let Some(n) = &mut self.now { n.most = Some(t + s.hi + SHORT); } } }
            }
        }
        if let Event::Kill { who, .. } = e { self.foes.remove(*who); if self.now.as_ref().is_some_and(|n| n.boss == *who) { self.now = None; out.push(News::Down { boss: who.to_string(), after: 0 }); } }
        let Some((dst, p, zero)) = self.stroke(e, ours) else { return out };
        if self.foes.get(dst).is_none_or(|f| f.t < t) { out.extend(self.second(dst, t)); }
        let f = self.foes.entry(dst.into()).or_insert_with(|| Foe { first: t, all_zero: true, ..Default::default() });
        f.t = t; f.sizes.extend(p); f.hits += 1; f.all += 1; f.zero += usize::from(zero); f.all_zero &= zero;
        if let (2, true, true, Some(s)) = (f.all, f.all_zero, self.now.is_none(), self.known.iter().find(|s| s.cue.is_none() && s.boss == dst).cloned()) { let from = f.first; out.push(self.up(dst.into(), 0, from, None, Some(&s))); }
        out
    }
    /// The last second with hits on this one is over: what it says.
    fn second(&mut self, foe: &str, t: i64) -> Vec<News> {
        let Some(f) = self.foes.get_mut(foe) else { return vec![] }; let at = f.t; let mut sizes = std::mem::take(&mut f.sizes); let (hits, zero) = (std::mem::take(&mut f.hits), std::mem::take(&mut f.zero)); if hits == 0 { return vec![]; }
        let size = (sizes.len() > 1).then(|| middle(&mut sizes));
        if zero * 5 >= hits * 4 { if f.run == 0 || at - f.last > 2 && f.from != f.first { (f.run, f.from) = (0, at); } f.run += 1; f.last = at; } else { f.run = 0; }
        let (run, from) = (f.run, f.from); let mut out = vec![];
        if let Some(n) = self.now.as_mut().filter(|n| n.boss == foe && n.until.is_none()) {
            // With only one hit in a second, one that did something is enough to show that an immune boss is not immune any more.
            let normal = size.map_or(zero == 0 && n.low == 0 && at - n.since > SOON, |p| p >= NORMAL); if normal { n.high += 1; } else if size.is_some_and(|p| p < LOW) || zero == hits { n.low += 1; n.high = 0; n.small = at; }
            if n.high >= 2 && at > n.since + SOON { out.extend(self.down(t)); }
        } else if self.sudden && run >= SUDDEN && size.is_some_and(|p| p <= NONE) && self.now.is_none() { out.push(self.up(foe.into(), 0, from, None, None)); }
        out
    }
    /// What time does: a shield whose length is known is over.
    pub fn tick(&mut self, now: i64) -> Vec<News> { if self.now.as_ref().is_some_and(|n| n.until.is_some_and(|u| now >= u) || n.until.is_none() && n.most.is_some_and(|m| now >= m && now - n.small > SOON)) { self.down(now).into_iter().collect() } else { vec![] } }
}

/// For the page: the line that announces it as one would say it.
pub fn plain(c: &Cue) -> String { match c { Cue::Message { text } => text.clone(), Cue::Says { text, .. } => text.clone(), Cue::Hit { name, .. } => name.clone() }.replace(&format!("{BOSS} "), "").replace(BOSS, "the boss") }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{fight::Fight, line::parse_line, Tracker};
    /// What the log says in a fight of 100 seconds with `boss`, second by second. `share`: how much of a hit gets through, in percent. `extra`: what is said, and when.
    fn lines(boss: &str, share: impl Fn(i64) -> i64, extra: &[(i64, &str)]) -> Vec<(i64, String)> {
        let mut v = vec![];
        for i in 0..=100 {
            for l in extra.iter().filter(|x| x.0 == i) { v.push((i, l.1.to_string())); }
            for (who, what, usual) in [("YOUR", "Slash", 900), ("Scout1's", "Gut", 500), ("Scout1's", "Stab", 300)] {
                // No two hits are the same size.
                let x = usual * share(i) * (90 + (i * 7 + usual) % 21) / 100 / 100; v.push((i, if x == 0 { format!("{who} {what} hits {boss} but fails to inflict any damage.") } else { format!("{who} {what} hits {boss} for {x}B crushing damage.") }));
            }
            if i % 10 == 0 { v.push((i, "Healer1's Balm heals Scout1 for 5 hit points.".into())); }
        } v
    }
    fn fight(start: i64, l: &[(i64, String)]) -> Fight { let mut t = Tracker::new("Hero"); t.feed(start - 5, "You have entered Pit [Heroic] 2."); for (i, l) in l { t.feed(start + i, l); } t.tick(start + 999).unwrap() }
    fn known(all: &[Vec<(i64, String)>]) -> Vec<Shield> { let l: Vec<Lesson> = all.iter().enumerate().map(|(i, l)| Lesson::of(&fight(i as i64 * 5000 + 10_000, l)).unwrap()).collect(); learn(&l.iter().collect::<Vec<_>>()) }
    fn hear(g: &mut Guard, start: i64, l: &[(i64, String)]) -> Vec<(i64, News)> { l.iter().flat_map(|(i, l)| { let e = parse_line(l, "Hero").unwrap(); g.hear(start + i, &e, &|n| n == "Hero" || n == "Scout1").into_iter().map(|n| (*i, n)).collect::<Vec<_>>() }).collect() }
    const RAGE: &str = "\\#FF0000Grak curls up!"; const WAVE: &str = "\\#FF0000Grak waves!";
    /// Shielded from 2 to 7 seconds after each line at 20 and 60, with 15% getting through.
    fn curls(i: i64) -> i64 { if (22..28).contains(&i) || (62..68).contains(&i) { 15 } else { 100 } }
    fn curled() -> Vec<(i64, String)> { lines("Grak", curls, &[(20, RAGE), (40, WAVE), (60, RAGE), (80, WAVE)]) }

    #[test] fn a_line_that_a_shield_follows_is_learned_and_counted_down() {
        assert!(known(&[curled()]).is_empty(), "twice may be chance"); let k = known(&[curled(), curled()]); assert_eq!(k.len(), 1, "the wave announces nothing: {k:#?}");
        let s = &k[0]; assert_eq!((s.boss.as_str(), s.times, s.of, s.fights, s.usual, s.exact, s.immune()), ("Grak", 4, 4, 2, 8, true, false)); assert!((13..=17).contains(&s.through), "{}", s.through); assert_eq!(s.key(), "Grak|Grak curls up!");
        let mut g = Guard::default(); g.set(k, true); let n = hear(&mut g, 50_000, &curled());
        assert_eq!(n.iter().map(|x| x.0).collect::<Vec<_>>(), [20, 28, 60, 68]); assert!(matches!(&n[0].1, News::Up { boss, until: Some(50_028), since: 50_020, .. } if boss == "Grak"), "{n:?}"); assert_eq!(n[1].1, News::Down { boss: "Grak".into(), after: 8 });
    }
    #[test] fn a_pause_is_no_shield_and_neither_is_a_weak_ability() {
        let mut l = lines("Grak", |_| 100, &[(20, RAGE), (60, RAGE)]); l.retain(|(i, _)| !(22..28).contains(i) && !(62..68).contains(i)); for i in [22, 24, 26, 62, 64, 66] { l.push((i, "Scout1's Poke hits Grak for 2B crushing damage.".into())); } l.sort_by_key(|x| x.0);
        assert!(known(&[l.clone(), l.clone(), l.clone()]).is_empty()); assert!(fight(10_000, &l).shields(&[]).is_empty());
    }
    #[test] fn a_shield_of_any_length_ends_when_hits_are_normal_again() {
        let long = |n: i64| lines("Grak", move |i| if (21..21 + n).contains(&i) { 5 } else { 100 }, &[(20, RAGE)]); let k = known(&[long(10), long(25), long(40), long(17)]); assert_eq!((k.len(), k[0].exact, k[0].lo, k[0].hi), (1, false, 11, 41), "{k:#?}");
        let mut g = Guard::default(); g.set(k, true); let n = hear(&mut g, 90_000, &long(30)); assert!(matches!(&n[0], (20, News::Up { until: None, .. })), "{n:?}"); assert!(matches!(&n[1..], [(53, News::Down { after: 33, .. })]), "two normal seconds are over in the third: {n:?}");
    }
    #[test] fn immune_from_the_pull_until_somebody_says_so() {
        const DONE: &str = "\\aNPC 1234 Grak:Grak\\/a says, \"My guards are gone!\""; let pull = |n: i64| lines("Grak", move |i| if i < n { 0 } else { 100 }, &[(n, DONE)]); let k = known(&[pull(20), pull(44), pull(31)]);
        assert_eq!(k.len(), 1, "{k:#?}"); assert!(k[0].cue.is_none() && k[0].immune() && matches!(&k[0].end, Some(Cue::Says { text, .. }) if text.contains("guards")), "{k:#?}");
        let mut g = Guard::default(); g.set(k, false); let n = hear(&mut g, 90_000, &pull(50)); assert!(matches!(&n[..], [(0, News::Up { since: 90_000, until: None, through: 0, .. }), (50, News::Down { after: 50, .. })]), "{n:?}");
    }
    #[test] fn nobody_said_so_but_nothing_gets_through() {
        let l = lines("Grak", |i| if (30..50).contains(&i) { 0 } else { 100 }, &[]); let mut g = Guard::default(); g.set(vec![], true); let n = hear(&mut g, 90_000, &l);
        assert!(matches!(&n[..], [(35, News::Up { since: 90_030, until: None, .. }), (52, News::Down { .. })]), "{n:?}"); let mut g = Guard::default(); g.set(vec![], false); assert!(hear(&mut g, 90_000, &l).is_empty(), "only if that is wanted");
        assert_eq!(fight(10_000, &l).shields(&[]), [Drop { from: 30, to: 49, through: 0, open: false }]);
    }
    #[test] fn what_three_bosses_do_is_about_any_boss() {
        let of = |b: &str| lines(b, curls, &[(20, &format!("\\#FF0000{b} curls up!")), (60, &format!("\\#FF0000{b} curls up!"))]); let k = known(&[of("Grak"), of("Old Marl"), of("Vex")]); assert_eq!(k.len(), 1, "{k:#?}"); assert!(k[0].boss.is_empty());
        let mut g = Guard::default(); g.set(k, true); let n = hear(&mut g, 90_000, &of("Newcomer")); assert!(matches!(&n[0], (20, News::Up { boss, .. }) if boss == "Newcomer"), "one never met before: {n:?}");
    }
    #[test] fn what_it_cost_is_measured_against_hits_outside_of_it_and_without_pets() {
        let mut l = lines("Grak", |i| if i < 45 { 10 } else { 100 }, &[]); for i in 0..45 { l.push((i, "Hero's shadow hits Grak for 1B crushing damage.".into())); } l.sort_by_key(|x| x.0);
        let f = fight(10_000, &l); let (sum, n) = f.lost["Hero"].iter().fold((0.0, 0), |(x, n), l| (x + l.1 as f64 / 1e9, n + l.2)); assert_eq!(n, 45, "one Slash a second, and nothing of the shadow"); assert!((sum / 45.0 - 810.0).abs() < 40.0, "a Slash is 900 and 90 came through: {sum}");
    }
    #[test] fn a_dead_boss_has_no_shield() { let mut g = Guard::default(); g.set(known(&[curled(), curled()]), true); let mut l = curled(); l.retain(|x| x.0 <= 23); l.push((23, "Hero has killed Grak.".into())); let n = hear(&mut g, 90_000, &l); assert_eq!(n.last(), Some(&(23, News::Down { boss: "Grak".into(), after: 0 })), "{n:?}"); }
}
