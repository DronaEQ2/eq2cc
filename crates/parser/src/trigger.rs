//! Triggers: what the player wants to be told about, and hearing it in a line of the log. What a boss does is heard by `boss::Watch`; everything else here.
//! Patterns are run by the regex crate, which takes the same time for every pattern of the same length. So one that somebody shared cannot make the meter hang.
use crate::boss::{Cue, Timing};
use crate::buffs::{chat, secs_in, Buff, Channel, How, RENEWED};
use crate::line::Event;
use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

/// The same thing again within this many seconds is still the same one.
const SAME: i64 = 3;
/// Longer patterns are nobody's own words.
pub const LONGEST: usize = 400;

/// What sets it off.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum When {
    /// Something a boss does, learned from the fights with it.
    Cue { cue: Cue },
    /// Somebody writes it in the group or the raid.
    Chat { text: String, #[serde(default)] regex: bool },
    /// Any line of the log.
    Line { text: String, #[serde(default)] regex: bool },
    /// It hits or heals somebody. `by`: "" for whoever it is, "me", or a name.
    Ability { name: String, #[serde(default)] by: String },
    /// The player writes this word themself, most often with a macro.
    Hand { text: String },
    /// It kept somebody alive. "": whichever it was.
    Save { #[serde(default)] spell: String },
    /// Somebody of the group casts it, and it is still there.
    Buff { spell: String },
    /// A boss takes hardly any damage, see `shield.rs`. There is one for all bosses. `sudden`: also if nothing announced it. `off`: the shields that it is quiet about, by their key.
    /// Its second warning, `early`, comes when a shield is over that lasted `early_secs` or longer.
    Shield { #[serde(default)] sudden: bool, #[serde(default)] off: Vec<String> },
}
/// Where in the list it is, and where it works.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "in", rename_all = "snake_case")]
pub enum Place { General, Class { class: String }, Zone { zone: String }, Boss { boss: String, zones: Vec<String> } }
impl Place { pub fn here(&self, zone: &str) -> bool { match self { Place::General | Place::Class { .. } => true, Place::Zone { zone: z } => z == zone, Place::Boss { zones, .. } => zones.iter().any(|z| z == zone) } } }

/// Whom it must be about.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "who", content = "name", rename_all = "snake_case")]
pub enum Whom { Me, Tank, Healers, #[default] Anybody, One(String) }
/// Which of the player's characters it is for.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "as", content = "class", rename_all = "snake_case")]
pub enum Play { #[default] Any, Healers, Class(String) }
/// The two roles that the game itself builds on.
const TANKS: [&str; 6] = ["guardian", "berserker", "monk", "bruiser", "shadowknight", "paladin"];
const HEALERS: [&str; 7] = ["templar", "inquisitor", "warden", "fury", "mystic", "defiler", "channeler"];
impl Whom { pub fn is(&self, who: &str, me: &str, class: &str) -> bool { match self { Whom::Me => who == me, Whom::Tank => TANKS.contains(&class), Whom::Healers => HEALERS.contains(&class), Whom::Anybody => true, Whom::One(n) => n.eq_ignore_ascii_case(who) } } }
impl Play { pub fn is(&self, class: &str) -> bool { match self { Play::Any => true, Play::Healers => HEALERS.contains(&class), Play::Class(c) => c == class } } }

fn yes() -> bool { true }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Trigger {
    /// 0: not kept yet.
    #[serde(default)] pub id: u64,
    pub when: When, pub place: Place, #[serde(default = "yes")] pub on: bool,
    /// What to show and to say. `voice` empty: the same words.
    pub words: String, #[serde(default)] pub voice: String, #[serde(default = "yes")] pub show: bool, #[serde(default = "yes")] pub say: bool,
    /// A bar and a number that count down. `secs` None: what was learned, or the number in the message.
    #[serde(default)] pub timer: bool, #[serde(default, skip_serializing_if = "Option::is_none")] pub secs: Option<(i64, i64)>,
    #[serde(default)] pub sound: String, #[serde(default)] pub colour: u8,
    /// Say something once more this many seconds before the end.
    #[serde(default)] pub early: bool, #[serde(default)] pub early_secs: i64, #[serde(default)] pub early_words: String,
    /// If it comes again: let the running timer finish instead of starting over.
    #[serde(default)] pub finish: bool,
    /// Of a message that names somebody: also when that is not the player.
    #[serde(default)] pub anybody: bool,
    #[serde(default)] pub whom: Whom, #[serde(default)] pub play: Play, #[serde(default)] pub note: String,
    /// Who shared it.
    #[serde(default, skip_serializing_if = "String::is_empty")] pub from: String,
    /// What the fights of whoever had this file taught about its time. It is only used while our own say nothing, so that a friend who gets the file has a countdown before the first fight.
    #[serde(default, skip_serializing_if = "Option::is_none")] pub learned: Option<Timing>,
}
impl Trigger {
    pub fn new(when: When, place: Place, words: &str) -> Trigger { Trigger { id: 0, when, place, on: true, words: words.into(), voice: String::new(), show: true, say: true, timer: false, secs: None, sound: String::new(), colour: 0, early: false, early_secs: 3, early_words: String::new(), finish: false, anybody: false, whom: Whom::Anybody, play: Play::Any, note: String::new(), from: String::new(), learned: None } }
    /// The one for shields, as it is before anybody switches it on.
    pub fn shield() -> Trigger { Trigger { on: false, say: false, voice: "Shield, hold".into(), timer: true, colour: 3, early: true, early_secs: 10, early_words: "Hit it".into(), ..Trigger::new(When::Shield { sudden: true, off: vec![] }, Place::General, "Hold") } }
    pub fn is_shield(&self) -> bool { matches!(self.when, When::Shield { .. }) }
    pub fn spoken(&self) -> &str { if self.voice.trim().is_empty() { &self.words } else { &self.voice } }
    /// The same thing sets both off, in the same part of the list.
    pub fn same(&self, o: &Trigger) -> bool { if self.is_shield() && o.is_shield() { return true; } self.when == o.when && match (&self.place, &o.place) { (Place::Boss { boss: a, zones: x }, Place::Boss { boss: b, zones: y }) => a == b && x.iter().any(|z| y.contains(z)), (a, b) => a == b } }
    /// Whatever a file or somebody else wrote is made to fit.
    pub fn tidy(mut self) -> Trigger {
        let cut = |s: &mut String, n: usize| *s = s.chars().filter(|c| !c.is_control()).take(n).collect::<String>().trim().into();
        cut(&mut self.words, 40); cut(&mut self.voice, 80); cut(&mut self.early_words, 60); cut(&mut self.note, 300); cut(&mut self.from, 60); cut(&mut self.sound, 20);
        self.colour = self.colour.min(4); self.early_secs = self.early_secs.clamp(1, 60); self.secs = self.secs.map(|(a, b)| (a.clamp(1, 3600), b.clamp(a.clamp(1, 3600), 3600)));
        self
    }
}

/// The learned time, or the one the player wrote over it.
pub fn timing(learned: Timing, secs: Option<(i64, i64)>) -> Timing {
    let Some((lo, hi)) = secs else { return learned };
    match learned { Timing::After { then, .. } => Timing::After { lo, hi, then }, Timing::Told { by, .. } => Timing::Told { by, lo, hi }, Timing::Every { .. } => Timing::Every { lo, hi }, Timing::Unknown => Timing::After { lo, hi, then: None } }
}

/// What the player reads in the game: without the marks for colours and for names one can click.
pub fn clean(s: &str) -> Cow<'_, str> {
    if !s.contains('\\') { return s.into(); }
    let mut s = s; if let Some(r) = s.strip_prefix("\\#") { if r.len() > 6 && r.is_char_boundary(6) { s = &r[6..]; } }
    if !s.contains("\\a") { return s.into(); }
    let mut out = String::new();
    while let Some((a, r)) = s.split_once("\\a") { let Some((link, rest)) = r.split_once("\\/a") else { break }; out.push_str(a); out.push_str(link.split_once(':').map_or(link, |x| x.1)); s = rest; }
    out.push_str(s); out.into()
}

/// The player's words as a pattern: big and small letters are the same, a * stands for anything, and other numbers fit too.
pub(crate) fn pattern(text: &str) -> String {
    let (mut out, mut digits) = (String::new(), false);
    for c in text.trim().chars() {
        if c.is_ascii_digit() { if !digits { out.push_str(r"\d+"); } digits = true; continue; } digits = false;
        if c == '*' { out.push_str(".*?"); } else { out.push_str(&regex::escape(&c.to_string())); }
    }
    out
}
pub fn compile(text: &str, regex: bool) -> Result<Regex, &'static str> {
    if text.trim().is_empty() { return Err("There are no words to listen for yet."); } if text.len() > LONGEST { return Err("That is too long."); }
    let p = if regex { text.to_string() } else { pattern(text) }; let r = RegexBuilder::new(&p).case_insensitive(true).size_limit(1 << 20).dfa_size_limit(1 << 20).nest_limit(40).build().map_err(|_| "This pattern uses something the meter does not know.")?;
    if r.is_match("") { return Err("That fits every line."); } Ok(r)
}

enum Test { Chat(Regex), Line(Regex), Hand(Regex), Ability(String, String), Save(String), Buff(String) }
/// Something was heard. `i`: which of the list.
#[derive(Debug, Clone, PartialEq)]
pub struct Heard { pub i: usize, pub who: Option<String>, pub spell: Option<String>, pub secs: Option<i64>,
    /// Not the start of it but its end.
    pub over: bool }
/// Listens for everything that is not about a boss.
#[derive(Default)]
pub struct Ears { list: Vec<(Test, usize, Whom)>, last: Vec<(i64, Option<String>)> }
impl Ears {
    /// `list`: with the number each one is known by. One whose pattern cannot be used hears nothing.
    pub fn new<'a>(list: impl Iterator<Item = (usize, &'a Trigger)>) -> Ears {
        let list: Vec<_> = list.filter_map(|(i, t)| Some((match &t.when {
            When::Cue { .. } | When::Shield { .. } => return None, When::Chat { text, regex } => Test::Chat(compile(text, *regex).ok()?), When::Line { text, regex } => Test::Line(compile(text, *regex).ok()?), When::Hand { text } => Test::Hand(compile(text, false).ok()?),
            When::Ability { name, .. } if name.trim().is_empty() => return None, When::Ability { name, by } => Test::Ability(name.trim().into(), by.trim().into()), When::Save { spell } => Test::Save(spell.clone()), When::Buff { spell } => Test::Buff(spell.clone()) }, i, t.whom.clone()))).collect();
        Ears { last: vec![(i64::MIN / 2, None); list.len()], list }
    }
    pub fn is_empty(&self) -> bool { self.list.is_empty() }
    /// One line. `e`, `buff`: what it says, if that is known. `class`: of one of us.
    pub fn hear(&mut self, t: i64, s: &str, e: Option<&Event>, buff: Option<&Buff>, me: &str, class: &dyn Fn(&str) -> String) -> Vec<Heard> {
        let (mut out, mut said, mut plain) = (vec![], None, None);
        for ((test, i, whom), last) in self.list.iter().zip(&mut self.last) {
            let said = &mut said; let mut chat = || *said.get_or_insert_with(|| chat(s, me));
            let is = |who: &str| whom.is(who, me, &class(who)); let hit = |who: Option<&str>, spell: Option<&str>, secs| Some(Heard { i: *i, who: who.map(Into::into), spell: spell.map(Into::into), secs, over: false });
            let h = match test {
                Test::Chat(r) => chat().filter(|c| matches!(c.1, Channel::Group | Channel::Raid) && r.is_match(&clean(c.2))).and_then(|c| hit(None, None, secs_in(c.2))),
                Test::Hand(r) => chat().filter(|c| c.0 == me && s.starts_with("You ") && r.is_match(c.2)).and_then(|c| hit(None, None, secs_in(c.2))),
                Test::Line(r) => { let p = plain.get_or_insert_with(|| clean(s)); if r.is_match(p) || matches!(p, Cow::Owned(_)) && r.is_match(s) || p.len() != s.len() && r.is_match(s) { hit(None, None, secs_in(p)) } else { None } }
                Test::Ability(name, by) => match e { Some(Event::Damage { src, dst, .. } | Event::Heal { src, dst, .. } | Event::Ward { src, dst, .. } | Event::Avoid { src, dst, .. } | Event::Cure { src, dst, .. })
                    if src.ability.is_some_and(|a| a.eq_ignore_ascii_case(name)) && (by.is_empty() || (if by.eq_ignore_ascii_case("me") { src.name == me } else { by.eq_ignore_ascii_case(src.name) })) && is(dst) => hit(Some(dst), None, None), _ => None },
                Test::Save(spell) => buff.filter(|b| b.how == How::Save && (spell.is_empty() || *spell == *b.spell) && b.on.as_deref().is_none_or(is)).and_then(|b| hit(b.on.as_deref(), Some(&b.spell), None)),
                Test::Buff(spell) => match buff { Some(b) if *spell == *b.spell && b.on.as_deref().is_none_or(is) => { let mut h = hit(b.on.as_deref(), Some(&b.spell), b.secs); if b.how == How::End { if t - last.0 <= RENEWED { continue; } if let Some(h) = &mut h { h.over = true; } } h } _ => None },
            };
            let Some(h) = h else { continue };
            if h.over { out.push(h); continue; }
            // One save on another person is another one. An attack on all of us is still one attack.
            let who = matches!(test, Test::Save(_)).then(|| h.who.clone()).flatten(); if t - last.0 <= SAME && last.1 == who { continue; }
            *last = (t, who); out.push(h);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{buffs::Book, line::parse_line, Spells};
    fn chat_line(who: &str, text: &str) -> String { format!("\\aPC 7 {who}:{who}\\/a says to the group, \"{text}\"") }
    struct T { ears: Ears, book: Book }
    impl T {
        fn new(v: Vec<(When, Whom)>) -> T { let v: Vec<Trigger> = v.into_iter().map(|(w, h)| Trigger { whom: h, ..Trigger::new(w, Place::General, "x") }).collect(); T { ears: Ears::new(v.iter().enumerate()), book: Book::new(&Spells::load("Aid of Grom\t1\t2\t200\t600\tinquisitor\to\nLoudest Hymn\t1\t2\t300\t15\tdirge\tg\nRed Rage\t1\t2\t280\t120\tberserker\ts\n")) } }
        fn hear(&mut self, t: i64, s: &str) -> Vec<Heard> { let b = self.book.hear(t, s, parse_line(s, "Hero").as_ref(), "Hero", &|n| n != "Grak").0; self.ears.hear(t, s, parse_line(s, "Hero").as_ref(), b.as_ref(), "Hero", &|n| if n == "Tank1" { "guardian".into() } else { "fury".into() }) }
        fn who(&mut self, t: i64, s: &str) -> Vec<(usize, Option<String>, Option<i64>, bool)> { self.hear(t, s).into_iter().map(|h| (h.i, h.who, h.secs, h.over)).collect() }
    }
    fn text(t: &str) -> String { t.into() }
    #[test] fn a_call_in_the_group_with_its_time() {
        let mut t = T::new(vec![(When::Chat { text: text("song up * 32 sec"), regex: false }, Whom::Anybody)]);
        assert_eq!(t.who(100, &chat_line("Scout1", "Song UP for all, 40 sec")), [(0, None, Some(40), false)], "other numbers fit, and are the time");
        assert!(t.who(101, &chat_line("Scout1", "song up for all, 40 sec")).is_empty(), "still the same one"); assert!(t.who(200, &chat_line("Scout1", "song over")).is_empty());
        assert!(t.who(200, "\\aPC 7 Scout1:Scout1\\/a says to the guild, \"song up 40 sec\"").is_empty(), "not the group");
    }
    #[test] fn by_hand_only_when_the_player_writes_it() { let mut t = T::new(vec![(When::Hand { text: text("go1") }, Whom::Anybody)]); assert!(t.who(1, &chat_line("Scout1", "go1")).is_empty()); assert_eq!(t.who(1, "You tell Scout1, \"go1 20 sec\"").len(), 1); }
    #[test] fn a_line_as_the_player_sees_it_or_as_it_is_written() {
        let line = "\\#FF00FF\\aNPC 7 Grak:Grak\\/a stomps!"; assert_eq!(clean(line), "Grak stomps!"); assert_eq!(clean("\\#FF0000Run (now)!"), "Run (now)!"); assert_eq!(clean("\\aITEM -11576 388 0 0 0:Dark Hopper\\/a dont need"), "Dark Hopper dont need");
        let mut t = T::new(vec![(When::Line { text: text("grak stomps!"), regex: false }, Whom::Anybody), (When::Line { text: text("^\\\\#FF00FF.*(?<who>stomps)"), regex: true }, Whom::Anybody), (When::Line { text: text("run (now)"), regex: false }, Whom::Anybody)]);
        assert_eq!(t.who(1, line).len(), 2); assert_eq!(t.who(1, "\\#FF0000Run (now)!").len(), 1);
    }
    #[test] fn patterns_that_cannot_be_used() { for (p, r) in [("", false), ("(a", true), ("(?=a)b", true), (".*", true), ("(a|b)\\1", true), ("((a{999}){999}){999}", true)] { assert!(compile(p, r).is_err(), "{p}"); } assert!(compile("(a", false).is_ok()); assert!(compile(&"a".repeat(500), false).is_err());
        let r = compile("(x+x+)+y", true).unwrap(); let long = "x".repeat(200_000); let t = std::time::Instant::now(); assert!(!r.is_match(&long)); assert!(t.elapsed().as_secs() < 2, "a pattern made to hang others"); }
    #[test] fn an_ability_by_me_or_by_anybody() {
        let a = |by: &str| (When::Ability { name: text("fire breath"), by: by.into() }, Whom::Anybody); let mut t = T::new(vec![a(""), a("me"), a("grak"), (a("").0, Whom::Tank)]);
        assert_eq!(t.hear(1, "Grak's Fire Breath hits Tank1 for 9B heat damage.").iter().map(|h| h.i).collect::<Vec<_>>(), [0, 2, 3]); assert_eq!(t.hear(50, "YOUR Fire Breath hits Grak for 9B heat damage.").iter().map(|h| h.i).collect::<Vec<_>>(), [0, 1]);
    }
    #[test] fn a_save_on_the_tank() {
        let mut t = T::new(vec![(When::Save { spell: String::new() }, Whom::Tank), (When::Save { spell: text("Other") }, Whom::Anybody), (When::Save { spell: text("Aid of Grom") }, Whom::Me)]);
        assert_eq!(t.hear(1, "Tank1 is protected from death by Aid of Grom!"), [Heard { i: 0, who: Some("Tank1".into()), spell: Some("Aid of Grom".into()), secs: None, over: false }]); assert!(t.hear(2, "Tank1 is protected from death by Aid of Grom!").is_empty());
        assert!(t.hear(60, "Mage1 is protected from death by Aid of Grom!").is_empty()); assert_eq!(t.hear(90, "Healer1 protects your life with Aid of Grom!").iter().map(|h| h.i).collect::<Vec<_>>(), [2]);
    }
    #[test] fn a_buff_its_renewal_and_its_end() {
        let mut t = T::new(vec![(When::Buff { spell: text("Loudest Hymn") }, Whom::Me)]); let (on, off) = ("Your group is protected by Bard's Loudest Hymn!", "Tank1's group is no longer protected by a Loudest Hymn.");
        assert_eq!(t.who(10, on), [(0, None, None, false)]); assert!(t.who(12, off).is_empty(), "that was the old one"); assert_eq!(t.who(39, off), [(0, None, None, true)]);
    }
    #[test] fn what_a_tank_casts_on_itself() {
        let mut t = T::new(vec![(When::Buff { spell: text("Red Rage") }, Whom::Tank), (When::Buff { spell: text("Red Rage") }, Whom::Me)]); assert_eq!(t.who(10, "Tank1's Red Rage heals Tank1 for 5 hit points."), [(0, Some(text("Tank1")), None, false)]);
        assert!(t.who(20, "Tank1's Red Rage heals Tank1 for 5 hit points.").is_empty(), "it still runs"); assert!(t.who(22, "Mage1's Red Rage heals Mage1 for 5 hit points.").is_empty(), "no tank"); assert_eq!(t.who(150, "Tank1's Red Rage heals Tank1 for 5 hit points.").len(), 1);
    }
    #[test] fn a_time_written_over_the_learned_one() {
        let c = Cue::hit("Grak", "Stomp"); assert_eq!(timing(Timing::After { lo: 6, hi: 9, then: Some(c.clone()) }, Some((7, 7))), Timing::After { lo: 7, hi: 7, then: Some(c) }); assert_eq!(timing(Timing::Unknown, Some((7, 7))), Timing::After { lo: 7, hi: 7, then: None }); assert_eq!(timing(Timing::Unknown, None), Timing::Unknown);
    }
    #[test] fn what_others_wrote_is_made_to_fit() {
        let t = Trigger { words: "a\n".repeat(99), secs: Some((0, 99_999)), colour: 77, early_secs: -5, ..Trigger::new(When::Save { spell: String::new() }, Place::General, "") }.tidy(); assert_eq!((t.words.len(), t.secs, t.colour, t.early_secs), (40, Some((1, 3600)), 4, 1));
        let old: Trigger = serde_json::from_str(r#"{"when":{"kind":"buff","spell":"X"},"place":{"in":"general"},"words":"x"}"#).unwrap(); assert!(old.on && old.show && old.say && !old.timer, "what is missing gets its usual value");
    }
}
