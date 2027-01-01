//! Triggers while the game runs: listening for what the player switched on, the big text, the timer bars and the voice.
//! What a boss does is learned from the saved fights (`eq2_parser::boss`), everything else is heard by `eq2_parser::trigger`. Nothing is switched on by itself.
//! The page where they are chosen is `triggers.rs`.
use crate::{saved, voice};
use eq2_parser::{boss::{self, Call, Cue, Row, Timing, Want, Watch, SOMEBODY}, buffs::{chat, Book, Buff, BuffRow}, debuffs::Weak, fight::has_a_name, line::{split_time, Event}, parse_line, shield::{Guard, News, Shield}, trigger::{clean, timing, Ears, Heard, Place, Trigger, When}, Spells};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{mpsc::Sender, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{collections::HashMap, fs};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

/// A line older than this by the clock warns of nothing: the log was only just opened, or the game had stopped.
const STALE: i64 = 10;
/// How long a text without a number stays, in milliseconds. That of a shield is shorter, the bar says the rest. And the one after a shield.
const STAY: i64 = 4000; const HOLD: i64 = 3000; const FREE: i64 = 2000;
/// The end of a bar that counts up: later than anything.
const NEVER: i64 = 86_400_000;
/// Texts and bars shown at once.
const MOST: usize = 3; const BARS: usize = 8;
/// A trigger that is only tried out counts down no longer than this, in seconds.
const TRIED: i64 = 12;
/// The windows of the big text and of the bars at their normal size. The pages draw themselves for these.
const WIDE: f64 = 1000.0; const HIGH: f64 = 420.0; const BAR_WIDE: f64 = 340.0; const BAR_HIGH: f64 = 390.0;

pub fn ms() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64) }

/// What the page needs to draw the picture of an attack, like `AbilityRow`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pic { name: String, from: String, kind: String, pet: bool, ward: bool, auto: bool, icon: Option<(i32, i32)>, boss: bool }
pub fn pic(cue: &Cue, kind: &str, spells: &Spells) -> Option<Pic> {
    let Cue::Hit { from, name } = cue else { return None };
    Some(Pic { name: name.clone(), from: from.clone(), kind: kind.into(), pet: false, ward: false, auto: false, icon: spells.get(name).filter(|s| s.icon >= 0).map(|s| (s.icon, s.backdrop)), boss: cue.is_general() || eq2_parser::fight::has_a_name(from) })
}
/// The picture of something one of us casts.
pub fn shield_pic(open: bool) -> Pic { Pic { name: String::new(), from: String::new(), kind: if open { "open" } else { "shield" }.into(), pet: false, ward: false, auto: false, icon: None, boss: false } }
pub fn spell_pic(name: &str, spells: &Spells) -> Option<Pic> { let s = spells.get(name)?; (s.icon >= 0).then(|| Pic { name: name.into(), from: String::new(), kind: String::new(), pet: false, ward: false, auto: false, icon: Some((s.icon, s.backdrop)), boss: false }) }

/// One big text. Times in milliseconds; `from` and `to` are when the thing comes, None if that is not known.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Text { id: u64, words: String, name: String, pic: Option<Pic>, colour: Option<u8>, from: Option<i64>, to: Option<i64>, until: i64, #[serde(skip)] of: usize, #[serde(skip)] ahead: bool }
/// One timer bar, from `start` to `from`. If the time is only known to lie between two moments, the second one is `to`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Bar { id: u64, name: String, pic: Option<Pic>, colour: u8, start: i64, from: i64, to: i64, until: i64,
    /// From here on it is red.
    early: Option<i64>,
    /// How long a shield lasts. `up`: nobody knows, so it counts how long it has been.
    hold: bool, up: bool,
    /// Something that weakens an enemy. Of a boss it stays when it is over, and is `missing` until it is cast again.
    debuff: bool, missing: bool, #[serde(skip)] held: Option<Held>, #[serde(skip)] words: String, #[serde(skip)] of: usize, #[serde(skip)] key: String }

/// Who has weakened whom. `last`: its last tick, and after `quiet` without one it is gone, whatever the time says. Both in milliseconds.
#[derive(Debug, Clone, PartialEq)]
struct Held { by: String, on: String, boss: bool, last: i64, quiet: Option<i64> }

/// A trigger with what is known about it: what it leads to, and how long that takes.
#[derive(Clone)]
pub struct Armed { pub t: Trigger, pub name: String, pub pic: Option<Pic>, target: Option<Cue>, pub timing: Timing,
    /// Of a buff: how long it lasts. Of a save: until it can be cast again.
    pub secs: Option<i64>, general: bool,
    /// It weakens an enemy.
    pub debuff: bool }
/// What the saved fights teach about everything that is switched on here.
#[derive(Default, Clone)]
pub struct Facts { pub rows: HashMap<String, Vec<Row>>, pub general: Vec<Row>, pub buffs: Vec<BuffRow>, pub shields: Vec<Shield> }
impl Facts {
    pub fn of(store: &eq2_store::Store, place: &str, list: &[&Trigger], spells: &Spells) -> Facts {
        let mut f = Facts::default();
        for t in list { match &t.place { Place::Boss { boss, .. } if !f.rows.contains_key(boss) => { f.rows.insert(boss.clone(), store.boss(boss, place)); } _ => {} } }
        if list.iter().any(|t| matches!(&t.when, When::Cue { cue } if cue.is_general())) { f.general = store.general(); }
        if list.iter().any(|t| matches!(t.when, When::Buff { .. } | When::Save { .. })) { f.buffs = store.buffs(spells); }
        if list.iter().any(|t| t.is_shield()) { f.shields = store.shields(); } f
    }
    fn known(&self, t: &Trigger) -> &[Row] { match &t.place { Place::Boss { boss, .. } => self.rows.get(boss).map_or(&[], |v| v), _ => &self.general } }
    /// How long this spell lasts, and until it can be cast again.
    fn times(&self, spell: &str, spells: &Spells) -> (i64, i64) { self.buffs.iter().find(|b| b.spell == spell).map(|b| (b.secs, b.again)).or_else(|| spells.get(spell).map(|s| s.weakens.as_ref().map_or((s.duration, s.recast), |w| (w.secs, w.again))).map(|(a, b)| (a.round() as i64, b.round() as i64))).unwrap_or((0, 0)) }
    /// The time of a spell that came along in the file. None if we know it ourselves.
    fn brought(&self, t: &Trigger) -> Option<i64> { if self.taught(t).is_some() { return None; } match t.learned { Some(Timing::After { hi, .. }) => Some(hi), _ => None } }
    /// What our own fights say about its time.
    pub fn taught(&self, t: &Trigger) -> Option<Timing> {
        let every = |secs: i64| (secs > 0).then_some(Timing::After { lo: secs, hi: secs, then: None });
        match &t.when { When::Cue { cue } => self.known(t).iter().find(|r| r.cue == *cue).map(|r| r.about(&t.words, t.learned.as_ref())).filter(|x| *x != Timing::Unknown), When::Buff { spell } => self.buffs.iter().find(|b| b.spell == *spell).and_then(|b| every(b.secs)), When::Save { spell } => self.buffs.iter().find(|b| b.spell == *spell).and_then(|b| every(b.again)), _ => None }
    }
    pub fn arm(&self, t: &Trigger, book: &Book, spells: &Spells) -> Armed {
        let mut a = Armed { t: t.clone(), name: String::new(), pic: None, target: None, timing: Timing::Unknown, secs: None, general: false, debuff: matches!(&t.when, When::Buff { spell } if spells.weakening(spell).is_some()) };
        match &t.when {
            When::Cue { cue } => {
                let known = self.known(t); let kind = |c: &Cue| known.iter().find(|r| r.cue == *c).map_or("", |r| &r.kind);
                a.timing = timing(self.taught(t).or_else(|| t.learned.clone()).unwrap_or(Timing::Unknown), t.secs); a.general = cue.is_general();
                a.target = match &a.timing { Timing::After { then: Some(t), .. } => Some(t.clone()), _ if cue.is_hit() => Some(cue.clone()), _ => None };
                a.name = a.target.as_ref().map_or(String::new(), |t| told(t, "")); a.pic = a.target.as_ref().and_then(|t| pic(t, kind(t), spells));
            }
            When::Buff { spell } => { a.pic = spell_pic(spell, spells); a.secs = self.brought(t).or(Some(self.times(spell, spells).0)).filter(|s| *s > 0); }
            When::Save { spell } if !spell.is_empty() => { a.pic = spell_pic(spell, spells); a.secs = self.brought(t).or(Some(self.times(spell, spells).1)).filter(|s| *s > 0); }
            When::Ability { name, .. } => a.pic = spell_pic(name, spells),
            When::Shield { .. } => { a.pic = Some(shield_pic(false)); a.name = "The boss is shielded, 15% gets through".into(); }
            When::Chat { text, .. } | When::Line { text, .. } | When::Hand { text } => a.pic = book.named(text).and_then(|n| spell_pic(n, spells)), _ => {}
        }
        a
    }
}

