//! Events -> fights -> numbers per player.
use crate::buffs::{chat, Book, Buff, Channel, How};
use crate::line::{parse_line, Crit, Event, Source, Swing, INTERCEPT, NOBODY};
use crate::curse::{self, Curses, Quick};
use crate::learn::{Lasts, Rule};
use crate::shield::{self, Felt, Lost, Strokes};
use crate::spells::Spells;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::sync::Arc;

/// Seconds without combat that end a fight. Same as ACT.
pub const GAP: i64 = 6;
/// Someone whose first action comes later than this, and after a tenth of the fight, joined late.
pub const LATE: i64 = 10;
/// How long lines between people we cannot place are remembered, in case one turns out to be ours.
const REMEMBER: i64 = 180;
/// The game can stop for some seconds in the middle of a fight. Then nothing at all is written, not even a buff, and after that everything at once.
const FROZEN: i64 = 30;
/// It only looks like that if much was written until then: this many lines in the last three seconds. Alone, ten quiet seconds between two pulls are normal.
const BUSY: usize = 40;
/// So long after a fight a chest may still show that its boss died.
const LOOT: i64 = 300;
/// So many seconds without a line, in the middle of a busy log, are shown as a stop of the game.
const STOPPED: i64 = 5;
/// How many seconds before a death are kept for looking back at it.
pub const RECAP: i64 = 10;
pub const AUTO: &str = "Auto Attack";
type Name = Arc<str>;
type Key = (Name, Name, Name); // who, with what, to whom

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Stat {
    pub hits: u32, pub avoided: u32, pub sum: f64, pub min: f64, pub max: f64, pub nonzero: u32,
    /// normal, legendary, fabled, mythical
    pub crits: [u32; 4], pub kind: String, pub pet: bool, pub ward: bool,
    /// Extra hits the log calls "multi attacks".
    #[serde(default)] pub doubles: u32,
    /// Every second in which this hit or missed the target. What double cast, and where one cast ends, is worked out from it when somebody looks
    /// (`judge`), because the rules for that are learned and get better.
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub(crate) seen: Vec<Use>,
    /// Uses, and those that were double cast. A use is one cast or one tick on one target: several normal hits in the same second are parts of one use,
    /// or an ability that lands three hits and one double would look like 33%. Only in sums, and in fights saved before 0.11.
    #[serde(default, skip_serializing_if = "none")] pub uses: u32, #[serde(default, skip_serializing_if = "none")] pub doubled: u32,
    /// The part of `sum` that wards and interceptions stopped. The log takes it off the hit; we put it back, or a fully warded boss would seem to hit for nothing.
    #[serde(default)] pub stopped: f64,
    /// It is known that this one can double cast, so 0% means 0% and not "we cannot tell".
    #[serde(default)] pub can: bool,
    /// What became of those that did not land: resisted, parried, riposted, dodged, blocked, missed, anything else. Together they are `avoided`.
    #[serde(default)] pub missed: [u32; 7],
    /// Hits that did nothing: "but fails to inflict any damage". They are in `hits`, as in ACT.
    #[serde(default)] pub zero: u32,
    /// Every cast of something that works over time, on this target, in order. Its ticks count once together in `uses`, or one unlucky cast would look like nine.
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub runs: Vec<Run>,
    /// The second in which it cannot be known whether a use was doubled.
    #[serde(skip)] void_at: Option<i64>,
    /// Uses that landed in the second the target died. Only in sums.
    #[serde(skip)] cut: u32,
}
/// One cast of something that works over time, on one target: when it began, its ticks, whether they are doubled (all of them are, or none; not known if
/// the target died or resisted in the only one), and when the last one was.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Run(pub i64, pub u32, pub Option<bool>, #[serde(skip)] i64);
/// What one of us did and got in each second that had any: seconds from the start, and how much.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Line { pub dealt: Vec<(i64, u64)>, pub healed: Vec<(i64, u64)>, pub taken: Vec<(i64, u64)> }
/// One attack of an enemy: the seconds in which it did something to us, how much, and to how many of us.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Attack { pub from: Name, pub name: Name, pub at: Vec<(i64, u64, u8)> }
fn tally(v: &mut Vec<(i64, f64)>, t: i64, x: f64) { let i = v.partition_point(|e| e.0 < t); match v.get_mut(i) { Some(e) if e.0 == t => e.1 += x, _ => v.insert(i, (t, x)) } }
/// One second of one ability on one target: when, how many lines (hits, doubles and misses), and what was among them.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(crate) struct Use(pub i64, pub u8, pub u8);
/// It hit; "multi attacks" was there; it was also resisted or missed; the target died.
pub(crate) const HIT: u8 = 1; pub(crate) const MULTI: u8 = 2; pub(crate) const MISS: u8 = 4; pub(crate) const DEAD: u8 = 8;
fn none(n: &u32) -> bool { *n == 0 }
/// Ticks further apart than this are of two casts.
pub(crate) const TICK: i64 = 7;
/// What the log says happened to an attack -> its place in `Stat::missed`.
fn miss(how: &str) -> usize { ["resist", "parry", "riposte", "dodge", "block", "miss"].iter().position(|h| *h == how).unwrap_or(6) }
impl Stat {
    fn mark(&mut self, t: i64, what: u8) {
        let i = self.seen.partition_point(|u| u.0 < t);
        if self.seen.get(i).is_none_or(|u| u.0 != t) { self.seen.insert(i, Use(t, 0, if self.void_at == Some(t) { DEAD } else { 0 })); }
        let u = &mut self.seen[i]; u.1 = u.1.saturating_add(1); u.2 |= what;
    }
    fn died(&mut self, t: i64) { self.void_at = Some(t); if let Some(u) = self.seen.iter_mut().rev().find(|u| u.0 == t) { u.2 |= DEAD; } }
    /// Whether one use was doubled, if that can be known.
    fn known(&self, r: &Rule, lines: u8, what: u8) -> Option<bool> {
        let double = what & MULTI > 0 || r.lines.is_some_and(|n| u32::from(lines) > n);
        (what & DEAD == 0 && (what & MISS == 0 || r.lines.is_some())).then_some(double)
    }
    /// What happened to most of the attacks that did not land.
    fn resisted(&self) -> &'static str {
        let most = (0..7).filter(|i| self.missed[*i] > 0).max_by_key(|i| (self.missed[*i], std::cmp::Reverse(*i)));
        most.map_or("not known", |i| ["resisted", "parried", "riposted", "dodged", "blocked", "missed", "stopped"][i])
    }
    /// Uses, doubled ones, and casts. If the target died or part of it was resisted, the double may be what is missing, so that use does not count at all.
    /// Not even one that is seen to be doubled: counting those and dropping the others would push the rate up. A direct attack shows its double by the
    /// number of lines, and there a miss is a line too.
    fn judge(&self, r: &Rule) -> (u32, u32, Vec<Run>) {
        if self.seen.is_empty() { return (self.uses, self.doubled, self.runs.clone()); }
        let (mut uses, mut doubled, mut runs) = (0, 0, Vec::<Run>::new());
        for &Use(t, lines, what) in self.seen.iter().filter(|u| u.2 & HIT > 0) {
            let known = self.known(r, lines, what);
            let Some(l) = r.over else { if let Some(d) = known { uses += 1; doubled += u32::from(d); } continue };
            // One tick: of the last cast, unless that is over by now or this one is doubled and that one was not. Then a new cast began.
            match runs.last_mut().filter(|r| t - r.3 <= TICK && t - r.0 <= l.secs && (known.is_none() || r.2.is_none() || r.2 == known)) { Some(r) => *r = Run(r.0, r.1 + 1, r.2.or(known), t), None => runs.push(Run(t, 1, known, t)) }
        }
        for d in runs.iter().filter_map(|r| r.2) { uses += 1; doubled += u32::from(d); }
        (uses, doubled, runs)
    }
    fn add(&mut self, v: f64, c: Crit) {
        self.hits += 1;
        if v > 0.0 { self.min = if self.nonzero == 0 { v } else { self.min.min(v) }; self.max = self.max.max(v); self.sum += v; self.nonzero += 1; }
        match c { Crit::No => {} Crit::Normal => self.crits[0] += 1, Crit::Legendary => self.crits[1] += 1, Crit::Fabled => self.crits[2] += 1, Crit::Mythical => self.crits[3] += 1 }
    }
    fn adc(&self) -> Option<f64> { (self.doubled > 0 || self.can && self.uses > 0).then(|| f64::from(self.doubled) / f64::from(self.uses) * 100.0) }
    /// Why there is no rate for something that can double cast: what happened to the target, or to the attack. None if there is one, or if it cannot double.
    fn unjudged(&self) -> Option<&'static str> {
        if !self.can || self.adc().is_some() { return None; }
        if self.cut > 0 { return Some("target died"); }
        Some(self.resisted())
    }
    /// Two parts of the same thing, one after the other.
    fn join(&mut self, o: &Stat) {
        let mut seen = std::mem::take(&mut self.seen); seen.extend(&o.seen); seen.sort_by_key(|u| u.0);
        seen.dedup_by(|b, a| { let same = a.0 == b.0; if same { a.1 = a.1.saturating_add(b.1); a.2 |= b.2; } same });
        self.merge(o, &Rule::default()); if !seen.is_empty() { (self.uses, self.doubled) = (0, 0); self.runs.clear(); } self.seen = seen;
    }
    fn merge(&mut self, o: &Stat, r: &Rule) {
        let (uses, doubled, runs) = o.judge(r);
        // Two damage types under one name: the one with the biggest hit. "The first" would be a coin toss, these come in no fixed order.
        if !o.kind.is_empty() && (self.kind.is_empty() || (o.max, &self.kind) > (self.max, &o.kind)) { self.kind = o.kind.clone(); }
        if o.nonzero > 0 { self.min = if self.nonzero == 0 { o.min } else { self.min.min(o.min) }; self.max = self.max.max(o.max); }
        self.hits += o.hits; self.avoided += o.avoided; self.sum += o.sum; self.nonzero += o.nonzero; self.pet |= o.pet; self.ward |= o.ward;
        self.doubles += o.doubles; self.uses += uses; self.doubled += doubled; self.can |= o.can; self.stopped += o.stopped;
        // The targets come in no fixed order. Without one, the rows of the card would change places every second.
        if !runs.is_empty() { self.runs.extend(&runs); self.runs.sort_by_key(|r| (r.0, std::cmp::Reverse(r.1))); }
        self.cut += o.cut + o.seen.iter().filter(|u| u.2 & HIT > 0 && u.2 & DEAD > 0).count() as u32;
        self.zero += o.zero; for i in 0..4 { self.crits[i] += o.crits[i]; } for i in 0..7 { self.missed[i] += o.missed[i]; }
    }
}

