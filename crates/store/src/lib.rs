//! The "Saved fights" folder: a folder per day, a zipped file per boss fight, one file per zone visit for everything else.
//! The files are what counts. `index.json` only saves reading them all at every start; it follows whatever is moved, copied or deleted by hand.
use chrono::{Local, TimeZone};
use eq2_parser::{shield::{self, Shield}, boss::{self, Lesson}, buffs::{self, BuffRow, Cast}, debuffs::{self, Weakened}, fight::{same_place, Fight}, learn::{self, Evidence, Rules}, Outcome, Spells};
use flate2::{read::MultiGzDecoder, write::GzEncoder, Compression};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;
use std::fs;

/// Raise this when the parser learns something. A fight read again from its log then replaces the older version of itself.
/// 2: which uses count for ADC. 7: a fight keeps what was seen second by second, and what double cast is worked out from that.
/// 8: deaths without a killer. 9: a boss's chest, a stop of the game. 10: what everybody did second by second.
/// 11: buffs. 15: also those that only show by what they do. 16: also those people cast on themselves, and those the table gives to no class. 17: also companions that are called for a while.
pub const VERSION: u32 = 17;
/// Raise this when more is learned from the saved files, or when the spell table says something new about what weakens enemies. Then only the files are looked through again, not the logs.
const TAUGHT: u32 = 1;
const INDEX: &str = "index.json";
/// What each file teaches about abilities and about bosses. Like the index, it only saves reading all files again.
const LEARNED: &str = "learned.gz";
const KIND: &str = "eq2fight";

#[derive(Serialize)]
struct Out<'a> { v: u32, server: &'a str, fight: &'a Fight }
#[derive(Deserialize)]
struct In { v: u32, server: String, fight: Fight }

/// One saved fight, without its numbers per ability.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry { pub v: u32, pub server: String, pub me: String, pub zone: String, pub title: String, pub named: bool, pub outcome: Outcome, pub start: i64, pub last: i64, pub secs: i64, pub dps: f64, pub deaths: u32 }
impl Entry {
    fn of(v: u32, server: &str, f: &Fight) -> Entry {
        let w = f.view(&Spells::default(), false);
        Entry { v, server: server.into(), me: f.me.clone(), dps: w.players.iter().find(|p| p.me).map_or(0.0, |p| p.dps), zone: w.zone, title: w.title, named: w.named, outcome: w.outcome, start: f.start, last: f.last, secs: w.secs, deaths: w.deaths }
    }
    fn same_person(&self, server: &str, me: &str) -> bool { self.me == me && self.server == server }
    fn is(&self, k: &Key) -> bool { self.start == k.start && self.same_person(&k.server, &k.me) }
}
/// What tells one fight from all others.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Key { pub server: String, pub me: String, pub start: i64 }
/// Fights that belong together: one zone, without a long break.
#[derive(Debug, Clone, Serialize)]
pub struct Visit { pub zone: String, pub server: String, pub me: String, pub start: i64, pub last: i64, pub fights: Vec<Entry> }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Show { Bosses, Everything, Wipes }
impl Show { fn has(self, e: &Entry) -> bool { match self { Show::Bosses => e.named, Show::Everything => true, Show::Wipes => e.named && e.outcome == Outcome::Wipe } } }

#[derive(Default, Clone, Serialize, Deserialize)]
struct Known { size: u64, changed: u64, fights: Vec<Entry> }
#[derive(Default, Serialize, Deserialize)]
struct Index {
    /// The version of the meter that read the logs. After a change they are read again from the start, so that old fights get better too.
    #[serde(default)] v: u32, #[serde(default)] taught: u32,
    files: BTreeMap<String, Known>,
    /// How far each log has been read.
    #[serde(default)] logs: HashMap<String, u64>,
    /// Fights somebody deleted, here or in the folder. They are still in the log, and must not come back from there. Server, name, start, end.
    #[serde(default)] gone: Vec<(String, String, i64, i64)>,
    /// Logs that ACT had put aside were read once more, see `read_misnamed_again`.
    #[serde(default)] renamed: bool }

type Learned = BTreeMap<String, Taught>;
#[derive(Serialize, Deserialize)]
struct Taught { day: i64, abilities: Evidence, bosses: Vec<Lesson>, #[serde(default)] buffs: Vec<Cast>, /** What weakened enemies. */ #[serde(default)] weak: Vec<Weakened>, /** In how many fights each class was there, not counting the player's own. */ #[serde(default)] company: BTreeMap<String, usize> }
/// A zone, as far as it was fought in. Solo and heroic are two.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Zone { pub zone: String, pub last: i64, pub bosses: Vec<Foe> }
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Foe { pub boss: String, pub fights: usize, pub last: i64 }
pub struct Store { root: PathBuf, index: Index, changed: bool, learned: Learned,
    /// Worked out when asked for: what each day shows, and the rules for each day.
    days: HashMap<i64, Arc<Evidence>>, rules: HashMap<i64, Arc<Rules>> }

/// A name in the game is only letters. The letters, if there is more behind them.
fn right_name(me: &str) -> Option<&str> { let i = me.find(|c: char| !c.is_alphabetic())?; (i > 0).then(|| &me[..i]) }
fn stamp(p: &Path) -> Option<(u64, u64)> { let m = fs::metadata(p).ok()?; Some((m.len(), m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_millis() as u64)) }
fn read(p: &Path) -> Vec<In> {
    let Ok(f) = fs::File::open(p) else { return vec![] };
    // A file cut short, or a line from a newer version, must not take the good ones with it.
    BufReader::new(MultiGzDecoder::new(BufReader::new(f))).lines().map_while(Result::ok).filter_map(|l| serde_json::from_str(&l).ok()).collect()
}
/// Written beside it first: a crash half way leaves the old file.
fn write(p: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(d) = p.parent() { fs::create_dir_all(d)?; }
    let part = p.with_extension("part"); fs::write(&part, bytes)?; fs::rename(&part, p)
}
fn pack(fights: &[In]) -> io::Result<Vec<u8>> {
    let mut z = GzEncoder::new(vec![], Compression::default());
    for x in fights { serde_json::to_writer(&mut z, &Out { v: x.v, server: &x.server, fight: &x.fight })?; z.write_all(b"\n")?; }
    z.finish()
}
fn cast(f: &Fight) -> Vec<Cast> { f.buffs.iter().map(|b| Cast { class: b.by.as_ref().map_or(String::new(), |n| f.class_then(n).into()), me: f.me.as_str().into(), buff: b.clone() }).collect() }
fn company(f: &Fight) -> BTreeSet<String> { f.players().into_iter().filter(|p| *p != f.me).map(|p| f.class_then(p).to_string()).filter(|c| !c.is_empty()).collect() }
/// What Windows allows in a file name.
fn clean(s: &str) -> String {
    let s: String = s.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { ' ' } else { c }).take(80).collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" "); let s = s.trim_end_matches('.').trim(); if s.is_empty() { "Fight".into() } else { s.into() }
}
fn time(t: i64, form: &str) -> String { Local.timestamp_opt(t, 0).earliest().map_or_else(|| t.to_string(), |d| d.format(form).to_string()) }