#[derive(Serialize, Deserialize)]
struct Kept { #[serde(default = "yes")] all: bool, #[serde(default)] next: u64, #[serde(default)] triggers: Vec<Trigger> }
fn yes() -> bool { true }
impl Default for Kept { fn default() -> Self { Kept { all: true, next: 1, triggers: vec![] } } }

pub struct Warn { file: Option<PathBuf>, kept: Kept, say: Sender<voice::Say>, pub loud: u8, pub size: f64, pub at: Option<(i32, i32)>, pub bars_at: Option<(i32, i32)>, pub arranging: bool,
    /// Who plays, with their class, where, and with whom. The list below is for this place.
    pub me: String, pub class: String, pub place: String, people: HashMap<String, String>, set: Vec<Armed>, watch: Watch,
    /// Which of the list each one in `watch` is.
    wants: Vec<usize>, ears: Ears, guard: Guard, weak: Weak,
    /// The player was told of the shield that is up now.
    held: bool, book: Book, spells: Spells, facts: Facts,
    /// Something was chosen, or a fight was learned from, since that list was made.
    chosen: bool, learned: bool, fighting: bool,
    texts: Vec<Text>, bars: Vec<Bar>, next: u64,
    /// How late the log came in fights, in milliseconds: for each second, from its beginning to when its first line was read here.
    /// The stamps have whole seconds, so this is the most it can be. In a busy fight the first line is from the beginning of its second.
    late: Vec<i64>, second: i64 }
pub type Shared = Mutex<Warn>;

/// How late the game writes its log, as far as seen.
#[derive(Serialize)]
pub struct Late { seconds: usize, usual: i64, tenth: i64 }

/// The first sentence, and not all of a long one.
pub fn short(text: &str) -> String {
    let first = text.split_inclusive(['.', '!', '?']).next().unwrap_or(text).trim(); let text = if first.chars().count() < 12 { text } else { first };
    if text.chars().count() > 64 { format!("{}…", text.chars().take(63).collect::<String>().trim_end()) } else { text.into() }
}
/// The words of a message for the line below the order, with the person in it.
pub fn told(cue: &Cue, who: &str) -> String {
    let text = match cue { Cue::Hit { name, .. } => return name.clone(), Cue::Message { text } => text.clone(), Cue::Says { who, text } => match text.split_once(", \"") { Some((_, t)) => t.trim_end_matches('"').into(), None => format!("{who} {text}") } };
    let text = text.replace(&format!("{}'s", boss::BOSS), "").replace(boss::BOSS, "");
    short(text.trim().replace(&format!("{SOMEBODY}'s"), &if who == "you" { "your".into() } else { format!("{who}'s") }).replace(SOMEBODY, who).as_str())
}

/// Writes it beside the old one first, so that a crash loses nothing.
pub fn write(p: &Path, what: &impl Serialize) { if let Ok(t) = serde_json::to_vec_pretty(what) { if let Some(d) = p.parent() { let _ = fs::create_dir_all(d); } let part = p.with_extension("part"); if fs::write(&part, t).is_ok() { let _ = fs::rename(part, p); } } }
/// None if there is none. Not written by us, or by a newer version: put aside, not written over.
pub fn read<T: serde::de::DeserializeOwned>(p: &Path) -> Option<T> { let b = fs::read(p).ok()?; match serde_json::from_slice(&b) { Ok(k) => Some(k), Err(_) => { let _ = fs::rename(p, p.with_extension("old.json")); None } } }

/// The one for shields is always in the list, off until somebody switches it on.
fn shielded(k: &mut Kept) { if !k.triggers.iter().any(Trigger::is_shield) { let id = k.next.max(k.triggers.iter().map(|x| x.id + 1).max().unwrap_or(1)); k.next = id + 1; k.triggers.push(Trigger { id, ..Trigger::shield() }); } }

impl Warn {
    pub fn new(file: Option<PathBuf>, say: Sender<voice::Say>, loud: u8, size: f64, at: Option<(i32, i32)>, bars_at: Option<(i32, i32)>) -> Warn {
        let mut kept = file.as_deref().and_then(read::<Kept>).unwrap_or_default(); shielded(&mut kept);
        Warn { file, kept, say, loud, size, at, bars_at, arranging: false, me: String::new(), class: String::new(), place: String::new(), people: HashMap::new(), set: vec![], watch: Watch::default(), wants: vec![], ears: Ears::default(), guard: Guard::default(), weak: Weak::default(), held: false, book: Book::default(), spells: Spells::default(), facts: Facts::default(),
            chosen: true, learned: false, fighting: false, texts: vec![], bars: vec![], next: 1, late: vec![], second: 0 }
    }
    pub fn list(&self) -> &[Trigger] { &self.kept.triggers }
    pub fn all(&self) -> bool { self.kept.all }
    pub fn set_all(&mut self, on: bool) { self.kept.all = on; self.save(); }
    fn save(&mut self) { self.chosen = true; if let Some(p) = &self.file { write(p, &self.kept); } }
    /// Keeps a trigger, a new one or a changed one. If there is one for the same thing already, it takes its place.
    pub fn keep(&mut self, t: Trigger) -> u64 {
        let mut t = t.tidy(); if t.words.is_empty() { t.words = "Trigger".into(); }
        if t.id == 0 { t.id = self.kept.triggers.iter().find(|x| x.same(&t)).map_or(0, |x| x.id); } if t.id == 0 { t.id = self.kept.next.max(self.kept.triggers.iter().map(|x| x.id + 1).max().unwrap_or(1)); self.kept.next = t.id + 1; }
        // Changed to listen for something else: what was learned was about the old one.
        if self.kept.triggers.iter().any(|x| x.id == t.id && x.when != t.when) { t.learned = None; }
        let id = t.id; match self.kept.triggers.iter_mut().find(|x| x.id == id) { Some(x) => *x = t, None => self.kept.triggers.push(t) } self.save(); id
    }
    /// Writes down with each trigger what the fights say now. What they do not say stays as it was.
    pub fn teach(&mut self, known: Vec<(u64, Timing)>) {
        let mut news = false; for (id, k) in known { if let Some(t) = self.kept.triggers.iter_mut().find(|t| t.id == id && t.learned.as_ref() != Some(&k)) { t.learned = Some(k); news = true; } }
        if news { if let Some(p) = &self.file { write(p, &self.kept); } }
    }
    pub fn forget(&mut self, id: u64) { self.kept.triggers.retain(|t| t.id != id); shielded(&mut self.kept); self.save(); }
    /// For a problem report: how many are switched on, of how many.
    pub fn count(&self) -> String { format!("{} on of {}", self.kept.triggers.iter().filter(|t| t.on).count(), self.kept.triggers.len()) }
    pub fn any(&self) -> bool { self.kept.triggers.iter().any(|t| t.on) }
    /// Works in this zone, for this character.
    pub fn here(&self, t: &Trigger) -> bool { t.on && t.place.here(&self.place) && t.play.is(&self.class) }

    /// Makes the list for this place.
    fn arm(&mut self, facts: Facts, spells: &Spells) {
        if self.book.is_empty() { self.book = Book::new(spells); } self.spells = spells.clone(); let old: Vec<u64> = self.set.iter().map(|a| a.t.id).collect();
        self.set = if self.kept.all { self.kept.triggers.iter().filter(|t| self.here(t) && (t.show || t.say || t.timer || !t.sound.is_empty())).map(|t| facts.arm(t, &self.book, spells)).collect() } else { vec![] };
        let (mut wants, mut want) = (vec![], vec![]); for (i, a) in self.set.iter().enumerate() { if let When::Cue { cue } = &a.t.when { wants.push(i); want.push(Want { cue: cue.clone(), timing: a.timing.clone(), count: a.t.timer, anybody: a.t.anybody }); } }
        let now: HashMap<u64, usize> = self.set.iter().enumerate().map(|(i, a)| (a.t.id, i)).collect();
        // What runs goes on, unless it was switched off or belongs to another zone.
        let to = |of: usize| if of == usize::MAX { Some(of) } else { old.get(of).and_then(|id| now.get(id)).copied() };
        self.texts.retain_mut(|t| to(t.of).map(|i| t.of = i).is_some()); self.bars.retain_mut(|b| to(b.of).map(|i| b.of = i).is_some());
        self.wants = wants; self.watch = Watch::new(&self.me, want); self.ears = Ears::new(self.set.iter().enumerate().map(|(i, a)| (i, &a.t))); if let Some(When::Shield { sudden, .. }) = self.shield().map(|i| self.set[i].t.when.clone()) { self.guard.set(facts.shields.clone(), sudden); }
        self.facts = facts; (self.chosen, self.learned) = (false, false);
    }
    fn shield(&self) -> Option<usize> { self.set.iter().position(|a| a.t.is_shield()) }
    fn play(&self, a: &Armed, who: Option<&str>) {
        if !a.t.sound.is_empty() && self.loud > 0 { voice::sound(&a.t.sound); }
        if a.t.say { let w = a.t.spoken(); let _ = self.say.send(voice::Say { words: match who { Some(n) => format!("{w}, {n}"), None => w.into() }, loud: self.loud, asked: false }); }
    }
    fn show(&mut self, a: &Armed, of: usize, name: String, pic: Option<Pic>, due: Option<(i64, i64)>, now: i64, ahead: bool) {
        if !a.t.show { return; } let until = due.map_or(now + STAY, |d| d.1 + 1500); let id = self.next; self.next += 1;
        // An attack is always red. Something of the player's own has its own colour.
        let colour = (!matches!(a.t.when, When::Cue { .. })).then_some(a.t.colour);
        // Two orders at once are one too many: what the player chose for this very moment counts, and a shield still has its bar.
        let shield = |of: usize| self.set.get(of).is_some_and(|a| a.t.is_shield()); if !shield(of) { let gone: Vec<u64> = self.texts.iter().filter(|t| shield(t.of)).map(|t| t.id).collect(); self.texts.retain(|t| !gone.contains(&t.id)); }
        self.texts.push(Text { id, words: a.t.words.clone(), name, pic, colour, from: due.map(|d| d.0), to: due.map(|d| d.1), until, of, ahead }); if self.texts.len() > MOST { self.texts.remove(0); }
        self.texts.sort_by_key(|t| (t.from.unwrap_or(0), t.id));
    }
    /// `key`: a bar with the same one takes its place.
    fn bar(&mut self, a: &Armed, of: usize, key: &str, name: String, pic: Option<Pic>, start: i64, (from, to): (i64, i64), now: i64) {
        if to <= now { return; }
        if let Some(b) = self.bars.iter().position(|b| b.of == of && b.key == key) { if a.t.finish && self.bars[b].from > now { return; } self.bars.remove(b); }
        let id = self.next; self.next += 1; let early = a.t.early.then(|| from - a.t.early_secs * 1000).filter(|e| *e > now);
        self.bars.push(Bar { id, name, pic, colour: a.t.colour, start, from, to, until: to + 700, early, hold: false, up: false, debuff: false, missing: false, held: None, words: if a.t.early_words.is_empty() { a.t.spoken().into() } else { a.t.early_words.clone() }, of, key: key.into() });
        self.sort();
    }
    /// The next one to end is on top. What is missing waits at the bottom, and is the first to go if there are too many.
    fn sort(&mut self) { self.bars.sort_by_key(|b| (b.missing, b.from, b.id)); self.bars.truncate(BARS); }