/// One thing that happened to someone who may be ours. `n` is the line's number: a second is too coarse to tell what came before a death.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Blow { t: i64, n: u64, what: What, from: Name, with: Name, to: Name, kind: Name, got: f64, stopped: f64 }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum What { Hit, Heal, Ward, Drain }
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Killed { t: i64, n: u64, who: Name, by: Name }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome { Kill, Wipe, Ended }

/// JSON cannot use a tuple as a map key, so maps are saved as lists.
mod pairs {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::{collections::HashMap, hash::Hash};
    pub fn serialize<S: Serializer, K: Serialize, V: Serialize>(m: &HashMap<K, V>, s: S) -> Result<S::Ok, S::Error> { s.collect_seq(m) }
    pub fn deserialize<'d, D: Deserializer<'d>, K: Deserialize<'d> + Eq + Hash, V: Deserialize<'d>>(d: D) -> Result<HashMap<K, V>, D::Error> { Ok(Vec::<(K, V)>::deserialize(d)?.into_iter().collect()) }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Fight {
    pub me: String, pub zone: String, pub start: i64, pub last: i64,
    #[serde(with = "pairs")] damage: HashMap<Key, Stat>,
    #[serde(with = "pairs")] heals: HashMap<Key, Stat>,
    #[serde(with = "pairs")] cures: HashMap<(Key, bool), u32>,
    deaths: HashMap<Name, u32>,
    friends: HashSet<Name>, foes: HashSet<Name>,
    classes: HashMap<Name, String>,
    /// Boss warnings and when they came, in seconds from the start. Kept for part 2.
    pub messages: Vec<(i64, String, String)>,
    /// When each enemy ability landed. Kept for part 2.
    #[serde(with = "pairs")] pub casts: HashMap<(Name, Name), Vec<i64>>,
    /// When each one first did something. For those who come late.
    #[serde(default)] first: HashMap<Name, i64>,
    /// Who of us died when, and what happened to them just before. Recaps are worked out from these when asked for, because
    /// hits on someone we did not know yet are read later than the line that says they died.
    #[serde(default)] killed: Vec<Killed>, #[serde(default)] blows: Vec<Blow>,
    /// When we entered the zone, as a clock time. 0 if that was not seen.
    #[serde(default)] pub visit: i64,
    /// For finding out why a fight was lost (`why.rs`). Clock times. What enemies say (their number, name, words), which enemies died,
    /// and who was freed of which curse.
    /// The seconds in which a heal over time healed: by whom, with what, on whom ("" if a cast is on everybody at once).
    #[serde(default, with = "pairs", skip_serializing_if = "HashMap::is_empty")] mended: HashMap<Key, Vec<i64>>,
    #[serde(default)] pub(crate) said: Vec<(i64, i64, Name, Name)>, #[serde(default)] pub(crate) felled: Vec<(i64, Name)>, #[serde(default)] pub(crate) uncursed: Vec<(i64, Name, Name)>,
    /// Damage to each named enemy, second by second. Of a finished fight only that to the boss is kept.
    #[serde(default)] pub(crate) on_boss: HashMap<Name, Vec<(i64, f64)>>,
    /// Damage in each second while the fight runs: by whom, with what (only if it is not one of us), on whom. And healing, by whom. Who is ours can still change,
    /// so what is kept of a finished fight, `lines` and `attacks`, is made from it at the end.
    #[serde(skip)] flow: HashMap<Key, Vec<(i64, f64)>>, #[serde(skip)] healing: HashMap<Name, Vec<(i64, f64)>>,
    /// Every hit of ours on an enemy with a name. Of a finished fight only what it says about shields of the boss is kept: how big hits were in each second, and what
    /// everybody lost in those in which they were small.
    #[serde(skip)] strokes: HashMap<Name, Strokes>, #[serde(default, skip_serializing_if = "Vec::is_empty")] pub(crate) felt: Vec<Felt>, #[serde(default, skip_serializing_if = "BTreeMap::is_empty")] pub(crate) lost: Lost,
    #[serde(default)] pub(crate) lines: BTreeMap<Name, Line>, #[serde(default)] pub(crate) attacks: Vec<Attack>,
    /// Every cure: when, by whom, of what, on whom, and whether it was a curse.
    #[serde(default)] pub(crate) cured: Vec<(i64, Name, Name, Name, bool)>,
    /// The game stopped: the last second before, and the first one after, in which everything is written that happened in between. Seconds from the start.
    #[serde(default)] pub(crate) froze: Vec<(i64, i64)>,
    /// What was cast on us, as far as the log shows it. From a little before the fight.
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub buffs: Vec<Buff>,
    /// When one of the group called it a wipe.
    #[serde(default)] pub(crate) gave_up: Option<i64>,
    /// When you died in it and went to a revive point.
    #[serde(default, skip_serializing_if = "Option::is_none")] pub(crate) released: Option<i64>,
    /// Power drains on us by something the group cures: with what, on whom, and the clock times. With the hits in `damage` it shows who still had an effect.
    #[serde(default, with = "pairs", skip_serializing_if = "HashMap::is_empty")] pub(crate) drained: HashMap<(Name, Name), Vec<i64>>,
    /// When the game did not let you use something, as a clock time, and why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub(crate) refused: Vec<(i64, Name)>,
    /// Several fights added up: what to call them, and the seconds between them, which do not count.
    #[serde(skip)] whole: Option<String>, #[serde(skip)] idle: i64,
    #[serde(skip)] trimmed: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct AbilityRow { pub name: String, pub from: Option<String>, pub total: f64, pub pct: f64, pub per_sec: f64, pub hits: u32, pub avoided: u32, pub missed: [u32; 7], pub zero: u32, pub to_hit: f64, pub avg: f64, pub min: f64, pub max: f64, pub crit: f64, pub doubles: u32, pub doubled: u32, pub uses: u32,
    /// Share of uses that were double cast. None when it never happened and we do not know whether it can.
    pub adc: Option<f64>,
    /// It can double cast, but nothing it did here could be judged: why ("target died", "resisted").
    pub unjudged: Option<&'static str>,
    /// For what somebody did to enemies: every cast, for looking at how that rate came about. And how many hits one normal cast writes, if the log does not mark a double.
    pub casts: Vec<Cast>, pub lines: Option<u32>, pub legendary: u32, pub fabled: u32, pub mythical: u32, pub kind: String, pub pet: bool, pub ward: bool, pub auto: bool,
    /// How much of the total never got through, in percent.
    pub stopped: f64,
    /// The game's picture numbers for this spell and what goes behind it, if the spell is known.
    pub icon: Option<(i32, i32)>,
    /// The source is a named mob.
    pub boss: bool, pub ticks: Option<Ticks> }
/// One cast on one target. `hits` are its lines in the log; if one of them did not land, `missed` is set. `doubled` is None if that cannot be known, and then `why` says what happened.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Cast { pub at: i64, pub on: String, pub hits: u32, pub missed: bool, pub doubled: Option<bool>, pub why: Option<&'static str> }
/// What something that works over time did: all its ticks on all targets, the casts they came from, and the ticks a full cast has.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Ticks { pub ticks: u32, pub casts: u32, pub full: u32,
    /// How many there would be if every cast had worked to its end.
    pub most: u32,
    /// Ticks that were doubled, and of how many that is known: not when the target died or resisted in the only one. None if we do not know whether it can.
    pub doubled: Option<(u32, u32)>,
    /// For each cast and target: the number of the cast, and its ticks.
    pub each: Vec<(u32, u32)>,
    /// It is a class's own spell, so somebody cast it. If not, it may be something that sets itself off.
    pub cast: bool }
impl Ticks {
    /// A heal over time. The log does not write a tick on somebody with full health, so a gap means nothing: a cast is over when its time is.
    /// Checked with the abilities that do damage in the same ticks: the casts are the same in 50 of 57 fights.
    fn heal(l: Lasts, on: &[&Vec<i64>]) -> Option<Ticks> {
        let mut runs: Vec<Run> = vec![];
        for v in on { let mut cur: Option<Run> = None; for &t in *v { match &mut cur { Some(r) if t - r.0 <= l.secs => r.1 += 1, _ => { runs.extend(cur.take()); cur = Some(Run(t, 1, None, t)); } } } runs.extend(cur); }
        runs.sort_by_key(|r| (r.0, std::cmp::Reverse(r.1)));
        Ticks::from(l.ticks?, &runs, false)
    }
    fn from(usual: u32, runs: &[Run], can: bool) -> Option<Ticks> {
        if runs.is_empty() { return None; }
        // Some people get more ticks than others out of the same spell: if more of their casts have that many, that is a full one for them.
        let count = |n: u32| runs.iter().filter(|r| r.1 == n).count();
        let full = runs.iter().map(|r| r.1).filter(|n| *n > usual && count(*n) > count(usual).max(1)).max_by_key(|n| count(*n)).unwrap_or(usual);
        // What begins on several targets at once is one cast.
        let (mut casts, mut at) = (0, i64::MIN / 2);
        let each: Vec<(u32, u32)> = runs.iter().map(|r| { if r.0 - at > 1 { casts += 1; } at = r.0; (casts, r.1) }).collect();
        Some(Ticks { ticks: each.iter().map(|e| e.1).sum(), casts, full, most: each.iter().map(|e| e.1.max(full)).sum(), doubled: can.then(|| { let sum = |ok: fn(Option<bool>) -> bool| runs.iter().filter(|r| ok(r.2)).map(|r| r.1).sum(); (sum(|d| d == Some(true)), sum(|d| d.is_some())) }), each, cast: false })
    }
}
#[derive(Debug, Clone, Serialize)]
pub struct Died { pub at: i64, pub who: String }
#[derive(Debug, Clone, Default, Serialize)]
pub struct Second { pub through: f64, pub stopped: f64, pub healed: f64, pub hits: u32 }
/// One attack in the last seconds. The names are those of `AbilityRow`, so it gets the same picture.
#[derive(Debug, Clone, Serialize)]
pub struct DeathHit { pub name: String, pub from: Option<String>, pub kind: String, pub through: f64, pub stopped: f64, pub max: f64, pub hits: u32, pub pet: bool, pub ward: bool, pub auto: bool, pub icon: Option<(i32, i32)>, pub boss: bool }
#[derive(Debug, Clone, Serialize)]
pub struct Help { pub name: String, pub from: String, pub total: f64, pub ward: bool }
#[derive(Debug, Clone, Serialize)]
pub struct Recap { pub at: i64, pub by: String,
    /// The last seconds one by one. The last entry is the second they died in.
    pub seconds: Vec<Second>, pub hits: Vec<DeathHit>, pub help: Vec<Help>,
    /// What the killer landed in that last second: how much got through and how much was stopped. Empty if the log does not say.
    pub last: Vec<(f64, f64)> }
