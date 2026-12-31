//! What weakens an enemy: Tracing Wound, Dispatch. The log has its hits and nothing else, neither when it was cast nor when it ends. What it does and how long comes from
//! the spell table. Whether a hit is a new cast or a tick of the last one shows in the beat: ticks come at even steps, and the first one after a new cast does not.
//! So of those with ticks the end shows too: no more ticks.
use crate::{buffs::{Buff, How, SOONEST}, fight::{Fight, HIT}, line::Event, spells::{without_rank, Spells, Weakens}};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// One of them on one enemy: since when, the last hit, and the longest step between two ticks so far.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct On { pub start: i64, pub last: i64, step: i64 }
impl Weakens {
    /// One more hit at `t`. True: it was cast again.
    pub fn hit(&self, old: Option<On>, t: i64) -> (On, bool) {
        let new = On { start: t, last: t, step: 0 }; let Some(o) = old.filter(|o| t >= o.last) else { return (new, true) }; if t == o.last { return (o, false); }
        let (gap, since) = (t - o.last, t - o.start); let over = since as f32 > self.secs + 1.5;
        // Nobody can cast it again sooner than this, but it can be over before: some things make everything ready at once.
        let can = over || since >= ((self.again * SOONEST) as i64).max(2);
        // People make their ticks come faster than the table says, never slower.
        let ticks = self.beat > 0.0 && gap as f32 <= self.beat + 1.5; let off = gap + 2 <= o.step;
        if can && (!ticks || off || over) { return (new, true); }
        (On { start: o.start, last: t, step: if ticks { o.step.max(gap) } else { o.step } }, false)
    }
    /// So long after the last tick it is no longer there. None if it has no ticks: then only the time can say it.
    pub fn quiet(&self) -> Option<i64> { (self.beat > 0.0).then(|| self.beat.ceil() as i64 + 2) }
}

/// Listens for them while the game runs.
#[derive(Debug, Default)]
pub struct Weak { on: HashMap<(String, String, String), On> }
impl Weak {
    pub fn over(&mut self) { self.on.clear(); }
    /// A hit of something that weakens an enemy: which, by whom, on whom, and whether that was a new cast.
    pub fn hear(&mut self, t: i64, e: Option<&Event>, spells: &Spells, ours: &dyn Fn(&str) -> bool) -> Option<(Buff, bool)> {
        let Some(Event::Damage { src, dst, .. }) = e else { return None }; if src.pet { return None; } let (spell, w) = spells.weakening(src.ability?)?; if !ours(src.name) || ours(dst) { return None; }
        let k = (spell.to_string(), src.name.to_string(), dst.to_string()); let (now, new) = w.hit(self.on.get(&k).copied(), t); self.on.insert(k, now);
        Some((Buff { at: t, spell: spell.into(), how: How::Weaken, on: Some((*dst).into()), by: Some(src.name.into()), secs: None }, new))
    }
}

