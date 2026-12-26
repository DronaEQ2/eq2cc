//! Cure Curse: when somebody cast it, and how long that person needs until the next one.
//! The start of a cast has a line of its own, 1 to 2 s before the cure (155 of 161 cures in 14 days), so one that cured nothing counts too, and an interrupted one does not.
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// The words of the game when somebody begins to cast it. If a patch changes them, the countdown starts with the cure, as it did before 0.5.0.
const BEGINS: &str = "Divine energies begin to coalesce about ";
/// A cast is over after this many seconds, whether or not it cured something. The slowest cure came after 3.
const CAST: i64 = 4;
/// What is known before anything was learned: 60 s in the game's own description, less for Templars.
pub fn usual(class: &str) -> i64 { if class == "templar" { 50 } else { 60 } }
/// The log counts whole seconds, so two seconds less are not faster yet.
const SURE: i64 = 3;

/// Somebody cast it again sooner than usual. `foe` is the boss of that fight, and `after` what it did since the time before: a boss may have reset it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Quick { #[serde(default, skip_serializing_if = "String::is_empty")] pub who: String, pub at: i64, pub secs: i64, #[serde(default)] pub foe: String, #[serde(default)] pub after: Vec<String> }

/// How many faster ones it takes, how far apart they may be, and how long they count: what somebody wears changes, and so does the game.
const TIMES: usize = 3; const NEAR: i64 = 5; pub const DAYS: i64 = 60;

/// How long somebody needs, learned from how soon they cast it again. A single fast one teaches nothing, for a boss can reset it: it takes three that are alike, against two
/// different enemies, and hardly any that are faster still. Resets come at any time, a shorter wait never goes below its own length.
pub fn learn(quick: &[Quick], class: &str, now: i64) -> i64 {
    let most = usual(class); let mut v: Vec<&Quick> = quick.iter().filter(|q| now - q.at <= DAYS * 86400 && q.secs <= most - SURE).collect(); v.sort_by_key(|q| q.secs);
    (0..v.len()).find(|&i| { let near: Vec<_> = v[i..].iter().take_while(|q| q.secs <= v[i].secs + NEAR).collect(); near.len() >= TIMES && near.iter().map(|q| &q.foe).collect::<HashSet<_>>().len() >= 2 && i * 4 <= v.len() - i }).map_or(most, |i| v[i].secs)
}

/// When the last one went off, whether a cure proves it, and since when another one is being cast.
#[derive(Debug, Clone, Copy, Default)]
struct Casts { last: Option<(i64, bool)>, begun: Option<i64> }
impl Casts {
    /// Nobody interrupted it and nothing was cured: there was nothing to cure.
    fn settle(&mut self, t: i64) { if let Some(b) = self.begun.filter(|b| t - b > CAST) { (self.last, self.begun) = (Some((b + 1, false)), None); } }
}

