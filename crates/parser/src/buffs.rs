//! What people cast on each other, as far as the log shows it: a line that names the spell, a save from death, somebody who says so in the group with the time,
//! or what the buff does while it runs: "Tank1's Unholy Horses hits a rat". Then nobody writes when it was cast, only that it works.
//! Which spells there are, whose they are and how long they last comes from the spell table. No spell is built in here.
use crate::{debuffs::Weakened, line::{parse_line, source, Event}, spells::{Spell, Spells}};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

/// Seconds. Shorter ones are over before anybody looks, and what lasts for hours needs no timer.
pub(crate) const LASTS: std::ops::RangeInclusive<f32> = 5.0..=600.0;
/// The end of the old one is written a few seconds after the new one began.
pub const RENEWED: i64 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum How { Start, End, /** It has just kept somebody alive. */ Save, /** Somebody says in the group or raid that they cast it. */ Call, /** It does something, and did not a moment ago. */ Work,
    /// It weakens an enemy, which is then who it is `on`. Only while the game runs, never saved: older versions do not know it, and the hits are in the fight anyway.
    Weaken }
/// Something cast on one of us. The words of the line are not kept.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Buff { pub at: i64, pub spell: Arc<str>, pub how: How,
    /// None: the whole group.
    #[serde(default, skip_serializing_if = "Option::is_none")] pub on: Option<Arc<str>>, #[serde(default, skip_serializing_if = "Option::is_none")] pub by: Option<Arc<str>>,
    /// What a call says how long it lasts. And of `Work`, for how long it was seen to do something.
    #[serde(default, skip_serializing_if = "Option::is_none")] pub secs: Option<i64> }

/// Who said it, where, and what. Also for what one writes oneself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel { Group, Raid, Guild, Other }
pub fn chat<'a>(s: &'a str, me: &'a str) -> Option<(&'a str, Channel, &'a str)> {
    let (head, said) = s.split_once(", \"")?; let said = said.strip_suffix('"').unwrap_or(said);
    let (who, verb) = if let Some(r) = head.strip_prefix("\\aPC ") { let (link, verb) = r.split_once("\\/a ")?; let n = link.split_once(' ')?.1.split_once(':')?.0; (n.strip_prefix("Mercenary ").unwrap_or(n), verb) } else { (me, head.strip_prefix("You ")?) };
    if !verb.starts_with("say") && !verb.starts_with("tell") { return None; }
    Some((who, if verb.contains(" to the group") { Channel::Group } else if verb.contains(" to the raid") { Channel::Raid } else if verb.contains(" to the guild") || verb.contains(" to the officers") { Channel::Guild } else { Channel::Other }, said))
}

/// "saves for 3 min 30 sec" -> 210. The last time in it, because that is where people write it.
pub fn secs_in(text: &str) -> Option<i64> {
    let t = text.to_lowercase(); let mut v: Vec<(i64, bool, usize, usize)> = vec![]; let b = t.as_bytes(); let mut i = 0;
    while i < b.len() {
        if !b[i].is_ascii_digit() { i += 1; continue; }
        let from = i; while i < b.len() && b[i].is_ascii_digit() { i += 1; } let n: i64 = t[from..i].parse().unwrap_or(0); let glued = from > 0 && (b[from - 1].is_ascii_alphanumeric() || matches!(b[from - 1], b'.' | b','));
        let mut j = i; while j < b.len() && b[j] == b' ' { j += 1; } let k = j + t[j..].find(|c: char| !c.is_alphabetic()).unwrap_or(t.len() - j);
        let min = match &t[j..k] { "s" | "sec" | "secs" | "second" | "seconds" => false, "m" | "min" | "mins" | "minute" | "minutes" => true, _ => continue };
        if !glued && (1..=3600).contains(&n) { v.push((n, min, from, k)); } i = k;
    }
    let (n, min, from, _) = v.pop()?; let more = v.pop().filter(|x| !min && x.1 && from - x.3 <= 5).map_or(0, |x| x.0 * 60); Some(if min { n * 60 } else { n } + more).filter(|s| *s <= 3600)
}

/// The helpful spells of the table, ready to be found in a line.
#[derive(Debug, Clone, Default)]
pub struct Book { by_word: HashMap<String, Vec<Arc<str>>>, calls: Vec<(String, Arc<str>)>,
    /// Those that end long before they can be cast again, by their first word. A buff that always runs needs no timer.
    works: HashMap<String, Vec<Works>>, /** Those of them that are on nobody but who casts them. */ alone: HashSet<Arc<str>>, runs: HashMap<Whose, Runs> }
