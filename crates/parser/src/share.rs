//! Triggers in the words of ACT: one line for what to listen for, one for its timer, each short enough for the game's chat.
//! What somebody else wrote is only ever words and numbers here. It can name no file and start nothing.
use crate::boss::{Cue, BOSS};
use crate::boss::SOMEBODY;
use crate::trigger::{Place, Trigger, When, LONGEST};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The game takes 256 characters in one message. A little is left for the way the game counts.
pub const ROOM: usize = 250;
/// Nobody needs more in one go.
pub const MANY: usize = 300;
/// The colours of the bars, as in themes.css.
const COLOURS: [i64; 5] = [0xc93a40, 0xb06f12, 0x27805a, 0x2f6db5, 0x7a49c9];

/// One line of ACT.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Act {
    /// `sound`: 0 nothing, 1 a beep, 2 a file on that person's PC, 3 the voice. `timer`: the name of the timer it starts.
    Trigger { pattern: String, said: String, sound: u8, zone: String, timer: Option<String> },
    Timer { name: String, secs: i64, early: i64, colour: u8, note: String },
}

fn escape(s: &str) -> String {
    let mut out = String::new(); let mut c = s.chars().peekable();
    while let Some(x) = c.next() { match x {
        '&' => out.push_str("&amp;"), '<' => out.push_str("&lt;"), '>' => out.push_str("&gt;"), '"' => out.push_str("&quot;"), '#' => out.push_str("&#35;"),
        // ACT writes these two so, because the game's chat would change them.
        '\\' if c.peek() == Some(&'\\') => { c.next(); out.push_str("&#92;&#92;"); } '\\' if c.peek() == Some(&'s') => out.push_str("&#92;"),
        x if x.is_control() => {} x => out.push(x) } }
    out
}
fn unescape(s: &str) -> String {
    let (mut out, mut s) = (String::new(), s);
    while let Some((a, r)) = s.split_once('&') {
        out.push_str(a); let Some((name, rest)) = r.split_once(';').filter(|x| x.0.len() <= 8) else { out.push('&'); s = r; continue };
        let c = match name { "amp" => Some('&'), "lt" => Some('<'), "gt" => Some('>'), "quot" => Some('"'), "apos" => Some('\''), n => n.strip_prefix("#x").map(|h| u32::from_str_radix(h, 16)).or_else(|| n.strip_prefix('#').map(|d| d.parse())).and_then(Result::ok).and_then(char::from_u32) };
        match c { Some(c) => { out.push(c); s = rest; } None => { out.push('&'); s = r; } }
    }
    out.push_str(s); out
}
/// The parts of `<Name a="…" b="…" />`, and what comes after it.
fn element(s: &str) -> Option<(HashMap<String, String>, &str)> {
    let mut at = HashMap::new(); let mut s = s;
    loop {
        s = s.trim_start(); if let Some(r) = s.strip_prefix("/>").or_else(|| s.strip_prefix('>')) { return Some((at, r)); }
        let (name, r) = s.split_once('=')?; let r = r.trim_start().strip_prefix('"')?; let (value, r) = r.split_once('"')?; if name.len() > 30 { return None; }
        at.insert(name.trim().into(), unescape(value)); s = r;
    }
}
/// Every trigger and timer in a text: a line of the chat, several of them, or ACT's own settings file.
pub fn read(text: &str) -> Vec<Act> {
    let (mut v, mut s) = (vec![], text);
    while v.len() < MANY {
        let next = ["<Trigger ", "<Spell "].iter().filter_map(|k| s.find(k).map(|i| (i, *k))).min(); let Some((i, k)) = next else { break };
        s = &s[i + k.len()..]; let Some((a, rest)) = element(s) else { continue }; s = rest;
        // The short names are those in the chat, the long ones those in the settings file.
        let get = |short: &str, long: &str| a.get(short).or_else(|| a.get(long)).cloned().unwrap_or_default(); let yes = |v: String| v == "T" || v == "True";
        let cut = |s: String, n: usize| s.chars().filter(|c| !c.is_control()).take(n).collect::<String>().trim().to_string();
        if k == "<Trigger " { let pattern = get("R", "Regex"); if pattern.is_empty() || pattern.len() > LONGEST { continue; }
            v.push(Act::Trigger { pattern, said: cut(get("SD", "SoundData"), 200), sound: get("ST", "SoundType").parse().unwrap_or(0), zone: cut(get("C", "Category"), 100), timer: Some(cut(get("TN", "TimerName"), 80)).filter(|n| !n.is_empty() && yes(get("T", "Timer"))) }); }
        else { let (name, secs) = (cut(get("N", "Name"), 80), get("T", "Timer").parse::<i64>().unwrap_or(0)); if name.is_empty() || !(1..=3600).contains(&secs) { continue; }
            let c: i64 = get("FC", "FillColor").parse().unwrap_or(0); let far = |a: i64| -> i64 { (0..3).map(|i| { let d = (a >> (8 * i) & 255) - (c >> (8 * i) & 255); d * d }).sum() }; let colour = (0..5).min_by_key(|i| far(COLOURS[*i])).unwrap_or(0) as u8;
            v.push(Act::Timer { name, secs, early: get("WV", "WarningValue").parse().unwrap_or(0).clamp(0, 60), colour, note: cut(get("Tt", "Tooltip"), 300) }); }
    }
    v
}