impl Store {
    /// Opens the folder and brings the list up to date with the files in it. Makes nothing yet: the folder appears with the first fight.
    pub fn open(root: &Path) -> Store {
        let old: Index = fs::read(root.join(INDEX)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let mut s = Store { root: root.into(), index: Index { v: VERSION, taught: TAUGHT, files: BTreeMap::new(), logs: if old.v == VERSION { old.logs } else { HashMap::new() }, gone: old.gone, renamed: old.renamed }, changed: old.v != VERSION || old.taught != TAUGHT, learned: Learned::new(), days: HashMap::new(), rules: HashMap::new() };
        let mut taught: Learned = fs::File::open(root.join(LEARNED)).ok().and_then(|f| serde_json::from_reader(BufReader::new(MultiGzDecoder::new(BufReader::new(f)))).ok()).filter(|_| old.v == VERSION && old.taught == TAUGHT).unwrap_or_default();
        let (mut known, mut dirs) = (old.files, vec![root.to_path_buf()]);
        while let Some(d) = dirs.pop() { for p in fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()) {
            if p.is_dir() { dirs.push(p); continue; }
            if p.extension().is_none_or(|e| e != KIND) { continue; }
            let (Some(name), Some((size, at))) = (s.name(&p), stamp(&p)) else { continue };
            match (known.remove(&name), taught.remove(&name)) { (Some(k), Some(e)) if (k.size, k.changed) == (size, at) => { s.learned.insert(name.clone(), e); s.index.files.insert(name, k); } _ => s.learn(&p) }
        } }
        // Their file is gone and they are in no other: deleted by hand.
        let here: HashSet<Key> = s.entries().map(|(_, e)| Key { server: e.server.clone(), me: e.me.clone(), start: e.start }).collect();
        for e in known.into_values().flat_map(|k| k.fights) { s.changed = true; if !here.contains(&Key { server: e.server.clone(), me: e.me.clone(), start: e.start }) { s.index.gone.push((e.server, e.me, e.start, e.last)); } }
        s
    }
    pub fn root(&self) -> &Path { &self.root }
    fn name(&self, p: &Path) -> Option<String> { Some(p.strip_prefix(&self.root).ok()?.to_str()?.replace('\\', "/")) }
    fn learn(&mut self, p: &Path) {
        let (Some(name), Some((size, changed))) = (self.name(p), stamp(p)) else { return };
        let all = read(p); let mut e = Evidence::default(); for x in &all { e.add(&x.fight); }
        self.teach(&name, all.first().map(|x| Taught { day: learn::day(x.fight.start), abilities: e, bosses: all.iter().filter_map(|x| Lesson::of(&x.fight)).collect(), buffs: all.iter().flat_map(|x| cast(&x.fight)).collect(), weak: debuffs::weakened(all.iter().map(|x| &x.fight), Spells::built_in()), company: all.iter().flat_map(|x| company(&x.fight)).fold(BTreeMap::new(), |mut m, c| { *m.entry(c).or_default() += 1; m }) }));
        let fights = all.iter().map(|x| Entry::of(x.v, &x.server, &x.fight)).collect(); self.index.files.insert(name, Known { size, changed, fights }); self.changed = true;
    }
    /// Another opinion about one file, or none any more. What was worked out with the old one is forgotten.
    fn teach(&mut self, name: &str, new: Option<Taught>) {
        let old = self.learned.remove(name); for d in old.iter().chain(&new).map(|x| x.day) { self.days.remove(&d); self.rules.retain(|r, _| (r - d).abs() > learn::DAYS); }
        if let Some(n) = new { self.learned.insert(name.into(), n); }
    }
    /// What the fights around this time teach about abilities. Quick: a few thousandths of a second, and nothing if it was asked before.
    pub fn rules(&mut self, at: i64, spells: &Spells) -> Arc<Rules> {
        let day = learn::day(at); if let Some(r) = self.rules.get(&day) { return r.clone(); }
        let near: BTreeMap<i64, Vec<&Evidence>> = self.learned.values().filter(|t| (t.day - day).abs() <= learn::DAYS).fold(BTreeMap::new(), |mut m, t| { m.entry(t.day).or_insert_with(Vec::new).push(&t.abilities); m });
        for (d, all) in &near { self.days.entry(*d).or_insert_with(|| { let mut x = Evidence::default(); all.iter().for_each(|e| x.merge(e)); Arc::new(x) }); }
        let r = Arc::new(learn::rules(day, near.keys().map(|d| (*d, &*self.days[d])), spells)); self.rules.insert(day, r.clone()); r
    }
    /// What the fights with one boss in one place teach about it.
    pub fn boss(&self, name: &str, place: &str) -> Vec<boss::Row> { boss::rows(&self.learned.values().flat_map(|t| &t.bosses).filter(|l| l.boss == name && l.place == place).collect::<Vec<_>>()) }
    /// What many bosses do, wherever they are.
    pub fn general(&self) -> Vec<boss::Row> { boss::general(&self.learned.values().flat_map(|t| &t.bosses).collect::<Vec<_>>()) }
    /// What announces that a boss takes hardly any damage, and which bosses are like that from the pull on.
    pub fn shields(&self) -> Vec<Shield> { shield::learn(&self.learned.values().flat_map(|t| &t.bosses).collect::<Vec<_>>()) }
    /// What people cast on each other and on enemies, by class and spell. What weakens an enemy comes first.
    pub fn buffs(&self, spells: &Spells) -> Vec<BuffRow> {
        let mut v = buffs::debuff_rows(self.learned.values().flat_map(|t| &t.weak), spells); v.extend(buffs::rows(self.learned.values().flat_map(|t| &t.buffs), spells)); v.sort_by(|a, b| a.class.cmp(&b.class)); v
    }
    /// The classes of everybody the player fought beside, with the number of fights.
    pub fn company(&self) -> BTreeMap<String, usize> { let mut m = BTreeMap::new(); for (c, n) in self.learned.values().flat_map(|t| &t.company) { *m.entry(c.clone()).or_default() += n; } m }
    /// Every zone with a boss in it, the last one visited first, and the same for its bosses.
    pub fn zones(&self) -> Vec<Zone> {
        let mut all: HashMap<&str, HashMap<&str, (HashSet<i64>, i64)>> = HashMap::new();
        for l in self.learned.values().flat_map(|t| &t.bosses) { let e = all.entry(&l.place).or_default().entry(&l.boss).or_default(); e.0.insert(l.start); e.1 = e.1.max(l.start); }
        let mut v: Vec<Zone> = all.into_iter().map(|(z, b)| { let mut bosses: Vec<Foe> = b.into_iter().map(|(n, (f, last))| Foe { boss: n.into(), fights: f.len(), last }).collect(); bosses.sort_by(|a, b| b.last.cmp(&a.last).then(a.boss.cmp(&b.boss))); Zone { zone: z.into(), last: bosses[0].last, bosses } }).collect();
        v.sort_by(|a, b| b.last.cmp(&a.last).then(a.zone.cmp(&b.zone))); v
    }
    fn entries(&self) -> impl Iterator<Item = (&String, &Entry)> { self.index.files.iter().flat_map(|(n, k)| k.fights.iter().map(move |e| (n, e))) }
    pub fn len(&self) -> usize { self.index.files.values().map(|k| k.fights.len()).sum() }
    pub fn is_empty(&self) -> bool { self.len() == 0 }