/// How often one of us weakened an enemy with one spell, in the fights of one file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Weakened { pub spell: String, pub by: String, #[serde(default)] pub class: String, pub times: usize, pub last: i64 }
/// From the seconds that a saved fight keeps. So old fights teach it as well.
pub fn weakened<'a>(fights: impl Iterator<Item = &'a Fight>, spells: &Spells) -> Vec<Weakened> {
    let mut all: BTreeMap<(String, String, String), (usize, i64)> = BTreeMap::new();
    for f in fights { for (who, ability, _, seen) in f.used() {
        let Some((spell, w)) = spells.weakening(ability) else { continue }; let mut on = None;
        for u in seen.iter().filter(|u| u.2 & HIT > 0) { let (now, new) = w.hit(on, u.0); on = Some(now); if new { let e = all.entry((spell.into(), who.into(), f.class_then(who).into())).or_default(); e.0 += 1; e.1 = e.1.max(u.0); } }
    } }
    all.into_iter().map(|((spell, by, class), (times, last))| Weakened { spell, by, class, times, last }).collect()
}
/// The table's own name of an ability, without its rank.
pub(crate) fn named<'a, T>(table: &'a HashMap<String, T>, ability: &str) -> Option<(&'a str, &'a T)> { table.get_key_value(ability).or_else(|| table.get_key_value(without_rank(ability))).map(|(k, v)| (k.as_str(), v)) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::line::parse_line;
    fn w(secs: f32, again: f32, beat: f32) -> Weakens { Weakens { does: "less protected".into(), secs, again, beat } }
    /// The seconds in which it was cast.
    fn casts(w: &Weakens, at: &[i64]) -> Vec<i64> { let mut on = None; at.iter().filter(|t| { let (n, new) = w.hit(on, **t); on = Some(n); new }).copied().collect() }
    #[test] fn a_new_cast_is_out_of_beat() {
        assert_eq!(casts(&w(36.2, 53.0, 4.5), &[0, 5, 9, 14, 18, 23, 28, 32, 37, 65, 70, 74, 79]), [0, 65], "it ran out, and came again");
        assert_eq!(casts(&w(24.0, 12.0, 4.0), &[0, 3, 6, 7, 10, 13, 16, 19, 22, 25, 28, 31]), [0, 7], "cast again while it ran");
        assert_eq!(casts(&w(24.0, 12.0, 4.0), &[0, 3, 4, 7]), [0], "nobody can cast it again so soon"); assert_eq!(casts(&w(18.0, 250.0, 3.0), &[0, 2, 4, 6, 8, 9, 11, 13, 15, 30, 32, 33, 35]), [0, 30], "it was over, so it was ready again");
        assert_eq!(casts(&w(24.0, 6.0, 6.0), &[0, 6, 12, 18, 24, 30, 36]), [0, 30], "right on the beat, but it cannot last so long");
    }
    #[test] fn without_ticks_every_hit_is_a_cast() {
        assert_eq!(casts(&w(20.0, 20.0, 0.0), &[0, 13, 24, 36, 37, 50]), [0, 13, 24, 36, 50]); assert_eq!(casts(&w(60.0, 2.0, 0.0), &[0, 1, 2, 4]), [0, 2, 4]); assert_eq!((w(20.0, 20.0, 0.0).quiet(), w(36.2, 53.0, 4.5).quiet()), (None, Some(7)));
    }
    #[test] fn heard_in_the_log() {
        let s = Spells::load("Deep Wound\t1\t2\t360\t53\tassassin\t\teasier to hit\t36\t53\t4.5\nGut\t1\t2\t0\t53\tassassin\t\n"); let mut k = Weak::default();
        let mut h = |t, l: &str| k.hear(t, parse_line(l, "Hero").as_ref(), &s, &|n| matches!(n, "Hero" | "Bob")).map(|(b, new)| (b.spell.to_string(), b.by.unwrap().to_string(), b.on.unwrap().to_string(), new));
        let is = |by: &str, on: &str, new| Some(("Deep Wound".to_string(), by.to_string(), on.to_string(), new));
        assert_eq!(h(10, "YOUR Deep Wound III hits Grak for 5 disease damage."), is("Hero", "Grak", true)); assert_eq!(h(15, "YOUR Deep Wound III hits Grak for 5 disease damage."), is("Hero", "Grak", false));
        assert_eq!(h(16, "Bob's Deep Wound hits Grak for 5 disease damage."), is("Bob", "Grak", true), "of somebody else"); assert_eq!(h(17, "YOUR Deep Wound III multi attacks a rat for 5 disease damage."), is("Hero", "a rat", true), "on another one");
        for l in ["YOUR Gut hits Grak for 5 disease damage.", "Grak's Deep Wound hits Bob for 5 disease damage.", "YOU hit Grak for 5 slashing damage.", "YOU try to slash Grak with Deep Wound, but miss."] { assert_eq!(h(18, l), None, "{l}"); }
    }
}