#[derive(Debug, Clone, Serialize)]
pub struct CureRow { pub effect: String, pub on: String, pub curse: bool, pub times: u32 }
#[derive(Debug, Clone, Default, Serialize)]
pub struct PlayerView { pub name: String, pub class: String, pub me: bool, pub damage: f64, pub dps: f64, pub healing: f64, pub hps: f64,
    /// Hits at full size, and how much of that wards and interceptions stopped.
    pub taken: f64, pub stopped: f64, pub healed: f64, pub det: u32, pub curse: u32, pub deaths: u32,
    /// Seconds into the fight of the first thing they did, if that was late enough to matter.
    pub joined: Option<i64>,
    /// Per second from then to the end of the fight. Not to their last action: dying early must not raise it.
    pub joined_dps: f64, pub joined_hps: f64,
    /// When this person can cure a curse again, as a clock time. None if they were never seen doing it. The app fills it in.
    pub curse_ready: Option<i64>,
    /// How many seconds this person needs between two of them, as far as it is known.
    pub curse_secs: i64,
    /// Dead right now, as far as the log shows. The app fills it in.
    pub down: bool }
/// Everything a player did to enemies, as one line.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Totals { pub hits: u32, pub to_hit: f64, pub crit: f64, pub doubles: u32, pub doubled: u32, pub uses: u32,
    /// Over the abilities that are known to be able to double cast, whether or not they did in this fight. Counting only those that did gave 100% in short fights.
    pub adc: Option<f64>, pub unjudged: Option<&'static str>, pub legendary: u32, pub fabled: u32, pub mythical: u32 }
#[derive(Debug, Clone, Serialize)]
pub struct Breakdown { pub player: PlayerView, pub totals: Totals, pub damage_out: Vec<AbilityRow>, pub damage_in: Vec<AbilityRow>, pub heal_out: Vec<AbilityRow>, pub heal_in: Vec<AbilityRow>, pub cures: Vec<CureRow>, pub recaps: Vec<Recap> }
#[derive(Debug, Clone, Serialize)]
pub struct FightView { pub title: String, pub named: bool, pub outcome: Outcome, pub zone: String, pub start: i64, pub secs: i64, pub live: bool, pub players: Vec<PlayerView>, pub deaths: u32, pub died: Vec<Died> }

fn trash(n: &str) -> bool { n.starts_with(|c: char| c.is_lowercase()) || n.starts_with("A ") || n.starts_with("An ") }
/// An enemy with a name of its own, not "a rat".
pub fn has_a_name(n: &str) -> bool { n != NOBODY && !trash(n) }
/// "Bob's shadow" as a target is a pet, not a player.
fn owned(n: &str) -> bool { n.contains("'s ") || n.contains("s' ") }

impl Fight {
    pub fn secs(&self) -> i64 { (self.last - self.start - self.idle).max(1) }
    /// Somebody's class, as far as it was known when the fight began.
    pub fn class_then(&self, who: &str) -> &str { self.classes.get(who).map_or("", |c| c) }
    /// All fights of a zone as one. They must be in order.
    pub fn whole(name: &str, fights: Vec<Fight>) -> Option<Fight> {
        let secs: i64 = fights.iter().map(Fight::secs).sum(); let first = fights.first()?.start;
        let mut all = fights.into_iter().rev().reduce(|mut later, f| { later.join(f); later })?;
        all.start = first; all.idle = all.last - first - secs; all.whole = Some(name.into()); Some(all)
    }
    /// Puts the fight just before this one in front of it.
    fn join(&mut self, old: Fight) {
        let by = self.start - old.start; self.start = old.start;
        for (k, s) in old.damage { self.damage.entry(k).or_default().join(&s); }
        for (k, s) in old.heals { self.heals.entry(k).or_default().join(&s); }
        for (k, n) in old.cures { *self.cures.entry(k).or_default() += n; }
        for (k, n) in old.deaths { *self.deaths.entry(k).or_default() += n; }
        for (k, t) in old.first { let x = self.first.entry(k).or_insert(t); *x = t.min(*x); }
        self.killed.splice(0..0, old.killed); self.blows.splice(0..0, old.blows);
        for (k, v) in old.mended { let m = self.mended.entry(k).or_default(); m.extend(v); m.sort_unstable(); m.dedup(); }
        self.said.splice(0..0, old.said); self.felled.splice(0..0, old.felled); self.uncursed.splice(0..0, old.uncursed);
        for (k, v) in old.on_boss { self.on_boss.entry(k).or_default().splice(0..0, v); }
        for (k, v) in old.flow { let to = self.flow.entry(k).or_default(); for (t, x) in v { tally(to, t, x); } }
        for (k, v) in old.strokes { let to = self.strokes.entry(k).or_default(); for (k, v) in v { to.entry(k).or_default().splice(0..0, v); } }
        for (k, v) in old.healing { let to = self.healing.entry(k).or_default(); for (t, x) in v { tally(to, t, x); } }
        self.cured.splice(0..0, old.cured); self.refused.splice(0..0, old.refused);
        for (k, v) in old.drained { self.drained.entry(k).or_default().splice(0..0, v); }
        self.gave_up = old.gave_up.or(self.gave_up); self.released = self.released.or(old.released);
        self.friends.extend(old.friends); self.foes.extend(old.foes); for (k, c) in old.classes { self.classes.entry(k).or_insert(c); }
        self.shift(by);
        self.messages.splice(0..0, old.messages);
        for (k, v) in old.casts { self.casts.entry(k).or_default().splice(0..0, v); }
    }
    fn shift(&mut self, by: i64) { if by > 0 { self.messages.iter_mut().for_each(|m| m.0 += by); self.casts.values_mut().flatten().for_each(|c| *c += by); } }
    /// Forgets what happened longer ago than a recap needs, unless that person died soon after it.
    fn trim(&mut self, now: i64) {
        self.trimmed = now; let killed = &self.killed;
        self.blows.retain(|b| b.t + RECAP >= now || killed.iter().any(|k| k.who == b.to && (0..=RECAP).contains(&(k.t - b.t))));
    }
    /// The end of the fight: who is ours is known now.
    fn tidy(&mut self, froze: &[(i64, i64)]) {
        let (start, people) = (self.start, self.players().into_iter().map(Name::from).collect::<HashSet<_>>()); let whole = |x: f64| x.round() as u64;
        let mut lines: HashMap<Name, [BTreeMap<i64, f64>; 3]> = HashMap::new(); let mut hits: HashMap<(Name, Name), BTreeMap<i64, (f64, HashSet<Name>)>> = HashMap::new();
        let healing = std::mem::take(&mut self.healing).into_iter().filter(|(k, _)| people.contains(k)).map(|(k, v)| (k, 1, v)); let mut all: Vec<_> = healing.collect();
        for ((from, with, to), v) in std::mem::take(&mut self.flow) {
            if people.contains(&to) && !self.friend(&from) {
                let h = hits.entry((from.clone(), with)).or_default(); for (t, x) in &v { let e = h.entry(t - start).or_default(); e.0 += x; if *x > 0.0 { e.1.insert(to.clone()); } }
                all.push((to, 2, v));
            } else if people.contains(&from) && !self.friend(&to) { all.push((from, 0, v)); }
        }
        for (who, i, v) in all { let l = &mut lines.entry(who).or_default()[i]; for (t, x) in v { if x > 0.0 { *l.entry(t - start).or_default() += x; } } }
        self.lines = lines.into_iter().map(|(k, v)| { let [dealt, healed, taken] = v.map(|m| m.into_iter().map(|(t, x)| (t, whole(x))).collect()); (k, Line { dealt, healed, taken }) }).collect();
        let sum = |v: &BTreeMap<i64, (f64, HashSet<Name>)>| v.values().map(|x| x.0).sum::<f64>(); let all: f64 = hits.values().map(sum).sum();
        let mut v: Vec<_> = hits.into_iter().filter(|((from, with), v)| &**from != NOBODY && !with.is_empty() && &**with != AUTO && sum(v) >= all * 0.01).collect();
        v.sort_by(|a, b| sum(&b.1).total_cmp(&sum(&a.1)).then_with(|| a.0.cmp(&b.0)));
        self.attacks = v.into_iter().map(|((from, name), v)| Attack { from, name, at: v.into_iter().filter(|x| x.1.0 > 0.0).map(|(t, (x, to))| (t, whole(x), to.len().min(255) as u8)).collect() }).collect();
        self.froze = froze.iter().filter(|(a, b)| *a >= start && *b <= self.last).map(|(a, b)| (a - start, b - start)).collect();
        let mut cured = std::mem::take(&mut self.cured); cured.retain(|c| people.contains(&c.1) && !self.foes.contains(&c.3)); cured.sort_by_key(|c| c.0); for c in &mut cured { c.0 -= start; } self.cured = cured;
        let healed: HashSet<&Name> = self.cured.iter().filter(|c| !c.4).map(|c| &c.2).collect(); self.drained.retain(|k, _| healed.contains(&k.0) && people.contains(&k.1));
    }
    /// Every attack on one of us: from, with, to, how much, how many hits.
    pub(crate) fn hits_on_us(&self) -> impl Iterator<Item = (&str, &str, &str, f64, u32)> { self.damage.iter().filter(|(k, _)| self.friend(&k.2) && !self.friend(&k.0)).map(|(k, s)| (&*k.0, &*k.1, &*k.2, s.sum, s.hits)) }
    /// The damage type of an attack.
    pub(crate) fn kind_of(&self, from: &str, with: &str) -> String { self.damage.iter().filter(|(k, s)| &*k.0 == from && &*k.1 == with && !s.kind.is_empty()).max_by(|a, b| a.1.max.total_cmp(&b.1.max)).map_or(String::new(), |x| x.1.kind.clone()) }
    /// Our deaths in order: seconds from the start, and who.
    pub(crate) fn fallen(&self) -> Vec<(i64, &str)> { self.fallen_by().into_iter().map(|x| (x.0, x.1)).collect() }
    /// And by whom.
    pub(crate) fn fallen_by(&self) -> Vec<(i64, &str, &str)> {
        let p = self.players(); let mut k: Vec<&Killed> = self.killed.iter().filter(|k| p.contains(&&*k.who)).collect(); k.sort_by_key(|k| k.n);
        k.into_iter().map(|k| (k.t - self.start, &*k.who, &*k.by)).collect()
    }
    /// The seconds, from the start, in which this effect did something to this one of us: hits and power drains.
    pub(crate) fn suffered(&self, effect: &str, who: &str) -> Vec<i64> {
        let hits = self.damage.iter().filter(|(k, _)| &*k.1 == effect && &*k.2 == who && !self.friend(&k.0)).flat_map(|(_, s)| s.seen.iter().filter(|u| u.2 & HIT > 0).map(|u| u.0));
        let mut v: Vec<i64> = hits.chain(self.drained.iter().filter(|(k, _)| &*k.0 == effect && &*k.1 == who).flat_map(|x| x.1.iter().copied())).map(|t| t - self.start).collect(); v.sort_unstable(); v.dedup(); v
    }
    /// Second by second what each of us did to enemies with each ability, for `learn.rs`.
    pub(crate) fn used(&self) -> impl Iterator<Item = (&str, &str, &str, &[Use])> { self.damage.iter().filter(|(k, s)| !s.pet && !s.seen.is_empty() && self.friend(&k.0) && !self.friend(&k.2)).map(|(k, s)| (&*k.0, &*k.1, &*k.2, &s.seen[..])) }
    /// The seconds in which each heal over time healed.
    pub(crate) fn mends(&self) -> impl Iterator<Item = (&str, &[i64])> { self.mended.iter().filter(|(k, _)| self.friend(&k.0)).map(|(k, v)| (&*k.1, &v[..])) }
    /// Something may have cut this short at `t`: its target died, or the fight was over, before the next tick could have come.
    pub(crate) fn cut_short(&self, on: &str, t: i64) -> bool { self.last - t < TICK || self.felled.iter().any(|(at, who)| &**who == on && (0..=TICK).contains(&(at - t))) }
    fn friend(&self, n: &str) -> bool { self.friends.contains(n) }
    /// The times in which its boss took hardly any damage. `known`: what the saved fights taught.
    pub fn shields(&self, known: &[shield::Shield]) -> Vec<shield::Drop> { crate::boss::Lesson::of(self).map_or(vec![], |l| shield::found(&l, known)) }
    /// How big our hits on its boss were, second by second.
    pub fn felt(&self) -> &[Felt] { &self.felt }
    /// Everything somebody used.
    fn uses(&self, p: &str) -> impl Iterator<Item = &str> { let v: HashSet<&str> = self.damage.keys().chain(self.heals.keys()).filter(|k| &*k.0 == p).map(|k| &*k.1).collect(); v.into_iter() }
    fn met(&self, n: &str) -> bool { self.damage.keys().any(|k| &*k.0 == n || &*k.2 == n) }
    /// It died, but there is no line for it. The last moment somebody hit it is as near as we can get.
    fn must_be_dead(&mut self, n: &str) {
        if self.deaths.contains_key(n) { return; }
        let (n, t) = (Name::from(n), self.on_boss.get(n).and_then(|v| v.last()).map_or(self.last, |x| x.0));
        for (k, s) in &mut self.damage { if k.2 == n { s.died(t); } }
        self.felled.push((t, n.clone())); self.deaths.insert(n, 1);
    }