fn literal(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() { match c { '#' => out.push_str(r"\d+"), SOMEBODY | BOSS => out.push_str(".+"), c if r"\.+*?()|[]{}^$".contains(c) => { out.push('\\'); out.push(c); } c => out.push(c) } } out
}
/// What to listen for as a pattern of ACT. `short`: so many words left out at the end.
fn pattern(when: &When, short: usize) -> Result<String, &'static str> {
    // Any words of a sentence are enough to know it again, but not one or two.
    let some = |s: &str| -> Result<String, &'static str> { let w: Vec<&str> = s.split(' ').collect(); if short > 0 && w.len() < short + 3 { return Err("It is too long for the game's chat."); } Ok(w[..w.len() - short].join(" ")) };
    let whole = |s: String| if short > 0 { Err("It is too long for the game's chat.") } else { Ok(s) };
    match when {
        When::Cue { cue: Cue::Hit { from, name } } => whole(format!("{}'s? {} ", if from.contains(BOSS) { String::new() } else { literal(from) }, literal(name))),
        When::Cue { cue: Cue::Message { text } } => some(text.trim_start_matches(BOSS).trim()).map(|s| literal(&s)),
        When::Cue { cue: Cue::Says { text, .. } } => { let said = text.split_once(", \"").map_or(text.as_str(), |x| x.1).trim_end_matches('"'); some(said).map(|s| literal(&s)) }
        When::Chat { text, regex: true } | When::Line { text, regex: true } => whole(text.clone()),
        When::Chat { text, .. } | When::Line { text, .. } | When::Hand { text } => some(text).map(|s| format!("(?i){}", crate::trigger::pattern(&s))),
        When::Ability { name, by } => whole(if by == "me" { format!("YOUR {} ", literal(name)) } else if by.is_empty() { format!("{} (critically |multi )?(hits|heals|attacks)", literal(name)) } else { format!("{}'s? {} ", literal(by), literal(name)) }),
        When::Save { spell } => whole(format!("(protected from death by|protects your life with) {}", literal(spell)).trim_end().into()),
        When::Shield { .. } => Err("Everybody's meter finds shields by itself."),
        When::Buff { .. } => Err("The game writes this buff in several ways, too many for one line of chat."),
    }
}
/// The lines for the game's chat. `secs`: how long it counts down, if that is known.
pub fn write(t: &Trigger, secs: Option<(i64, i64)>) -> Result<Vec<String>, &'static str> {
    let zone = match &t.place { Place::General => "General".into(), Place::Class { class } => if class.is_empty() { "General".into() } else { class.clone() }, Place::Zone { zone } => zone.clone(), Place::Boss { zones, .. } => zones.first().cloned().unwrap_or_default() };
    let secs = secs.filter(|s| t.timer && s.1 > 1).map(|(lo, hi)| (lo.max(1), hi)); let on = |b: bool| if b { "T" } else { "F" }; let name = escape(&t.words);
    let first = |short: usize, zone: &str| pattern(&t.when, short).map(|p| format!(r#"<Trigger R="{}" SD="{}" ST="{}" CR="F" C="{}" T="{}" TN="{name}" Ta="F" />"#, escape(&p), if t.say { escape(t.spoken()) } else { String::new() }, if t.say { 3 } else { 0 }, escape(zone), on(secs.is_some())));
    let mut short = 0; let line = loop { let l = first(short, &zone)?; if l.chars().count() <= ROOM { break l; } short += 1; }; let mut v = vec![line];
    if let Some((lo, hi)) = secs {
        // A time that is only known to lie between two: ACT has no place for that, so it is written in front of the note.
        let mut note = if hi > lo { format!("{lo}-{hi} s {}", t.note) } else { t.note.clone() }.trim().to_string();
        let timer = |note: &str| format!(r#"<Spell N="{name}" T="{lo}" OM="F" R="F" A="F" WV="{}" RD="F" M="F" Tt="{}" FC="{}" RV="-3" C="{}" RC="F" />"#, if t.early { t.early_secs } else { 0 }, escape(note), COLOURS[usize::from(t.colour.min(4))] - 0x100_0000, escape(&zone));
        while timer(&note).chars().count() > ROOM { if note.pop().is_none() { return Err("It is too long for the game's chat."); } } v.push(timer(&note));
    }
    Ok(v)
}

/// The words of a simple pattern, as the player would write them. None if it is more than words.
pub fn plain(pattern: &str) -> Option<String> {
    // Ours does not mind big and small letters anyway. ACT does, unless it is told.
    let (mut out, mut c) = (String::new(), pattern.strip_prefix("(?i)").unwrap_or(pattern).chars().peekable());
    while let Some(x) = c.next() { match x {
        '\\' => match c.next()? { 'd' => { if c.peek() == Some(&'+') { c.next(); } out.push('7'); } 'w' if c.peek() == Some(&'+') => { c.next(); out.push('*'); } 's' => out.push(' '), x if x.is_ascii_alphanumeric() => return None, x => out.push(x) },
        '.' if matches!(c.peek(), Some('+' | '*')) => { c.next(); if c.peek() == Some(&'?') { c.next(); } out.push('*'); } '.' => out.push('.'), '+' | '*' | '?' | '(' | ')' | '|' | '[' | ']' | '{' | '}' | '^' | '$' => return None, x => out.push(x) } }
    Some(out.trim().into()).filter(|s: &String| !s.is_empty())
}
/// Would this pattern have heard it? Tried on the line as the game writes it.
pub fn fits(pattern: &Regex, cue: &Cue) -> bool {
    let fill = |s: &str| s.replace(BOSS, "Grak").replace(SOMEBODY, "Bob").replace('#', "7");
    match cue { Cue::Message { text } => pattern.is_match(&fill(text)), Cue::Hit { from, name } => pattern.is_match(&format!("{}'s {} hits YOU for 5 crushing damage.", fill(from), fill(name))),
        Cue::Says { who, text } => { let (w, t) = (fill(who), fill(text)); pattern.is_match(&format!("\\aNPC 1 {w}:{w}\\/a {t}")) || pattern.is_match(&format!("{w} {t}")) } }
}
/// A trigger of ACT as one of ours. Its timer comes with a line of its own. `$1` and the like are left out: we do not fill them in.
pub fn trigger(pattern: &str, said: &str, sound: u8, timer: Option<&str>) -> Trigger {
    let said = Regex::new(r"\$(\{\w+\}|\w+)").unwrap().replace_all(if sound == 3 { said } else { "" }, "").split_whitespace().collect::<Vec<_>>().join(" "); let simple = plain(pattern);
    let guess = || simple.as_deref().unwrap_or("Trigger").split([' ', '*']).filter(|w| !w.is_empty()).take(4).collect::<Vec<_>>().join(" ");
    let words = timer.map(String::from).filter(|n| !n.is_empty()).or_else(|| Some(said.clone()).filter(|s| !s.is_empty())).unwrap_or_else(guess);
    Trigger { say: sound == 3, sound: match sound { 1 | 2 => "Ding".into(), _ => String::new() }, voice: if said == words { String::new() } else { said }, timer: timer.is_some(), ..Trigger::new(match simple { Some(text) => When::Line { text, regex: false }, None => When::Line { text: pattern.into(), regex: true } }, Place::General, &words) }
}
/// "13-18 s Hide behind the rock": the time that our own lines carry in the note, and the rest.
pub fn between(note: &str) -> (Option<(i64, i64)>, &str) {
    let r = note.split_once(" s").and_then(|(a, r)| { let (lo, hi) = a.split_once('-')?; let (lo, hi) = (lo.parse().ok()?, hi.parse().ok()?); (0 < lo && lo < hi && (r.is_empty() || r.starts_with(' '))).then_some(((lo, hi), r.trim())) }); r.map_or((None, note), |x| (Some(x.0), x.1))
}

#[cfg(test)]
mod tests {
    use super::*; use crate::trigger::compile;
    fn boss(when: When) -> Trigger { Trigger { timer: true, ..Trigger::new(when, Place::Boss { boss: "Grak".into(), zones: vec!["Pit: Deep Hole [Heroic]".into()] }, "Duck") } }
    fn back(l: &str) -> (Trigger, String) { match read(l).remove(0) { Act::Trigger { pattern, said, sound, timer, .. } => (trigger(&pattern, &said, sound, timer.as_deref()), pattern), a => panic!("{a:?}") } }
    /// These two were written by ACT 3.8 itself, from its own code.
    #[test] fn what_act_writes_is_read() {
        let l = r##"<Trigger R="a&#92;&#92;b&#92;sc\&#35;FF\/a\b (?&lt;who&gt;\w+) says &quot;it's&quot;" SD="Get &quot;back&quot; &amp; run" ST="3" CR="T" C="Pit of Grak" T="T" TN="Grak&apos;s roar" Ta="F" />"##;
        assert_eq!(read(l), [Act::Trigger { pattern: r##"a\\b\sc\#FF\/a\b (?<who>\w+) says "it's""##.into(), said: "Get \"back\" & run".into(), sound: 3, zone: "Pit of Grak".into(), timer: Some("Grak's roar".into()) }]);
        let (t, p) = back(l); assert!(compile(&p, true).is_ok()); assert_eq!((t.words.as_str(), t.spoken(), t.timer), ("Grak's roar", "Get \"back\" & run", true)); assert!(matches!(t.when, When::Line { regex: true, .. }));
        let l = r#"<Spell N="Grak's roar" T="13" OM="F" R="F" A="F" WV="3" RD="F" M="T" Tt="duck &amp; &quot;cover&quot;" FC="-3589568" RV="-15" C="Pit of Grak" RC="T" SS="" WS="tts x" />"#;
        assert_eq!(read(l), [Act::Timer { name: "Grak's roar".into(), secs: 13, early: 3, colour: 0, note: "duck & \"cover\"".into() }]);
        // Its settings file has the same with longer names.
        let l = r#"<CustomTriggers><Trigger Active="True" Regex="plain words!" SoundData="C:\x.wav" SoundType="2" CategoryRestrict="False" Category=" General" Timer="False" TimerName="" Tabbed="False" /></CustomTriggers>"#;
        let (t, _) = back(l); assert_eq!(t.when, When::Line { text: "plain words!".into(), regex: false }); assert_eq!((t.words.as_str(), t.sound.as_str(), t.say), ("plain words!", "Ding", false));
    }
    #[test] fn ours_come_back_the_same() {
        let cue = Cue::Message { text: "Grak's tail will destroy you (in # seconds)!".into() }; let t = Trigger { note: "Hide <behind> the rock".into(), early: true, colour: 2, ..boss(When::Cue { cue: cue.clone() }) };
        let l = write(&t, Some((13, 18))).unwrap(); assert_eq!(l.len(), 2); assert!(l.iter().all(|l| l.len() <= ROOM && l.is_ascii()), "{l:?}");
        assert_eq!(l[0], r#"<Trigger R="Grak's tail will destroy you \(in \d+ seconds\)!" SD="Duck" ST="3" CR="F" C="Pit: Deep Hole [Heroic]" T="T" TN="Duck" Ta="F" />"#);
        let (b, p) = back(&l[0]); assert!(fits(&compile(&p, true).unwrap(), &cue)); assert_eq!((b.words.as_str(), b.timer), ("Duck", true));
        let Act::Timer { name, secs, early, colour, note } = &read(&l[1])[0] else { panic!() }; assert_eq!((name.as_str(), *secs, *early, *colour), ("Duck", 13, 3, 2)); assert_eq!(between(note), (Some((13, 18)), "Hide <behind> the rock"));
        assert_eq!(between("13 s only"), (None, "13 s only")); assert_eq!(between("get out-of-here s"), (None, "get out-of-here s"));
        // Without a time that is known there is no timer line.
        assert_eq!(write(&t, None).unwrap().len(), 1); assert_eq!(write(&t, Some((0, 1))).unwrap().len(), 1); assert!(write(&t, Some((0, 4))).unwrap()[1].contains("T=\"1\""));
    }
    #[test] fn every_kind_is_heard_again() {
        let hit = Cue::Hit { from: "Grak".into(), name: "Fire Breath".into() }; let says = Cue::Says { who: "Grak".into(), text: "says, \"No keepers left!\"".into() }; let does = Cue::Says { who: BOSS.into(), text: "releases a barrage of attacks!".into() }; let any = Cue::Message { text: format!("{BOSS} prepares to leap at {SOMEBODY}'s place!") };
        for c in [&hit, &says, &does, &any] { let l = write(&boss(When::Cue { cue: c.clone() }), None).unwrap(); let p = compile(&back(&l[0]).1, true).unwrap(); assert!(fits(&p, c), "{l:?}"); assert!([&hit, &says, &does, &any].iter().filter(|x| fits(&p, x)).count() == 1); }
        let heard = |w: When, line: &str| compile(&back(&write(&boss(w), None).unwrap()[0]).1, true).unwrap().is_match(line);
        assert!(heard(When::Save { spell: String::new() }, "Tank1 is protected from death by Redemption!")); assert!(heard(When::Save { spell: "Redemption".into() }, "Healer1 protects your life with Redemption!"));
        assert!(heard(When::Ability { name: "Gut".into(), by: "me".into() }, "YOUR Gut critically hits Grak for 5 crushing damage.")); assert!(!heard(When::Ability { name: "Gut".into(), by: "me".into() }, "Bob's Gut hits Grak for 5 crushing damage."));
        assert!(heard(When::Chat { text: "bladedance * 32 sec".into(), regex: false }, "\\aPC 1 Bob:Bob\\/a says to the group, \"Bladedance AE prevent 30 sec\""));
        let t = back(&write(&boss(When::Chat { text: "bladedance * 32 sec".into(), regex: false }), None).unwrap()[0]).0; assert_eq!(t.when, When::Line { text: "bladedance * 7 sec".into(), regex: false });
        assert!(write(&boss(When::Buff { spell: "Loud Hymn".into() }), None).is_err());
    }
    #[test] fn a_long_one_is_cut_to_what_the_chat_takes() {
        let text = "The great stone of the mountain begins to tremble & shake as \"Grak\" calls out to the ancient spirits of the deep, and all who stand below it should very quickly find another place to be than right here!".to_string(); let cue = Cue::Message { text };
        let t = boss(When::Cue { cue: cue.clone() }); let l = write(&Trigger { note: "x".repeat(300), ..t.clone() }, Some((9, 9))).unwrap(); assert!(l.iter().all(|l| l.chars().count() <= ROOM), "{l:?}"); assert!(fits(&compile(&back(&l[0]).1, true).unwrap(), &cue));
        assert!(write(&boss(When::Line { text: "(a|b) ".repeat(60), regex: true }), None).is_err());
    }
    #[test] fn nonsense_does_no_harm() {
        for l in ["<Trigger ", "<Trigger R=", "<Trigger R=\"", "<Trigger R=\"a\"", "<Spell N=\"\" T=\"x\" />", "<Spell N=\"a\" T=\"999999\" />", "<Trigger R=\"\" />", "&&&;<Trigger \u{0}>"] { assert!(read(l).is_empty(), "{l}"); }
        assert_eq!(unescape("a & b &foo; &#x41; &#1114112;"), "a & b &foo; A &#1114112;"); assert_eq!(read(&"<Trigger R=\"a b\" />".repeat(MANY + 50)).len(), MANY);
        // What only .NET knows cannot be used, and says so.
        assert!(compile(r"(?<=a)b", true).is_err()); assert_eq!(plain("Get back! .*now"), Some("Get back! *now".into())); assert_eq!(plain(r"a|b"), None); assert_eq!(plain(r"in \d+ s\."), Some("in 7 s.".into()));
    }
}