    /// Where a new fight goes. A boss fight gets a name one can read, everything else goes to the file of that zone visit.
    fn place(&self, f: &Fight, e: &Entry) -> String {
        if !e.named { let at = if f.visit > 0 { f.visit } else { f.start }; return format!("{}/{} {}, other fights.{KIND}", time(at, "%Y-%m-%d"), time(at, "%H.%M"), clean(if e.zone.is_empty() { "Unknown zone" } else { &e.zone })); }
        let how = match e.outcome { Outcome::Kill => "kill", Outcome::Wipe => "wipe", Outcome::Ended => "ended" };
        let base = format!("{}/{} {}, {how}, {}m{:02}", time(f.start, "%Y-%m-%d"), time(f.start, "%H.%M"), clean(&e.title), e.secs / 60, e.secs % 60);
        (1..).map(|i| if i == 1 { format!("{base}.{KIND}") } else { format!("{base} ({i}).{KIND}") }).find(|n| !self.index.files.contains_key(n) && !self.root.join(n).exists()).unwrap_or(base)
    }

    /// Saves those that are not there yet, and says how many that were. A fight that turned out to be longer, or was read by a better version of the meter, replaces the old one.
    pub fn save(&mut self, server: &str, fights: Vec<Fight>) -> io::Result<usize> {
        let mut add: BTreeMap<String, Vec<In>> = BTreeMap::new(); let mut n = 0;
        // Older versions of fights that share a file with others go together, at the end: that file is then written once and not once per fight.
        let mut old: BTreeMap<String, Vec<(String, i64)>> = BTreeMap::new();
        // Of two that overlap the later one is right: it turned out to be longer, or its boss to be dead.
        let mut kept = vec![]; for f in fights { eq2_parser::fight::keep(&mut kept, f); }
        for f in kept {
            if self.index.gone.iter().any(|g| g.0 == server && g.1 == f.me && g.2 <= f.last && g.3 >= f.start) { continue; }
            let e = Entry::of(VERSION, server, &f);
            let met: Vec<(String, Entry)> = self.entries().filter(|(name, x)| x.same_person(server, &f.me) && x.start <= f.last && x.last >= f.start && !old.get(*name).is_some_and(|o| o.contains(&(x.me.clone(), x.start)))).map(|(n, x)| (n.clone(), x.clone())).collect();
            // Better is: longer, then newer, then one that knows its zone (at the start only the end of a log is read, and the zone can be missing), then one that knows how it ended.
            let rank = |x: &Entry| (x.last - x.start, x.v, !x.zone.is_empty(), match x.outcome { Outcome::Kill => 2, Outcome::Wipe => 1, Outcome::Ended => 0 }); if met.iter().any(|(_, x)| rank(x) >= rank(&e)) { continue; }
            for (name, x) in &met {
                if self.index.files[name].fights.len() > 1 { old.entry(name.clone()).or_default().push((x.me.clone(), x.start)); } else { self.remove(&Key { server: server.into(), me: f.me.clone(), start: x.start })?; }
            }
            // Not yet written ones of this same call cannot overlap: the tracker hands out each stretch of time once.
            let place = self.place(&f, &e); n += 1;
            if e.named { self.put(&place, vec![In { v: VERSION, server: server.into(), fight: f }])?; } else { add.entry(place).or_default().push(In { v: VERSION, server: server.into(), fight: f }); }
        }
        for name in old.keys() { add.entry(name.clone()).or_default(); }
        for (place, new) in add {
            let p = self.root.join(&place); let mut all = read(&p); if let Some(o) = old.get(&place) { all.retain(|x| x.server != server || !o.contains(&(x.fight.me.clone(), x.fight.start))); }
            all.extend(new); all.sort_by_key(|x| x.fight.start);
            if all.is_empty() { fs::remove_file(&p)?; self.index.files.remove(&place); self.teach(&place, None); self.changed = true; } else { self.put(&place, all)?; }
        }
        Ok(n)
    }
    fn put(&mut self, name: &str, fights: Vec<In>) -> io::Result<()> { let p = self.root.join(name); write(&p, &pack(&fights)?)?; self.learn(&p); Ok(()) }