    /// Something that weakens an enemy hit it. `new`: it was cast again, and is not only ticking.
    fn weaken(&mut self, of: usize, b: &Buff, new: bool, now: i64) {
        let (by, on, at) = (b.by.as_deref().unwrap_or(""), b.on.as_deref().unwrap_or(""), b.at * 1000); let old = self.bars.iter().position(|x| x.of == of && x.held.is_some());
        if !new {
            // Still there, although it had been given up: the game had stopped, or nobody was near enough to see it.
            let Some(x) = old.map(|i| &mut self.bars[i]) else { return }; let Some(h) = x.held.as_mut().filter(|h| h.by == by && h.on == on) else { return }; h.last = at;
            if x.missing && x.to > now { x.missing = false; x.from = x.to; x.until = x.to + 700; self.sort(); } return;
        }
        // Next to a boss the others do not count.
        let boss = has_a_name(on); let was = old.map(|i| (self.bars[i].start, self.bars[i].held.as_ref().is_some_and(|h| h.boss))); if was.is_some_and(|w| w.1) && !boss { return; }
        let a = self.set[of].clone(); let quiet = self.spells.weakening(&b.spell).and_then(|x| x.1.quiet()).map(|q| q * 1000 + 1000);
        // On five enemies at once it is still one cast.
        if was.is_none_or(|w| at - w.0 > 3000) { self.texts.retain(|t| t.of != of); self.play(&a, None); self.show(&a, of, format!("{} on {on}", b.spell), a.pic.clone(), None, now, false); }
        let Some(secs) = a.t.secs.map(|s| s.1).or(a.secs).filter(|_| a.t.timer) else { return }; if at + secs * 1000 <= now { return; }
        self.bars.retain(|x| x.of != of); self.bar(&a, of, "", a.t.words.clone(), a.pic.clone(), at, (at + secs * 1000, at + secs * 1000), now);
        if let Some(x) = self.bars.iter_mut().find(|x| x.of == of) { x.debuff = true; x.held = Some(Held { by: by.into(), on: on.into(), boss, last: at, quiet }); red(x, now); }
    }

    /// A boss did something.
    fn call(&mut self, c: Call, now: i64, ahead: bool) {
        let i = self.wants[c.want]; let a = self.set[i].clone(); let who = c.who.as_deref().filter(|w| *w != self.me); let When::Cue { cue } = &a.t.when else { return };
        let name = if a.name.is_empty() { told(cue, who.unwrap_or("you")) } else { a.name.clone() };
        let due = c.due.map(|(a, b)| (a * 1000, b * 1000)); if due.is_some_and(|d| d.1 + 1500 <= now) { return; } let from = due.map(|d| d.0);
        // Two things may tell of the same attack: its message and the attack itself, both chosen, or the start of the fight and later its message.
        // One warning is enough. The later news is the better one, but a time only expected from the last one never is.
        if a.target.is_some() {
            let set = &self.set; let same = |of: usize| of != i && set.get(of).is_some_and(|b| b.target == a.target);
            if self.texts.iter().any(|t| same(t.of) && t.until > now && (t.from == from || ahead)) || !ahead && from.is_some() && self.bars.iter().any(|b| same(b.of) && Some(b.from) == from) { return; }
            let v: Vec<u64> = self.texts.iter().filter(|t| same(t.of) && t.from.is_some_and(|f| f > now - 1500)).map(|t| t.id).chain(self.bars.iter().filter(|b| same(b.of) && !ahead && from.is_some()).map(|b| b.id)).collect(); self.texts.retain(|t| !v.contains(&t.id)); self.bars.retain(|b| !v.contains(&b.id));
        }
        // Called when it was about to come, and here it is: nothing new to say.
        let again = self.texts.iter().any(|t| t.of == i && t.ahead); self.texts.retain(|t| t.of != i);
        if !again { self.play(&a, who); } self.show(&a, i, name, a.pic.clone(), due, now, ahead);
        // One that comes again and again has had its bar since the last time.
        if let (Some(d), false) = (due, ahead) { self.bar(&a, i, "", a.t.words.clone(), a.pic.clone(), now, d, now); }
    }
    /// What it counted down to is there: "NOW" for a moment, then gone.
    fn done(&mut self, i: usize, now: i64) {
        for t in self.texts.iter_mut().filter(|t| t.of == i && t.from.is_some()) { (t.from, t.to, t.until) = (Some(now), Some(now), t.until.min(now + 700)); }
        for b in self.bars.iter_mut().filter(|b| b.of == i) { (b.from, b.to, b.until, b.early) = (b.from.min(now), b.to.min(now), b.until.min(now + 700), None); }
    }
    /// Something else was heard. `at`: when, in milliseconds. `line`: what the log says.
    fn heard(&mut self, h: Heard, line: &str, at: i64, now: i64) {
        let a = self.set[h.i].clone(); let key = match (&a.t.when, &h.spell) { (When::Save { .. }, Some(s)) => format!("{s}\t{}", h.who.as_deref().unwrap_or("")), (When::Buff { .. }, _) => h.who.clone().unwrap_or_default(), _ => String::new() };
        if h.over { for b in self.bars.iter_mut().filter(|b| b.of == h.i && b.from > now && (key.is_empty() || b.key.is_empty() || b.key == key)) { (b.from, b.to, b.until, b.early) = (now, now, now + 700, None); } return; }
        self.fire(&a, h.i, &key, h, line, at, now);
    }
    #[allow(clippy::too_many_arguments)]
    fn fire(&mut self, a: &Armed, of: usize, key: &str, h: Heard, line: &str, at: i64, now: i64) {
        let who = h.who.as_deref().filter(|w| *w != self.me); let on = who.map_or(String::new(), |w| format!(" on {w}"));
        let spell = h.spell.clone().unwrap_or_default(); let pic = if spell.is_empty() { a.pic.clone() } else { spell_pic(&spell, &self.spells).or(a.pic.clone()) };
        let name = match &a.t.when { When::Save { .. } => format!("{spell}{}", if who.is_none() { " on you".into() } else { on }), When::Buff { .. } => format!("{spell}{on}"), When::Ability { name, .. } => format!("{name}{on}"), _ => short(chat(line, &self.me).map_or(clean(line).as_ref(), |c| c.2)) };
        let times = || self.facts.times(&spell, &self.spells);
        let secs = a.t.secs.or(match &a.t.when { When::Save { .. } => Some(times().1), When::Buff { .. } => h.secs.or(a.secs).or(Some(times().0)), _ => h.secs }.filter(|s| *s > 0).map(|s| (s, s)));
        self.texts.retain(|t| t.of != of || of == usize::MAX); self.play(a, who); self.show(a, of, name, pic.clone(), None, now, false);
        if let (true, Some((lo, hi))) = (a.t.timer, secs) { let bar = match (&a.t.when, who) { (When::Save { .. }, _) => format!("{spell} again"), (When::Buff { .. }, Some(w)) => format!("{} · {w}", a.t.words), _ => a.t.words.clone() }; self.bar(a, of, key, bar, pic, at, (at + lo * 1000, at + hi * 1000), now); }
    }
    /// A shield went up or down.
    fn guarded(&mut self, n: News, now: i64) {
        let Some(of) = self.shield() else { return }; let a = self.set[of].clone(); let When::Shield { off, .. } = &a.t.when else { return };
        match n {
            News::Up { boss, through, since, until, key } => { if off.contains(&key) || until.is_some_and(|u| u * 1000 <= now) { return; } self.held = true; self.hold(&a, of, "", (&boss, through), since * 1000, until.map(|u| u * 1000), now); }
            News::Down { boss, after } => {
                self.texts.retain(|t| t.of != of); self.bars.retain(|b| b.of != of);
                if !std::mem::take(&mut self.held) || !a.t.early || after < a.t.early_secs { return; }
                if a.t.say { let _ = self.say.send(voice::Say { words: a.t.early_words.clone(), loud: self.loud, asked: false }); }
                if a.t.show && self.texts.is_empty() { self.big(of, a.t.early_words.clone(), format!("{boss} can be hurt now"), shield_pic(true), 2, now + FREE); }
            }
        }
    }
    /// The big text for a moment, unless another one is there, and the bar until it is over.
    #[allow(clippy::too_many_arguments)]
    fn hold(&mut self, a: &Armed, of: usize, key: &str, (boss, through): (&str, i64), since: i64, until: Option<i64>, now: i64) {
        let immune = through <= 2; self.texts.retain(|t| t.of != of); self.play(a, None);
        if a.t.show && self.texts.iter().all(|t| t.until <= now) {
            // The word is the player's own if they wrote another.
            let words = if immune && a.t.words == Trigger::shield().words { "Immune".into() } else { a.t.words.clone() }; let name = if immune { format!("Nothing gets through {boss}") } else { format!("{boss} is shielded, {through}% gets through") };
            self.big(of, words, name, shield_pic(false), a.t.colour, now + HOLD);
        }
        if !a.t.timer { return; } let (id, end) = (self.next, until.unwrap_or(now + NEVER)); self.next += 1; self.bars.retain(|b| b.of != of || b.key != key);
        self.bars.push(Bar { id, name: if immune { "Immune".into() } else { format!("Shielded, {through}% gets through") }, pic: Some(shield_pic(false)), colour: a.t.colour, start: since, from: end, to: end, until: end, early: None, hold: true, up: until.is_none(), debuff: false, missing: false, held: None, words: String::new(), of, key: key.into() });
        self.sort();
    }
    fn big(&mut self, of: usize, words: String, name: String, pic: Pic, colour: u8, until: i64) { let id = self.next; self.next += 1; self.texts.push(Text { id, words, name, pic: Some(pic), colour: Some(colour), from: None, to: None, until, of, ahead: false }); }

