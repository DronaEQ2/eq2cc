//! What the log does not say outright, worked out from many fights: which abilities can double cast, how long one cast works and how many ticks it has.
//! The game's makers change these things, so nothing of it is built in for good. Each fight is judged by the fights closest to it in time: its own day first,
//! then the days around it, until there is enough to go by. After a patch a few fights are enough, and older fights keep the rules of their own time.
use crate::fight::{Fight, Use, AUTO, DEAD, HIT, MISS, MULTI, TICK};
use crate::spells::Spells;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, OnceLock};

/// Fights further away than this many days say nothing about a fight.
pub const DAYS: i64 = 30;
pub fn day(t: i64) -> i64 { t.div_euclid(86400) }

/// How long one cast works at the most, in seconds, and the usual number of ticks. No number: seen too seldom to show it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lasts { pub secs: i64, pub ticks: Option<u32> }
/// What is known about one ability.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rule {
    /// It can double cast, so 0% means 0% and not "we cannot tell".
    pub can: bool,
    /// It works over time.
    pub over: Option<Lasts>,
    /// Direct attacks write a double cast as more plain "hits" lines, not as "multi attacks". This is how many lines one normal cast has.
    pub lines: Option<u32> }

/// Direct attacks and their lines per cast. The one thing that cannot be learned while playing, because the log never says when these double.
/// Measured by `tools/find_double_hits.py`. Not used when the fights around do not fit it.
fn direct() -> &'static HashMap<&'static str, u32> {
    static LIST: OnceLock<HashMap<&str, u32>> = OnceLock::new();
    LIST.get_or_init(|| include_str!("../../../data/double_hits.tsv").lines().filter_map(|l| { let (a, n) = l.split_once('\t')?; Some((a, n.trim().parse().ok()?)) }).collect())
}
type Told = HashMap<&'static str, (Lasts, bool)>;
/// The game's own words, from Census: ability, seconds, ticks, "all" if one cast is on everybody at once. `tools/make_tick_table.py`.
fn told(tsv: &'static str) -> Told { tsv.lines().filter_map(|l| { let mut f = l.split('\t'); Some((f.next()?, (Lasts { secs: f.next()?.parse().ok()?, ticks: f.next()?.trim().parse().ok() }, f.next().is_some_and(|x| x.trim() == "all")))) }).collect() }
fn harms() -> &'static Told { static LIST: OnceLock<Told> = OnceLock::new(); LIST.get_or_init(|| told(include_str!("../../../data/ticks.tsv"))) }
/// Heals over time. They cannot be learned: a tick on somebody with full health is not in the log.
pub(crate) fn heals(ability: &str) -> Option<(Lasts, bool)> { static LIST: OnceLock<Told> = OnceLock::new(); LIST.get_or_init(|| told(include_str!("../../../data/heal_ticks.tsv"))).get(ability).copied() }

/// What was seen of one ability on its targets. A row is ticks that follow each other: from the first to the last in seconds, how many, and how often that was seen.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Rows { /** seconds with a tick */ uses: u32, /** followed by another */ near: u32, /** by one that does the same */ same: u32, /** doubled */ dbl: u32, rows: Vec<(u32, u32, u32)>, /** cut short */ cut: Vec<(u32, u32, u32)> }
/// What some fights show, small enough to keep for every fight there ever was.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Evidence {
    /// Who, with what: seconds in which it hit, and how many of them were doubled. Only those where that can be told.
    casts: BTreeMap<String, BTreeMap<String, (u32, u32)>>,
    ticks: BTreeMap<String, Rows>,
    /// Of direct attacks: how many seconds had 1 line, 2 lines, and so on.
    lines: BTreeMap<String, BTreeMap<String, Vec<u32>>>,
    /// Of heals over time: seconds from one tick to the next, and how often.
    #[serde(default)] gaps: BTreeMap<String, BTreeMap<i64, u32>> }
impl Evidence {
    pub fn is_empty(&self) -> bool { self.casts.is_empty() && self.ticks.is_empty() && self.lines.is_empty() && self.gaps.is_empty() }
    pub fn add(&mut self, f: &Fight) {
        for (ability, at) in f.mends() {
            let Some((l, _)) = heals(ability) else { continue };
            for g in at.windows(2).map(|w| w[1] - w[0]).filter(|g| *g <= l.secs / 2 + 1) { *self.gaps.entry(ability.into()).or_default().entry(g).or_default() += 1; }
        }
        for (who, ability, on, seen) in f.used() {
            if ability == AUTO { continue; }
            let clear = |u: &&Use| u.2 & HIT > 0 && u.2 & DEAD == 0;
            if direct().contains_key(ability) {
                let v = self.lines.entry(who.into()).or_default().entry(ability.into()).or_default();
                for u in seen.iter().filter(clear).filter(|u| u.2 & MULTI == 0) { let n = usize::from(u.1.clamp(1, 12)); if v.len() < n { v.resize(n, 0); } v[n - 1] += 1; }
            }
            let (n, d) = seen.iter().filter(clear).filter(|u| u.2 & MISS == 0).fold((0, 0), |(n, d), u| (n + 1, d + u32::from(u.2 & MULTI > 0)));
            if n > 0 { let x = self.casts.entry(who.into()).or_default().entry(ability.into()).or_default(); x.0 += n; x.1 += d; }
            let hits: Vec<(i64, bool)> = seen.iter().filter(|u| u.2 & HIT > 0).map(|u| (u.0, u.2 & MULTI > 0)).collect();
            let Some(&(first, _)) = hits.first() else { continue };
            let r = self.ticks.entry(ability.into()).or_default(); r.uses += hits.len() as u32; r.dbl += hits.iter().filter(|h| h.1).count() as u32;
            let (mut from, mut n) = (first, 1);
            for (i, &(t, d)) in hits.iter().enumerate() {
                match hits.get(i + 1) { Some(&(t2, d2)) if t2 - t <= TICK => { r.near += 1; r.same += u32::from(d == d2); n += 1; } next => { row(if f.cut_short(on, t) { &mut r.cut } else { &mut r.rows }, (t - from) as u32, n, 1); if let Some(x) = next { from = x.0; n = 1; } } }
            }
        }
    }
    pub fn merge(&mut self, o: &Evidence) {
        for (w, m) in &o.casts { let x = self.casts.entry(w.clone()).or_default(); for (a, c) in m { let y = x.entry(a.clone()).or_default(); y.0 += c.0; y.1 += c.1; } }
        for (a, m) in &o.gaps { let x = self.gaps.entry(a.clone()).or_default(); for (g, n) in m { *x.entry(*g).or_default() += n; } }
        for (a, r) in &o.ticks { self.ticks.entry(a.clone()).or_default().merge(r); }
        for (w, m) in &o.lines { let x = self.lines.entry(w.clone()).or_default(); for (a, v) in m { let y = x.entry(a.clone()).or_default(); if y.len() < v.len() { y.resize(v.len(), 0); } for (p, q) in y.iter_mut().zip(v) { *p += q; } } }
    }
}
/// One or two ticks tell nothing about how long a cast is.
fn row(v: &mut Vec<(u32, u32, u32)>, secs: u32, n: u32, times: u32) { if n < 3 { return; } match v.iter_mut().find(|r| (r.0, r.1) == (secs, n)) { Some(r) => r.2 += times, None => v.push((secs, n, times)) } }
impl Rows {
    fn merge(&mut self, o: &Rows) { self.uses += o.uses; self.near += o.near; self.same += o.same; self.dbl += o.dbl; for r in &o.rows { row(&mut self.rows, r.0, r.1, r.2); } for r in &o.cut { row(&mut self.cut, r.0, r.1, r.2); } }
    /// Seconds, not ticks, end a cast: some people get 11 ticks in the same 25 seconds in which others get 9. So: many rows of one length in seconds, and hardly
    /// any that are a little longer. What double casts gives itself away a second time, since all ticks of a cast are doubled or none are.
    /// `said` is the length the game gives, for when the log leaves room for doubt. Those whose target died before the next tick count only with `all`: next to enemies that die fast every spell looks short.
    /// Also says whether that is enough to stop looking at days further away: ten whole casts, if their doubles tell them apart. Anything else that goes off
    /// all the time looks like ticks if one does not look long enough.
    fn verdict(&self, said: i64, all: bool) -> (Verdict, bool) {
        let (uses, near, same, dbl) = (f64::from(self.uses), f64::from(self.near), f64::from(self.same), f64::from(self.dbl));
        if self.near < 30 { return (Verdict::Few, false); }
        if near < 0.35 * uses { return (Verdict::Unclear, false); }
        let p = dbl / uses; let chance = p * p + (1.0 - p) * (1.0 - p);
        let whole = if chance >= 0.93 && p > 0.5 { same / near >= 0.97 } else { chance < 0.93 && (same / near - chance) / (1.0 - chance) >= 0.8 };
        // Something that never doubles and goes off all the time has rows of every length. That only shows if none are left out.
        let rows: Vec<(u32, u32, u32)> = self.rows.iter().chain(self.cut.iter().filter(|_| all || !whole)).copied().collect();
        let long: u32 = rows.iter().map(|r| r.2).sum(); let many = f64::from(long);
        if long < 3 { return (Verdict::Few, false); }
        let at = |s: i64| f64::from(rows.iter().filter(|r| i64::from(r.0) == s).map(|r| r.2).sum::<u32>());
        if chance < 0.93 && !whole { return (Verdict::Unclear, false); }          // a direct hit with ticks after it, such as Quick Strike
        if !whole && (uses < 40.0 || near < 0.5 * uses || long < 10) { return (Verdict::Few, false); }
        let lengths: HashSet<i64> = rows.iter().map(|r| i64::from(r.0)).collect();
        let mut best = lengths.iter().filter(|s| at(**s) + at(**s - 1) >= (0.1 * many).max(6.0)).map(|s| ((at(*s) + at(*s - 1)) / ((1..6).map(|k| at(s + k)).sum::<f64>() + 2.0), *s)).max_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))).unwrap_or((0.0, 0));
        if best.0 < 2.5 && said >= 4 && at(said) + at(said + 1) >= (0.05 * many).max(5.0) { best = (2.5, said + 1); }
        let sure = best.0 >= 2.5 && if whole { at(best.1) + at(best.1 - 1) >= 10.0 } else { self.near >= MANY };
        let mut show = true;
        if whole && (best.0 < 0.9 || best.0 < 1.4 && at(best.1) + at(best.1 - 1) < 10.0) {         // seen too seldom: good enough for ADC, not to show
            show = false; best = (0.9, if said >= 4 { said + 1 } else { lengths.iter().copied().max_by(|a, b| at(*a).total_cmp(&at(*b)).then(b.cmp(a))).unwrap_or(0) });
        }
        if best.0 < (if whole { 0.9 } else { 2.5 }) || best.1 < 2 { return (Verdict::Unclear, false); }
        let mut n: BTreeMap<u32, u32> = BTreeMap::new(); for r in rows.iter().filter(|r| (best.1 - 1..=best.1).contains(&i64::from(r.0))) { *n.entry(r.1).or_default() += r.2; }
        (Verdict::Yes(Lasts { secs: best.1, ticks: n.into_iter().max_by_key(|x| (x.1, x.0)).map(|x| x.0).filter(|_| show) }), sure)
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
enum Verdict { Few, Unclear, Yes(Lasts) }