/// A buff that runs. One that people cast on themselves runs for each of them on its own.
type Whose = (Arc<str>, Option<Arc<str>>);
#[derive(Debug, Clone)]
struct Works { spell: Arc<str>, secs: i64, /** A companion that is there for a while, as the log calls it: "shadow". */ called: Option<Arc<str>>, /** Nobody can cast it again sooner. */ again: i64, /** On one person. */ one: bool, /** On nobody but who casts it. */ own: bool }
/// A buff that was seen to work: since when, and the last time. `told`: the game writes when it begins, which is better.
#[derive(Debug, Clone, Copy)]
struct Runs { start: i64, last: i64, told: bool }
/// Only those that cannot be cast again for this long.
pub(crate) const RARE: f32 = 30.0;
/// The game lets nobody bring that time below half. A little less, for the way seconds are counted.
pub(crate) const SOONEST: f32 = 0.45;
/// So many seconds without a sign of it, and what comes after is the next one, if it can be.
const QUIET: i64 = 6;
fn words(s: &str) -> impl Iterator<Item = &str> { s.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()) }
impl Book {
    pub fn new(spells: &Spells) -> Book {
        let mut b = Book::default();
        for (name, s) in spells.all() {
            let Some(helps) = s.helps else { continue }; let n: Arc<str> = name.as_str().into();
            // A short single word is also an ordinary one: "chaos", "encore".
            if name.contains(' ') && name.len() >= 9 || name.len() >= 8 { b.calls.push((name.to_lowercase(), n.clone())); }
            // The table knows no class of what comes with points spent (Crusader's Faith, Divine Waters). `rows` finds whose it is.
            if LASTS.contains(&s.duration) && s.recast >= RARE && s.recast > s.duration { b.works.entry(name.split(' ').next().unwrap_or(name).into()).or_default().push(Works { spell: n.clone(), secs: s.duration.round() as i64, called: None, again: (s.recast * SOONEST) as i64, one: helps == 'o', own: helps == 's' }); }
            if helps != 's' && !s.classes.is_empty() && LASTS.contains(&s.duration) { let mut w: Vec<&str> = words(name).filter(|w| w.len() >= 5).collect(); w.sort_unstable(); w.dedup(); for w in w { b.by_word.entry(w.into()).or_default().push(n.clone()); } }
        }
        // "Bob's shadow hits a rat": the small letters say that it is a companion, and not a spell.
        for (called, name, s) in spells.pets() { b.works.entry(called.split(' ').next().unwrap_or(called).into()).or_default().push(Works { spell: name.into(), secs: s.duration.round() as i64, called: Some(called.into()), again: (s.recast * SOONEST) as i64, one: false, own: true }); }
        b.alone = b.works.values().flatten().filter(|w| w.own).map(|w| w.spell.clone()).collect();
        b.calls.sort_by_key(|c| (std::cmp::Reverse(c.0.len()), c.0.clone())); b
    }
    /// "Tank1's Unholy Horses XIII hits a rat" -> the spell and Tank1. The name of a spell goes on with a verb in small letters, so "Chaos Essence" is not "Chaos".
    fn worked<'a>(&self, s: &'a str, me: &'a str) -> Option<(&Works, &'a str)> {
        if s.starts_with('\\') || s.contains('"') { return None; } let x = source(s, me); let a = x.ability?; let first = &a[..a.find(' ')?];
        let goes_on = |r: &str| { let r = r.strip_prefix(' ').and_then(|x| x.split_once(' ')).filter(|x| !x.0.is_empty() && x.0.bytes().all(|c| b"IVXL".contains(&c))).map_or(r, |x| &r[1 + x.0.len()..]); r.starts_with("'s ") || r.strip_prefix(' ').is_some_and(|x| x.starts_with(char::is_lowercase)) };
        self.works.get(first)?.iter().filter(|w| match &w.called { Some(c) => a.strip_prefix(&**c).is_some_and(|r| !r.starts_with("'s ") && goes_on(r)), None => a.strip_prefix(&*w.spell).is_some_and(goes_on) }).max_by_key(|w| w.spell.len()).map(|w| (w, x.name))
    }
    fn whose(&self, spell: &Arc<str>, by: Option<&str>) -> Whose { (spell.clone(), by.filter(|_| self.alone.contains(spell)).map(Arc::from)) }
    /// Like `read`, and it remembers what runs, so that it can tell when a buff begins to work. Then also for how long one has worked that did before.
    pub fn hear(&mut self, at: i64, s: &str, e: Option<&Event>, me: &str, ours: &dyn Fn(&str) -> bool) -> (Option<Buff>, Option<(Whose, i64)>) {
        if let Some(b) = self.read(at, s, me, ours) {
            if matches!(b.how, How::Start | How::Call) && !self.works.is_empty() { let k = self.whose(&b.spell, b.by.as_deref().or(b.on.as_deref())); let told = b.how == How::Start || self.runs.get(&k).is_some_and(|r| r.told); self.runs.insert(k, Runs { start: at, last: at, told }); } return (Some(b), None);
        }
        let Some((w, by)) = self.worked(s, me).filter(|x| ours(x.1)) else { return (None, None) }; let w = w.clone(); let k: Whose = (w.spell.clone(), w.own.then(|| by.into()));
        let old = self.runs.get(&k).copied(); if old.is_some_and(|r| r.told) { return (None, None); }
        // A ward does nothing while nobody is hit, so a silence alone is not its end.
        if let Some(r) = old.filter(|r| at - r.last <= w.secs && (at - r.last < QUIET || at - r.start < w.again)) { self.runs.insert(k.clone(), Runs { last: at, ..r }); return (None, Some((k, at - r.start))); }
        let on = match e { _ if w.own => Some(Arc::from(by)), Some(Event::Heal { dst, .. } | Event::Ward { dst, .. }) if w.one && ours(dst) => Some(Arc::from(*dst)), _ => None };
        self.runs.insert(k, Runs { start: at, last: at, told: false }); (Some(Buff { at, spell: w.spell, how: How::Work, on, by: Some(by.into()), secs: None }), None)
    }
    pub fn is_empty(&self) -> bool { self.calls.is_empty() }
    /// The spell that somebody's own words name, if they name one.
    pub fn named(&self, text: &str) -> Option<&str> { let low = text.to_lowercase(); self.calls.iter().find(|c| low.contains(&c.0)).map(|c| &*c.1) }
    /// `ours`: whether that is the name of one of us.
    pub fn read(&self, at: i64, s: &str, me: &str, ours: &dyn Fn(&str) -> bool) -> Option<Buff> {
        if let Some((who, ch, said)) = chat(s, me) {
            if !matches!(ch, Channel::Group | Channel::Raid) { return None; } let secs = secs_in(said)?; let low = said.to_lowercase();
            let spell = self.calls.iter().find(|c| low.contains(&c.0))?.1.clone(); return Some(Buff { at, spell, how: How::Call, on: None, by: Some(who.into()), secs: Some(secs) });
        }
        if s.starts_with('\\') || !s.ends_with(['.', '!']) || s.contains(['"', '\\', '(', ':']) { return None; } let line = s.trim_end_matches(['.', '!']);
        let name = |n: &str| -> Option<Arc<str>> { if matches!(n, "You" | "YOU" | "you" | "Your" | "your") { Some(me.into()) } else { ours(n).then(|| n.into()) } };
        // "Healer1 protects your life with Aid!", "Tank1 is protected from death by Aid!"
        if let Some((a, x)) = line.split_once(" protects your life with ") { return Some(Buff { at, spell: x.into(), how: How::Save, on: Some(me.into()), by: Some(a.into()), secs: None }); }
        if let Some((a, x)) = line.split_once(" is protected from death by ").or_else(|| line.split_once(" are protected from death by ")) { return Some(Buff { at, spell: x.into(), how: How::Save, on: Some(name(a).unwrap_or_else(|| a.into())), by: None, secs: None }); }
        // It is named at the end: "protected by Healer1's Loudest Hymn!". By its whole name, or by the one word that no other helpful spell has: "You feel inspired by the Jester."
        // Or the other way round: "The Jester inspires Tank1."
        let find = |t: &str| -> Option<(Arc<str>, bool)> { words(t).filter(|w| w.len() >= 5 && w.starts_with(char::is_uppercase)).find_map(|w| { let v = self.by_word.get(w)?; v.iter().filter(|n| t.ends_with(&***n)).max_by_key(|n| n.len()).map(|n| (n.clone(), true)).or_else(|| (v.len() == 1 && !ours(w) && t.ends_with(w)).then(|| (v[0].clone(), false))) }) };
        let (spell, whole) = line.rsplit_once(" by ").and_then(|x| find(x.1)).or_else(|| { let mut w = line.strip_prefix("The ")?.split(' '); let (a, _, c, d) = (w.next()?, w.next()?, w.next()?, w.next()); (d.is_none() && name(c).is_some()).then(|| find(a)).flatten() })?;
        if parse_line(s, me).is_some() { return None; }
        let make = |how, on, by| Some(Buff { at, spell: spell.clone(), how, on, by, secs: None });
        let by = whole.then(|| line.strip_suffix(&*spell).and_then(|x| x.strip_suffix("'s ")).and_then(|x| x.rsplit_once(" by ")).map(|x| Arc::from(x.1))).flatten();
        let end = [" no longer ", " fades", " wears off", " expires", " dissipates", " subsides"].iter().any(|e| s.contains(e));
        // Of the group there is a line for everybody. Yours is enough, but its end is written only with the names of others.
        if let Some((a, _)) = s.split_once(" group ") { return if end { make(How::End, None, by) } else if matches!(a, "Your" | "your") { make(How::Start, None, by) } else { None }; }
        let on = s.split_once(' ').and_then(|x| name(x.0)).or_else(|| [" is ", " feels ", " looks "].iter().find_map(|v| name(s.split_once(v)?.0))).or_else(|| line.split(' ').skip(1).find_map(name))?;
        make(if end { How::End } else { How::Start }, Some(on), by)
    }
}