    /// As if it were happening now, because somebody wants to see it. A long timer is cut short.
    pub fn try_one(&mut self, t: Trigger, facts: &Facts, spells: &Spells) {
        if self.book.is_empty() { self.book = Book::new(spells); } if self.spells.is_empty() { self.spells = spells.clone(); }
        let a = facts.arm(&t, &self.book, spells); let (now, of) = (ms(), usize::MAX); let cut = |s: i64| s.min(TRIED);
        if t.is_shield() { self.hold(&a, of, &t.id.to_string(), ("The boss", 15), now, Some(now + 8000), now); return; }
        if let When::Cue { cue } = &t.when {
            let due = match a.timing { Timing::After { lo, hi, .. } | Timing::Told { lo, hi, .. } if t.timer && hi > 1 => Some((now + cut(lo) * 1000, now + cut(hi) * 1000)), Timing::Every { .. } if t.timer => Some((now + boss::LEAD * 1000, now + boss::LEAD * 1000)), _ => None };
            self.play(&a, None); let name = if a.name.is_empty() { told(cue, "you") } else { a.name.clone() }; self.show(&a, of, name, a.pic.clone(), due, now, false); if let Some(d) = due { let k = t.id.to_string(); self.bar(&a, of, &k, t.words.clone(), a.pic.clone(), now, d, now); } return;
        }
        let mut t = t; let spell = match &t.when { When::Buff { spell } | When::Save { spell } => Some(spell.clone()), _ => None }; let secs = t.secs.map(|s| s.0).or(a.secs).unwrap_or(TRIED); if t.timer { t.secs = Some((cut(secs), cut(secs))); }
        let line = match &t.when { When::Chat { text, .. } | When::Line { text, .. } | When::Hand { text } => text.clone(), _ => String::new() }; let a = Armed { t, ..a }; let k = a.t.id.to_string();
        self.fire(&a, of, &k, Heard { i: of, who: None, spell, secs: None, over: false }, &line, now, now);
        if let (true, Some(b)) = (a.debuff, self.bars.iter_mut().find(|b| b.of == of && b.key == k)) { b.debuff = true; b.held = Some(Held { by: String::new(), on: String::new(), boss: true, last: now, quiet: None }); red(b, now); }
    }