    pub fn players(&self) -> Vec<&str> {
        let mut v: BTreeMap<&str, ()> = BTreeMap::new();
        for (s, _, d) in self.damage.keys().chain(self.heals.keys()).chain(self.cures.keys().map(|k| &k.0)) {
            for n in [s, d] { if self.friend(n) && !owned(n) { v.insert(n, ()); } }
        }
        v.into_keys().collect()
    }

    /// The named mob that took the most damage per death. Trash only if nothing had a name.
    pub fn title(&self) -> (String, bool) {
        if let Some(w) = &self.whole { return (w.clone(), false); }
        let mut m: HashMap<&str, f64> = HashMap::new();
        for ((_, _, d), s) in &self.damage { if self.foes.contains(d) { *m.entry(d).or_default() += s.sum; } }
        let best = |named: bool| m.iter().filter(|(n, _)| !trash(n) == named).map(|(n, v)| (*n, v / f64::from(*self.deaths.get(*n).unwrap_or(&1)))).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(a.0)));
        match best(true) { Some((n, _)) => (n.into(), true), None => (best(false).map_or("Fight".into(), |x| x.0.into()), false) }
    }

    pub fn outcome(&self) -> Outcome {
        if self.whole.is_some() { return Outcome::Ended; }
        if self.deaths.contains_key(self.title().0.as_str()) { return Outcome::Kill; }
        let p = self.players();
        let dead = p.iter().filter(|n| self.deaths.contains_key(**n)).count();
        // The log misses deaths, mostly the last ones, because you are gone by then. So it is also a wipe if you left for a revive point, nobody fought on, and half of you are known to be dead.
        let left = self.deaths.contains_key(self.me.as_str()) && self.released.is_some_and(|t| self.last - t <= GAP);
        if dead >= (p.len().max(2) - 1) || (left && dead * 2 >= p.len()) { Outcome::Wipe } else { Outcome::Ended }
    }

    fn rows<'a>(&'a self, spells: &Spells, m: &'a HashMap<Key, Stat>, pick: impl Fn(&Key) -> bool, with_from: bool) -> Vec<AbilityRow> {
        let mut g: HashMap<(Option<&str>, &str), Stat> = HashMap::new();
        for (k, s) in m.iter().filter(|(k, _)| pick(k)) { g.entry((with_from.then_some(&*k.0), &k.1)).or_default().merge(s, &spells.rules.of(&k.1)); }
        let all: f64 = g.values().map(|s| s.sum).sum::<f64>().max(1.0);
        let secs = self.secs() as f64;
        let mut v: Vec<AbilityRow> = g.into_iter().map(|((from, name), mut s)| {
            let rule = spells.rules.of(name); s.can |= !s.pet && rule.can;
            let (h, tries) = (f64::from(s.hits.max(1)), f64::from((s.hits + s.avoided).max(1)));
            AbilityRow { ticks: rule.over.and_then(|l| Ticks::from(l.ticks?, &s.runs, s.can)), name: name.into(), from: from.map(Into::into), total: s.sum, pct: s.sum / all * 100.0, per_sec: s.sum / secs, hits: s.hits, avoided: s.avoided, missed: s.missed, zero: s.zero, to_hit: f64::from(s.hits) / tries * 100.0,
                avg: s.sum / f64::from(s.nonzero.max(1)), min: s.min, max: s.max, crit: f64::from(s.crits.iter().sum::<u32>()) / h * 100.0, doubles: s.doubles, doubled: s.doubled, uses: s.uses, adc: s.adc(), unjudged: s.unjudged(), casts: vec![], lines: None, legendary: s.crits[1], fabled: s.crits[2], mythical: s.crits[3], kind: s.kind, pet: s.pet, ward: s.ward, auto: name == AUTO, stopped: s.stopped / s.sum.max(1.0) * 100.0, icon: None, boss: from.is_some_and(|f| f != NOBODY && !trash(f)) && with_from }
        }).collect();
        v.sort_by(|a, b| b.total.total_cmp(&a.total).then(b.hits.cmp(&a.hits)).then(a.name.cmp(&b.name)).then(a.from.cmp(&b.from)));
        v
    }

    pub(crate) fn class(&self, p: &str, spells: &Spells) -> String {
        spells.class_of(self.uses(p)).or_else(|| self.classes.get(p).cloned()).unwrap_or_default()
    }

    fn player(&self, p: &str, spells: &Spells) -> PlayerView {
        let mut v = PlayerView { name: p.into(), me: p == self.me, class: self.class(p, spells), deaths: *self.deaths.get(p).unwrap_or(&0), ..Default::default() };
        for ((s, _, d), x) in &self.damage {
            if &**s == p && !self.friend(d) { v.damage += x.sum; }
            if &**d == p && !self.friend(s) { v.taken += x.sum; v.stopped += x.stopped; }
        }
        for ((s, _, d), x) in &self.heals { if &**s == p { v.healing += x.sum; } if &**d == p { v.healed += x.sum; } }
        // Taking a buff off an enemy uses the same words as a cure. It is not one.
        for (((s, _, d), curse), n) in &self.cures { if &**s == p && !self.foes.contains(d) { if *curse { v.curse += n } else { v.det += n } } }
        let secs = self.secs() as f64;
        v.dps = v.damage / secs; v.hps = v.healing / secs;
        v.joined = self.first.get(p).map(|t| t - self.start).filter(|j| *j > LATE && *j * 10 > self.secs() && self.whole.is_none());
        if let Some(j) = v.joined { let left = (self.secs() - j).max(1) as f64; v.joined_dps = v.damage / left; v.joined_hps = v.healing / left; }
        v
    }

    pub fn view(&self, spells: &Spells, live: bool) -> FightView {
        let (title, named) = self.title();
        let mut players: Vec<PlayerView> = self.players().into_iter().map(|p| self.player(p, spells)).collect();
        players.sort_by(|a, b| b.damage.total_cmp(&a.damage).then(a.name.cmp(&b.name)));
        let mut k: Vec<&Killed> = self.killed.iter().filter(|k| players.iter().any(|p| p.name == *k.who)).collect(); k.sort_by_key(|k| k.n);
        let died = k.into_iter().map(|k| Died { at: k.t - self.start, who: k.who.to_string() }).collect();
        FightView { died, title, named, outcome: self.outcome(), zone: self.zone.clone(), start: self.start, secs: self.secs(), live, deaths: players.iter().map(|p| p.deaths).sum(), players }
    }

    fn totals(&self, p: &str, spells: &Spells) -> Totals {
        let mut by: HashMap<&str, Stat> = HashMap::new();
        for ((_, a, _), s) in self.damage.iter().filter(|(k, _)| &*k.0 == p && !self.friend(&k.2)) { by.entry(a).or_default().merge(s, &spells.rules.of(a)); }
        let (mut all, mut can) = (Stat::default(), Stat::default());
        for (a, s) in &by { all.merge(s, &Rule::default()); if !s.pet && spells.rules.of(a).can { can.merge(s, &Rule::default()); can.can = true; } }
        let hits = f64::from(all.hits.max(1));
        Totals { hits: all.hits, to_hit: f64::from(all.hits) / f64::from((all.hits + all.avoided).max(1)) * 100.0, crit: f64::from(all.crits.iter().sum::<u32>()) / hits * 100.0,
            doubles: all.doubles, doubled: can.doubled, uses: can.uses, adc: can.adc(), unjudged: can.unjudged(), legendary: all.crits[1], fabled: all.crits[2], mythical: all.crits[3] }
    }

    /// The last seconds before each death of this person.
    pub(crate) fn recaps(&self, p: &str, spells: &Spells) -> Vec<Recap> {
        let mut deaths: Vec<&Killed> = self.killed.iter().filter(|k| &*k.who == p).collect(); deaths.sort_by_key(|k| k.n);
        let mut blows: Vec<&Blow> = self.blows.iter().filter(|b| &*b.to == p).collect(); blows.sort_by_key(|b| b.n);
        let mut before = 0;
        deaths.into_iter().map(|k| {
            let mut r = Recap { at: k.t - self.start, by: k.by.to_string(), seconds: vec![Second::default(); RECAP as usize + 1], hits: vec![], help: vec![], last: vec![] };
            let mut help: HashMap<(&str, &str, bool), f64> = HashMap::new(); let mut hits: HashMap<(&str, &str), DeathHit> = HashMap::new();
            // Wards are written before what they stopped. If that was a power drain, they did not help here.
            let mut wards: Vec<&Blow> = vec![];
            // Not what came before an earlier death: they were brought back in between.
            for b in blows.iter().filter(|b| b.n > before && b.n < k.n && k.t - b.t <= RECAP) {
                let s = &mut r.seconds[(RECAP - (k.t - b.t).max(0)) as usize];
                match b.what {
                    What::Heal => { s.healed += b.got; *help.entry((&b.from, &b.with, false)).or_default() += b.got; }
                    What::Ward => wards.push(b),
                    What::Drain => wards.clear(),
                    What::Hit => {
                        let w = std::mem::take(&mut wards);
                        if self.friend(&b.from) { continue; }
                        for w in w.iter().filter(|w| w.t == b.t) { *help.entry((&w.from, &w.with, true)).or_default() += w.got; }
                        s.through += b.got; s.stopped += b.stopped; s.hits += 1;
                        if b.t == k.t && b.from == k.by && b.got > 0.0 { r.last.push((b.got, b.stopped)); }
                        let h = hits.entry((&b.from, &b.with)).or_insert_with(|| DeathHit { name: b.with.to_string(), from: Some(b.from.to_string()), kind: String::new(), through: 0.0, stopped: 0.0, max: 0.0, hits: 0, pet: false, ward: false,
                            auto: &*b.with == AUTO, icon: spells.get(&b.with).filter(|s| s.icon >= 0).map(|s| (s.icon, s.backdrop)), boss: &*b.from != NOBODY && !trash(&b.from) });
                        h.through += b.got; h.stopped += b.stopped; h.max = h.max.max(b.got); h.hits += 1; if h.kind.is_empty() { h.kind = b.kind.to_string(); }
                    }
                }
            }
            before = k.n;
            r.hits = hits.into_values().collect(); r.hits.sort_by(|a, b| b.through.total_cmp(&a.through).then(b.stopped.total_cmp(&a.stopped)).then(a.name.cmp(&b.name)).then(a.from.cmp(&b.from)));
            r.help = help.into_iter().map(|((from, name, ward), total)| Help { name: name.into(), from: from.into(), total, ward }).filter(|h| h.total > 0.0).collect();
            r.help.sort_by(|a, b| b.total.total_cmp(&a.total).then(a.name.cmp(&b.name)));
            r
        }).collect()
    }

    /// How the double cast rate of one ability came about. The same as `Stat::judge`, but one by one.
    fn casts(&self, p: &str, ability: &str, r: &Rule) -> Vec<Cast> {
        let mut v = vec![];
        for (k, s) in self.damage.iter().filter(|(k, s)| &*k.0 == p && &*k.1 == ability && !s.pet && !self.friend(&k.2)) {
            let mut put = |at: i64, hits: u32, doubled: Option<bool>, what: u8| v.push(Cast { at: at - self.start, on: k.2.to_string(), hits, missed: what & MISS > 0, doubled, why: doubled.is_none().then(|| if what & DEAD > 0 { "target died" } else { s.resisted() }) });
            if r.over.is_none() { for &Use(t, lines, what) in s.seen.iter().filter(|u| u.2 & HIT > 0) { put(t, lines.into(), s.known(r, lines, what), what); } }
            else { for d in s.judge(r).2 { let mine = || s.seen.iter().filter(|u| (d.0..=d.3).contains(&u.0)); put(d.0, mine().map(|u| u32::from(u.1)).sum(), d.2, mine().fold(0, |a, u| a | u.2)); } }
        }
        v.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| a.on.cmp(&b.on))); v
    }

    pub fn breakdown(&self, p: &str, spells: &Spells) -> Breakdown {
        let mut cures: Vec<CureRow> = self.cures.iter().filter(|((k, _), _)| &*k.0 == p && !self.foes.contains(&k.2)).map(|((k, c), n)| CureRow { effect: k.1.to_string(), on: k.2.to_string(), curse: *c, times: *n }).collect();
        cures.sort_by(|a, b| b.curse.cmp(&a.curse).then(b.times.cmp(&a.times)).then(a.effect.cmp(&b.effect)).then(a.on.cmp(&b.on)));
        let draw = |mut v: Vec<AbilityRow>| { for r in &mut v { let s = spells.get(&r.name); r.icon = s.filter(|s| s.icon >= 0).map(|s| (s.icon, s.backdrop)); if let Some(t) = &mut r.ticks { t.cast = s.is_some_and(|s| !s.classes.is_empty()); } } v };
        let mut mended = self.rows(spells, &self.heals, |k| &*k.0 == p, false);
        for r in &mut mended { if let Some(l) = spells.rules.heal(&r.name) { r.ticks = Ticks::heal(l, &self.mended.iter().filter(|(k, _)| &*k.0 == p && *k.1 == *r.name).map(|(_, v)| v).collect::<Vec<_>>()); } }
        Breakdown { player: self.player(p, spells), totals: self.totals(p, spells), cures, recaps: self.recaps(p, spells),
            damage_out: { let mut v = draw(self.rows(spells, &self.damage, |k| &*k.0 == p && !self.friend(&k.2), false)); for r in v.iter_mut().filter(|r| r.adc.is_some() || r.unjudged.is_some()) { let rule = spells.rules.of(&r.name); (r.casts, r.lines) = (self.casts(p, &r.name, &rule), rule.lines); } v }, damage_in: draw(self.rows(spells, &self.damage, |k| &*k.2 == p && !self.friend(&k.0), true)),
            heal_out: draw(mended), heal_in: draw(self.rows(spells, &self.heals, |k| &*k.2 == p, true)) }
    }
}

