//! What each boss does and says, and when, learned from the fights with it. Nothing about any boss is built in.
//! A fight teaches a `Lesson`; all lessons about one boss make its list of `Row`s; and `Watch` says when something the player asked for happens.
use crate::fight::{has_a_name, Fight};
use crate::line::Event;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// Stands for the name of one of us in a text: "leaps at \u{1}'s location".
pub const SOMEBODY: char = '\u{1}';
/// Stands for the name of whatever boss it is, in things that many of them do: "\u{2} prepares to unleash a barrage of attacks!".
pub const BOSS: char = '\u{2}';
/// Something counts as done by any boss once this many have done it.
const MANY: usize = 3;
/// Lines of one attack no further apart than this are one use of it.
const SAME: i64 = 3;
/// A warning is about something that comes at most this many seconds later.
const SOON: i64 = 25;
/// How often something must have been seen before its time counts for anything.
const ENOUGH: usize = 3;
/// Only this many of the newest are used, so that what a patch changed is forgotten.
const NEWEST: usize = 14;
/// A countdown to something that simply comes again shows up this long before it.
pub const LEAD: i64 = 5;

/// Something to be warned about. The words are as in the log, but with `SOMEBODY` for a name and # for numbers.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Cue {
    /// A coloured line on the screen.
    Message { text: String },
    /// An enemy says or does something, in words.
    Says { who: String, text: String },
    /// An attack lands on one of us.
    Hit { from: String, name: String },
}
impl Cue {
    /// `names`: everybody whose name may stand in the text.
    pub fn message(text: &str, names: &[&str]) -> Cue { Cue::Message { text: plain(text, names) } }
    pub fn says(who: &str, text: &str, names: &[&str]) -> Cue { Cue::Says { who: who.into(), text: plain(text, names) } }
    pub fn hit(from: &str, name: &str) -> Cue { Cue::Hit { from: from.into(), name: name.into() } }
    pub fn is_hit(&self) -> bool { matches!(self, Cue::Hit { .. }) }
    /// Whether that is what just happened. If the text names somebody, also whom.
    pub fn heard<'a>(&self, e: &Event<'a>) -> Option<Option<&'a str>> {
        match (self, e) {
            (Cue::Message { text }, Event::Message { text: t, .. }) => fits(text, t),
            (Cue::Says { who, text }, Event::Say { who: w, text: t, .. }) if by(who, w) => fits(text, t),
            (Cue::Hit { from, name }, Event::Damage { src, .. }) if src.ability == Some(name) && by(from, src.name) => Some(None),
            _ => None,
        }
    }
    /// What any boss does, done by this one.
    pub fn is_one_of(&self, any: &Cue) -> bool {
        match (any, self) { (Cue::Message { text: a }, Cue::Message { text: b }) => fits(a, b).is_some(), (Cue::Says { who: w, text: a }, Cue::Says { who, text: b }) => by(w, who) && fits(a, b).is_some(), (Cue::Hit { from: w, name: a }, Cue::Hit { from, name: b }) => by(w, from) && a == b, _ => false }
    }
    /// The same for one boss, if it is about any.
    pub(crate) fn with(self, boss: &str) -> Cue { let f = |s: String| s.replace(BOSS, boss); match self { Cue::Message { text } => Cue::Message { text: f(text) }, Cue::Says { who, text } => Cue::Says { who: f(who), text: f(text) }, Cue::Hit { from, name } => Cue::Hit { from: f(from), name } } }
    /// It is about any boss, not about one.
    pub fn is_general(&self) -> bool { match self { Cue::Message { text } => text.contains(BOSS), Cue::Says { who, .. } | Cue::Hit { from: who, .. } => who.contains(BOSS) } }
    /// The same words, but with a name in them that was not known to be one.
    fn covers(&self, o: &Cue) -> bool {
        let fit = |a: &str, b: &str| a.contains(SOMEBODY) && !b.contains(SOMEBODY) && a.chars().count() > 8 && fits(a, b).is_some();
        match (self, o) { (Cue::Message { text: a }, Cue::Message { text: b }) => fit(a, b), (Cue::Says { who, text: a }, Cue::Says { who: w, text: b }) => who == w && fit(a, b), _ => false }
    }
}
fn by(want: &str, who: &str) -> bool { want == who || want.starts_with(BOSS) && has_a_name(who) }
fn plain(text: &str, names: &[&str]) -> String {
    let (mut out, mut word) = (String::new(), String::new());
    let end = |word: &mut String, out: &mut String| { if names.contains(&word.as_str()) { out.push(SOMEBODY); } else { out.push_str(word); } word.clear(); };
    for c in text.chars() { if c.is_alphabetic() { word.push(c); } else { end(&mut word, &mut out); if !c.is_ascii_digit() { out.push(c); } else if !out.ends_with('#') { out.push('#'); } } }
    end(&mut word, &mut out); out
}
/// Whether a line of the log says this. The name that stands where `SOMEBODY` does comes along.
fn fits<'a>(pattern: &str, text: &'a str) -> Option<Option<&'a str>> {
    // The name of a boss can be several words, so whatever makes the rest fit is it.
    if let Some((a, b)) = pattern.split_once(BOSS) { return (0..=text.len()).filter(|i| text.is_char_boundary(*i) && fits(a, &text[..*i]).is_some()).find_map(|i| (i + 2..=text.len()).filter(|j| text.is_char_boundary(*j)).find_map(|j| fits(b, &text[j..]))); }
    let (mut t, mut who) = (text, None);
    for c in pattern.chars() {
        let n = match c {
            SOMEBODY => { let n = t.find(|c: char| !c.is_alphabetic()).unwrap_or(t.len()); if n == 0 || who.is_some_and(|w| w != &t[..n]) { return None; } who = Some(&t[..n]); n }
            '#' if t.starts_with(|c: char| c.is_ascii_digit()) => t.find(|c: char| !c.is_ascii_digit()).unwrap_or(t.len()),
            c => { if !t.starts_with(c) { return None; } c.len_utf8() }
        };
        t = &t[n..];
    }
    t.is_empty().then_some(who)
}