    /// New lines of the log. `fresh`: written since the last time, and not what was there when the log was opened.
    fn hear(&mut self, lines: &[String], fresh: bool, fighting: bool, now: i64) {
        let me = self.me.clone();
        // At a pull the usual size of a hit is only known from before.
        if !fresh { if self.kept.all && self.kept.triggers.iter().any(|t| t.on && t.is_shield()) { let people = &self.people; for l in lines { if let Some(e) = split_time(l).and_then(|(_, s)| parse_line(s, &me)) { self.guard.learn(&e, &|n| n == me || people.contains_key(n)); } } } return; }
        for l in lines {
            let Some((t, s)) = split_time(l) else { continue };
            if t > self.second { self.second = t; if fighting && (0..120_000).contains(&(now - t * 1000)) { self.late.push(now - t * 1000); if self.late.len() > 20_000 { self.late.drain(..10_000); } } }
            if self.set.is_empty() || now / 1000 - t > STALE { continue; }
            let e = parse_line(s, &me);
            if let (Some(e), false) = (&e, self.watch.is_empty()) {
                let (mut calls, done) = self.watch.hear(t, e); for i in done { self.done(self.wants[i], now); }
                for (w, (lo, hi)) in self.watch.runs() { let i = self.wants[w]; let a = self.set[i].clone(); self.bar(&a, i, "", a.t.words.clone(), a.pic.clone(), t * 1000, (lo * 1000, hi * 1000), now); }
                // What this boss was given its own trigger for needs none for any boss.
                if calls.iter().any(|c| !self.set[self.wants[c.want]].general) { calls.retain(|c| !self.set[self.wants[c.want]].general); }
                for c in calls { self.call(c, now, false); }
            }
            if self.set.iter().any(|a| a.debuff) {
                let hit = { let people = &self.people; self.weak.hear(t, e.as_ref(), &self.spells, &|n| n == me || people.contains_key(n)) };
                if let Some((b, new)) = hit { let by = b.by.as_deref().unwrap_or(""); let class = self.people.get(by).cloned().unwrap_or_default(); let v: Vec<usize> = (0..self.set.len()).filter(|i| { let a = &self.set[*i]; a.debuff && a.t.whom.is(by, &me, &class) && matches!(&a.t.when, When::Buff { spell } if *spell == *b.spell) }).collect(); for i in v { self.weaken(i, &b, new, now); } }
                if let Some(Event::Kill { who, .. }) = &e { self.bars.retain(|b| b.held.as_ref().is_none_or(|h| h.on != *who)); }
            }
            // Last, so that it is known whether the player's own warning for the same moment is up.
            let mut news = vec![]; if let (Some(e), Some(_)) = (&e, self.shield()) { let people = &self.people; let ours = |n: &str| n == me || people.contains_key(n); if fighting { news = self.guard.hear(t, e, &ours); } else { self.guard.learn(e, &ours); } }
            let heard = if self.ears.is_empty() { vec![] } else { let people = &self.people; let buff = self.book.hear(t, s, e.as_ref(), &self.me, &|n| people.contains_key(n)).0; let class = |n: &str| people.get(n).cloned().unwrap_or_default(); self.ears.hear(t, s, e.as_ref(), buff.as_ref(), &self.me, &class) };
            for h in heard { self.heard(h, s, t * 1000, now); }
            for n in news { self.guarded(n, now); }
        }
        if self.fighting && !fighting {
            self.watch.over(); self.guard.over(); self.weak.over(); self.bars.retain(|b| b.held.is_none() || b.of == usize::MAX); self.held = false; if let Some(i) = self.shield() { self.texts.retain(|t| t.of != i); self.bars.retain(|b| b.of != i); } let set = &self.set; let cue = |of: usize| set.get(of).is_some_and(|a| matches!(a.t.when, When::Cue { .. })); self.texts.retain(|t| t.from.is_none() || !cue(t.of)); self.bars.retain(|b| !cue(b.of));
            // Kept so that it can be looked up after playing.
            if let (Some(p), Some(l)) = (&self.file, self.late()) { let _ = fs::write(p.with_file_name("Settings").join("log-delay.json"), serde_json::to_vec(&l).unwrap_or_default()); }
        }
        self.fighting = fighting; if fighting { if self.shield().is_some() { for n in self.guard.tick(now / 1000) { self.guarded(n, now); } } for c in self.watch.tick(now / 1000) { self.call(c, now, true); } }
    }
    /// What time does: the second warning of a bar, and what is over goes.
    fn tick(&mut self, now: i64) {
        let mut say = vec![]; for b in self.bars.iter_mut() { if b.early.is_some_and(|e| now >= e) && !b.words.is_empty() { say.push(std::mem::take(&mut b.words)); } }
        for words in say { let _ = self.say.send(voice::Say { words, loud: self.loud, asked: false }); }
        let mut gone = false; for b in self.bars.iter_mut().filter(|b| !b.missing) {
            let Some(h) = &b.held else { continue }; if now < b.from && h.quiet.is_none_or(|q| now - h.last <= q) { continue; }
            // `to` still says how long it should have lasted.
            let tried = b.of == usize::MAX; gone = true; b.from = b.from.min(now); (b.early, b.missing, b.until) = if h.boss && (self.fighting || tried) { (None, true, now + if tried { STAY } else { NEVER }) } else { (None, false, now) };
        }
        if gone { self.sort(); } self.texts.retain(|t| t.until > now); self.bars.retain(|b| b.until > now);
    }
    fn late(&self) -> Option<Late> { let mut v = self.late.clone(); if v.len() < 20 { return None; } v.sort_unstable(); Some(Late { seconds: v.len(), usual: v[v.len() / 2], tenth: v[v.len() * 9 / 10] }) }
}

/// It is red for its last three seconds, also if nothing is to be said then.
fn red(b: &mut Bar, now: i64) { if b.early.is_none() { b.words.clear(); b.early = Some(b.from - 3000).filter(|e| *e > now); } }

/// Who plays, where, and who belongs to the group.
pub struct Now { pub me: String, pub zone: String, pub people: Vec<(String, String)> }
/// Called about ten times a second with what is new in the log.
pub fn listen(app: &AppHandle, lines: &[String], fresh: bool, fighting: bool, n: Now, spells: &Spells) {
    let state = app.state::<Shared>(); let mut w = state.lock().unwrap(); let now = ms(); let place = boss::place(&n.zone); let class = n.people.iter().find(|p| p.0 == n.me).map_or("", |p| &p.1);
    let moved = w.me != n.me || w.place != place || w.class != class; if moved { (w.me, w.place, w.class, w.chosen) = (n.me.clone(), place.into(), class.into(), true); }
    if w.people.len() != n.people.len() || n.people.iter().any(|(p, c)| w.people.get(p) != Some(c)) { w.people = n.people.into_iter().collect(); }
    // In a fight only what somebody just chose changes the list. What is learned waits for the end of it.
    if w.chosen || w.learned && !fighting {
        if let Ok(s) = app.state::<saved::Shared>().try_lock() { if let Some(s) = &s.store { let f = { let on: Vec<&Trigger> = w.kept.triggers.iter().filter(|t| w.here(t)).collect(); Facts::of(s, &w.place, &on, spells) }; w.arm(f, spells); } }
    }
    let ids = |w: &Warn| (w.texts.iter().map(|t| (t.id, t.from)).collect::<Vec<_>>(), w.bars.iter().map(|b| (b.id, b.from, b.missing)).collect::<Vec<_>>());
    let before = ids(&w); w.hear(lines, fresh, fighting, now); w.tick(now); let after = ids(&w);
    let news = before != after; if news { drop(w); send(app); } else { drop(w); } if moved { let _ = app.emit("place", ()); }
}
/// Sends what is to be seen to its windows, and hides those with nothing in them.
fn send(app: &AppHandle) {
    let (t, b, arranging) = { let s = app.state::<Shared>(); let w = s.lock().unwrap(); (w.texts.clone(), w.bars.clone(), w.arranging) };
    let _ = app.emit("texts", &t); let _ = app.emit("bars", &b);
    for (label, none) in [("warning", t.is_empty()), ("timers", b.is_empty())] { if let Some(w) = app.get_webview_window(label) { if none && !arranging { crate::front::hide(&w); } else { crate::front::appear(&w); } } }
}
/// A fight was saved, so more may be known.
pub fn learned(app: &AppHandle) { app.state::<Shared>().lock().unwrap().learned = true; }

/// The windows of the big text and of the bars. Clicks go through them to the game. Made before they are needed: making them takes a moment.
pub fn windows(app: &AppHandle) {
    for (label, page, title) in [("warning", "warning.html", "EQ2 Combat Companion warnings"), ("timers", "timers.html", "EQ2 Combat Companion timers")] {
        if app.get_webview_window(label).is_some() { continue; } let size = app.state::<Shared>().lock().unwrap().size; let (x, y) = normal(label);
        let Ok(w) = WebviewWindowBuilder::new(app, label, WebviewUrl::App(page.into())).title(title).inner_size(x * size, y * size).resizable(false).maximizable(false)
            .data_directory(crate::home::settings()).decorations(false).transparent(true).shadow(false).always_on_top(crate::front::top()).skip_taskbar(true).focusable(false).focused(false).visible(false).build() else { continue };
        let _ = w.set_ignore_cursor_events(true); put(app, &w); crate::front::settle(&w);
    }
}
fn normal(label: &str) -> (f64, f64) { if label == "timers" { (BAR_WIDE, BAR_HIGH) } else { (WIDE, HIGH) } }
/// Where its upper edge has its middle. If that was never set, or is on no screen now: the text in the upper part of the screen the meter is on, the bars right of its middle.
fn put(app: &AppHandle, w: &WebviewWindow) {
    let Ok(z) = w.outer_size() else { return }; let bars = w.label() == "timers"; let at = { let s = app.state::<Shared>(); let s = s.lock().unwrap(); if bars { s.bars_at } else { s.at } };
    let at = at.filter(|a| crate::on_screen(w, a.0, a.1)).or_else(|| { let m = app.get_webview_window("overlay")?.current_monitor().ok()??; let (x, y) = if bars { (72, 34) } else { (50, 22) }; Some((m.position().x + m.size().width as i32 * x / 100, m.position().y + m.size().height as i32 * y / 100)) });
    let Some((x, y)) = at else { return };
    let _ = w.set_position(if crate::testing() { PhysicalPosition::new(if bars { -8000 } else { -9000 }, 2000) } else { PhysicalPosition::new(x - z.width as i32 / 2, y) });
}
/// Where one of them was dragged to. None if nobody is arranging them.
pub fn moved(app: &AppHandle, label: &str, x: i32, y: i32, wide: u32) -> Option<(i32, i32)> { let s = app.state::<Shared>(); let mut w = s.lock().unwrap(); if !w.arranging { return None; } let at = Some((x + wide as i32 / 2, y)); if label == "timers" { w.bars_at = at; } else { w.at = at; } at }
pub fn resize(app: &AppHandle, size: f64) {
    app.state::<Shared>().lock().unwrap().size = size;
    for label in ["warning", "timers"] { if let Some(w) = app.get_webview_window(label) { let (x, y) = normal(label); let _ = w.set_size(tauri::LogicalSize::new(x * size, y * size)); put(app, &w); } }
    let on = app.state::<Shared>().lock().unwrap().arranging; let _ = app.emit("arrange", on);
}

#[tauri::command(async)]
pub fn texts(state: tauri::State<Shared>) -> Vec<Text> { state.lock().unwrap().texts.clone() }
#[tauri::command(async)]
pub fn bars(state: tauri::State<Shared>) -> Vec<Bar> { state.lock().unwrap().bars.clone() }
/// Says something now, because somebody pressed "listen".
#[tauri::command(async)]
pub fn say(state: tauri::State<Shared>, words: String) { let w = state.lock().unwrap(); let _ = w.say.send(voice::Say { words, loud: w.loud, asked: true }); }
#[tauri::command(async)]
pub fn play_sound(name: String) { voice::sound(&name); }

/// Shows and says these as if they were happening, one after the other. Without any: a sample.
#[tauri::command]
pub async fn try_out(app: AppHandle, list: Vec<Trigger>) {
    windows(&app); let list = if list.is_empty() { vec![Trigger { timer: true, secs: Some((5, 5)), ..Trigger::new(When::Line { text: "This is a test".into(), regex: false }, Place::General, "Get back") }] } else { list };
    for (i, t) in list.into_iter().take(8).enumerate() {
        if i > 0 { let _ = tauri::async_runtime::spawn_blocking(|| std::thread::sleep(std::time::Duration::from_millis(3000))).await; }
        let spells = app.state::<crate::Shared>().lock().unwrap().spells.clone(); let place = match &t.place { Place::Boss { zones, .. } => zones.first().cloned().unwrap_or_default(), _ => String::new() };
        let facts = app.state::<saved::Shared>().lock().unwrap().store.as_ref().map(|s| Facts::of(s, &place, &[&t], &spells)).unwrap_or_default();
        app.state::<Shared>().lock().unwrap().try_one(t, &facts, &spells); send(&app);
    }
}
/// Moving the big text and the bars: they show a sample and can be dragged. Clicks go through to the game again when that is over.
#[tauri::command]
pub async fn arrange(app: AppHandle, on: bool) {
    windows(&app); app.state::<Shared>().lock().unwrap().arranging = on;
    for label in ["warning", "timers"] { if let Some(w) = app.get_webview_window(label) { let _ = w.set_ignore_cursor_events(!on); } }
    let _ = app.emit("arrange", on); let _ = app.emit("look", ()); send(&app);
}
#[derive(Serialize)]
pub struct Setup { loud: u8, size: f64, arranging: bool, late: Option<Late> }
#[tauri::command(async)]
pub fn setup(state: tauri::State<Shared>) -> Setup { let w = state.lock().unwrap(); Setup { loud: w.loud, size: w.size, arranging: w.arranging, late: w.late() } }

#[cfg(test)]
mod tests {
    use super::*;
    use eq2_parser::trigger::Whom;
    use std::sync::mpsc;
    fn line(t: i64, s: &str) -> String { format!("({t})[Sun Dec 20 20:54:51 2026] {s}") }
    fn cue(c: &Cue, boss: &str, zone: &str, words: &str) -> Trigger { Trigger { timer: true, ..Trigger::new(When::Cue { cue: c.clone() }, Place::Boss { boss: boss.into(), zones: vec![zone.into()] }, words) } }
    fn row(cue: &Cue, timing: Timing) -> Row { Row { cue: cue.clone(), timing, label: boss::Label::Exact, times: 9, fights: 3, of: 3, died: 0, people: 0, most: 0, sum: 0, kind: "poison".into(), also: vec![] } }
    fn spells() -> Spells { Spells::load("Red Rage\t1\t2\t280\t120\tberserker\ts\nAid of Grom\t1\t2\t200\t600\tinquisitor\to\nLoudest Hymn\t1\t2\t300\t15\tdirge\tg\n") }
    fn empty(zone: &str) -> (Warn, mpsc::Receiver<voice::Say>) { let (say, heard) = mpsc::channel(); let mut w = Warn::new(None, say, 80, 1.0, None, None); (w.me, w.place) = ("Hero".into(), zone.into()); w.people = [("Hero", "fury"), ("Tank1", "guardian"), ("Mage1", "wizard")].map(|(a, b)| (a.to_string(), b.to_string())).into(); (w, heard) }
    fn arm(w: &mut Warn, boss: &str, rows: Vec<Row>, general: Vec<Row>) { w.arm(Facts { rows: HashMap::from([(boss.to_string(), rows)]), general, ..Facts::default() }, &spells()); }
    fn ready() -> (Warn, mpsc::Receiver<voice::Say>, Cue, Cue) {
        let (mut w, heard) = empty("Pit [Heroic]");
        let (m, h) = (Cue::message("Grak draws a deep breath! Get back!", &[]), Cue::hit("Grak", "Fire Breath")); let leap = Cue::message("Grak leaps at Bob's spot!", &["Bob"]);
        for t in [cue(&m, "Grak", "Pit [Heroic]", "Get back"), cue(&h, "Grak", "Pit [Heroic]", "Fire"), cue(&leap, "Grak", "Pit [Heroic]", "Move"), cue(&m, "Grak", "Pit [Solo]", "Solo")] { w.keep(t); }
        let v = vec![row(&m, Timing::After { lo: 6, hi: 6, then: Some(h.clone()) }), row(&h, Timing::Told { by: m.clone(), lo: 6, hi: 6 }), row(&leap, Timing::Unknown)]; arm(&mut w, "Grak", v, vec![]); (w, heard, m, h)
    }
    fn said(r: &mpsc::Receiver<voice::Say>) -> Vec<String> { r.try_iter().map(|s| s.words).collect() }
    const T: i64 = 1_797_800_000;
    #[test] fn one_warning_for_the_message_and_its_attack() {
        let (mut w, heard, ..) = ready(); w.hear(&[line(T, "\\#FF0000Grak draws a deep breath! Get back!")], true, true, T * 1000 + 700);
        assert_eq!((w.texts.len(), w.bars.len()), (1, 1), "{:?}", w.texts); let t = &w.texts[0]; assert_eq!((t.words.as_str(), t.name.as_str(), t.from, t.to), ("Get back", "Fire Breath", Some((T + 6) * 1000), Some((T + 6) * 1000)), "from the time in the line, not from when it was read"); assert!(t.pic.as_ref().is_some_and(|p| p.boss));
        assert_eq!((w.bars[0].name.as_str(), w.bars[0].from), ("Get back", (T + 6) * 1000)); assert_eq!(said(&heard), ["Get back"]);
        w.hear(&[line(T + 6, "Grak's Fire Breath hits YOU for 9B heat damage.")], true, true, T * 1000 + 6300); assert_eq!((w.texts[0].from, w.texts[0].until, w.bars[0].until), (Some(T * 1000 + 6300), T * 1000 + 7000, T * 1000 + 6700), "it landed"); w.tick(T * 1000 + 7001); assert!(w.texts.is_empty() && w.bars.is_empty());
    }
    #[test] fn old_lines_and_other_people_warn_of_nothing() {
        let (mut w, heard, ..) = ready(); let l = [line(T, "\\#FF0000Grak draws a deep breath! Get back!")];
        w.hear(&l, false, true, T * 1000); w.hear(&l, true, true, (T + 60) * 1000); w.hear(&[line(T + 1, "\\#FF0000Grak leaps at Bob's spot!")], true, true, T * 1000 + 1500); assert!(w.texts.is_empty() && heard.try_recv().is_err());
        w.hear(&[line(T + 20, "\\#FF0000Grak leaps at Hero's spot!")], true, true, T * 1000 + 20_500); assert_eq!((w.texts[0].words.as_str(), w.texts[0].name.as_str(), w.texts[0].from), ("Move", "Grak leaps at your spot!", None)); assert!(w.bars.is_empty(), "no time is known, so there is no bar");
    }
    #[test] fn better_news_takes_the_place_of_older() {
        let (mut w, _heard) = empty("Pit"); let (a, b, h) = (Cue::message("Grak wakes!", &[]), Cue::message("Grak stares at all!", &[]), Cue::hit("Grak", "Stare"));
        for c in [&a, &b] { w.keep(cue(c, "Grak", "Pit", "Turn")); } arm(&mut w, "Grak", vec![row(&a, Timing::After { lo: 15, hi: 17, then: Some(h.clone()) }), row(&b, Timing::After { lo: 6, hi: 6, then: Some(h) })], vec![]);
        w.hear(&[line(T, "\\#FF0000Grak wakes!")], true, true, T * 1000 + 100); assert_eq!(w.texts[0].from, Some((T + 15) * 1000)); w.hear(&[line(T + 16, "\\#FF0000Grak stares at all!")], true, true, (T + 16) * 1000 + 100);
        assert_eq!((w.texts.iter().map(|t| t.from).collect::<Vec<_>>(), w.bars.iter().map(|t| t.from).collect::<Vec<_>>()), (vec![Some((T + 22) * 1000)], vec![(T + 22) * 1000]));
    }
    #[test] fn what_comes_again_and_again_has_a_bar_all_the_time_and_a_text_shortly_before() {
        let (mut w, heard) = empty("Pit"); let h = Cue::hit("Grak", "Tantrum"); w.keep(cue(&h, "Grak", "Pit", "Tantrum")); arm(&mut w, "Grak", vec![row(&h, Timing::Every { lo: 30, hi: 32 })], vec![]); let hit = |t| line(t, "Grak's Tantrum hits YOU for 9B heat damage.");
        w.hear(&[hit(T)], true, true, T * 1000 + 200); assert_eq!((w.texts.len(), w.bars.len(), w.bars[0].from, w.bars[0].to), (0, 1, (T + 30) * 1000, (T + 32) * 1000)); assert!(said(&heard).is_empty());
        w.hear(&[], true, true, (T + 25) * 1000 + 50); assert_eq!((w.texts.len(), w.bars.len()), (1, 1)); assert_eq!(said(&heard), ["Tantrum"]); w.hear(&[hit(T + 31)], true, true, (T + 31) * 1000); assert_eq!(w.bars.iter().map(|b| b.from).collect::<Vec<_>>(), [(T + 61) * 1000], "and runs again");
    }
    #[test] fn a_time_the_player_wrote_and_a_word_before_the_end() {
        let (mut w, heard) = empty("Pit"); let m = Cue::message("Grak wakes!", &[]); w.keep(Trigger { secs: Some((20, 20)), early: true, early_secs: 3, early_words: "Now".into(), ..cue(&m, "Grak", "Pit", "Turn") }); arm(&mut w, "Grak", vec![], vec![]);
        w.hear(&[line(T, "\\#FF0000Grak wakes!")], true, true, T * 1000); assert_eq!(w.bars[0].from, (T + 20) * 1000); assert_eq!(said(&heard), ["Turn"]); w.tick((T + 16) * 1000); assert!(said(&heard).is_empty()); w.tick((T + 17) * 1000); w.tick((T + 18) * 1000); assert_eq!(said(&heard), ["Now"], "once");
    }
    #[test] fn any_boss_but_only_once() {
        let (mut w, heard) = empty("Pit"); let (any, one) = (Cue::Message { text: "\u{2} prepares to throw rocks!".into() }, Cue::message("Grak prepares to throw rocks!", &[]));
        w.keep(Trigger { timer: true, ..Trigger::new(When::Cue { cue: any.clone() }, Place::General, "Rocks") }); let rows = vec![row(&any, Timing::After { lo: 5, hi: 6, then: Some(Cue::Says { who: "\u{2}".into(), text: "throws rocks!".into() }) })]; arm(&mut w, "Grak", vec![], rows.clone());
        w.hear(&[line(T, "\\#FF00FFOld Bob prepares to throw rocks!")], true, true, T * 1000); assert_eq!((w.texts[0].name.as_str(), w.bars[0].from, w.bars[0].to), ("throws rocks!", (T + 5) * 1000, (T + 6) * 1000)); assert_eq!(said(&heard), ["Rocks"]);
        w.keep(cue(&one, "Grak", "Pit", "My rocks")); arm(&mut w, "Grak", vec![], rows); w.hear(&[line(T + 60, "\\#FF00FFGrak prepares to throw rocks!")], true, true, (T + 60) * 1000); assert_eq!(said(&heard), ["My rocks"], "its own trigger counts");
    }
    #[test] fn a_save_on_the_tank_and_a_call_in_the_group() {
        let (mut w, heard) = empty("Pit"); w.keep(Trigger { timer: true, whom: Whom::Tank, ..Trigger::new(When::Save { spell: String::new() }, Place::Class { class: "inquisitor".into() }, "Tank saved") }); w.keep(Trigger { timer: true, finish: true, ..Trigger::new(When::Chat { text: "hymn up".into(), regex: false }, Place::General, "Hymn") }); arm(&mut w, "", vec![], vec![]);
        w.hear(&[line(T, "Tank1 is protected from death by Aid of Grom!"), line(T, "Mage1 is protected from death by Aid of Grom!")], true, false, T * 1000); assert_eq!((w.texts[0].name.as_str(), w.bars[0].name.as_str(), w.bars[0].from), ("Aid of Grom on Tank1", "Aid of Grom again", (T + 600) * 1000)); assert_eq!(said(&heard), ["Tank saved, Tank1"]);
        let call = |t, n: u8| line(t, &format!("\\aPC 7 Mage1:Mage1\\/a says to the group, \"hymn up {n} sec\"")); w.hear(&[call(T + 1, 40)], true, false, (T + 1) * 1000); w.hear(&[call(T + 9, 40)], true, false, (T + 9) * 1000);
        assert_eq!(w.bars.iter().map(|b| (b.name.as_str(), b.from)).collect::<Vec<_>>(), [("Hymn", (T + 41) * 1000), ("Aid of Grom again", (T + 600) * 1000)], "the running one was let finish");
    }
    #[test] fn a_long_timer_goes_on_when_the_list_changes() {
        let (mut w, _heard) = empty("Pit"); let id = w.keep(Trigger { timer: true, ..Trigger::new(When::Save { spell: String::new() }, Place::General, "Saved") }); arm(&mut w, "", vec![], vec![]); w.hear(&[line(T, "Tank1 is protected from death by Aid of Grom!")], true, false, T * 1000);
        w.keep(Trigger::new(When::Hand { text: "go1".into() }, Place::General, "Go")); w.place = "Hall".into(); arm(&mut w, "", vec![], vec![]); assert_eq!(w.bars.len(), 1); let t = w.list().iter().find(|t| t.id == id).unwrap().clone(); w.keep(Trigger { on: false, ..t }); arm(&mut w, "", vec![], vec![]); assert!(w.bars.is_empty());
    }
    #[test] fn a_buff_and_its_end() {
        let (mut w, _heard) = empty("Pit"); w.keep(Trigger { timer: true, ..Trigger::new(When::Buff { spell: "Loudest Hymn".into() }, Place::Class { class: "dirge".into() }, "Hymn") }); arm(&mut w, "", vec![], vec![]);
        w.hear(&[line(T, "Your group is protected by Mage1's Loudest Hymn!")], true, false, T * 1000); assert_eq!(w.bars[0].from, (T + 30) * 1000); w.hear(&[line(T + 20, "Tank1's group is no longer protected by a Loudest Hymn.")], true, false, (T + 20) * 1000); assert_eq!(w.bars[0].from, (T + 20) * 1000); w.tick((T + 21) * 1000); assert!(w.bars.is_empty());
    }
    /// Deep Wound ticks every 4.5 seconds, Low Blow does not.
    fn weak(whom: Whom) -> (Warn, mpsc::Receiver<voice::Say>) {
        let (mut w, heard) = empty("Pit"); let s = Spells::load("Deep Wound\t1\t2\t322\t53\tassassin\t\ttakes more damage\t36\t53\t4.5\nLow Blow\t1\t2\t0\t0\tassassin\ts\teasier to hit\t20\t30\t0\n");
        for n in ["Deep Wound", "Low Blow"] { w.keep(Trigger { timer: true, show: false, say: false, whom: whom.clone(), ..Trigger::new(When::Buff { spell: n.into() }, Place::Class { class: "assassin".into() }, n) }); } w.arm(Facts::default(), &s); (w, heard)
    }
    fn hits(t: i64, who: &str, what: &str, on: &str) -> String { line(t, &format!("{who} {what} hits {on} for 5 disease damage.")) }
    fn bars(w: &Warn) -> Vec<(&str, i64, bool)> { w.bars.iter().map(|b| (b.name.as_str(), b.from / 1000 - T, b.missing)).collect() }
    #[test] fn what_weakens_a_boss_stays_as_missing_until_it_is_cast_again() {
        let (mut w, _heard) = weak(Whom::Anybody); w.hear(&[hits(T, "YOUR", "Low Blow", "Grak"), hits(T, "YOUR", "Deep Wound II", "Grak")], true, true, T * 1000); assert_eq!(bars(&w), [("Low Blow", 20, false), ("Deep Wound", 36, false)]); assert_eq!(w.bars[0].early, Some((T + 17) * 1000), "red at the end");
        for t in [5, 9, 14, 18] { w.hear(&[hits(T + t, "YOUR", "Deep Wound II", "Grak")], true, true, (T + t) * 1000); w.tick((T + t) * 1000); } assert_eq!(bars(&w), [("Low Blow", 20, false), ("Deep Wound", 36, false)], "ticks are no new cast");
        w.tick((T + 21) * 1000); assert_eq!(bars(&w), [("Deep Wound", 36, false), ("Low Blow", 20, true)]); w.tick((T + 25) * 1000); w.hear(&[hits(T + 40, "Tank1's", "Low Blow", "Grak")], true, true, (T + 40) * 1000); assert_eq!(bars(&w).into_iter().find(|b| b.0 == "Low Blow"), Some(("Low Blow", 60, false)), "somebody cast it again");
    }
    #[test] fn without_its_ticks_it_is_gone_and_with_them_it_is_back() {
        let (mut w, _heard) = weak(Whom::Anybody); for t in [0, 5, 9] { w.hear(&[hits(T + t, "YOUR", "Deep Wound", "Grak")], true, true, (T + t) * 1000); } w.tick((T + 16) * 1000); assert_eq!(bars(&w), [("Deep Wound", 36, false)]);
        w.tick((T + 18) * 1000); assert!(w.bars[0].missing); w.hear(&[hits(T + 18, "YOUR", "Deep Wound", "Grak")], true, true, (T + 19) * 1000); assert_eq!(bars(&w), [("Deep Wound", 36, false)], "it was only a pause");
    }
    #[test] fn next_to_a_boss_the_others_do_not_count() {
        let (mut w, _heard) = weak(Whom::Anybody); w.hear(&[hits(T, "YOUR", "Low Blow", "a rat")], true, true, T * 1000); assert_eq!(w.bars.len(), 1); w.tick((T + 21) * 1000); assert!(w.bars.is_empty(), "of a rat it is not missing");
        w.hear(&[hits(T + 30, "YOUR", "Low Blow", "a rat"), hits(T + 30, "YOUR", "Low Blow", "Grak")], true, true, (T + 30) * 1000); w.hear(&[hits(T + 45, "YOUR", "Low Blow", "a rat")], true, true, (T + 45) * 1000); assert_eq!(bars(&w), [("Low Blow", 50, false)]); w.tick((T + 51) * 1000); assert!(w.bars[0].missing);
        w.hear(&[line(T + 55, "You have killed Grak.")], true, true, (T + 55) * 1000); assert!(w.bars.is_empty(), "dead");
    }
    #[test] fn the_end_of_the_fight_and_whose_it_is() {
        let (mut w, _heard) = weak(Whom::Me); w.hear(&[hits(T, "Tank1's", "Low Blow", "Grak")], true, true, T * 1000); assert!(w.bars.is_empty(), "of somebody else"); w.hear(&[hits(T + 1, "YOUR", "Low Blow", "Grak")], true, true, (T + 1) * 1000); w.tick((T + 30) * 1000); assert!(w.bars[0].missing);
        w.hear(&[], true, false, (T + 40) * 1000); assert!(w.bars.is_empty()); let (mut w, _heard) = weak(Whom::Anybody); w.hear(&[hits(T, "YOUR", "Low Blow", "Grak")], true, false, T * 1000); w.tick((T + 21) * 1000); assert!(w.bars.is_empty(), "nothing is missing when nobody fights");
    }
    /// Plays a real log through the bars: EQ2_LOG=<log> EQ2_SPELLS="Tracing Wound,Crippling Strike" EQ2_ME=<name> cargo test real_log -- --ignored --nocapture
    #[test] #[ignore = "needs a log of the game"] fn how_the_bars_do_in_a_real_log() {
        let raw = fs::read(std::env::var("EQ2_LOG").unwrap()).unwrap(); let text = String::from_utf8_lossy(&raw); let me = std::env::var("EQ2_ME").unwrap(); let (mut w, _heard) = empty("Pit"); w.me = me.clone(); let s = Spells::built_in().clone();
        for n in std::env::var("EQ2_SPELLS").unwrap().split(',') { w.keep(Trigger { timer: true, show: false, say: false, whom: Whom::Me, ..Trigger::new(When::Buff { spell: n.into() }, Place::Class { class: String::new() }, n) }); } w.arm(Facts::default(), &s);
        let (mut last, mut now, mut spans, mut gone) = (0, 0, HashMap::<String, (i64, i64, i64, i64)>::new(), HashMap::<String, i64>::new());
        for l in text.lines() { let Some((t, x)) = split_time(l) else { continue }; while now < t { now += 1; if now - last > 8 { now = t; } w.hear(&[], true, now - last <= 8, now * 1000); w.tick(now * 1000);
                for b in &w.bars { let v = spans.entry(b.name.clone()).or_default(); if b.missing { v.1 += 1; gone.entry(b.name.clone()).or_insert(now); } else { v.0 += 1; if let Some(g) = gone.remove(&b.name) { v.2 += 1; if b.start < g * 1000 { v.3 += 1; } } } } if w.bars.is_empty() { gone.clear(); } }
            if matches!(parse_line(x, &me), Some(Event::Damage { .. })) { last = t; } w.hear(&[l.to_string()], true, t - last <= 8, t * 1000); }
        for (n, v) in &spans { println!("{n}: up {} s, missing {} s, came back {} times, of these {} without a new cast", v.0, v.1, v.2, v.3); } assert!(spans.values().any(|v| v.0 > 0) && spans.values().any(|v| v.1 > 0), "a replay in which nothing is ever missing shows nothing");
    }
    #[test] fn what_is_missing_leaves_room_for_the_rest() {
        let (mut w, _heard) = weak(Whom::Anybody); w.hear(&[hits(T, "YOUR", "Low Blow", "Grak")], true, true, T * 1000); w.tick((T + 21) * 1000); assert!(w.bars[0].missing); let a = w.set[0].clone();
        for i in 0..BARS as i64 { w.bar(&a, 99, &i.to_string(), "Other".into(), None, (T + 21) * 1000, ((T + 90) * 1000, (T + 90) * 1000), (T + 21) * 1000); } assert_eq!(w.bars.len(), BARS); assert!(w.bars.iter().all(|b| !b.missing));
    }
    #[test] fn the_same_buff_of_two_people_is_two_bars_with_their_names() {
        let (mut w, _heard) = empty("Pit"); w.keep(Trigger { timer: true, show: false, ..Trigger::new(When::Buff { spell: "Red Rage".into() }, Place::Class { class: "berserker".into() }, "Rage") }); arm(&mut w, "", vec![], vec![]); let rage = |t, n: &str| line(t, &format!("{n}'s Red Rage heals {n} for 5 hit points."));
        w.hear(&[rage(T, "Tank1")], true, false, T * 1000); w.hear(&[rage(T + 5, "Mage1"), rage(T + 6, "Tank1")], true, false, (T + 6) * 1000); w.hear(&[line(T + 9, "YOUR Red Rage heals YOU for 5 hit points.")], true, false, (T + 9) * 1000);
        assert_eq!(w.bars.iter().map(|b| (b.name.as_str(), b.from / 1000 - T)).collect::<Vec<_>>(), [("Rage · Tank1", 28), ("Rage · Mage1", 33), ("Rage", 37)]);
    }
    #[test] fn the_end_of_the_fight_ends_the_countdown() { let (mut w, ..) = ready(); w.hear(&[line(T, "\\#FF0000Grak draws a deep breath! Get back!")], true, true, T * 1000); w.hear(&[], true, false, T * 1000 + 2000); assert!(w.texts.is_empty() && w.bars.is_empty()); }
    /// Grak curls up and takes 15% for 8 seconds, or he takes nothing at all from the pull on.
    fn shielded(exact: bool) -> (Warn, mpsc::Receiver<voice::Say>) {
        let (mut w, heard) = empty("Pit"); let t = w.list().iter().find(|t| t.is_shield()).unwrap().clone(); assert!(!t.on, "nothing is switched on by itself"); w.keep(Trigger { on: true, ..t });
        let s = Shield { boss: "Grak".into(), cue: exact.then(|| Cue::message("Grak curls up!", &[])), end: Some(Cue::message("Grak wakes!", &[])), times: 9, of: 9, fights: 3, usual: 8, lo: 8, hi: 8, exact, through: if exact { 15 } else { 0 } };
        w.arm(Facts { shields: vec![s], ..Facts::default() }, &spells()); (w, heard)
    }
    #[test] fn a_shield_is_a_big_text_for_three_seconds_and_a_bar_until_it_is_over() {
        let (mut w, heard) = shielded(true); let now = T * 1000 + 300; w.hear(&[line(T, "\\#FF0000Grak curls up!")], true, true, now); assert_eq!((w.texts.len(), w.bars.len()), (1, 1)); assert!(said(&heard).is_empty(), "the voice is off at first");
        let (t, b) = (&w.texts[0], &w.bars[0]); assert_eq!((t.words.as_str(), t.name.as_str(), t.from, t.until, t.colour), ("Hold", "Grak is shielded, 15% gets through", None, now + 3000, Some(3))); assert_eq!((b.name.as_str(), b.from, b.hold, b.up), ("Shielded, 15% gets through", (T + 8) * 1000, true, false));
        w.tick(now + 3001); assert_eq!((w.texts.len(), w.bars.len()), (0, 1), "only the bar is left"); w.hear(&[], true, true, (T + 8) * 1000); assert!(w.bars.is_empty() && w.texts.is_empty(), "nothing more after a short one");
    }
    #[test] fn a_long_shield_counts_up_and_its_end_is_told() {
        let (mut w, _heard) = shielded(false); let miss = |t| line(t, "YOUR Slash hits Grak but fails to inflict any damage."); w.hear(&[miss(T), miss(T + 1)], true, true, (T + 1) * 1000); assert_eq!((w.texts[0].words.as_str(), w.texts[0].name.as_str()), ("Immune", "Nothing gets through Grak"));
        assert!(w.bars[0].up && w.bars[0].start == T * 1000, "{:?}", w.bars); w.tick((T + 25) * 1000); assert_eq!((w.texts.len(), w.bars.len()), (0, 1)); let now = (T + 30) * 1000; w.hear(&[line(T + 30, "\\#FF0000Grak wakes!")], true, true, now);
        assert!(w.bars.is_empty()); let t = &w.texts[0]; assert_eq!((t.words.as_str(), t.name.as_str(), t.until, t.colour), ("Hit it", "Grak can be hurt now", now + 2000, Some(2)));
    }
    #[test] fn the_players_own_text_stays_and_the_shield_has_only_its_bar() {
        let (mut w, _heard) = shielded(true); let s = w.facts.shields.clone(); let any = Cue::Message { text: "\u{2} curls up!".into() }; w.keep(Trigger { timer: true, ..Trigger::new(When::Cue { cue: any.clone() }, Place::General, "Barrage") });
        w.arm(Facts { general: vec![row(&any, Timing::After { lo: 3, hi: 3, then: None })], shields: s, ..Facts::default() }, &spells()); w.hear(&[line(T, "\\#FF0000Grak curls up!")], true, true, T * 1000);
        assert_eq!(w.texts.iter().map(|t| t.words.as_str()).collect::<Vec<_>>(), ["Barrage"]); assert_eq!(w.bars.iter().map(|b| (b.name.as_str(), b.hold)).collect::<Vec<_>>(), [("Barrage", false), ("Shielded, 15% gets through", true)]);
        let (mut w, _heard) = shielded(true); w.hear(&[line(T, "\\#FF0000Grak curls up!")], true, true, T * 1000); w.keep(Trigger::new(When::Chat { text: "run".into(), regex: false }, Place::General, "Run")); let f = w.facts.clone(); w.arm(f, &spells());
        w.hear(&[line(T + 1, "\\aPC 7 Mage1:Mage1\\/a says to the group, \"run\"")], true, true, (T + 1) * 1000); assert_eq!(w.texts.iter().map(|t| t.words.as_str()).collect::<Vec<_>>(), ["Run"], "and takes its place if it comes later"); assert_eq!(w.bars.len(), 1);
    }
    #[test] fn a_shield_that_was_switched_off_is_quiet_and_the_fights_end_clears_the_rest() {
        let (mut w, _heard) = shielded(true); w.hear(&[line(T, "\\#FF0000Grak curls up!")], true, true, T * 1000); w.hear(&[], true, false, (T + 1) * 1000); assert!(w.texts.is_empty() && w.bars.is_empty());
        let t = w.list().iter().find(|t| t.is_shield()).unwrap().clone(); let id = t.id; w.keep(Trigger { id: 0, when: When::Shield { sudden: true, off: vec!["Grak|Grak curls up!".into()] }, ..t }); assert_eq!(w.list().iter().filter(|t| t.is_shield()).map(|t| t.id).collect::<Vec<_>>(), [id], "there is only one"); let f = w.facts.clone(); w.arm(f, &spells());
        w.hear(&[line(T + 100, "\\#FF0000Grak curls up!")], true, true, (T + 100) * 1000); assert!(w.texts.is_empty() && w.bars.is_empty()); w.forget(id); assert!(w.list().iter().any(|t| t.is_shield() && !t.on), "it can be switched off but not lost");
    }
    #[test] fn off_and_not_for_this_character() {
        let (mut w, ..) = ready(); assert_eq!(w.set.len(), 3); w.set_all(false); arm(&mut w, "Grak", vec![], vec![]); assert!(w.set.is_empty()); w.set_all(true); for t in w.list().to_vec() { w.keep(Trigger { play: eq2_parser::trigger::Play::Class("wizard".into()), ..t }); } w.class = "fury".into(); arm(&mut w, "Grak", vec![], vec![]); assert!(w.set.is_empty()); w.class = "wizard".into(); arm(&mut w, "Grak", vec![], vec![]); assert_eq!(w.set.len(), 3);
    }
    #[test] fn triggers_are_kept_and_a_broken_file_is_put_aside() {
        let d = std::env::temp_dir().join(format!("eq2warn-{}", std::process::id())); let _ = fs::remove_dir_all(&d); fs::create_dir_all(&d).unwrap(); let p = d.join("triggers.json"); let new = || Warn::new(Some(p.clone()), mpsc::channel().0, 80, 1.0, None, None);
        let list = |w: &Warn| w.list().iter().map(|t| (t.id, t.words.clone())).collect::<Vec<_>>(); let is = |v: &[(u64, &str)]| v.iter().map(|x| (x.0, x.1.to_string())).collect::<Vec<_>>(); let mut w = new(); assert_eq!(list(&w), is(&[(1, "Hold")]), "nobody made one yet: only the one for shields");
        let turn = cue(&Cue::message("Grak wakes!", &[]), "Grak", "Pit [Heroic]", "Turn"); assert_eq!(w.keep(turn.clone()), 2); assert_eq!(w.keep(Trigger { words: "Look".into(), ..turn }), 2, "the same thing is not there twice"); assert_eq!(w.keep(Trigger::new(When::Save { spell: String::new() }, Place::General, "Saved")), 3); assert_eq!(list(&new()), is(&[(1, "Hold"), (2, "Look"), (3, "Saved")]));
        fs::write(&p, "nonsense").unwrap(); assert_eq!(list(&new()), is(&[(1, "Hold")])); assert_eq!(fs::read_to_string(p.with_extension("old.json")).unwrap(), "nonsense"); let _ = fs::remove_dir_all(d);
    }
    #[test] fn a_friend_who_gets_the_file_has_the_countdown_before_the_first_fight() {
        let (mut w, _, m, h) = ready(); let ids: Vec<u64> = w.list().iter().filter(|t| t.when == When::Cue { cue: m.clone() } || t.when == When::Cue { cue: h.clone() }).map(|t| t.id).collect();
        let f = Facts { rows: HashMap::from([("Grak".to_string(), vec![row(&m, Timing::After { lo: 6, hi: 6, then: Some(h.clone()) }), row(&h, Timing::Told { by: m.clone(), lo: 6, hi: 6 })])]), ..Facts::default() };
        let known: Vec<_> = w.list().iter().filter_map(|t| Some((t.id, f.taught(t)?))).collect(); assert_eq!(known.iter().map(|k| k.0).collect::<Vec<_>>(), ids); w.teach(known); let file = serde_json::to_string(&w.kept).unwrap();
        let (mut friend, heard) = empty("Pit [Heroic]"); friend.kept = serde_json::from_str(&file).unwrap(); arm(&mut friend, "Grak", vec![], vec![]);
        friend.hear(&[line(T, "\\#FF0000Grak draws a deep breath! Get back!")], true, true, T * 1000 + 700); assert_eq!((friend.texts.len(), friend.bars.len(), friend.bars[0].from), (1, 1, (T + 6) * 1000)); assert_eq!(said(&heard), ["Get back"]);
        arm(&mut friend, "Grak", vec![row(&m, Timing::After { lo: 9, hi: 9, then: None })], vec![]); assert_eq!(friend.set.iter().find(|a| a.t.id == ids[0]).unwrap().timing, Timing::After { lo: 9, hi: 9, then: None }, "their own fights count more");
        let t = Trigger { when: When::Cue { cue: Cue::message("Grak yawns.", &[]) }, ..friend.list().iter().find(|t| t.id == ids[0]).unwrap().clone() }; friend.keep(t); assert_eq!(friend.list().iter().find(|t| t.id == ids[0]).unwrap().learned, None, "listens for something else now");
    }
    #[test] fn how_late_the_log_is() { let (mut w, ..) = ready(); assert!(w.late().is_none()); for i in 0..40 { w.hear(&[line(T + i, "x"), line(T + i, "y")], true, true, (T + i) * 1000 + if i % 8 == 0 { 3000 } else { 900 }); } let l = w.late().unwrap(); assert_eq!((l.seconds, l.usual, l.tenth), (40, 900, 3000)); }
}