    pub fn load(&self, k: &Key) -> Option<Fight> { let (n, _) = self.entries().find(|(_, e)| e.is(k))?; read(&self.root.join(n)).into_iter().find(|x| x.server == k.server && x.fight.me == k.me && x.fight.start == k.start).map(|x| x.fight) }
    /// Deletes one fight for good.
    pub fn delete(&mut self, k: &Key) -> io::Result<()> {
        let Some(g) = self.entries().find(|(_, e)| e.is(k)).map(|(_, e)| (e.server.clone(), e.me.clone(), e.start, e.last)) else { return Ok(()) };
        self.remove(k)?; self.index.gone.push(g); self.flush()
    }
    /// Takes one out, and its file if nothing else is in it.
    fn remove(&mut self, k: &Key) -> io::Result<()> {
        let Some(name) = self.entries().find(|(_, e)| e.is(k)).map(|x| x.0.clone()) else { return Ok(()) };
        let p = self.root.join(&name); let mut all = read(&p); all.retain(|x| !(x.server == k.server && x.fight.me == k.me && x.fight.start == k.start));
        self.changed = true; if all.is_empty() { fs::remove_file(&p)?; self.index.files.remove(&name); self.teach(&name, None); return Ok(()); } self.put(&name, all)
    }

    /// Newest first, grouped by zone visit, until about `limit` fights. The flag says that there are more.
    pub fn visits(&self, show: Show, limit: usize) -> (Vec<Visit>, bool) {
        let mut all: Vec<&Entry> = self.entries().map(|x| x.1).collect(); all.sort_by(|a, b| b.start.cmp(&a.start).then(a.me.cmp(&b.me)));
        // A fight file that was copied is there twice.
        let mut seen = HashSet::new(); all.retain(|e| seen.insert((&e.server, &e.me, e.start)));
        let (mut v, mut n): (Vec<Visit>, usize) = (vec![], 0);
        for e in all {
            let same = v.last().is_some_and(|x| x.start - e.last < 3600 && e.same_person(&x.server, &x.me) && same_place(&x.zone, &e.zone));
            if !same { v.retain(|x| !x.fights.is_empty()); if n >= limit { return (v, true); } v.push(Visit { zone: e.zone.clone(), server: e.server.clone(), me: e.me.clone(), start: e.start, last: e.last, fights: vec![] }); }
            let Some(x) = v.last_mut() else { continue }; x.start = e.start; if show.has(e) { x.fights.push(e.clone()); n += 1; }
        }
        v.retain(|x| !x.fights.is_empty()); (v, false)
    }
    /// Every fight of one person between two times, in order: a whole zone visit.
    pub fn between(&self, server: &str, me: &str, start: i64, last: i64) -> Vec<Fight> {
        let files: HashSet<&String> = self.entries().filter(|(_, e)| e.same_person(server, me) && e.start >= start && e.last <= last).map(|x| x.0).collect();
        let mut v: Vec<Fight> = files.into_iter().flat_map(|n| read(&self.root.join(n))).filter(|x| x.server == server && x.fight.me == me && x.fight.start >= start && x.fight.last <= last).map(|x| x.fight).collect();
        v.sort_by_key(|f| f.start); v.dedup_by_key(|f| f.start); v
    }
    /// Kills of the same boss in the same kind of zone, the closest in time first.
    pub fn kills(&self, f: &Fight, most: usize) -> Vec<Fight> {
        let title = f.title().0; let mut v: Vec<&Entry> = self.entries().map(|x| x.1).filter(|e| e.named && e.outcome == Outcome::Kill && e.title == title && same_place(&e.zone, &f.zone)).collect();
        v.sort_by_key(|e| ((e.start - f.start).abs(), e.start)); v.dedup_by_key(|e| e.start); v.truncate(most);
        v.into_iter().filter_map(|e| self.load(&Key { server: e.server.clone(), me: e.me.clone(), start: e.start })).collect()
    }