/// A buff with what the fight it was seen in knows: the class of who cast it, and whose log it is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cast { pub buff: Buff, #[serde(default)] pub class: String, pub me: Arc<str> }
/// One spell of the Class pages, learned from the fights.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BuffRow { pub spell: String, pub class: String, pub icon: Option<(i32, i32)>, pub saves: usize, pub calls: usize, pub on_me: usize, pub on_group: usize, pub on_others: usize,
    /// How often it was only seen by what it does.
    pub works: usize,
    /// How long it lasts, and until it can be cast again. 0: not known.
    pub secs: i64, pub again: i64,
    /// Whether `secs` was seen often enough. If not, it is what the table says, or longer if it was seen to last longer.
    pub sure: bool,
    /// The game also writes when it ends.
    pub ends: bool,
    /// One person, the group, or the one who casts it. p: a companion for a while. e: it weakens an enemy, and `does` says how.
    pub helps: char, pub does: String,
    /// Who cast it, as far as that is known. The latest first.
    pub by: Vec<String>, pub last: i64 }
/// How long it lasts, from how long it was seen to work each time, and whether that is sure. None if that is no buff with an end: over at once, or it goes on and on.
fn worked(mut v: Vec<i64>, table: i64) -> Option<(i64, bool)> {
    v.sort_unstable(); let (half, most, longest) = (*v.get(v.len() / 2)?, *v.get(v.len() * 3 / 4)?, *v.last()?);
    // A fight that ends or nobody to help cuts it short, by any length. The real one is the length that comes again and again. What people have learned makes many longer than the table says.
    let (n, long) = v.iter().filter(|x| **x * 2 >= table).map(|x| (v.iter().filter(|y| (**y - x).abs() <= 1).count(), *x)).max().unwrap_or((0, 0)); let clear = n >= 5 && n * 6 >= v.len();
    // Seen once or twice it is shown too, if it lasted long enough to be a buff at all.
    let few = v.len() < 3; if if few { longest < *LASTS.start() as i64 } else { half < 3 } { return None; }
    let on_and_on = |x: i64| x * 5 > table * 8; if on_and_on(if few { longest } else { most }) && !(clear && long < table * 3) { return None; }
    // After a few times the longest is the best guess. After many without a length of its own it is two casts in one, and the table knows better.
    Some(if clear || n >= 5 { (long, true) } else if v.len() >= 5 { (table, false) } else { (v.iter().rev().find(|x| !on_and_on(**x)).map_or(table, |x| table.max(*x)), false) })
}
/// Whose a spell is that the table gives to no class: of the one class that nearly always casts it, or of two that were both seen to do so often enough. Otherwise everybody can have it.
fn owners(votes: &BTreeMap<&str, usize>) -> Vec<String> {
    let all: usize = votes.values().sum(); let mut v: Vec<_> = votes.iter().map(|x| (*x.1, *x.0)).collect(); v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(b.1)));
    match v[..] { [(n, c), ..] if n * 10 >= all * 9 => vec![c.into()], [(n, a), (m, b), ..] if (n + m) * 10 >= all * 9 && m >= 5 && m * 10 >= all => vec![a.into(), b.into()], _ => vec![String::new()] }
}
fn middle(mut v: Vec<i64>) -> Option<i64> { v.sort_unstable(); v.get(v.len() / 2).copied() }
pub fn rows<'a>(seen: impl Iterator<Item = &'a Cast>, spells: &Spells) -> Vec<BuffRow> {
    let mut by: BTreeMap<&str, Vec<&Cast>> = BTreeMap::new(); for x in seen { by.entry(&x.buff.spell).or_default().push(x); }
    let mut out: Vec<BuffRow> = by.into_iter().flat_map(|(name, mut v)| (|| {
        if v.iter().any(|x| x.buff.how != How::Work) { v.retain(|x| x.buff.how != How::Work); } v.sort_by_key(|x| x.buff.at); let s = spells.get(name).cloned(); let pet = s.as_ref().is_some_and(|s| s.helps.is_none()); let s = s.unwrap_or(Spell { icon: -1, backdrop: -1, duration: 0.0, recast: 0.0, classes: vec![], helps: Some('o'), weakens: None });
        let by_work = if v[0].buff.how == How::Work { Some(worked(v.iter().map(|x| x.buff.secs.unwrap_or(0)).collect(), s.duration.round() as i64)?) } else { None };
        let (mut gaps, mut start) = (vec![], None); let mut told: Vec<(&Buff, bool)> = vec![];
        for x in &v { let b = &x.buff; let told = &mut told; let mine = b.on.as_ref().is_some_and(|o| *o == x.me); match b.how { How::End => if let Some(t) = start { if (RENEWED..=600).contains(&(b.at - t)) { gaps.push(b.at - t); start = None; } }, How::Start => { start = Some(b.at); told.push((b, mine)); } _ => told.push((b, mine)) } }
        told.dedup_by(|a, b| a.0.how == b.0.how && a.0.on == b.0.on && a.0.by == b.0.by && a.0.at - b.0.at <= 3); let last = told.last()?.0.at;
        // The class that owns the spell. Of several, or of one that every class can have, the class of who cast it.
        let mut votes: BTreeMap<&str, usize> = BTreeMap::new(); for c in v.iter().map(|x| &x.class) { if !c.is_empty() && (s.classes.is_empty() || s.classes.contains(c)) { *votes.entry(c).or_default() += 1; } }
        let by_all = s.classes.is_empty() && by_work.is_some(); let classes = if by_all { owners(&votes) } else { vec![if s.classes.len() == 1 { s.classes[0].clone() } else { votes.iter().max_by_key(|x| x.1).map(|x| x.0.to_string()).or(s.classes.first().cloned()).unwrap_or_default() }] };
        let count = |f: &dyn Fn(&Buff, bool) -> bool| told.iter().filter(|b| f(b.0, b.1)).count(); let ends = gaps.len() >= 3;
        let said = by_work.map(|x| x.0).or_else(|| middle(told.iter().filter_map(|b| b.0.secs).collect()));
        let secs = middle(gaps).filter(|_| ends).or(said).unwrap_or(s.duration.round() as i64);
        Some(classes.into_iter().map(|class| {
        // A buff of the group that everybody can have is named with everybody it works for. So nobody knows who cast it.
        let mut who: Vec<String> = vec![]; if !(by_all && class.is_empty() && s.helps != Some('s') && !pet) { for x in v.iter().rev().filter(|x| !by_all || class.is_empty() || x.class == class) { if let Some(x) = &x.buff.by { if !who.iter().any(|w| **w == **x) { who.push(x.to_string()); } } } } who.truncate(6);
        BuffRow { spell: name.into(), icon: (s.icon >= 0).then_some((s.icon, s.backdrop)), saves: count(&|b, _| b.how == How::Save), calls: count(&|b, _| b.how == How::Call), works: if by_all && !class.is_empty() { v.iter().filter(|x| x.class == class).count() } else { count(&|b, _| b.how == How::Work) }, on_me: count(&|b, mine| !matches!(b.how, How::Call | How::Work) && mine), on_group: count(&|b, _| b.how == How::Start && b.on.is_none()), on_others: count(&|b, mine| !matches!(b.how, How::Call | How::Work) && b.on.is_some() && !mine),
            class, secs, sure: by_work.is_none_or(|x| x.1), again: s.recast.round() as i64, ends, helps: if pet { 'p' } else { s.helps.unwrap_or('o') }, does: String::new(), by: who, last } }).collect::<Vec<_>>())
    })().unwrap_or_default()).collect();
    sort(&mut out); out
}
fn sort(out: &mut [BuffRow]) {
    out.sort_by(|a, b| a.class.cmp(&b.class).then((b.saves + b.calls + b.on_me + b.on_group + b.on_others + b.works).cmp(&(a.saves + a.calls + a.on_me + a.on_group + a.on_others + a.works))).then(a.spell.cmp(&b.spell)));
}
/// What weakens enemies, one row for each class that was seen to do it. How long it lasts is what the table says.
pub fn debuff_rows<'a>(seen: impl Iterator<Item = &'a Weakened>, spells: &Spells) -> Vec<BuffRow> {
    let mut by: BTreeMap<&str, Vec<&Weakened>> = BTreeMap::new(); for x in seen { by.entry(&x.spell).or_default().push(x); }
    let mut out = vec![];
    for (name, mut v) in by {
        let Some((s, w)) = spells.get(name).and_then(|s| Some((s, s.weakens.as_ref()?))) else { continue }; v.sort_by_key(|x| std::cmp::Reverse(x.last));
        // The table says whose it is. If it names several, or none, it is with those who cast it.
        let of = |x: &Weakened| match &s.classes[..] { [c] => Some(c.clone()), [] => Some(x.class.clone()), all => all.contains(&x.class).then(|| x.class.clone()) };
        let mut votes: BTreeMap<&str, usize> = BTreeMap::new(); for x in v.iter().filter(|x| !x.class.is_empty()) { *votes.entry(&x.class).or_default() += x.times; }
        let known = if s.classes.is_empty() { owners(&votes) } else { let mut k: Vec<String> = v.iter().filter_map(|x| of(x)).collect(); k.sort(); k.dedup(); k };
        for class in known {
            let mine: Vec<_> = v.iter().filter(|x| class.is_empty() || of(x).as_ref() == Some(&class)).collect(); if mine.is_empty() { continue; } let mut who: Vec<String> = vec![]; for x in &mine { if !who.contains(&x.by) && who.len() < 6 { who.push(x.by.clone()); } }
            out.push(BuffRow { spell: name.into(), class, icon: (s.icon >= 0).then_some((s.icon, s.backdrop)), saves: 0, calls: 0, on_me: 0, on_group: 0, on_others: 0, works: mine.iter().map(|x| x.times).sum(), secs: w.secs.round() as i64, again: w.again.round() as i64, sure: true, ends: false, helps: 'e', does: w.does.clone(), by: who, last: mine[0].last });
        }
    }
    sort(&mut out); out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn spells() -> Spells { Spells::load("Aid of Grom\t1\t2\t200\t600\tinquisitor\to\nLoudest Hymn\t1\t2\t300\t15\tdirge\tg\nJoker's Hat\t1\t2\t300\t30\ttroubador\to\nBladedance\t1\t2\t300\t600\t\ts\nTrue Belief\t1\t2\t160\t120\t\tg\nChaos\t1\t2\t300\t90\tberserker\tg\nLoud Noise\t1\t2\t300\t90\tfury\t\n") }
    fn read(s: &str) -> Option<(String, How, Option<String>, Option<String>, Option<i64>)> { Book::new(&spells()).read(100, s, "Hero", &|n| matches!(n, "Tank1" | "Big Bob")).map(|b| (b.spell.to_string(), b.how, b.on.map(|x| x.to_string()), b.by.map(|x| x.to_string()), b.secs)) }
    fn is(spell: &str, how: How, on: Option<&str>, by: Option<&str>, secs: Option<i64>) -> Option<(String, How, Option<String>, Option<String>, Option<i64>)> { Some((spell.into(), how, on.map(Into::into), by.map(Into::into), secs)) }
    #[test] fn times_in_a_call() {
        for (t, n) in [("parry 23 sec", Some(23)), ("1min for all", Some(60)), ("one save for 3 min 30 sec ", Some(210)), ("4.3 more fervor 35 sec", Some(35)), ("8.7 ferv  60 sec", Some(60)), ("100% parry for 20 second", Some(20)), ("curing Hero!", None), ("4 secrets", None), ("in 10 get ready", None)] { assert_eq!(secs_in(t), n, "{t}"); }
    }
    #[test] fn who_says_what_where() {
        assert_eq!(chat("\\aPC -1 Tank1:Tank1\\/a says to the group, \"Hi, \"you\"\"", "Hero"), Some(("Tank1", Channel::Group, "Hi, \"you\""))); assert_eq!(chat("You say to the raid party, \"Go\"", "Hero"), Some(("Hero", Channel::Raid, "Go")));
        assert_eq!(chat("\\aPC 3 Mercenary Big Bob:Mercenary Big Bob\\/a tells General (3), \"x\"", "Hero"), Some(("Big Bob", Channel::Other, "x"))); assert_eq!(chat("\\aNPC 3 Grak:Grak\\/a says, \"x\"", "Hero"), None); assert_eq!(chat("You hit a rat.", "Hero"), None);
    }
    #[test] fn buffs_the_game_writes_about() {
        assert_eq!(read("Tank1 is protected from death by Aid of Grom!"), is("Aid of Grom", How::Save, Some("Tank1"), None, None)); assert_eq!(read("Big Bob protects your life with Aid of Grom!"), is("Aid of Grom", How::Save, Some("Hero"), Some("Big Bob"), None));
        assert_eq!(read("Your group is protected by Big Bob's Loudest Hymn!"), is("Loudest Hymn", How::Start, None, Some("Big Bob"), None)); assert_eq!(read("Tank1's group is protected by a Loudest Hymn!"), None); assert_eq!(read("Tank1's group is no longer protected by a Loudest Hymn."), is("Loudest Hymn", How::End, None, None, None));
        assert_eq!(read("You feel inspired by the Joker."), is("Joker's Hat", How::Start, Some("Hero"), None, None)); assert_eq!(read("The Joker inspires Tank1."), is("Joker's Hat", How::Start, Some("Tank1"), None, None)); assert_eq!(read("Tank1 begins to play the song of the Joker."), None);
        assert_eq!(read("Tank1's Loudest Hymn hits a rat for 5 mental damage."), None); assert_eq!(read("Somebody is Loudest."), None);
    }
    #[test] fn buffs_somebody_calls() {
        let c = |t: &str| read(&format!("\\aPC -1 Tank1:Tank1\\/a says to the group, \"{t}\"")); assert_eq!(c("bladedance ae prevent 32 sec"), is("Bladedance", How::Call, None, Some("Tank1"), Some(32)));
        assert_eq!(c("bladedance now"), None); assert_eq!(c("total chaos for 20 min"), None, "an ordinary word"); assert_eq!(read("\\aPC -1 Tank1:Tank1\\/a says to the guild, \"bladedance 32 sec\""), None);
    }
    fn horses() -> Book { Book::new(&Spells::load("Unholy Horses\t1\t2\t190\t116\tshadowknight\tg\nBig Ward\t1\t2\t300\t100\tmystic\to\nChaos\t1\t2\t300\t90\tberserker\tg\nBreeze\t1\t2\t60\t2\tcoercer\tg\nRed Rage\t1\t2\t280\t120\tberserker\ts\nTrue Belief\t1\t2\t160\t120\t\tg\n")) }
    #[test] fn a_buff_that_only_shows_by_what_it_does() {
        let mut b = horses(); let mut h = |t: i64, s: &str| { let (n, w) = b.hear(t, s, parse_line(s, "Hero").as_ref(), "Hero", &|n| matches!(n, "Tank1" | "Hero")); (n.map(|b| (b.spell.to_string(), b.how, b.on.map(|x| x.to_string()), b.by.map(|x| x.to_string()))), w.map(|w| w.1)) };
        let new = |spell: &str, on: Option<&str>, by: &str| (Some((spell.to_string(), How::Work, on.map(String::from), Some(by.to_string()))), None);
        assert_eq!(h(100, "Tank1's Unholy Horses XIII hits a rat for 5 crushing damage."), new("Unholy Horses", None, "Tank1")); assert_eq!(h(105, "Tank1's Unholy Horses's Hooves hits a rat for 5 disease damage."), (None, Some(5)));
        assert_eq!(h(120, "Tank1's Unholy Horses hits a rat for 5 crushing damage."), (None, Some(20)), "nobody can cast it again so soon"); assert_eq!(h(160, "Tank1's Unholy Horses multi attacks a rat for 5 crushing damage."), new("Unholy Horses", None, "Tank1"));
        assert_eq!(h(200, "YOUR Big Ward absorbs 5 points of damage from being done to Tank1. (9 points remaining)"), new("Big Ward", Some("Tank1"), "Hero")); assert_eq!(h(225, "YOUR Big Ward regenerates 5 points of absorption."), (None, Some(25)), "it was only quiet");
        for s in ["Tank1's Chaos Essence hits a rat for 5 heat damage.", "Tank1's Breeze refreshes Hero for 5 mana points.", "Grak's Unholy Horses hits Tank1 for 5 crushing damage.", "a rat hits Tank1's Unholy Horses for 5 crushing damage.", "\\aPC -1 Tank1:Tank1\\/a says to the group, \"Tank1's Unholy Horses hits a rat\""] { assert_eq!(h(900, s), (None, None), "{s}"); }
    }
    #[test] fn what_people_cast_on_themselves_runs_for_each_of_them() {
        let mut b = horses(); let mut h = |t: i64, s: &str| { let (n, w) = b.hear(t, s, parse_line(s, "Hero").as_ref(), "Hero", &|n| matches!(n, "Tank1" | "Tank2" | "Hero")); (n.map(|b| (b.how, b.on.map(|x| x.to_string()), b.by.map(|x| x.to_string()))), w.map(|((s, who), n)| (s.to_string(), who.map(|x| x.to_string()), n))) };
        let new = |n: &str| (Some((How::Work, Some(n.to_string()), Some(n.to_string()))), None); let on = |n: &str, t| (None, Some(("Red Rage".to_string(), Some(n.to_string()), t)));
        assert_eq!(h(100, "Tank1's Red Rage heals Tank1 for 5 hit points."), new("Tank1")); assert_eq!(h(110, "Tank2's Red Rage heals Tank2 for 5 hit points."), new("Tank2"), "the same buff of somebody else");
        assert_eq!(h(112, "Tank1's Red Rage heals Tank1 for 5 hit points."), on("Tank1", 12)); assert_eq!(h(115, "Tank2's Red Rage IV heals Tank2 for 5 hit points."), on("Tank2", 5)); assert_eq!(h(120, "YOUR Red Rage heals YOU for 5 hit points."), new("Hero"));
        assert_eq!(h(130, "Tank1's True Belief heals Hero for 5 hit points.").0, Some((How::Work, None, Some("Tank1".into()))), "the table knows no class of it"); assert_eq!(h(140, "Hero's True Belief heals Hero for 5 hit points.").1, Some(("True Belief".into(), None, 10)), "one for the group");
    }
    #[test] fn a_companion_that_is_called_for_a_while() {
        let s = Spells::load("Shadow\t1\t2\t300\t120\t\t\nUndead Horde\t1\t2\t120\t600\tnecromancer\t\nOld Friend\t1\t2\t36000\t5\tconjuror\t\n"); let mut b = Book::new(&s);
        let mut h = |t: i64, l: &str| { let (n, w) = b.hear(t, l, parse_line(l, "Hero").as_ref(), "Hero", &|n| matches!(n, "Bob" | "Hero")); (n.map(|b| (b.spell.to_string(), b.how, b.on.unwrap().to_string())), w.map(|w| w.1)) }; let new = |s: &str, n: &str| (Some((s.to_string(), How::Work, n.to_string())), None);
        assert_eq!(h(10, "YOUR shadow hits a rat for 5 slashing damage."), new("Shadow", "Hero")); assert_eq!(h(12, "Bob's shadow multi attacks a rat for 5 slashing damage."), new("Shadow", "Bob")); assert_eq!(h(38, "YOUR shadow hits a rat for 5 slashing damage."), (None, Some(28)));
        assert_eq!(h(100, "YOUR shadow hits a rat for 5 slashing damage."), new("Shadow", "Hero")); assert_eq!(h(100, "Bob's undead horde hits a rat for 5 slashing damage."), new("Undead Horde", "Bob"));
        for l in ["YOUR shadow's mirror image hits a rat for 5 slashing damage.", "Bob's Shadow Bolt hits a rat for 5 cold damage.", "Bob's old friend hits a rat for 5 slashing damage.", "Grak's shadow hits Bob for 5 slashing damage."] { assert_eq!(h(300, l), (None, None), "{l}"); }
        let c = |at| Cast { buff: Buff { at, spell: "Shadow".into(), how: How::Work, on: Some("Bob".into()), by: Some("Bob".into()), secs: Some(29) }, class: "assassin".into(), me: "Hero".into() }; let r = rows([c(0), c(200)].iter(), &s); assert_eq!((r[0].class.as_str(), r[0].helps, r[0].works, r[0].by.join(" ")), ("assassin", 'p', 2, "Bob".into()));
    }
    #[test] fn what_weakens_enemies_by_class() {
        let s = Spells::load("Deep Wound\t1\t2\t322\t53\tassassin\t\ttakes more damage\t36.2\t53\t4.5\nGut Strike\t1\t2\t0\t0\tassassin,brigand,ranger\ts\teasier to hit\t30\t120\t0\nVenom\t1\t2\t0\t0\t\t\tweaker\t30\t120\t0\nChaos\t1\t2\t300\t90\tberserker\tg\n");
        let w = |spell: &str, by: &str, class: &str, times, last| Weakened { spell: spell.into(), by: by.into(), class: class.into(), times, last };
        let v = [w("Deep Wound", "Bob", "", 5, 10), w("Deep Wound", "Hero", "assassin", 7, 20), w("Gut Strike", "Bob", "brigand", 2, 5), w("Gut Strike", "Hero", "assassin", 9, 5), w("Gut Strike", "Rat", "guardian", 9, 5), w("Venom", "Bob", "brigand", 9, 5), w("Chaos", "Bob", "berserker", 3, 5), w("Gone", "Bob", "", 3, 5)];
        let r = debuff_rows(v.iter(), &s); assert_eq!(r.iter().map(|r| (r.class.as_str(), r.spell.as_str(), r.works, r.secs, r.by.join(" "))).collect::<Vec<_>>(), [("assassin", "Deep Wound", 12, 36, "Hero Bob".into()), ("assassin", "Gut Strike", 9, 30, "Hero".into()), ("brigand", "Venom", 9, 30, "Bob".into()), ("brigand", "Gut Strike", 2, 30, "Bob".into())]);
        assert!(r.iter().all(|r| r.helps == 'e' && !r.does.is_empty()));
    }
    #[test] fn a_spell_of_no_class_is_of_those_who_cast_it() {
        let o = |v: &[(&str, usize)]| owners(&v.iter().copied().collect()).join("+"); assert_eq!(o(&[("paladin", 38)]), "paladin"); assert_eq!(o(&[("coercer", 106), ("conjuror", 5)]), "coercer"); assert_eq!(o(&[("defiler", 17), ("mystic", 13), ("scout", 1)]), "defiler+mystic");
        assert_eq!(o(&[("berserker", 1), ("coercer", 1)]), "", "seen too seldom to say"); assert_eq!(o(&[("guardian", 22), ("mystic", 26), ("warlock", 13)]), "", "everybody can have it"); assert_eq!(o(&[]), "");
        let c = |at, by: &str, class: &str| Cast { buff: Buff { at, spell: "True Belief".into(), how: How::Work, on: None, by: Some(by.into()), secs: Some(16) }, class: class.into(), me: "Hero".into() };
        let v: Vec<_> = (0..5).flat_map(|i| [c(i * 200, "Bob", "defiler"), c(100 + i * 200, "Bard", "mystic")]).collect(); let r = rows(v.iter(), &spells()); assert_eq!(r.iter().map(|r| (r.class.as_str(), r.by.join(" "), r.works, r.secs, r.sure)).collect::<Vec<_>>(), [("defiler", "Bob".into(), 5, 16, true), ("mystic", "Bard".into(), 5, 16, true)]);
        let v: Vec<_> = ["monk", "fury", "dirge"].iter().enumerate().map(|(i, k)| c(i as i64 * 200, "Bob", k)).collect(); let r = rows(v.iter(), &spells()); assert_eq!((r.len(), r[0].class.as_str(), r[0].by.len()), (1, "", 0), "named with everybody it works for, so nobody knows who cast it");
    }
    #[test] fn a_line_that_says_when_it_begins_is_better_than_what_it_does() {
        let mut b = Book::new(&Spells::load("Loudest Hymn\t1\t2\t300\t90\tdirge\tg\n")); let mut h = |t: i64, s: &str| b.hear(t, s, None, "Hero", &|_| true).0.map(|b| b.how);
        assert_eq!(h(10, "Your group is protected by Bard's Loudest Hymn!"), Some(How::Start)); assert_eq!(h(300, "Bard's Loudest Hymn heals Hero for 5 hit points."), None);
    }
    #[test] fn how_long_a_buff_works() {
        assert_eq!(worked(vec![39, 41], 28), Some((41, false)), "seen twice: longer than the table says, but not sure"); assert_eq!(worked(vec![9], 20), Some((20, false))); assert_eq!(worked(vec![3, 9, 14, 20, 26, 33, 41], 28), Some((28, false)), "seen often, but never twice the same: two casts in one"); assert_eq!((worked(vec![0, 4], 20), worked(vec![70], 20)), (None, None), "over at once, or not to be believed"); assert_eq!(worked(vec![0, 0, 0, 1, 9], 30), None, "over at once"); assert_eq!(worked(vec![50, 60, 70, 80], 20), None, "it goes on and on");
        assert_eq!(worked(vec![4, 9, 12], 20), Some((20, false))); assert_eq!(worked(vec![5, 9, 24, 27, 27, 27, 27, 27, 38], 16), Some((27, true)), "always longer than the table says"); assert_eq!(worked(vec![3, 8, 8, 8, 8, 8, 12, 15, 29, 30, 30, 30, 31, 31], 19), Some((30, true)), "what comes again and again, and not where a fight ended");
    }
    #[test] fn a_buff_is_known_by_its_best_sign() {
        let c = |at, how, secs| Cast { buff: Buff { at, spell: "Loudest Hymn".into(), how, on: None, by: Some("Bard".into()), secs }, class: "dirge".into(), me: "Hero".into() }; let v: Vec<_> = (0..3).map(|i| c(i * 100, How::Work, Some(9))).collect(); let r = rows(v.iter(), &spells());
        assert_eq!((r[0].works, r[0].secs, r[0].on_group, r[0].calls, r[0].by.as_slice()), (3, 30, 0, 0, &["Bard".to_string()][..])); let v = [v, vec![c(900, How::Start, None)]].concat(); let r = rows(v.iter(), &spells()); assert_eq!((r[0].works, r[0].on_group), (0, 1));
        let r = rows([c(1, How::Work, Some(9))].iter(), &spells()); assert_eq!((r[0].works, r[0].secs, r[0].sure), (1, 30, false)); assert!(rows([c(1, How::Work, None)].iter(), &spells()).is_empty());
    }
    #[test] fn what_is_learned_about_a_buff() {
        let b = |at, how, on: Option<&str>, by: Option<&str>, secs| Cast { buff: Buff { at, spell: "Loudest Hymn".into(), how, on: on.map(Into::into), by: by.map(Into::into), secs }, class: String::new(), me: "Hero".into() };
        let v: Vec<_> = (0..4).flat_map(|i| [b(100 + i * 100, How::Start, None, Some("Big Bob"), None), b(102 + i * 100, How::End, None, None, None), b(127 + i * 100, How::End, None, None, None)]).collect(); let r = rows(v.iter(), &spells());
        assert_eq!((r[0].class.as_str(), r[0].secs, r[0].on_group, r[0].ends, r[0].again), ("dirge", 27, 4, true, 15), "not what the table says, but what was seen");
        let c = |at, class: &str| Cast { buff: Buff { at, spell: "Bladedance".into(), how: How::Call, on: None, by: Some("Tank1".into()), secs: Some(32) }, class: class.into(), me: "Hero".into() }; let v = [c(1, "dirge"), c(2, "dirge"), c(90, "dirge")]; let r = rows(v.iter(), &spells());
        assert_eq!((r[0].class.as_str(), r[0].calls, r[0].secs, r[0].by.len()), ("dirge", 2, 32, 1));
    }
}