/// Keeps a finished fight. When people became known to be ours only after a fight had closed, it can turn out to be the first part of the
/// next one. That one then starts before the first part ended, and replaces it.
/// The same goes for one whose boss turned out to be dead: that can come after the next fight, so the place in the list matters.
pub fn keep(list: &mut Vec<Fight>, f: Fight) { list.retain(|x| x.last < f.start || x.start > f.last); let i = list.partition_point(|x| x.start < f.start); list.insert(i, f); }

/// Zones that are crowded exist several times: "Pit" and "Pit 2" are the same place.
pub fn same_place(a: &str, b: &str) -> bool { let plain = |s: &str| s.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end().to_string(); plain(a) == plain(b) }

/// Buffs from this many seconds before a fight belong to it: they are cast before the pull.
const EVE: i64 = 120;
/// Who is in the player's group, as far as the log says. Not the same as who is on our side: in an open zone strangers fight the same mobs.
#[derive(Default)]
struct Team { with: BTreeSet<Name>, gone: HashSet<Name>,
    /// Every one of them was named when they came. Not so for a group one joins, or before the log says anything.
    all: bool,
    /// The visit to a zone in which the group broke up. The others may go on fighting there.
    over: Option<i64> }
impl Team {
    fn join(&mut self, n: Name, named: bool) { self.gone.remove(&n); self.with.insert(n); self.all &= named; self.over = None; }
    fn leave(&mut self, n: &str) { self.with.remove(n); self.gone.insert(n.into()); }
    fn none(&mut self, visit: Option<i64>) { *self = Team { all: true, over: visit, ..Default::default() }; }
}
/// Only the player's own group gets into a zone with its kind behind the name: "Pit [Heroic]".
fn private(zone: &str) -> bool { zone.ends_with(']') }