#[derive(Debug, Clone, Default)]
pub struct Curses(HashMap<String, Casts>);
impl Curses {
    /// Every line of the log goes through here.
    pub fn hear(&mut self, t: i64, text: &str, me: &str) {
        if let Some(who) = text.strip_prefix(BEGINS) {
            let who = who.trim_end_matches('.'); let c = self.0.entry(if who.eq_ignore_ascii_case("you") { me } else { who }.into()).or_default(); c.settle(t); c.begun = Some(t);
        } else if let Some(who) = text.strip_suffix(" was interrupted!").or_else(|| (text == "Your spell has been interrupted!").then_some(me)) {
            if let Some(c) = self.0.get_mut(who) { c.settle(t); c.begun = None; }
        }
    }
    /// It cured something. Says after how many seconds it was cast again, and when the time before was, if both of them are proven.
    pub fn cured(&mut self, t: i64, who: &str) -> Option<(i64, i64)> {
        let c = self.0.entry(who.into()).or_default(); c.settle(t);
        // One cast can cure several things, each with a line.
        if c.begun.is_none() && c.last.is_some_and(|(l, _)| t - l <= CAST) { c.last = Some((t, true)); return None; }
        let begun = c.begun.take(); let before = c.last.replace((t, true)); let (l, sure) = before?;
        begun.filter(|b| sure && *b > l).map(|b| (b - l, l))
    }
    /// When this person cast it last, as a clock time. None if that was never seen.
    pub fn last(&self, who: &str) -> Option<i64> { let c = self.0.get(who)?; c.begun.map(|b| b + 1).or(c.last.map(|l| l.0)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn begins(c: &mut Curses, t: i64, who: &str) { c.hear(t, &format!("Divine energies begin to coalesce about {who}."), "Hero"); }
    #[test]
    fn starts_with_the_cast() {
        let mut c = Curses::default(); assert_eq!(c.last("Frida"), None);
        begins(&mut c, 100, "Frida"); assert_eq!(c.last("Frida"), Some(101)); assert_eq!(c.cured(102, "Frida"), None); assert_eq!(c.last("Frida"), Some(102));
        assert_eq!(c.cured(102, "Frida"), None, "a second curse, the same cast");
        // Nothing to cure: it is used up all the same, but it proves nothing about how soon the next one comes.
        begins(&mut c, 200, "Frida"); c.hear(210, "Bob was interrupted!", "Hero"); assert_eq!(c.last("Frida"), Some(201)); begins(&mut c, 230, "Frida"); assert_eq!(c.cured(231, "Frida"), None);
        begins(&mut c, 262, "Frida"); assert_eq!(c.cured(264, "Frida"), Some((31, 231)));
        // Without the line that it begins, as if a patch had changed it, it starts with the cure and teaches nothing.
        assert_eq!(c.cured(290, "Frida"), None); assert_eq!(c.last("Frida"), Some(290));
    }
    #[test]
    fn interrupted_does_not_count() {
        let mut c = Curses::default(); begins(&mut c, 100, "Frida"); c.cured(101, "Frida"); begins(&mut c, 170, "Frida"); assert_eq!(c.last("Frida"), Some(171));
        c.hear(171, "Frida was interrupted!", "Hero"); assert_eq!(c.last("Frida"), Some(101), "back to the one before"); begins(&mut c, 172, "Frida"); assert_eq!(c.cured(174, "Frida"), Some((71, 101)));
        // After it went off, an interruption is about another spell.
        c.hear(175, "Frida was interrupted!", "Hero"); assert_eq!(c.last("Frida"), Some(174));
        begins(&mut c, 300, "Frida"); c.hear(309, "Frida was interrupted!", "Hero"); assert_eq!(c.last("Frida"), Some(301));
        begins(&mut c, 100, "you"); c.hear(101, "Your spell has been interrupted!", "Hero"); assert_eq!(c.last("Hero"), None); begins(&mut c, 102, "YOU"); assert_eq!(c.last("Hero"), Some(103));
    }
    fn quick(v: &[(i64, &str)]) -> Vec<Quick> { v.iter().map(|(s, f)| Quick { who: String::new(), at: 1000, secs: *s, foe: f.to_string(), after: vec![] }).collect() }
    #[test]
    fn learns_only_from_what_repeats() {
        let l = |v: &[(i64, &str)], class: &str| learn(&quick(v), class, 2000);
        assert_eq!(l(&[], "fury"), 60); assert_eq!(l(&[], "templar"), 50); assert_eq!(l(&[(26, "A"), (52, "B")], "mystic"), 60, "what was in the logs");
        assert_eq!(l(&[(45, "A"), (46, "B")], "templar"), 50, "two are not enough"); assert_eq!(l(&[(46, "A"), (45, "B"), (49, "A")], "templar"), 50, "49 is no faster than usual"); assert_eq!(l(&[(46, "A"), (45, "B"), (47, "A")], "templar"), 45);
        assert_eq!(l(&[(30, "A"), (31, "A"), (32, "A")], "fury"), 60, "one boss that always resets it at that time"); assert_eq!(l(&[(3, "A"), (17, "B"), (24, "A"), (38, "C"), (45, "D"), (55, "B")], "fury"), 60, "resets at any time");
        assert_eq!(l(&[(12, "A"), (45, "A"), (46, "B"), (47, "C"), (50, "C")], "fury"), 45, "one reset among them"); assert_eq!(l(&[(12, "A"), (45, "A"), (46, "B"), (47, "C")], "fury"), 60, "too few for that");
        assert_eq!(learn(&quick(&[(45, "A"), (46, "B"), (47, "C")]), "fury", 1000 + DAYS * 86400 + 1), 60, "too long ago");
    }
}