/// The rules for the fights of one day.
#[derive(Debug, Clone, Default)]
pub struct Rules { can: HashSet<String>, over: HashMap<String, Option<Lasts>>, /** Listed, but the fights say otherwise. */ wrong: HashSet<String> }
impl Rules {
    /// From lists, for tests: names that double cast; and name, seconds and ticks.
    pub fn from_lists(can: &str, ticks: &str) -> Rules {
        Rules { can: can.lines().map(Into::into).collect(), over: ticks.lines().filter_map(|l| { let mut f = l.split('\t'); Some((f.next()?.to_string(), Some(Lasts { secs: f.next()?.parse().ok()?, ticks: f.next().and_then(|n| n.trim().parse().ok()) }))) }).collect(), wrong: HashSet::new() }
    }
    pub fn of(&self, ability: &str) -> Rule {
        let lines = direct().get(ability).copied().filter(|_| !self.wrong.contains(ability));
        Rule { can: lines.is_some() || self.can.contains(ability), over: self.over.get(ability).copied().unwrap_or_else(|| harms().get(ability).map(|x| x.0)), lines }
    }
    /// A heal over time. What it was seen to do as damage counts more than the game's words: Maelstrom takes 18 seconds, not 40.
    pub(crate) fn heal(&self, ability: &str) -> Option<Lasts> {
        let l = heals(ability)?.0; self.over.get(ability).copied().flatten().filter(|l| l.ticks.is_some()).or_else(|| (!self.wrong.contains(ability)).then_some(l))
    }
    /// Everything that holds, for a look at it: what double casts, what works for how long with how many ticks (0: not sure enough to show), and what is listed but wrong.
    pub fn list(&self) -> (Vec<&str>, Vec<(&str, i64, u32)>, Vec<&str>) {
        let mut a: Vec<&str> = self.can.iter().map(|x| &**x).collect(); a.sort_unstable(); let mut b: Vec<_> = self.over.iter().filter_map(|(n, l)| l.map(|l| (&**n, l.secs, l.ticks.unwrap_or(0)))).chain(harms().iter().filter(|x| !self.over.contains_key(&**x.0)).map(|(n, x)| (&**n, x.0.secs, x.0.ticks.unwrap_or(0)))).collect(); b.sort_unstable();
        let mut c: Vec<&str> = self.wrong.iter().map(|x| &**x).collect(); c.sort_unstable(); (a, b, c)
    }
}