/// Follows one character's log. Feed it every line in order.
pub struct Tracker {
    me: Name, zone: String, visit: i64, names: HashSet<Name>,
    /// true = friend. Worked out from who hits and who helps whom, starting from "me".
    side: HashMap<Name, bool>,
    /// Friends for sure: in the group, or healed by or healing one of us. Still friends after changing zone, or a pull before the first heal would be missed.
    sure: HashSet<Name>,
    team: Team,
    classes: HashMap<Name, String>,
    /// Channelers: their pet takes part of the hits meant for others, written as focus damage to the channeler.
    channelers: HashSet<Name>,
    /// What was just stopped for someone, and when. Belongs to the next hit on them in the same second.
    stopped: HashMap<Name, (i64, f64)>,
    cur: Option<Fight>,
    /// The last few fights, in case the new one turns out to be the rest of them.
    before: Vec<Fight>,
    /// Lines that belong to no fight yet: strangers, or people not yet known to be ours.
    stray: VecDeque<(i64, String, f64, u64)>,
    /// Lines counted so far.
    line: u64,
    /// When each person last cast Cure Curse, and the times somebody could again sooner than usual.
    curse: Curses, quick: Vec<Quick>,
    /// Who died and is not seen back on their feet yet.
    down: HashMap<Name, i64>,
    /// The last death of each name that was counted, and whether the line named a killer.
    fell: HashMap<Name, (i64, bool)>,
    /// Someone just turned out to be a friend, so the stray lines need another look.
    news: bool,
    /// When the last line of any kind was written, and the last time that nothing was for so long that it ended a fight.
    heard: i64, pause: Option<(i64, i64)>, stops: VecDeque<(i64, i64)>,
    /// The seconds of the last lines, for knowing how much was written before it.
    lines: VecDeque<i64>,
    /// The fight before that pause goes on: the game had only stopped.
    thawed: bool,
    /// The last boss fight, if the log does not say that the boss died. Its chest may.
    open: Option<Fight>,
    /// A fight to hand out again, because another one had to go first.
    late: Option<Fight>,
    /// For knowing somebody's class in a fight in which they did next to nothing.
    spells: Spells,
    /// The helpful ones of them, and what was cast lately.
    book: Book, buffs: VecDeque<Buff>,
    /// Up to when they were given to a fight.
    shared: i64,
}

/// Who hits whom, if this is that kind of line. Damage nobody did, such as falling, never starts or lengthens a fight, so it is not one.
fn blow<'a>(e: &Event<'a>) -> Option<(&'a str, &'a str)> {
    match e { Event::Damage { src, dst, .. } | Event::Avoid { src, dst, .. } | Event::Provoke { src, dst, .. } if src.name != NOBODY => Some((src.name, dst)), _ => None }
}

impl Tracker {
    pub fn new(me: &str) -> Self {
        let me: Name = me.into();
        Tracker { side: HashMap::from([(me.clone(), true)]), names: HashSet::from([me.clone()]), me, zone: String::new(), visit: 0, sure: HashSet::new(), team: Team::default(), classes: HashMap::new(), channelers: HashSet::new(), stopped: HashMap::new(), cur: None, before: vec![], stray: VecDeque::new(), line: 0, curse: Curses::default(), quick: vec![], down: HashMap::new(), fell: HashMap::new(), news: false, heard: 0, pause: None, stops: VecDeque::new(), lines: VecDeque::new(), thawed: false, open: None, late: None, spells: Spells::default(), book: Book::default(), buffs: VecDeque::new(), shared: 0 }
    }
    /// With the spell table it remembers what class somebody played in earlier fights.
    pub fn knowing(mut self, spells: &Spells) -> Self { self.spells = spells.clone(); self.book = Book::new(spells); self }
    /// Who belongs to us, and their class, "" if it is not known. Oneself comes first.
    pub fn people(&self) -> Vec<(String, String)> { std::iter::once(&self.me).chain(self.sure.iter().filter(|n| **n != self.me)).map(|n| (n.to_string(), self.classes.get(n).cloned().unwrap_or_default())).collect() }
    /// Who is in the group now, and their class, "" if it is not known. Oneself comes first.
    pub fn group(&self) -> Vec<(String, String)> { std::iter::once(&self.me).chain(self.team.with.iter().filter(|n| **n != self.me)).map(|n| (n.to_string(), self.class(n).into())).collect() }
    /// What a line says about the group.
    fn team(&mut self, text: &str, event: Option<&Event>) {
        if text.starts_with("Logging to '") && text.ends_with("*ON*") { return self.team.none(None); }          // written at every login
        if text.starts_with("You form a group with ") { self.team.none(None); }
        if text == "You have joined the group." { self.team = Team::default(); return; }
        let me = self.me.clone(); if let Some((who, Channel::Group, _)) = chat(text, &me) { if who != &*self.me && !who.contains('.') { if !self.team.with.contains(who) { let n = self.name(who); self.team.join(n, false); } } return; }
        let (a, b, helps) = match event {
            Some(Event::Joined(n)) => { let n = self.name(n); return self.team.join(n, true); }
            Some(Event::Left(n)) => return self.team.leave(n),
            Some(Event::Alone) => return self.team.none(Some(self.visit)),
            Some(Event::Heal { src, dst, .. } | Event::Ward { src, dst, .. }) => (src.name, *dst, true),
            Some(e) => match blow(e) { Some((a, b)) => (a, b, false), None => return }, None => return };
        // Inside a zone of one's own everybody on our side is with us. Outside only who helps us or is helped, and not if the log has named everybody.
        let own = private(&self.zone); if if own { self.team.over == Some(self.visit) } else { !helps || self.team.all } { return; }
        let ours = |n: &str| n == &*self.me || self.team.with.contains(n);
        for (n, other) in [(a, b), (b, a)] {
            if n == &*self.me || n == NOBODY || trash(n) || n.contains(' ') || self.team.with.contains(n) || self.team.gone.contains(n) || !(if own { self.side_of(n) == Some(true) } else { ours(other) }) { continue; }
            let n = self.name(n); return self.team.join(n, false);
        }
    }
    pub fn class(&self, who: &str) -> &str { self.classes.get(who).map_or("", |c| c) }
    pub fn current(&self) -> Option<&Fight> { self.cur.as_ref() }
    /// When this person last cast Cure Curse, as a clock time.
    pub fn last_curse(&self, who: &str) -> Option<i64> { self.curse.last(who) }
    /// The times since the last call that somebody cast it again sooner than usual.
    pub fn quick_curses(&mut self) -> Vec<Quick> { std::mem::take(&mut self.quick) }
    /// What the enemies did since then, for finding out what resets it.
    fn quick_curse(&self, t: i64, who: &str, secs: i64, from: i64) -> Quick {
        let (mut foe, mut after) = (String::new(), vec![]);
        if let Some(f) = self.snapshot() {
            let within = |s: i64| (from..=from + secs).contains(&s); let mut did: Vec<(i64, String)> = f.casts.iter().flat_map(|((n, a), v)| v.iter().filter(|s| within(f.start + **s)).map(move |s| (*s, format!("{n}: {a}")))).chain(f.messages.iter().filter(|m| within(f.start + m.0)).map(|m| (m.0, m.2.clone()))).chain(f.said.iter().filter(|s| within(s.0)).map(|s| (s.0 - f.start, format!("{} {}", s.2, s.3)))).collect();
            did.sort(); let mut seen = HashSet::new(); after = did.into_iter().filter(|d| seen.insert(d.1.clone())).map(|d| format!("{} s {}", f.start + d.0 - from, d.1)).take(40).collect(); foe = f.title().0;
        }
        Quick { who: who.into(), at: t, secs, foe, after }
    }
    pub fn is_down(&self, who: &str) -> bool { self.down.contains_key(who) }
    /// Follows who is dead. Being hit, healed or warded means they are back, and so does swinging a weapon. Their own spells and wards do not:
    /// those go on working after death (91 of 136 deaths in the log this was measured on).
    fn alive(&mut self, t: i64, event: &Event) {
        if let Event::Kill { who, .. } = event { let n = self.name(who); self.down.insert(n, t); return; }
        if self.down.is_empty() { return; }
        let mut up = |n: &str| if self.down.get(n).is_some_and(|d| t > *d) { self.down.remove(n); };
        match event {
            Event::Damage { src, dst, .. } | Event::Avoid { src, dst, .. } => { up(dst); if src.ability.is_none() && !src.pet { up(src.name); } }
            Event::Heal { dst, .. } | Event::Ward { dst, .. } => up(dst), _ => {}
        }
    }
    pub fn zone(&self) -> &str { &self.zone }

    fn name(&mut self, s: &str) -> Name {
        if let Some(n) = self.names.get(s) { return n.clone(); }
        let n: Name = s.into(); self.names.insert(n.clone()); n
    }
    fn side_of(&self, n: &str) -> Option<bool> {
        if n == NOBODY { return None; }
        self.side.get(n).copied().or_else(|| if owned(n) { self.side.get(crate::line::owner(n)).copied() } else { None })
    }
    fn ours(&self, (a, b): (&str, &str)) -> bool { self.side_of(a) == Some(true) || self.side_of(b) == Some(true) }
    fn learn(&mut self, n: &Name, friend: bool) {
        if &**n == NOBODY || *n == self.me || (friend && trash(n)) { return; }
        if self.side.insert(n.clone(), friend) != Some(friend) { self.news |= friend; }
    }