/// "Pit 2: Deep [Heroic] 3" -> without the number of the copy. Solo and heroic keep different names, so they are never mixed.
pub fn place(zone: &str) -> &str { zone.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end() }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Seen { cue: Cue, at: Vec<i64>,
    /// Of an attack: the most of us one use hit, the most it did then, all it did, and its damage type.
    #[serde(default, skip_serializing_if = "nothing")] people: u8, #[serde(default, skip_serializing_if = "nothing")] most: u64, #[serde(default, skip_serializing_if = "nothing")] sum: u64, #[serde(default, skip_serializing_if = "String::is_empty")] kind: String }
fn nothing<T: Default + PartialEq>(x: &T) -> bool { *x == T::default() }
/// What one fight teaches about its boss. Times are seconds from the start.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Lesson { pub boss: String, pub place: String, pub start: i64, secs: i64, seen: Vec<Seen>,
    /// When the one whose log it is died.
    died: Vec<i64>,
    /// How big our hits were in each second, for `shield.rs`.
    #[serde(default)] pub(crate) felt: Vec<crate::shield::Felt> }

/// The uses of an attack, from the seconds in which it did something.
fn uses(mut at: Vec<i64>) -> Vec<i64> { at.sort_unstable(); let (mut out, mut last) = (vec![], i64::MIN / 2); for t in at { if t - last > SAME { out.push(t); } last = t; } out }

impl Lesson {
    /// None if it was not a fight with somebody who has a name.
    pub fn of(f: &Fight) -> Option<Lesson> {
        let (boss, named) = f.title(); if !named { return None; }
        let secs = f.secs(); let (names, died) = (f.players(), f.fallen().into_iter().filter(|x| x.1 == f.me).map(|x| x.0).collect::<Vec<_>>());
        let mut told: BTreeMap<Cue, Vec<i64>> = BTreeMap::new();
        for (t, _, text) in &f.messages { told.entry(Cue::message(text, &names)).or_default().push(*t); }
        for (t, _, who, text) in &f.said { told.entry(Cue::says(who, text, &names)).or_default().push(t - f.start); }
        let mut seen: Vec<Seen> = told.into_iter().map(|(cue, at)| Seen { cue, at: uses(at.into_iter().filter(|t| (0..=secs).contains(t)).collect()), people: 0, most: 0, sum: 0, kind: String::new() })
            // "You die, failing to dodge it!" comes too late to warn of anything.
            .filter(|s| !s.at.is_empty() && !s.at.iter().all(|t| died.iter().any(|d| (t - d).abs() <= 1))).collect();
        for a in &f.attacks {
            let at = f.casts.get(&(a.from.clone(), a.name.clone())).cloned().unwrap_or_else(|| a.at.iter().map(|x| x.0).collect()); let at = uses(at);
            let (mut people, mut most, mut run, mut last) = (0, 0, 0, i64::MIN / 2);
            for (t, x, n) in &a.at { run = if t - last > SAME { *x } else { run + x }; last = *t; most = most.max(run); people = people.max(*n); }
            if !at.is_empty() { seen.push(Seen { cue: Cue::hit(&a.from, &a.name), at, people, most, sum: a.at.iter().map(|x| x.1).sum(), kind: f.kind_of(&a.from, &a.name) }); }
        }
        Some(Lesson { boss, place: place(&f.zone).into(), start: f.start, secs, seen, died, felt: f.felt.clone() })
    }
    /// The same, but with any boss instead of this one.
    fn anyone(&self) -> Lesson {
        let mut names: Vec<&str> = self.seen.iter().filter_map(|s| match &s.cue { Cue::Hit { from, .. } => Some(from.as_str()), Cue::Says { who, .. } => Some(who.as_str()), _ => None }).filter(|n| has_a_name(n)).chain([self.boss.as_str()]).collect();
        names.sort_unstable_by_key(|n| std::cmp::Reverse(n.len())); names.dedup();
        let text = |t: &str| names.iter().fold(t.to_string(), |t, n| t.replace(n, &BOSS.to_string())); let who = |n: &str| if names.contains(&n) { BOSS.to_string() } else { n.into() };
        let seen = self.seen.iter().map(|s| Seen { cue: match &s.cue { Cue::Message { text: t } => Cue::Message { text: text(t) }, Cue::Says { who: w, text: t } => Cue::Says { who: who(w), text: text(t) }, Cue::Hit { from, name } => Cue::Hit { from: who(from), name: name.clone() } }, ..s.clone() }).collect();
        Lesson { seen, ..self.clone() }
    }
    /// What was said and shown in it, with any boss instead of this one, and when.
    pub(crate) fn lines(&self) -> impl Iterator<Item = (Cue, &[i64])> {
        self.seen.iter().filter(|s| !s.cue.is_hit()).map(|s| (match &s.cue { Cue::Message { text } => Cue::Message { text: text.replace(&self.boss, &BOSS.to_string()) }, Cue::Says { who, text } => Cue::Says { who: who.replace(&self.boss, &BOSS.to_string()), text: text.replace(&self.boss, &BOSS.to_string()) }, c => c.clone() }, &s.at[..]))
    }
    /// For checking countdowns: how long after each time of one thing the other came, or the same one again, or the player's death. None if it did not.
    pub fn gaps(&self, from: &Cue, to: Option<&Cue>) -> Vec<Option<i64>> {
        let at = |c: &Cue| self.seen.iter().filter(|s| s.cue == *c || c.covers(&s.cue)).flat_map(|s| s.at.clone()).collect::<Vec<_>>();
        let (a, b) = (at(from), to.map_or_else(|| self.died.clone(), at)); let same = to == Some(from);
        a.iter().filter_map(|t| { let d = b.iter().map(|x| x - t).filter(|d| *d > 0 && (same || *d <= SOON)).min(); (d.is_some() || !same && self.secs - t > SOON).then_some(d) }).collect()
    }
}

/// When something comes, as far as the fights so far show.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "when", rename_all = "snake_case")]
pub enum Timing {
    /// Seconds after this very cue: the attack that follows, or the death of the player if `then` is None.
    After { lo: i64, hi: i64, then: Option<Cue> },
    /// Seconds after another cue. 0 to 1: together with it.
    Told { by: Cue, lo: i64, hi: i64 },
    /// Again and again, this many seconds after the last time.
    Every { lo: i64, hi: i64 },
    Unknown,
}
/// How good a countdown can be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Label { Exact, Range, Message, Nothing }
/// This close together, a number of seconds is as good as one can be read from a log that has only whole ones.
pub fn exact(lo: i64, hi: i64) -> bool { hi - lo <= 2 }

/// One line of a boss's list.
#[derive(Debug, Clone, Serialize)]
pub struct Row { pub cue: Cue, pub timing: Timing, pub label: Label,
    /// How often it was seen, in how many fights, and how many fights there were.
    pub times: usize, pub fights: usize, pub of: usize,
    /// How often the player died soon after it.
    pub died: usize, pub people: u8, pub most: u64, pub sum: u64, pub kind: String,
    /// Every attack that comes this many seconds after it, not only the one in `timing`. One call can announce two.
    #[serde(skip)] pub also: Vec<(Cue, i64, i64)> }
impl Row {
    /// Its time for somebody who wants to know about one attack. `named`: the words of the trigger, `before`: what it was about until now.
    /// Without this a trigger "Slam" began to count down to something else, once more fights showed that this came more punctually.
    pub fn about(&self, named: &str, before: Option<&Timing>) -> Timing {
        let is = |c: &Cue| matches!(c, Cue::Hit { name, .. } if name.eq_ignore_ascii_case(named.trim())); let before = match before { Some(Timing::After { then: Some(c), .. }) => Some(c), _ => None };
        if let Timing::After { then, .. } = &self.timing { if then.as_ref().is_some_and(|c| is(c)) { return self.timing.clone(); } }
        match self.also.iter().find(|a| is(&a.0)).or_else(|| self.also.iter().find(|a| Some(&a.0) == before)) { Some((c, lo, hi)) if !matches!(&self.timing, Timing::After { then: Some(t), .. } if t == c) => Timing::After { lo: *lo, hi: *hi, then: Some(c.clone()) }, _ => self.timing.clone() }
    }
}

/// Where most of them lie: the narrowest stretch that holds four out of five.
fn window(v: &[i64]) -> Option<(i64, i64)> { let mut v = v.to_vec(); v.sort_unstable(); let n = (v.len() * 4).div_ceil(5); (0..=v.len().checked_sub(n.max(1))?).map(|i| (v[i], v[i + n - 1])).min_by_key(|w| w.1 - w.0) }
fn narrow((lo, hi): (i64, i64)) -> bool { hi - lo <= ((lo + hi) * 3 / 20).max(6) }
/// The seconds between one time and the next. The newest come first.
fn every(gaps: &[i64]) -> Option<(i64, i64)> {
    let good = |g: &[i64]| window(g).filter(|w| g.len() > ENOUGH && w.0 >= 8 && narrow(*w));
    let g = &gaps[..gaps.len().min(NEWEST)];
    // If it is no longer what it was, but was something then and is something now, a patch changed it.
    good(g).or_else(|| (ENOUGH + 1..g.len().saturating_sub(ENOUGH)).find_map(|n| { let (new, old) = (good(&g[..n])?, good(&g[n..])?); (new.1 < old.0 || old.1 < new.0).then_some(new) }))
}

/// Everything about one boss. `lessons`: those with it in the same place.
pub fn rows(lessons: &[&Lesson]) -> Vec<Row> { list(lessons, false) }
/// What many bosses do, wherever they are. They are told apart by nothing but their words.
pub fn general(lessons: &[&Lesson]) -> Vec<Row> {
    let all: Vec<Lesson> = lessons.iter().map(|l| l.anyone()).collect(); let mut who: HashMap<&Cue, Vec<&str>> = HashMap::new();
    for l in &all { for s in &l.seen { let v = who.entry(&s.cue).or_default(); if !v.contains(&l.boss.as_str()) { v.push(&l.boss); } } }
    // It must be the boss who does it, not the crowd around it and not the game itself. What it only says, in quotes, is a story and not a warning.
    let good: std::collections::HashSet<Cue> = who.into_iter().filter(|(c, v)| v.len() >= MANY && match c { Cue::Message { text } => text.contains(BOSS), Cue::Says { who, text } => who.contains(BOSS) && !text.contains(", \""), Cue::Hit { from, .. } => from.contains(BOSS) }).map(|x| x.0.clone()).collect();
    let few: Vec<Lesson> = all.into_iter().map(|mut l| { l.seen.retain(|s| good.contains(&s.cue)); l }).filter(|l| !l.seen.is_empty()).collect(); list(&few.iter().collect::<Vec<_>>(), true)
}
/// `words`: what follows a message may be other words too, not only an attack.
fn list(lessons: &[&Lesson], words: bool) -> Vec<Row> {
    let mut l: Vec<&Lesson> = lessons.to_vec(); l.sort_by_key(|x| std::cmp::Reverse(x.start)); l.dedup_by_key(|x| x.start);
    let whole: Vec<&Cue> = { let mut v: Vec<&Cue> = l.iter().flat_map(|x| &x.seen).map(|s| &s.cue).filter(|c| matches!(c, Cue::Message { text } | Cue::Says { text, .. } if text.contains(SOMEBODY))).collect(); v.sort(); v.dedup(); v };
    // For each cue, the fights it was in and its times there, the newest fight first.
    let mut by: BTreeMap<&Cue, Vec<(usize, Vec<i64>)>> = BTreeMap::new(); let mut about: HashMap<&Cue, (u8, u64, u64, &str)> = HashMap::new();
    for (i, x) in l.iter().enumerate() { for s in &x.seen {
        let cue = whole.iter().find(|w| w.covers(&s.cue)).copied().unwrap_or(&s.cue);
        let v = by.entry(cue).or_default(); match v.last_mut() { Some(e) if e.0 == i => { e.1.extend(&s.at); e.1 = uses(std::mem::take(&mut e.1)); } _ => v.push((i, s.at.clone())) }
        let a = about.entry(cue).or_insert((0, 0, 0, &s.kind)); a.0 = a.0.max(s.people); a.1 = a.1.max(s.most); a.2 += s.sum;
    } }
    let all: f64 = l.iter().map(|x| x.secs as f64 + 1.0).sum(); let hits = by.keys().filter(|c| c.is_hit()).count().max(1) as f64;
    // How long after each time the other thing came, None if it did not though the fight went on for long enough. The newest first.
    let after = |v: &[(usize, Vec<i64>)], other: &dyn Fn(usize) -> Vec<i64>| -> Vec<Option<i64>> {
        let mut d = vec![]; for (i, at) in v { let o = other(*i); for t in at.iter().rev() { let x = o.iter().map(|x| x - t).filter(|d| (0..=SOON).contains(d)).min(); if x.is_some() || l[*i].secs - t > SOON { d.push(x); } } } d.truncate(NEWEST); d
    };
    // The chance that something which comes this often falls into such a stretch again and again without being meant, for as many things as were tried.
    let luck = |often: f64, (lo, hi): (i64, i64), n: usize, tried: f64| (often / all * (hi - lo + 1) as f64).min(1.0).powi(n as i32 - 1) * tried;
    let gaps = |v: &[(usize, Vec<i64>)]| -> Vec<i64> { v.iter().flat_map(|(_, at)| at.windows(2).rev().map(|w| w[1] - w[0]).collect::<Vec<_>>()).collect() };
    let round = |v: &[(usize, Vec<i64>)]| every(&gaps(v)).is_some();
    // What a message may announce: (message, chance, attack, from, to).
    let mut follows: Vec<(&Cue, f64, &Cue, i64, i64)> = vec![]; let mut also: HashMap<&Cue, Vec<(Cue, i64, i64)>> = HashMap::new();
    for (a, v) in by.iter().filter(|(c, _)| !c.is_hit()) {
        for (h, w) in by.iter().filter(|(c, _)| c.is_hit() || words && *c != a) {
            let d = after(v, &|i| w.iter().find(|x| x.0 == i).map_or(vec![], |x| x.1.clone())); let came: Vec<i64> = d.iter().flatten().copied().collect();
            if came.len() < ENOUGH || came.len() * 4 < d.len() * 3 { continue; }
            if let (true, Some((lo, hi))) = (h.is_hit(), window(&came).filter(|w| narrow(*w) && w.0 > 1)) { also.entry(a).or_default().push(((*h).clone(), lo, hi)); }
            let Some(win) = window(&came).filter(|w| narrow(*w) && w.1 - w.0 <= 2.max((w.0 + w.1) / 5)) else { continue };
            // Two things that each come round by themselves keep step for a whole fight, by chance. Then only each fight counts as a new throw of the dice.
            let n = if round(w) { v.iter().filter(|x| w.iter().any(|y| y.0 == x.0)).count() } else { came.len() };
            let p = luck(w.iter().map(|x| x.1.len()).sum::<usize>() as f64, win, n, hits);
            if p < 0.02 { follows.push((a, p, h, win.0, win.1)); }
        }
    }
    let deaths = l.iter().map(|x| x.died.len()).sum::<usize>() as f64;
    let mut out: Vec<Row> = by.iter().map(|(cue, v)| {
        let again = || every(&gaps(v)).map(|(lo, hi)| Timing::Every { lo, hi });
        let dead: Vec<i64> = if cue.is_hit() { vec![] } else { after(v, &|i| l[i].died.clone()).into_iter().flatten().collect() };
        let timing = if cue.is_hit() {
            // Announced: by whom, if most uses of it had that message before them.
            let told = follows.iter().filter(|f| f.2 == *cue).filter(|f| { let m = &by[f.0]; let n: usize = v.iter().map(|x| x.1.len()).sum();
                v.iter().map(|(i, at)| at.iter().filter(|t| m.iter().any(|(j, b)| i == j && b.iter().any(|x| (f.3 - 1..=f.4 + 1).contains(&(*t - x))))).count()).sum::<usize>() * 4 >= n * 3 }).min_by(|a, b| a.1.total_cmp(&b.1));
            match told { Some(f) => Timing::Told { by: f.0.clone(), lo: f.3, hi: f.4 }, None => again().unwrap_or(Timing::Unknown) }
        } else if let Some((_, _, h, lo, hi)) = follows.iter().filter(|f| f.0 == *cue && f.3 > 1).min_by(|a, b| a.1.total_cmp(&b.1)) { Timing::After { lo: *lo, hi: *hi, then: Some((*h).clone()) } }
        else if let Some((lo, hi)) = window(&dead).filter(|w| dead.len() >= ENOUGH && w.0 > 1 && narrow(*w) && luck(deaths, *w, dead.len(), 1.0) < 0.02) { Timing::After { lo, hi, then: None } }
        else { again().unwrap_or(Timing::Unknown) };
        let label = match &timing { Timing::After { lo, hi, .. } => if exact(*lo, *hi) { Label::Exact } else { Label::Range }, Timing::Told { lo, hi, .. } => if *hi <= 1 { Label::Message } else if exact(*lo, *hi) { Label::Exact } else { Label::Range },
            Timing::Every { .. } => Label::Range, Timing::Unknown => if cue.is_hit() { Label::Nothing } else { Label::Message } };
        let a = about[cue];
        Row { cue: (*cue).clone(), label, times: v.iter().map(|x| x.1.len()).sum(), fights: v.len(), of: l.len(), died: dead.len(), people: a.0, most: a.1, sum: a.2, kind: a.3.into(), timing, also: also.remove(cue).unwrap_or_default() }
    }).collect();
    // What it says before what it does, the best countdown first, and then what hurts most.
    out.sort_by(|a, b| a.cue.is_hit().cmp(&b.cue.is_hit()).then(if a.cue.is_hit() { b.sum.cmp(&a.sum) } else { a.label.cmp(&b.label).then(b.died.cmp(&a.died)).then(b.times.cmp(&a.times)) }).then(a.cue.cmp(&b.cue)));
    out
}

/// One thing the player wants to be warned about.
#[derive(Debug, Clone, PartialEq)]
pub struct Want { pub cue: Cue, pub timing: Timing,
    /// With a countdown, if there is one.
    pub count: bool,
    /// Also when it is about somebody else.
    pub anybody: bool }
/// Now is the time to warn. `from` and `to`: when it comes, as clock times, both the same if that is exact. None if that is not known, or not wanted.
#[derive(Debug, Clone, PartialEq)]
pub struct Call { pub want: usize, pub due: Option<(i64, i64)>, pub who: Option<String> }

/// Listens to a running fight. No clock of its own: it goes by the time each line carries.
#[derive(Default)]
pub struct Watch { want: Vec<Want>, me: String,
    /// When each one's cue was last seen, and when it was last called ahead of time.
    last: Vec<i64>, ahead: Vec<Option<(i64, i64)>>,
    /// Which have just begun to run until they come again, and until when.
    runs: Vec<(usize, (i64, i64))> }
impl Watch {
    pub fn new(me: &str, want: Vec<Want>) -> Watch { Watch { me: me.into(), last: vec![i64::MIN / 2; want.len()], ahead: vec![None; want.len()], runs: vec![], want } }
    pub fn is_empty(&self) -> bool { self.want.is_empty() }
    /// The fight is over: nothing comes again.
    pub fn over(&mut self) { self.ahead.fill(None); }
    /// One line. Which ones it sets off, and which of those that were called before it are done: the thing they counted down to is there.
    pub fn hear(&mut self, t: i64, e: &Event) -> (Vec<Call>, Vec<usize>) {
        let (mut calls, mut done) = (vec![], vec![]);
        for (i, w) in self.want.iter().enumerate() {
            let (cue, wait) = match &w.timing { Timing::Told { by, lo, hi } => (by, Some((*lo, *hi))), Timing::After { lo, hi, .. } => (&w.cue, Some((*lo, *hi))), _ => (&w.cue, None) };
            // The attack it warned of has landed, or the player is dead.
            let landed = match &w.timing { Timing::After { then: Some(c), .. } => c.heard(e).is_some(), Timing::Told { .. } => w.cue.heard(e).is_some(), _ => false } || matches!(e, Event::Kill { who, .. } if *who == self.me);
            if landed { done.push(i); }
            let Some(who) = cue.heard(e) else { continue };
            if t - std::mem::replace(&mut self.last[i], t) <= SAME { continue; }
            if let (Timing::Every { lo, hi }, true) = (&w.timing, w.count) { self.ahead[i] = Some((t + lo, t + hi)); self.runs.push((i, (t + lo, t + hi))); }
            // The next one can be told in time, so this one, which has landed already, need not be.
            if w.count && w.cue.is_hit() && matches!(w.timing, Timing::Every { .. }) { done.push(i); continue; }
            if !w.anybody && who.is_some_and(|x| x != self.me) { continue; }
            done.push(i); calls.push(Call { want: i, who: who.map(Into::into), due: wait.filter(|x| w.count && x.1 > 1).map(|(lo, hi)| (t + lo, t + hi)) });
        }
        (calls, done)
    }
    /// What `hear` has just set running until the next time.
    pub fn runs(&mut self) -> Vec<(usize, (i64, i64))> { std::mem::take(&mut self.runs) }
    /// About ten times a second, with the time now: what is about to come again.
    pub fn tick(&mut self, now: i64) -> Vec<Call> {
        let mut calls = vec![];
        for (i, a) in self.ahead.iter_mut().enumerate() { if a.is_some_and(|x| now >= x.0 - LEAD) { calls.push(Call { want: i, due: a.take().filter(|x| now <= x.1), who: None }); } }
        calls.retain(|c| c.due.is_some()); calls
    }
}

/// A short order for something, until the player writes a better one: a short call in the text, or the attack's name.
pub fn words(cue: &Cue, then: Option<&Cue>) -> String {
    let text = match cue { Cue::Hit { name, .. } => return name.clone(), Cue::Message { text } | Cue::Says { text, .. } => text };
    let text = text.split_once(", \"").map_or(text.as_str(), |x| x.1).trim_end_matches('"');
    let parts: Vec<&str> = text.split_inclusive(['.', '!', '?']).map(str::trim).collect(); let call = |s: &&str, most: usize| s.ends_with('!') && (2..=most).contains(&s.split(' ').count()) && !s.contains([SOMEBODY, '#']);
    // "It draws a deep breath! Get back!": what comes last is what to do.
    if let Some(c) = parts.iter().filter(|s| call(s, 3)).min_by_key(|s| s.len()).or_else(|| parts.last().filter(|s| parts.len() > 1 && call(s, 6))) { return c.trim_end_matches('!').into(); }
    if let Some(Cue::Hit { name, .. }) = then { return name.clone(); }
    // "stops to gather silk for a devastating shockwave!", "prepares to unleash a barrage of attacks!": the thing itself comes after "a".
    if let Some((_, thing)) = text.split_once(" a ").or_else(|| text.split_once(" an ")) {
        let v: Vec<&str> = thing.split([' ', '.', ',', '!', '?']).filter(|w| !w.is_empty()).collect();
        if (2..=4).contains(&v.len()) && !thing.contains([SOMEBODY, '#', BOSS]) { return v.join(" "); }
    }
    // Only the first part of a sentence: "No hoarders left, means it's all mine!"
    let text = text.split_once(", ").map_or(text, |x| if x.0.split(' ').count() > 1 { x.0 } else { text });
    let mut v: Vec<&str> = text.split([' ', '.', '!']).filter(|w| !w.is_empty() && !w.contains([SOMEBODY, '#'])).take(4).collect(); let cut = text.split_whitespace().count() > v.len();
    // Not "sinks its fangs into": a short word at the end only leads to the next one.
    while cut && v.len() > 2 && v.last().is_some_and(|w| w.chars().count() <= 4) { v.pop(); }
    v.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::line::parse_line;
    use crate::Tracker;
    const WARN: &str = "\\#FF0000Grak draws a deep breath! Get back!";
    /// A fight of 100 s with Grak, and what the log says besides at which second.
    fn fight(start: i64, extra: &[(i64, &str)]) -> Lesson {
        let mut t = Tracker::new("Hero"); t.feed(start - 5, "You have entered Pit [Heroic] 2.");
        for i in 0..=100 { t.feed(start + i, "YOU hit Grak for 5B crushing damage."); if i % 10 == 0 { t.feed(start + i, "Scout1 hits Grak for 5B crushing damage."); t.feed(start + i, "Healer1's Balm heals Scout1 for 5 hit points."); }
            for (at, l) in extra { if *at == i { t.feed(start + i, l); } } }
        Lesson::of(&t.tick(start + 999).unwrap()).unwrap()
    }
    const BREATH: &str = "Grak's Fire Breath hits YOU for 900B heat damage.";
    fn row<'a>(v: &'a [Row], what: &str) -> &'a Row { v.iter().find(|r| format!("{:?}", r.cue).contains(what)).unwrap_or_else(|| panic!("no {what} in {v:#?}")) }
    fn list(l: &[Lesson]) -> Vec<Row> { rows(&l.iter().collect::<Vec<_>>()) }

    #[test] fn a_name_in_a_text_can_be_anybody() {
        let c = Cue::message("Grak leaps at Scout1's spot in 12 s!", &["Scout"]); assert_eq!(c, Cue::Message { text: "Grak leaps at \u{1}#'s spot in # s!".into() });
        let c = Cue::message("Grak leaps at Bob's spot in 12 s!", &["Bob", "Rak"]); let hear = |l: &str| c.heard(&parse_line(l, "Hero").unwrap()).map(|w| w.map(String::from));
        assert_eq!(hear("\\#FF0000Grak leaps at Hero's spot in 3 s!"), Some(Some("Hero".into()))); assert_eq!(hear("\\#FF0000Grak leaps at the wall!"), None); assert_eq!(hear("\\#FF0000Grak leaps at Hero's spot in 3 s! Run"), None);
        assert_eq!(Cue::message("It is over.", &[]).heard(&parse_line("\\#00FF00It is over.", "Hero").unwrap()), Some(None));
        assert_eq!((place("Pit [Heroic] 2"), place("Pit [Solo]")), ("Pit [Heroic]", "Pit [Solo]"));
    }
    #[test] fn a_message_and_what_follows_it() {
        let l: Vec<Lesson> = (0..4).map(|i| fight(1000 + i * 1000, &[(20 + i, WARN), (26 + i, BREATH), (70 - i, WARN), (76 - i, BREATH)])).collect(); let r = list(&l);
        let w = row(&r, "deep breath"); assert_eq!((w.label, w.times, w.fights), (Label::Exact, 8, 4)); assert_eq!(w.timing, Timing::After { lo: 6, hi: 6, then: Some(Cue::hit("Grak", "Fire Breath")) });
        assert_eq!(row(&r, "Fire Breath").timing, Timing::Told { by: w.cue.clone(), lo: 6, hi: 6 }); assert_eq!(words(&w.cue, None), "Get back");
        let say = |t: &str, then: Option<&Cue>| words(&Cue::message(t, &["Bob"]), then); assert_eq!(say("Grak stops to gather silk for a devastating shockwave!", None), "devastating shockwave"); assert_eq!(say("\u{2} prepares to unleash a barrage of attacks!", None), "barrage of attacks"); assert_eq!(say("No keepers left, means it's all mine!", None), "No keepers left");
        assert_eq!(say("The tail will soon destroy you! Prepare to duck under it!", None), "Prepare to duck under it"); assert_eq!(say("Grak stares at Bob!", Some(&Cue::hit("Grak", "Stare"))), "Stare"); assert_eq!(say("Grak stares hard at Bob, who is late", None), "Grak stares"); assert_eq!(say("Grak sinks its fangs into Bob!", None), "Grak sinks its fangs");
        assert_eq!(row(&list(&l[..1]), "deep breath").label, Label::Message, "two times are not enough");
    }
    #[test] fn a_trigger_stays_with_its_attack() {
        const SLAM: &str = "Grak's Slam hits YOU for 900B crushing damage."; let slam = Cue::hit("Grak", "Slam"); let breath = Cue::hit("Grak", "Fire Breath");
        // The breath always comes 11 seconds after the call, the slam after 4 to 8.
        let l: Vec<Lesson> = [4, 8, 6, 5, 7, 8].iter().enumerate().map(|(i, s)| fight(1000 + i as i64 * 1000, &[(20, WARN), (20 + s, SLAM), (31, BREATH)])).collect(); let r = list(&l); let w = row(&r, "deep breath");
        assert_eq!(w.timing, Timing::After { lo: 11, hi: 11, then: Some(breath.clone()) }); let own = Timing::After { lo: 5, hi: 8, then: Some(slam.clone()) };
        assert_eq!(w.about("slam", None), own, "by its words"); assert_eq!(w.about("Duck", Some(&Timing::After { lo: 6, hi: 6, then: Some(slam) })), own, "or by what it was about before");
        for (named, before) in [("Duck", None), ("Fire Breath", None), ("Duck", Some(&w.timing))] { assert_eq!(w.about(named, before), w.timing); }
    }
    #[test] fn no_time_is_made_up() {
        // It lands all the time, so of course it also lands soon after every message.
        let often: Vec<(i64, &str)> = (0..33).map(|i| (i * 3 + 1, "Grak's Claw hits YOU for 900B crushing damage.")).collect();
        let l: Vec<Lesson> = (0..5).map(|i| { let mut v = often.clone(); v.extend([(15 + i * 7, WARN), ([40, 90, 55, 98, 62][i as usize], WARN)]); fight(1000 + i * 1000, &v) }).collect();
        assert_eq!((row(&list(&l), "deep breath").label, row(&list(&l), "Claw").label), (Label::Message, Label::Nothing));
        let l: Vec<Lesson> = [[20, 41], [20, 70], [20, 29], [20, 84]].iter().enumerate().map(|(i, a)| fight(1000 + i as i64 * 1000, &a.map(|t| (t, BREATH)))).collect(); assert_eq!(row(&list(&l), "Fire Breath").label, Label::Nothing);
    }
    #[test] fn a_patch_changes_a_boss() {
        let every = |start: i64, n: i64| { let v: Vec<(i64, &str)> = (0..100 / n).map(|i| (5 + i * n, BREATH)).filter(|x| x.0 <= 100).collect(); fight(start, &v) };
        let old: Vec<Lesson> = (0..3).map(|i| every(1000 + i * 1000, 30)).collect(); assert_eq!(row(&list(&old), "Fire Breath").timing, Timing::Every { lo: 30, hi: 30 });
        let mut all = old.clone(); all.extend((0..2).map(|i| every(9000 + i * 1000, 15))); assert_eq!(row(&list(&all), "Fire Breath").timing, Timing::Every { lo: 15, hi: 15 });
    }
    #[test] fn what_any_boss_does() {
        let of = |who: &str, start: i64| { let mut t = Tracker::new("Hero"); t.feed(start - 5, "You have entered Pit."); for i in 0..=100 { t.feed(start + i, &format!("YOU hit {who} for 5B crushing damage.")); if i % 10 == 0 { t.feed(start + i, "Healer1's Balm heals Hero for 5 hit points."); }
            if i == 30 || i == 60 { t.feed(start + i, &format!("\\#FF00FF{who} prepares to throw rocks!")); } if i == 35 || i == 65 { t.feed(start + i, &format!("\\aNPC 7 {who}:{who}\\/a throws rocks!")); } if i == 50 { t.feed(start + i, &format!("\\aNPC 7 {who}:{who}\\/a says, \"Ha!\"")); } } Lesson::of(&t.tick(start + 999).unwrap()).unwrap() };
        let l: Vec<Lesson> = ["Grak", "Big Bad Bob", "Zed of the Deep"].iter().enumerate().map(|(i, w)| of(w, 1000 + i as i64 * 1000)).collect(); let r = general(&l.iter().collect::<Vec<_>>()); assert!(general(&l[..2].iter().collect::<Vec<_>>()).is_empty(), "two are not many");
        let rocks = row(&r, "prepares"); assert_eq!((rocks.times, &rocks.timing), (6, &Timing::After { lo: 5, hi: 5, then: Some(Cue::says("\u{2}", "throws rocks!", &[])) })); assert!(!r.iter().any(|r| format!("{r:?}").contains("Ha!")), "talk");
        let mut w = Watch::new("Hero", vec![want(rocks.cue.clone(), rocks.timing.clone())]); assert_eq!(hear(&mut w, 100, "\\#FF00FFSome Other One prepares to throw rocks!").0[0].due, Some((105, 105))); assert_eq!(hear(&mut w, 105, "\\aNPC 9 Some Other One:Some Other One\\/a throws rocks!").1, [0]);
    }
    #[test] fn a_death_that_a_message_warned_of() {
        let l: Vec<Lesson> = [13, 18, 15].iter().enumerate().map(|(i, d)| fight(1000 + i as i64 * 1000, &[(30, WARN), (30 + d, "Grak has killed you."), (30 + d, "\\#FF0000You die, failing to run!")])).collect(); let r = list(&l);
        assert_eq!((&row(&r, "deep breath").timing, row(&r, "deep breath").died), (&Timing::After { lo: 13, hi: 18, then: None }, 3)); assert!(!r.iter().any(|r| format!("{:?}", r.cue).contains("failing")), "that is no warning");
    }
    #[test] fn solo_and_heroic_stay_apart_and_small_fights_teach_nothing() {
        assert_eq!(fight(1000, &[]).place, "Pit [Heroic]"); let mut t = Tracker::new("Hero"); for i in 0..9 { t.feed(1000 + i, "YOU hit a rat for 5 crushing damage."); } assert!(Lesson::of(&t.tick(2000).unwrap()).is_none());
    }

    fn want(cue: Cue, timing: Timing) -> Want { Want { cue, timing, count: true, anybody: false } }
    fn hear(w: &mut Watch, t: i64, l: &str) -> (Vec<Call>, Vec<usize>) { w.hear(t, &parse_line(l, "Hero").unwrap()) }
    #[test] fn warns_in_time() {
        let breath = Cue::hit("Grak", "Fire Breath"); let warn = Cue::message("Grak draws a deep breath! Get back!", &[]);
        let mut w = Watch::new("Hero", vec![want(warn.clone(), Timing::After { lo: 6, hi: 7, then: Some(breath.clone()) }), want(warn.clone(), Timing::After { lo: 13, hi: 18, then: None }), Want { count: false, ..want(breath.clone(), Timing::Told { by: warn, lo: 6, hi: 6 }) }]);
        let due = |c: &[Call]| c.iter().map(|c| c.due).collect::<Vec<_>>();
        let (c, _) = hear(&mut w, 100, WARN); assert_eq!(due(&c), [Some((106, 107)), Some((113, 118)), None]); assert!(hear(&mut w, 101, WARN).0.is_empty(), "the same one again");
        assert_eq!(hear(&mut w, 106, BREATH), (vec![], vec![0, 2]), "it landed"); assert_eq!(hear(&mut w, 115, "Grak has killed you.").1, [0, 1, 2]); assert_eq!(hear(&mut w, 140, WARN).0.len(), 3);
    }
    #[test] fn warns_only_about_yourself() {
        let c = Cue::message("Grak leaps at Bob's spot!", &["Bob"]); let mut w = Watch::new("Hero", vec![want(c.clone(), Timing::Unknown), Want { anybody: true, ..want(c, Timing::Unknown) }]);
        let who = |c: Vec<Call>| c.into_iter().map(|c| (c.want, c.who.unwrap())).collect::<Vec<_>>();
        assert_eq!(who(hear(&mut w, 100, "\\#FF0000Grak leaps at Bob's spot!").0), [(1, "Bob".to_string())]); assert_eq!(who(hear(&mut w, 110, "\\#FF0000Grak leaps at Hero's spot!").0), [(0, "Hero".to_string()), (1, "Hero".into())]);
    }
    #[test] fn warns_before_it_comes_again() {
        let mut w = Watch::new("Hero", vec![want(Cue::hit("Grak", "Fire Breath"), Timing::Every { lo: 30, hi: 34 })]); assert!(w.tick(90).is_empty());
        assert_eq!(hear(&mut w, 100, BREATH), (vec![], vec![0]), "too late to warn of this one"); assert!(w.tick(124).is_empty()); let c = w.tick(125); assert_eq!((c.len(), c[0].due), (1, Some((130, 134)))); assert!(w.tick(126).is_empty(), "once");
        assert_eq!(hear(&mut w, 131, BREATH).1, [0], "there it is"); w.over(); assert!(w.tick(156).is_empty(), "the fight is over");
        hear(&mut w, 200, BREATH); assert!(w.tick(300).is_empty(), "far too late");
    }
}