/// Works out the rules for a fight on `at` from what each day shows.
pub fn rules<'a>(at: i64, days: impl Iterator<Item = (i64, &'a Evidence)>, spells: &Spells) -> Rules {
    let mut days: Vec<(i64, &Evidence)> = days.filter(|d| (d.0 - at).abs() <= DAYS && !d.1.is_empty()).collect(); days.sort_by_key(|d| ((d.0 - at).abs(), d.0));
    let mut out = Rules::default();
    // Which can double cast. Not simply all that ever did: some part of Dagger Storm doubles 1% of the time beside 97% for everything else, and it would pull the total
    // down. So each is held against what is typical for the same people at that time, until about ten doubles were to be expected. Typical is the middle one of their
    // abilities, not the sum of all: a shadowknight has a few that double 98% of the time, among a dozen that do 25%, and next to a sum those look like exceptions.
    let mut ok: HashSet<&str> = days.iter().flat_map(|d| d.1.casts.values().flatten()).filter(|(a, c)| c.1 > 0 && !direct().contains_key(a.as_str())).map(|(a, _)| a.as_str()).collect();
    let mut people: HashMap<&str, Vec<(usize, &BTreeMap<String, (u32, u32)>)>> = HashMap::new(); for (i, d) in days.iter().enumerate() { for (w, m) in &d.1.casts { people.entry(w).or_default().push((i, m)); } }
    let typical = |ok: &HashSet<&str>| -> HashMap<(&str, usize), f64> { people.iter().flat_map(|(w, on)| on.iter().filter_map(|&(i, _)| Some(((*w, i), middle(days[i].0, on, &days, ok)?))).collect::<Vec<_>>()).collect() };
    // For each ability the days it was used on, nearest first.
    let mut used: HashMap<&str, Vec<(usize, &str, (u32, u32))>> = HashMap::new();
    for (i, d) in days.iter().enumerate() { for (w, m) in &d.1.casts { for (a, c) in m { if ok.contains(a.as_str()) { used.entry(a).or_default().push((i, w, *c)); } } } }
    let mut rate = typical(&ok);
    for _ in 0..5 {
        let new: HashSet<&str> = used.iter().filter(|(_, v)| {
            let (mut got, mut due, mut ever, mut last) = (0.0, 0.0, 0, usize::MAX);
            for &(i, w, (n, d)) in v.iter() {
                if due >= 10.0 && i != last { break; } last = i;
                ever += d; if let Some(r) = rate.get(&(w, i)) { got += f64::from(d); due += f64::from(n) * r; }
            }
            ever > 0 && got >= 0.5 * due
        }).map(|(a, _)| *a).collect();
        if new == ok { break; } ok = new; rate = typical(&ok);
    }
    // What works over time: day by day, until it is clear.
    let mut names: HashSet<&str> = HashSet::new(); for d in &days { names.extend(d.1.ticks.iter().filter(|(_, r)| r.near > 0).map(|(a, _)| a.as_str())); }
    for a in names {
        let said = spells.get(a).map_or(0, |s| s.duration.round() as i64); let mut sum = Rows::default(); let mut v = Verdict::Few;
        for r in days.iter().filter_map(|d| d.1.ticks.get(a)) {
            sum.merge(r); let (x, sure) = sum.verdict(said, false); if sure { v = x; break; }
        }
        if v == Verdict::Few { v = sum.verdict(said, false).0; if !matches!(v, Verdict::Yes(l) if l.ticks.is_some()) { v = sum.verdict(said, true).0; } }
        match v { Verdict::Few => {} Verdict::Unclear => { out.over.insert(a.into(), None); } Verdict::Yes(l) => { out.over.insert(a.into(), Some(l)); } }
    }
    // Direct attacks: do they still double as often as the rest, by the lines that one cast is supposed to have?
    for (a, &n) in direct() {
        let (mut uses, mut due, mut got, mut fits) = (0.0, 0.0, 0.0, 0.0); let n = n as usize;
        for (i, d) in days.iter().enumerate() {
            if due >= 20.0 && uses >= 60.0 { break; }
            for (v, r) in d.1.lines.iter().filter_map(|(w, m)| Some((m.get(*a)?, rate.get(&(w.as_str(), i))?))) {
                let all = f64::from(v.iter().sum::<u32>()); uses += all; due += all * r; got += f64::from(v.iter().skip(n).sum::<u32>()); fits += f64::from(v.get(n - 1).unwrap_or(&0) + v.get(2 * n - 1).unwrap_or(&0));
            }
        }
        if due >= 20.0 && uses >= 40.0 && (got < 0.4 * due || got - due > 0.4 * uses || fits < 0.5 * uses) { out.wrong.insert(a.to_string()); }
    }
    // Heals over time: do the ticks come as often as the game says?
    let mut names: HashSet<&str> = HashSet::new(); for d in &days { names.extend(d.1.gaps.keys().map(String::as_str)); }
    for a in names {
        let Some((Lasts { secs, ticks: Some(n) }, _)) = heals(a) else { continue }; let every = (secs - 1) as f64 / f64::from(n.max(2) - 1);
        let mut sum: BTreeMap<i64, u32> = BTreeMap::new(); for m in days.iter().filter_map(|d| d.1.gaps.get(a)) { if sum.values().sum::<u32>() >= 60 { break; } for (g, n) in m { *sum.entry(*g).or_default() += n; } }
        let often = sum.iter().max_by_key(|x| (x.1, -x.0)).map_or(0, |x| *x.0) as f64; if sum.values().sum::<u32>() >= 30 && (often - every).abs() >= 1.5 { out.wrong.insert(a.into()); }
    }
    out.can = ok.into_iter().map(Into::into).collect(); out
}
/// How often the middle one of somebody's abilities doubles, from the days closest to `at` until there are 200 uses. None if too little was seen of them.
fn middle(at: i64, on: &[(usize, &BTreeMap<String, (u32, u32)>)], days: &[(i64, &Evidence)], ok: &HashSet<&str>) -> Option<f64> {
    let mut near: Vec<_> = on.iter().collect(); near.sort_by_key(|x| (days[x.0].0 - at).abs()); let mut sum: HashMap<&str, (u32, u32)> = HashMap::new(); let mut all = 0;
    for (_, m) in near { if all >= 200 { break; } for (a, c) in m.iter().filter(|(a, _)| ok.contains(a.as_str())) { let x = sum.entry(a).or_default(); x.0 += c.0; x.1 += c.1; all += c.0; } }
    let mut v: Vec<(f64, f64)> = sum.values().filter(|c| c.0 >= 3).map(|c| (f64::from(c.1) / f64::from(c.0), f64::from(c.0.min(20)))).collect(); if v.len() < 3 || all < 15 { return None; }
    v.sort_by(|a, b| a.0.total_cmp(&b.0)); let half = v.iter().map(|x| x.1).sum::<f64>() / 2.0; let mut n = 0.0; v.into_iter().find(|x| { n += x.1; n >= half }).map(|x| x.0)
}
const MANY: u32 = 1000;

/// What every day shows, kept in memory. For whoever has all fights at hand; the app keeps the same per file (`eq2-store`).
#[derive(Debug, Clone, Default)]
pub struct Book(BTreeMap<i64, Evidence>);
impl Book {
    pub fn add(&mut self, f: &Fight) { self.0.entry(day(f.start)).or_default().add(f); }
    pub fn put(&mut self, day: i64, e: &Evidence) { self.0.entry(day).or_default().merge(e); }
    pub fn rules(&self, at: i64, spells: &Spells) -> Arc<Rules> { let d = day(at); Arc::new(rules(d, self.0.range(d - DAYS..=d + DAYS).map(|(d, e)| (*d, e)), spells)) }
    pub fn of(&self, day: i64) -> Option<&Evidence> { self.0.get(&day) }
    pub fn days(&self) -> impl Iterator<Item = i64> + '_ { self.0.keys().copied() }
}