    pub fn log_read(&self, log: &str) -> u64 { self.index.logs.get(log).copied().unwrap_or(0) }
    pub fn set_log_read(&mut self, log: &str, to: u64) { self.index.logs.insert(log.into(), to); self.changed = true; }
    /// Up to 0.4.0 a log that ACT had put aside, `eq2log_Hero.2026.12.26.txt`, was taken for a character of that name, and all its fights were saved a second time. Such logs are read once more, now for the right one.
    pub fn read_misnamed_again(&mut self) {
        if self.index.renamed { return; } (self.index.renamed, self.changed) = (true, true);
        let bad: HashSet<String> = self.entries().filter(|(_, e)| right_name(&e.me).is_some()).map(|(_, e)| format!("eq2log_{}.txt", e.me)).collect(); self.index.logs.retain(|p, _| !bad.iter().any(|b| p.ends_with(b.as_str())));
    }
    /// Takes out the second one of such a pair. One that is there only once stays, whatever its name.
    pub fn drop_misnamed(&mut self) -> io::Result<usize> {
        let bad: Vec<Entry> = self.entries().filter(|(_, e)| right_name(&e.me).is_some()).map(|x| x.1.clone()).collect(); let mut n = 0;
        for b in bad { let me = right_name(&b.me).unwrap_or_default(); if self.entries().any(|(_, e)| e.same_person(&b.server, me) && e.start <= b.start && e.last >= b.last) { self.remove(&Key { server: b.server, me: b.me, start: b.start })?; n += 1; } } Ok(n)
    }
    /// Writes the list, if it changed. Losing it only costs time at the next start.
    pub fn flush(&mut self) -> io::Result<()> { if !self.changed || self.is_empty() && !self.root.is_dir() { return Ok(()); } let mut z = GzEncoder::new(vec![], Compression::default()); serde_json::to_writer(&mut z, &self.learned)?; write(&self.root.join(LEARNED), &z.finish()?)?;
        write(&self.root.join(INDEX), &serde_json::to_vec(&self.index)?)?; self.changed = false; Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eq2_parser::Tracker;
    fn folder(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("eq2store-{}-{name}", std::process::id())); let _ = fs::remove_dir_all(&d); d }
    const DAY: i64 = 1_797_800_000;
    /// One hit a second on `who` from `start` for `n` seconds.
    fn fight(who: &str, start: i64, n: i64, zone: Option<(i64, &str)>) -> Fight {
        let mut t = Tracker::new("Hero"); if let Some((at, z)) = zone { t.feed(at, &format!("You have entered {z}.")); }
        for i in 0..=n { assert!(t.feed(start + i, &format!("YOU hit {who} for 4.1B crushing damage.")).is_none()); } t.feed(start + n, &format!("You have killed {who}.")); t.tick(start + n + 99).unwrap()
    }
    fn files(d: &Path) -> Vec<String> { let s = Store::open(d); s.index.files.keys().cloned().collect() }
    fn key(start: i64) -> Key { Key { server: "S".into(), me: "Hero".into(), start } }