    fn finish(&mut self) -> Option<Fight> {
        let mut f = self.cur.take()?;
        f.trim(f.last);
        let from = if self.shared < f.start { (self.shared + 1).max(f.start - EVE) } else { f.start }; self.shared = f.last; f.buffs = self.buffs.iter().filter(|b| (from..=f.last).contains(&b.at)).cloned().collect();
        self.before.retain(|b| f.last - b.last <= REMEMBER); self.before.push(f.clone());
        self.sides(&mut f);
        f.tidy(self.stops.make_contiguous());
        let boss = f.title().0; f.on_boss.retain(|n, _| **n == *boss);
        (f.felt, f.lost) = std::mem::take(&mut f.strokes).get(boss.as_str()).map(|s| shield::felt(s, f.start)).unwrap_or_default();
        for p in f.players() { if let Some(c) = self.spells.class_of(f.uses(p)) { self.classes.insert(p.into(), c); } }
        // A buff that shows only by what it does counts if somebody is there who can cast it. In a group each may be named with it, not only who cast it.
        let can = |n: &str, b: &Buff| self.spells.get(&b.spell).is_some_and(|s| self.classes.get(n).is_some_and(|c| s.classes.is_empty() || s.classes.contains(c)));
        let friends = &f.friends; f.buffs.retain_mut(|b| { if b.how != How::Work || b.by.as_ref().is_some_and(|n| can(n, b)) { return true; } if self.spells.get(&b.spell).is_none_or(|s| matches!(s.helps, None | Some('s')) || s.classes.is_empty()) { return false; } b.by = friends.iter().find(|n| can(n, b)).cloned(); b.by.is_some() });
        // Something a friend hit is needed, or it was only a scuffle between strangers.
        if !f.damage.iter().any(|((s, _, d), x)| x.sum > 0.0 && f.friend(s) && !f.friend(d)) { return None; }
        if f.title().1 { self.open = (f.outcome() != Outcome::Kill).then(|| f.clone()); }
        Some(f)
    }
    /// Its chest was opened. The log does not show a kill that happened too far away, for example while you lie dead somewhere else.
    fn looted(&mut self, t: i64, who: &str) -> Option<Fight> {
        if trash(who) || self.side_of(who) == Some(true) { return None; }
        if let Some(f) = self.cur.as_mut().filter(|f| f.met(who)) { f.must_be_dead(who); return None; }
        if !self.open.as_ref().is_some_and(|f| f.met(who) && t - f.last <= LOOT) { return None; }
        let mut f = self.open.take()?; f.must_be_dead(who); Some(f)
    }
    /// You went to a revive point. It is about the running fight, or about the last boss fight, if you died in it.
    fn released(&mut self, t: i64) -> Option<Fight> {
        if let Some(f) = self.cur.as_mut() { f.released = Some(t); return None; }
        let f = self.open.as_mut().filter(|f| f.released.is_none() && t - f.last <= LOOT && f.deaths.contains_key(f.me.as_str()))?; f.released = Some(t); Some(f.clone())
    }
    /// The game stopped, and this blow is about an enemy that was alive before that. So it is the same fight.
    fn thaw(&self, t: i64, event: &Event) -> bool {
        let (Some((from, to)), Some(old), Some(f), Some((a, b))) = (self.pause, self.before.last(), &self.cur, blow(event)) else { return false };
        to - from <= FROZEN && old.last >= from - 1 && f.start >= to && t <= to + 2 && [a, b].iter().any(|n| self.side_of(n) == Some(false) && old.met(n) && !old.deaths.contains_key(*n))
    }
    fn sides(&self, f: &mut Fight) {
        let names: HashSet<Name> = f.damage.keys().chain(f.heals.keys()).chain(f.cures.keys().map(|k| &k.0)).flat_map(|(a, _, b)| [a.clone(), b.clone()]).collect();
        f.friends.clear(); f.foes.clear();
        for n in names { match self.side_of(&n) { Some(true) => { if let Some(c) = self.classes.get(&n) { f.classes.insert(n.clone(), c.clone()); } f.friends.insert(n); } Some(false) => { f.foes.insert(n); } None => {} } }
    }
    /// The running fight with friends and foes filled in, for showing live.
    pub fn snapshot(&self) -> Option<Fight> { let mut f = self.current()?.clone(); self.sides(&mut f); Some(f) }

    /// Call about once a second with the time now. Ends the fight when nothing has happened for a while.
    pub fn tick(&mut self, now: i64) -> Option<Fight> { if self.cur.as_ref().is_some_and(|f| now - f.last > GAP) { self.finish() } else { self.late.take() } }

    /// Reads one line. Returns a fight when this line shows that the last one is over.
    pub fn feed(&mut self, t: i64, text: &str) -> Option<Fight> {
        // Nothing below may return early past this: a fight that ended here must reach the caller.
        let done = self.tick(t);
        let busy = self.lines.len() == BUSY && self.lines[0] >= self.heard - 2;
        if busy && (STOPPED..=FROZEN).contains(&(t - self.heard)) { if self.stops.len() == 50 { self.stops.pop_front(); } self.stops.push_back((self.heard, t)); }
        if t - self.heard >= GAP { self.pause = busy.then_some((self.heard, t)); }
        self.heard = t; if self.lines.len() == BUSY { self.lines.pop_front(); } self.lines.push_back(t);
        let me = self.me.clone(); self.curse.hear(t, text, &me);
        let event = parse_line(text, &me); let mut book = std::mem::take(&mut self.book); let (new, still) = book.hear(t, text, event.as_ref(), &me, &|n| self.side_of(n) == Some(true)); self.book = book;
        if let Some(b) = new { while self.buffs.front().is_some_and(|x| t - x.at > 3600) { self.buffs.pop_front(); } self.buffs.push_back(b); }
        if let Some(((spell, who), secs)) = still { if let Some(b) = self.buffs.iter_mut().rev().find(|b| b.how == How::Work && b.spell == spell && (who.is_none() || b.by == who)) { b.secs = Some(secs); } }
        let Some(event) = event else { self.team(text, None); return done };
        if let Event::Zone(z) = event {
            let done = done.or_else(|| self.finish()); self.open = None; self.pause = None;
            self.stray.clear(); self.before.clear(); self.zone = z.into(); self.visit = t;
            let sure = &self.sure; self.side.retain(|n, _| *n == me || sure.contains(n)); for n in &self.sure { self.side.insert(n.clone(), true); }
            return done;
        }
        if let Event::Looted(_) | Event::Released = event {
            let f = if let Event::Looted(who) = event { self.looted(t, who) } else { self.released(t) };
            return match (done, f) { (Some(d), Some(f)) if d.start != f.start => { self.late = Some(f); Some(d) } (d, f) => f.or(d) };
        }
        self.line += 1; let n = self.line;
        if let Event::Cure { src, curse: true, .. } = &event { if let Some((secs, from)) = self.curse.cured(t, src.name).filter(|x| x.0 < curse::usual("")) { let q = self.quick_curse(t, src.name, secs, from); self.quick.push(q); } }
        self.alive(t, &event);
        let stopped = self.pair(t, &event);
        self.meet(&event); self.team(text, Some(&event));
        let mine = blow(&event).map(|b| self.ours(b));
        if mine == Some(true) && self.cur.is_none() {
            self.down.retain(|_, d| t - *d <= GAP);
            self.cur = Some(Fight { me: self.me.to_string(), zone: self.zone.clone(), visit: self.visit, start: t, last: t, ..Default::default() });
            self.news = true;
        }
        if self.thaw(t, &event) { (self.thawed, self.news) = (true, true); }
        if self.news { self.news = false; self.look_back(); }
        if self.cur.is_none() || mine == Some(false) {
            // Strangers fighting nearby must not start or stretch our fight.
            while self.stray.front().is_some_and(|x| t - x.0 > REMEMBER) { self.stray.pop_front(); }
            self.stray.push_back((t, text.into(), stopped, n));
        } else { self.record(t, event, stopped, n); if let Some(f) = self.cur.as_mut().filter(|f| t > f.trimmed) { f.trim(t); } }
        done
    }

    /// Someone turned out to be ours, or a fight just began: moves the start back over what we did before we were known, and counts it.
    fn look_back(&mut self) {
        let Some(mut start) = self.cur.as_ref().map(|f| f.start) else { return };
        let me = self.me.clone();
        let mut parts = self.before.len();
        let frozen = if std::mem::take(&mut self.thawed) { self.pause = None; parts } else { 0 };
        let mut join = |start: &mut i64| while parts > 0 && (parts == frozen || *start - self.before[parts - 1].last <= GAP) { parts -= 1; *start = self.before[parts].start.min(*start); };
        for (t, s, ..) in self.stray.iter().rev() {
            join(&mut start);
            if *t >= start { continue; }
            if start - t > GAP { break; }
            if parse_line(s, &me).as_ref().and_then(blow).is_some_and(|b| self.ours(b)) { start = *t; }
        }
        join(&mut start);
        let old = self.before.split_off(parts);
        if let Some(f) = self.cur.as_mut() {
            for b in old.into_iter().rev() { f.join(b); }
            f.shift(f.start - start); f.start = start;
        }
        let i = self.stray.partition_point(|x| x.0 < start);
        for (t, s, stopped, n) in self.stray.split_off(i) {
            let Some(e) = parse_line(&s, &me) else { continue };
            if blow(&e).is_some_and(|b| !self.ours(b)) { self.stray.push_back((t, s, stopped, n)); } else { self.record(t, e, stopped, n); }
        }
    }

    /// Works out sides from one line, without counting anything.
    fn meet(&mut self, event: &Event) {
        match event {
            Event::Damage { .. } | Event::Avoid { .. } | Event::Provoke { .. } => if let Some((a, b)) = blow(event) {
                let (a, b) = (self.name(a), self.name(b));
                if a != b { match (self.side_of(&a), self.side_of(&b)) { (Some(x), None) => self.learn(&b, !x), (None, Some(x)) => self.learn(&a, !x), _ => {} } }
            },
            // Healing and warding tie two names to the same side, more surely than a hit ties them to opposite ones.
            Event::Heal { src, dst, .. } | Event::Ward { src, dst, .. } => {
                let (a, b) = (self.name(src.name), self.name(dst));
                if a != b { match (self.side_of(&a), self.side_of(&b)) {
                    (Some(true), _) => self.sure(&b), (_, Some(true)) => self.sure(&a),
                    (Some(false), None) => self.learn(&b, false), (None, Some(false)) => self.learn(&a, false), _ => {}
                } }
            }
            Event::Joined(n) => { let n = self.name(n); self.learn(&n, true); self.sure.insert(n); }
            Event::Left(n) => { self.sure.remove(*n); }
            Event::Alone => self.sure.clear(),
            Event::Class { name, class } => { let n = self.name(name); self.classes.insert(n.clone(), class.to_lowercase()); self.learn(&n, true); }
            _ => {}
        }
    }
    fn sure(&mut self, n: &Name) {
        self.learn(n, true);
        // A name in one word is a player's or a pet's. Longer ones could be a mob that was healed by mistake.
        if &**n != NOBODY && *n != self.me && !trash(n) && !n.contains(' ') && !self.sure.contains(n) { self.sure.insert(n.clone()); }
    }