    #[test] fn a_fight_comes_back_as_it_was() {
        let d = folder("same"); let mut s = Store::open(&d); assert!(!d.exists(), "nothing is made before there is a fight");
        let f = fight("Grak", DAY, 65, Some((DAY - 5, "Pit: Deep [Heroic]"))); assert_eq!(s.save("S", vec![f.clone()]).unwrap(), 1);
        let g = s.load(&key(DAY)).unwrap(); let show = |f: &Fight| serde_json::to_string(&(f.view(&Spells::default(), false), f.breakdown("Hero", &Spells::default()))).unwrap(); assert_eq!(show(&f), show(&g));
        assert_eq!(files(&d), [format!("{}/{} Grak, kill, 1m05.eq2fight", time(DAY, "%Y-%m-%d"), time(DAY, "%H.%M"))]);
    }
    #[test] fn a_boss_that_turned_out_to_be_dead() {
        let d = folder("chest"); let mut s = Store::open(&d); let mut t = Tracker::new("Hero"); let mut say = |at: i64, l: &str| t.feed(DAY + at, l); let mut v = vec![];
        for i in 0..20 { v.extend(say(i, "YOU hit Grak for 5 crushing damage.")); } for i in 40..45 { v.extend(say(i, "YOU hit a rat for 5 crushing damage.")); } v.extend(say(60, "Something stirs."));
        assert_eq!((v.len(), s.save("S", v.clone()).unwrap()), (2, 2)); assert!(files(&d).iter().any(|f| f.contains("Grak, ended")));
        let f = say(61, "You loot \\aITEM 1 -2:Helm\\/a from the Ornate Chest of Grak.").unwrap(); v.push(f.clone());
        assert_eq!(s.save("S", vec![f]).unwrap(), 1); assert!(files(&d).iter().any(|f| f.contains("Grak, kill"))); assert_eq!((s.len(), files(&d).len()), (2, 2), "the rat stays");
        assert_eq!(Store::open(&folder("chest2")).save("S", v).unwrap(), 2, "all in one go");
    }
    #[test] fn going_to_a_revive_point_turns_the_saved_fight_into_a_wipe() {
        let d = folder("released"); let mut s = Store::open(&d); let mut t = Tracker::new("Hero"); let mut say = |at: i64, x: &str| t.feed(DAY + at, x);
        for x in ["YOU hit Grak for 10 crushing damage.", "Tank hits Grak for 10 crushing damage.", "Healer hits Grak for 10 crushing damage.", "Bob hits Grak for 10 crushing damage.", "Grak hits Tank for 5 crushing damage.", "Grak hits Healer for 5 crushing damage.", "Grak hits Bob for 5 crushing damage.", "Grak has killed Bob.", "Grak has killed you."] { assert!(say(0, x).is_none()); }
        let first = say(10, "Something stirs.").unwrap(); s.save("S", vec![first]).unwrap(); assert!(files(&d).iter().any(|f| f.contains("Grak, ended")));
        let f = say(12, "Reviving in Pit [Heroic] at Old Hall.").unwrap(); assert_eq!(s.save("S", vec![f]).unwrap(), 1); assert_eq!((s.len(), files(&d).len()), (1, 1)); assert!(files(&d)[0].contains("Grak, wipe"));
    }
    #[test] fn nothing_is_saved_twice() {
        let d = folder("twice"); let mut s = Store::open(&d); let f = fight("Grak", DAY, 20, Some((DAY - 5, "Pit"))); s.save("S", vec![f.clone()]).unwrap();
        assert_eq!(s.save("S", vec![f.clone()]).unwrap(), 0); s.flush().unwrap(); assert_eq!(Store::open(&d).save("S", vec![f]).unwrap(), 0); assert_eq!(s.len(), 1);
        assert_eq!(s.save("S", vec![fight("Grak", DAY + 10, 10, Some((DAY - 5, "Pit")))]).unwrap(), 0, "only the end of one that is there");
        assert_eq!(s.save("S", vec![fight("Grak", DAY - 30, 50, Some((DAY - 35, "Pit")))]).unwrap(), 1, "it turned out to have started earlier"); assert_eq!((s.len(), files(&d).len()), (1, 1));
        assert_eq!(s.save("Other", vec![fight("Grak", DAY, 20, None)]).unwrap(), 1, "someone else at the same time"); assert_eq!(s.len(), 2);
    }
    #[test] fn fights_of_a_log_that_act_had_renamed() {
        let d = folder("misnamed"); let mut s = Store::open(&d); let old = |t: i64| { let mut f = fight("Grak", t, 20, None); f.me = "Hero.2026.12.26".into(); f }; s.save("S", vec![fight("Grak", DAY, 20, None)]).unwrap(); s.save("S", vec![old(DAY), old(DAY + 500)]).unwrap(); assert_eq!(s.len(), 3);
        for (p, n) in [("x/eq2log_Hero.txt", 5), ("x/eq2log_Hero.2026.12.26.txt", 9)] { s.set_log_read(p, n); } s.read_misnamed_again(); assert_eq!((s.log_read("x/eq2log_Hero.txt"), s.log_read("x/eq2log_Hero.2026.12.26.txt")), (5, 0));
        s.set_log_read("x/eq2log_Hero.2026.12.26.txt", 9); s.read_misnamed_again(); assert_eq!(s.log_read("x/eq2log_Hero.2026.12.26.txt"), 9, "only once");
        assert_eq!(s.drop_misnamed().unwrap(), 1); assert_eq!((s.len(), files(&d).len()), (2, 2), "the one that is nowhere else stays"); s.save("S", vec![fight("Grak", DAY + 500, 20, None)]).unwrap(); assert_eq!((s.drop_misnamed().unwrap(), s.len()), (1, 2)); assert!(s.load(&key(DAY)).is_some() && s.load(&key(DAY + 500)).is_some());
    }
    #[test] fn one_that_knows_its_zone_replaces_one_that_does_not() {
        let mut s = Store::open(&folder("zone")); s.save("S", vec![fight("Grak", DAY, 20, None)]).unwrap(); assert_eq!(s.save("S", vec![fight("Grak", DAY, 20, Some((DAY - 5, "Pit")))]).unwrap(), 1);
        assert_eq!((s.len(), s.load(&key(DAY)).unwrap().zone.as_str()), (1, "Pit")); assert_eq!(s.save("S", vec![fight("Grak", DAY, 20, None)]).unwrap(), 0);
    }
    #[test] fn other_fights_of_a_visit_share_a_file() {
        let d = folder("trash"); let mut s = Store::open(&d); let z = Some((DAY - 5, "Pit"));
        s.save("S", vec![fight("a rat", DAY, 5, z), fight("a bat", DAY + 60, 5, z)]).unwrap(); s.save("S", vec![fight("a cat", DAY + 120, 5, z), fight("Grak", DAY + 200, 5, z)]).unwrap();
        assert_eq!((files(&d).len(), s.len()), (2, 4)); assert_eq!(s.load(&key(DAY + 60)).unwrap().title().0, "a bat");
        s.delete(&key(DAY + 60)).unwrap(); assert!(s.load(&key(DAY + 60)).is_none() && s.load(&key(DAY)).is_some()); s.delete(&key(DAY + 200)).unwrap(); assert_eq!(files(&d).len(), 1);
    }
    #[test] fn the_list_follows_the_folder() {
        let d = folder("moved"); let mut s = Store::open(&d); s.save("S", vec![fight("Grak", DAY, 5, None), fight("Brun", DAY + 90, 5, None)]).unwrap(); s.set_log_read("a log", 7); s.flush().unwrap();
        let mut f = files(&d).into_iter(); fs::create_dir_all(d.join("Best")).unwrap(); fs::rename(d.join(f.next().unwrap()), d.join("Best/my first.eq2fight")).unwrap(); fs::remove_file(d.join(f.next().unwrap())).unwrap();
        let s = Store::open(&d); assert_eq!((s.len(), s.log_read("a log")), (1, 7)); assert_eq!(files(&d), ["Best/my first.eq2fight"]);
        let list = fs::read_to_string(d.join(INDEX)).unwrap(); fs::write(d.join(INDEX), list.replacen(&format!("\"v\":{VERSION}"), "\"v\":0", 1)).unwrap();
        assert_eq!(Store::open(&d).log_read("a log"), 0, "a new version reads the logs again");
        fs::remove_file(d.join(INDEX)).unwrap(); assert_eq!(Store::open(&d).len(), 1, "without the list");
        fs::write(d.join("Best/broken.eq2fight"), b"nonsense").unwrap(); assert_eq!(Store::open(&d).len(), 1, "a broken file");
    }
    #[test] fn deleted_ones_do_not_come_back_from_the_log() {
        let d = folder("gone"); let mut s = Store::open(&d); let all = || vec![fight("Grak", DAY, 5, None), fight("Brun", DAY + 90, 5, None), fight("Mog", DAY + 200, 5, None)];
        s.save("S", all()).unwrap(); s.flush().unwrap(); s.delete(&key(DAY)).unwrap(); fs::remove_file(d.join(files(&d).iter().find(|f| f.contains("Brun")).unwrap())).unwrap();
        let mut s = Store::open(&d); assert_eq!((s.save("S", all()).unwrap(), s.len()), (0, 1)); s.flush().unwrap(); assert_eq!(Store::open(&d).save("S", all()).unwrap(), 0);
        fs::remove_dir_all(&d).unwrap(); assert_eq!(Store::open(&d).save("S", all()).unwrap(), 3, "the whole folder deleted: starting over");
    }
    #[test] fn a_file_cut_short_keeps_what_is_whole() {
        let d = folder("cut"); let mut s = Store::open(&d); let z = Some((DAY - 5, "Pit")); s.save("S", vec![fight("a rat", DAY, 5, z)]).unwrap();
        let p = d.join(&files(&d)[0]); let mut b = fs::read(&p).unwrap(); let whole = b.clone(); b.extend(&whole[..whole.len() / 2]); fs::write(&p, b).unwrap(); assert_eq!(Store::open(&d).len(), 1);
    }
    #[test] fn visits_are_newest_first_and_filtered() {
        let mut s = Store::open(&folder("visits")); let (a, b) = (Some((DAY - 5, "Pit")), Some((DAY + 9000, "Hall 2")));
        s.save("S", vec![fight("Grak", DAY, 5, a), fight("a rat", DAY + 60, 5, a), fight("Grak", DAY + 120, 5, a), fight("Brun", DAY + 9010, 5, b), fight("a rat", DAY + 9100, 5, b)]).unwrap();
        let look = |show, n| { let (v, more) = s.visits(show, n); (v.iter().map(|x| (x.zone.clone(), x.fights.iter().map(|f| f.title.clone()).collect::<Vec<_>>().join(","))).collect::<Vec<_>>(), more) };
        let t = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(look(Show::Bosses, 99), (vec![t("Hall 2", "Brun"), t("Pit", "Grak,Grak")], false)); assert_eq!(look(Show::Everything, 99).0[1].1, "Grak,a rat,Grak");
        assert_eq!(look(Show::Bosses, 1), (vec![t("Hall 2", "Brun")], true)); assert_eq!(look(Show::Wipes, 99), (vec![], false));
        let v = &s.visits(Show::Bosses, 99).0[1]; assert_eq!(s.between("S", "Hero", v.start, v.last).len(), 3, "a whole visit has the small fights too");
        assert_eq!(s.kills(&fight("Grak", DAY + 130, 5, Some((1, "Pit 4"))), 9).iter().map(|f| f.start).collect::<Vec<_>>(), [DAY + 120, DAY]);
    }
    #[test] fn learns_from_the_files_that_are_there() {
        let d = folder("learn"); let mut s = Store::open(&d); let spells = Spells::default();
        let casts = |start: i64, double: bool| { let mut t = Tracker::new("Hero"); for i in 0..60 { for a in ["One", "Two", "Three"] { if double && i % 2 == 0 { t.feed(start + i * 3, &format!("YOUR {a} multi attacks Grak for 1 heat damage.")); } t.feed(start + i * 3, &format!("YOUR {a} hits Grak for 1 heat damage.")); } } t.tick(start + 9999).unwrap() };
        let day = 86_400; s.save("S", vec![casts(DAY, true), casts(DAY + 50 * day, false)]).unwrap(); let can = |s: &mut Store, at: i64| s.rules(at, &spells).of("One").can;
        assert_eq!((can(&mut s, DAY), can(&mut s, DAY + 5 * day), can(&mut s, DAY + 50 * day)), (true, true, false), "too long ago to say anything");
        s.save("S", vec![casts(DAY + 40 * day, true)]).unwrap(); assert!(!can(&mut s, DAY + 50 * day), "it did not double on that very day"); assert!(can(&mut s, DAY + 45 * day - 999_999)); s.flush().unwrap();
        let mut s = Store::open(&d); assert!(!s.changed, "nothing had to be read again"); assert!(can(&mut s, DAY)); fs::remove_file(d.join(LEARNED)).unwrap(); let mut s = Store::open(&d); assert!(can(&mut s, DAY), "without what was kept");
        s.delete(&key(DAY)).unwrap(); assert!(!can(&mut s, DAY), "a deleted fight teaches nothing");
    }
    #[test] fn learns_about_bosses() {
        let d = folder("boss"); let mut s = Store::open(&d); let f = |start: i64, zone: &str| { let mut t = Tracker::new("Hero"); t.feed(start - 5, &format!("You have entered {zone}.")); for i in 0..40 { t.feed(start + i, "YOU hit Grak for 5B crushing damage."); if i % 10 == 5 { t.feed(start + i, "Grak's Claw hits YOU for 5B crushing damage."); } } t.tick(start + 999).unwrap() };
        s.save("S", vec![f(DAY, "Pit [Heroic]"), f(DAY + 5000, "Pit [Heroic] 2"), f(DAY + 9000, "Pit [Solo]")]).unwrap(); s.flush().unwrap();
        for s in [&s, &Store::open(&d)] { let r = s.boss("Grak", "Pit [Heroic]"); assert_eq!((r.len(), r[0].times, r[0].fights, r[0].of), (1, 8, 2, 2)); assert_eq!(s.boss("Grak", "Pit [Solo]")[0].times, 4); assert!(s.boss("Grak", "").is_empty()); }
        // Written by 0.13, which knew nothing of bosses.
        let mut z = GzEncoder::new(vec![], Compression::default()); z.write_all(br#"{"a.eq2fight":[1,{}]}"#).unwrap(); fs::write(d.join(LEARNED), z.finish().unwrap()).unwrap(); assert_eq!(Store::open(&d).boss("Grak", "Pit [Heroic]").len(), 1);
    }
    #[test] fn a_newer_version_replaces_every_fight_in_a_shared_file() {
        // Saved by an older version, then all read from the log again, with one more: none twice, none lost, the neighbour of another server untouched.
        let d = folder("again"); let mut s = Store::open(&d); let f = |i: i64| fight("Grak", DAY + i * 100, 20, None); s.save("S", (0..30).map(f).collect()).unwrap(); s.save("Other", vec![f(3)]).unwrap();
        for k in s.index.files.values_mut() { for e in &mut k.fights { e.v = 1; } } assert_eq!(s.save("S", (0..31).map(f).collect()).unwrap(), 31);
        let mut at: Vec<_> = s.entries().filter(|(_, e)| e.server == "S").map(|(_, e)| (e.start, e.v)).collect(); at.sort(); assert_eq!(at, (0..31).map(|i| (DAY + i * 100, VERSION)).collect::<Vec<_>>()); assert_eq!(s.entries().filter(|(_, e)| e.server == "Other").count(), 1);
        s.flush().unwrap(); assert_eq!(Store::open(&d).len(), 32); assert!(s.load(&Key { server: "S".into(), me: "Hero".into(), start: DAY + 500 }).is_some());
    }
    #[test] fn names_windows_accepts() { assert_eq!((clean("Pit: Deep / \"End\"?"), clean("..."), clean("Grak.")), ("Pit Deep End".into(), "Fight".into(), "Grak".into())); }
}