    /// The channeler's pet took it, not the person.
    fn on_pet(&self, event: &Event) -> bool { matches!(event, Event::Damage { src, dst, kind, .. } if src.ability.is_none() && *kind == "focus" && self.channelers.contains(*dst)) }
    /// How much of this hit was stopped. A ward's line comes just before its hit, so this must see every line in the order of the log,
    /// also the ones that are put aside until we know who is ours.
    fn pair(&mut self, t: i64, event: &Event) -> f64 {
        match event {
            Event::Ward { src, dst, amount } => {
                if src.ability == Some(INTERCEPT) && !self.channelers.contains(src.name) { let n = self.name(src.name); self.channelers.insert(n); }
                let n = self.name(dst); let x = self.stopped.entry(n).or_default(); *x = (t, *amount + if x.0 == t { x.1 } else { 0.0 });
            }
            Event::Damage { dst, .. } if !self.on_pet(event) => if let Some(x) = self.stopped.remove(*dst) { if x.0 == t { return x.1; } },
            // Wards stop power drains too, in the same words. What was stopped then was power, not a hit.
            Event::Provoke { dst, drain: true, .. } => { self.stopped.remove(*dst); }
            _ => {}
        }
        0.0
    }

    /// The game can write one death twice: "Alas, Bob has died", which names no killer, and "Grak has killed Bob", up to a second apart and in any order.
    /// Says whether this is the second line of a pair, and keeps the killer's name.
    fn same_death(&mut self, t: i64, n: u64, who: &Name, by: &str) -> bool {
        let named = by != NOBODY; let by = self.name(by);
        // There is only one Bob, and he dies once a second at most: the game wrote three lines for that. Of enemies there can be many with one name.
        let one = !trash(who) && !owned(who) && self.side_of(who) != Some(false);
        let old = self.fell.insert(who.clone(), (t, named)).filter(|(at, before)| (t - at).abs() <= 1 && (one || *before != named)); let twice = old.is_some();
        if let Some((at, before)) = old {
            // The next line about this name is about another mob of that name.
            if one { self.fell.insert(who.clone(), (at, before || named)); } else { self.fell.remove(who); }
            if let (true, false, Some(k)) = (named, before, self.cur.as_mut().and_then(|f| f.killed.iter_mut().rev().find(|k| k.who == *who))) { (k.t, k.n, k.by) = (t, n, by); }
        }
        twice
    }

    /// Counts one line in the running fight.
    fn record(&mut self, t: i64, event: Event, stopped: f64, n: u64) {
        let mut key = |s: &Source, d: &str| -> Key { (self.name(s.name), self.name(s.ability.unwrap_or(AUTO)), self.name(d)) };
        let key = match &event {
            Event::Damage { src, dst, .. } | Event::Avoid { src, dst, .. } | Event::Heal { src, dst, .. } | Event::Ward { src, dst, .. } | Event::Provoke { src, dst, .. } => key(src, dst),
            Event::Cure { src, dst, effect, .. } => { let k = key(src, dst); (k.0, self.name(effect), k.2) }
            Event::Refused(why) => (self.me.clone(), self.name(why), self.me.clone()),
            Event::Kill { who, .. } => { let n = self.name(who); (n.clone(), n.clone(), n) }
            _ => (self.me.clone(), self.me.clone(), self.me.clone()),
        };
        if let Event::Kill { by, .. } = &event { if self.same_death(t, n, &key.0, by) { return; } }
        let on_pet = self.on_pet(&event);
        // For the recap of a death. Not about enemies: we do not look back at theirs.
        let (blow_, killed) = if self.side_of(&key.2) == Some(false) { (None, None) } else {
            let mut b = |what, kind: &str, got| Some(Blow { t, n, what, from: key.0.clone(), with: key.1.clone(), to: key.2.clone(), kind: self.name(kind), got, stopped });
            match &event {
                Event::Damage { amount, kind, .. } if !on_pet => (b(What::Hit, kind, *amount), None), Event::Heal { amount, .. } => (b(What::Heal, "", *amount), None),
                Event::Ward { amount, .. } => (b(What::Ward, "", *amount), None), Event::Provoke { drain: true, .. } => (b(What::Drain, "", 0.0), None),
                Event::Kill { by, .. } => (None, Some(Killed { t, n, who: key.0.clone(), by: self.name(by) })), _ => (None, None),
            }
        };
        let foe = self.side_of(&key.0) != Some(true); let ours = (!foe).then(|| self.name(""));
        let (hurt_foe, enemy) = (self.side_of(&key.0) != Some(false) && !trash(&key.2) && !owned(&key.2), self.side_of(&key.2) == Some(false));
        let said = if let Event::Say { who, text, .. } = &event { (self.side_of(who) != Some(true)).then(|| (self.name(who), self.name(text))) } else { None };
        let Some(f) = self.cur.as_mut() else { return };
        if blow(&event).is_some() { f.last = f.last.max(t); }
        if matches!(event, Event::Damage { .. } | Event::Avoid { .. } | Event::Provoke { .. } | Event::Heal { .. } | Event::Ward { .. } | Event::Cure { .. }) { let x = f.first.entry(key.0.clone()).or_insert(t); *x = t.min(*x); }
        f.blows.extend(blow_); f.killed.extend(killed);
        match &event {
            Event::Say { id, .. } => { if let Some((who, text)) = said { if f.said.len() < 4000 { f.said.push((t, *id, who, text)); } } return; }
            Event::GaveUp => { f.gave_up.get_or_insert(t); return; }
            Event::Refused(_) => { f.refused.push((t, key.1)); return; }
            Event::Provoke { drain: true, .. } if foe && !enemy => { let v = f.drained.entry((key.1.clone(), key.2.clone())).or_default(); if v.last() != Some(&t) { v.push(t); } }
            Event::Kill { .. } if enemy => f.felled.push((t, key.0.clone())),
            Event::Cure { curse, .. } if !enemy => { f.cured.push((t, key.0.clone(), key.1.clone(), key.2.clone(), *curse)); if *curse { f.uncursed.push((t, key.1.clone(), key.2.clone())); } }
            Event::Damage { amount, .. } if hurt_foe && !on_pet && *amount + stopped > 0.0 => {
                let v = f.on_boss.entry(key.2.clone()).or_default();
                match v.iter_mut().rev().take(4).find(|x| x.0 == t) { Some(x) => x.1 += amount + stopped, None => v.push((t, amount + stopped)) }
            }
            _ => {}
        }
        if on_pet { return; }
        match event {
            Event::Damage { src, amount, kind, crit, swing, .. } => {
                if hurt_foe && !foe && src.ability.is_some() { f.strokes.entry(key.2.clone()).or_default().entry((key.0.clone(), key.1.clone(), swing == Swing::Multi, src.pet)).or_default().push((t, amount)); }
                tally(f.flow.entry((key.0.clone(), ours.unwrap_or_else(|| key.1.clone()), key.2.clone())).or_default(), t, amount + stopped);
                if foe && src.ability.is_some() { let c = f.casts.entry((key.0.clone(), key.1.clone())).or_default(); if c.last() != Some(&(t - f.start)) { c.push(t - f.start); } }
                let s = f.damage.entry(key).or_default();
                s.add(amount + stopped, crit); s.pet |= src.pet; s.stopped += stopped; s.zero += u32::from(amount == 0.0);
                // A pet's or a plain attack's "multi attack" is the ordinary weapon kind.
                if src.ability.is_some() && !src.pet { let multi = swing == Swing::Multi; s.doubles += u32::from(multi); s.mark(t, if multi { HIT | MULTI } else { HIT }); }
                if s.kind.is_empty() { s.kind = kind.into(); }
            }
            Event::Avoid { src, how, .. } => { let s = f.damage.entry(key).or_default(); s.avoided += 1; s.missed[miss(how)] += 1; s.pet |= src.pet;
                if src.ability.is_some() && !src.pet { s.mark(t, MISS); } }
            Event::Heal { src, amount, crit, .. } => {
                if let (false, Some((_, all))) = (src.pet, src.ability.and_then(crate::learn::heals)) { let v = f.mended.entry((key.0.clone(), key.1.clone(), if all { "".into() } else { key.2.clone() })).or_default(); if v.last() != Some(&t) { v.push(t); } }
                tally(f.healing.entry(key.0.clone()).or_default(), t, amount);
                let s = f.heals.entry(key).or_default(); s.add(amount, crit); s.pet |= src.pet; }
            Event::Ward { src, amount, .. } => { tally(f.healing.entry(key.0.clone()).or_default(), t, amount); let s = f.heals.entry(key).or_default(); s.add(amount, Crit::No); s.pet |= src.pet; s.ward = true; }
            Event::Cure { curse, .. } => *f.cures.entry((key, curse)).or_default() += 1,
            Event::Kill { .. } => { for (k, s) in &mut f.damage { if k.2 == key.0 { s.died(t); } } *f.deaths.entry(key.0).or_default() += 1; }
            Event::Message { color, text } => f.messages.push((t - f.start, color.into(), text.into())),
            Event::Provoke { .. } | Event::Zone(_) | Event::Joined(_) | Event::Left(_) | Event::Alone | Event::Class { .. } | Event::Say { .. } | Event::GaveUp | Event::Released | Event::Refused(_) | Event::Looted(_) => {}
        }
    }
}
