//! One log line -> one event. The rules and their traps are written down in docs/LOG-RULES.md.

/// What the log itself calls someone it cannot name.
pub const NOBODY: &str = "Unknown";

/// Our name for it; the log gives none. ACT says "Interception" too.
pub const INTERCEPT: &str = "Interception";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Crit { No, Normal, Legendary, Fabled, Mythical }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Swing { Hit, Multi, Flurry, Aoe }

/// Who did something. `name` is the player or mob; `ability` is None for a plain auto attack.
/// `pet` is true when the thing after the owner's name is a pet ("Bob's shadow"), not a spell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source<'a> { pub name: &'a str, pub ability: Option<&'a str>, pub pet: bool }

#[derive(Debug, Clone, PartialEq)]
pub enum Event<'a> {
    Damage { src: Source<'a>, dst: &'a str, amount: f64, kind: &'a str, crit: Crit, swing: Swing },
    /// Missed, parried, resisted and so on.
    Avoid { src: Source<'a>, dst: &'a str, how: &'a str },
    Heal { src: Source<'a>, dst: &'a str, amount: f64, crit: Crit },
    /// Damage a ward stopped. The log never says whether it was a crit.
    Ward { src: Source<'a>, dst: &'a str, amount: f64 },
    Cure { src: Source<'a>, dst: &'a str, effect: &'a str, curse: bool },
    /// A taunt, anything else that changes a mob's hate, or a power drain. It hurts nobody, but it is fighting: pulls often begin with one.
    Provoke { src: Source<'a>, dst: &'a str, drain: bool },
    Kill { by: &'a str, who: &'a str },
    /// Somebody took or won something out of its chest or its corpse, so it is dead, whether or not the log said so.
    Looted(&'a str),
    Zone(&'a str),
    /// A coloured line in the middle of the screen, most often a boss warning.
    Message { color: &'a str, text: &'a str },
    /// Something an enemy or another computer-played figure says or does. The number is its own, so two of the same name can be told apart.
    Say { id: i64, who: &'a str, text: &'a str },
    /// One of the group wrote that this is a wipe. Only that it happened: what people write is never kept.
    GaveUp,
    /// You died and chose to come back at a revive point, not where you fell.
    Released,
    /// The game did not let you use something, because you were "stunned", "stifled" or "feared". Only written when you try.
    Refused(&'a str),
    Joined(&'a str),
    Left(&'a str),
    /// You left the group or it broke up.
    Alone,
    /// A guild mate logged in, which states their class.
    Class { name: &'a str, class: &'a str },
}

/// "39.9T" -> 39.9e12, "80,657" -> 80657.
pub fn number(s: &str) -> Option<f64> {
    let s = s.trim_end_matches('.');
    let (digits, mul) = match s.as_bytes().last()? {
        b'K' => (&s[..s.len() - 1], 1e3), b'M' => (&s[..s.len() - 1], 1e6), b'B' => (&s[..s.len() - 1], 1e9),
        b'T' => (&s[..s.len() - 1], 1e12), b'Q' => (&s[..s.len() - 1], 1e15), _ => (s, 1.0),
    };
    if !digits.starts_with(|c: char| c.is_ascii_digit()) { return None; }
    let v: f64 = if digits.contains(',') { digits.replace(',', "").parse().ok()? } else { digits.parse().ok()? };
    Some(v * mul)
}

/// `(1797800091)[Sun Dec 20 20:54:51 2026] text` -> (1797800091, text)
pub fn split_time(line: &str) -> Option<(i64, &str)> {
    let rest = line.strip_prefix('(')?;
    let (t, rest) = rest.split_once(')')?;
    Some((t.parse().ok()?, rest.strip_prefix('[')?.split_once("] ")?.1.trim_end()))
}

fn who<'a>(s: &'a str, me: &'a str) -> &'a str {
    // "Bob hits  for 5 damage.": the target was gone when the game wrote the line, so its name is empty. The hit still counts.
    if matches!(s, "YOU" | "You" | "you" | "YOURSELF" | "yourself") { me } else if s.trim().is_empty() { NOBODY } else { s }
}

/// Splits "Bob's Fireball", "Nemesis' Fireball", "YOUR Fireball", "Bob's shadow's mirror image" or plain "Bob".
pub(crate) fn source<'a>(s: &'a str, me: &'a str) -> Source<'a> {
    if matches!(s, "YOU" | "You") { return Source { name: me, ability: None, pet: false }; }
    let (name, rest) = if let Some(r) = s.strip_prefix("YOUR ").or_else(|| s.strip_prefix("Your ")) { (me, r) } else {
        // The owner is the FIRST possessive. A name ending in s is written "Nemesis' ", any other "Bob's ".
        let a = s.find("'s ").map(|i| (i, i + 3));
        let b = s.find("s' ").map(|i| (i + 1, i + 3));
        match [a, b].into_iter().flatten().min() {
            Some((end, next)) => (&s[..end], &s[next..]),
            None => return Source { name: s, ability: None, pet: false },
        }
    };
    Source { name, ability: Some(rest), pet: rest.starts_with(|c: char| c.is_lowercase()) }
}

/// "Bob's shadow" -> "Bob". A name without an owner comes back whole.
pub fn owner(s: &str) -> &str { source(s, "").name }

/// "a critical of 39.9T crushing", "a Fabled critical of 1K cold and 2K cold", "551.9M piercing"
fn crit_prefix(s: &str) -> (Crit, &str) {
    for (p, c) in [("a critical of ", Crit::Normal), ("a Legendary critical of ", Crit::Legendary), ("a Fabled critical of ", Crit::Fabled), ("a Mythical critical of ", Crit::Mythical)] {
        if let Some(r) = s.strip_prefix(p) { return (c, r); }
    }
    (Crit::No, s)
}

/// "35.7M focus and 1.2M focus": adds the amounts, keeps the first damage type.
fn add_up(s: &str) -> Option<(f64, &str)> {
    let (mut amount, mut kind) = (0.0, "");
    for part in s.split(" and ").flat_map(|p| p.split(", ")) {
        let (n, k) = part.trim().split_once(' ')?;
        amount += number(n)?;
        if kind.is_empty() { kind = k; }
    }
    Some((amount, kind))
}

fn damage<'a>(s: &'a str, me: &'a str) -> Option<Event<'a>> {
    // "YOU hit X", but "Bob hits X". The bare verbs only count straight after YOU, so "Bob's hit list hits X" stays whole.
    const YOU: [(&str, Swing); 4] = [("YOU hit ", Swing::Hit), ("YOU multi attack ", Swing::Multi), ("YOU flurry ", Swing::Flurry), ("YOU aoe attack ", Swing::Aoe)];
    const THEY: [(&str, Swing); 4] = [(" hits ", Swing::Hit), (" multi attacks ", Swing::Multi), (" flurries ", Swing::Flurry), (" aoe attacks ", Swing::Aoe)];
    // "Tank is hit by Fungal Drip for ...": nobody is named, so it comes from the area.
    if let Some((dst, rest)) = s.split_once(" is hit by ").or_else(|| s.split_once(" are hit by ")) {
        let i = rest.rfind(" for ")?;
        let (crit, amounts) = crit_prefix(rest[i + 5..].strip_suffix(" damage.")?);
        let (amount, kind) = add_up(amounts)?;
        return Some(Event::Damage { src: Source { name: NOBODY, ability: Some(&rest[..i]), pet: false }, dst: who(dst, me), amount, kind, crit, swing: Swing::Hit });
    }
    // "Tank is hit for 9.3B falling damage.": no attacker and no spell, only the damage type.
    if let Some((dst, rest)) = s.split_once(" is hit for ").or_else(|| s.split_once(" are hit for ")) {
        let (crit, amounts) = crit_prefix(rest.strip_suffix(" damage.")?);
        let (amount, kind) = add_up(amounts)?;
        return Some(Event::Damage { src: Source { name: NOBODY, ability: Some(kind), pet: false }, dst: who(dst, me), amount, kind, crit, swing: Swing::Hit });
    }
    let (from, rest, swing) = match YOU.iter().find_map(|(v, k)| s.strip_prefix(v).map(|r| ("YOU", r, *k))) {
        Some(x) => x,
        None => {
            let (i, v, k) = THEY.iter().filter_map(|(v, k)| s.find(v).map(|i| (i, *v, *k))).min_by_key(|x| x.0)?;
            (&s[..i], &s[i + v.len()..], k)
        }
    };
    let src = source(from, me);
    if let Some(i) = rest.find(" but fail") {
        return Some(Event::Damage { src, dst: who(&rest[..i], me), amount: 0.0, kind: "", crit: Crit::No, swing });
    }
    let i = rest.rfind(" for ")?;
    let (crit, amounts) = crit_prefix(rest[i + 5..].strip_suffix(" damage.")?);
    let (amount, kind) = add_up(amounts)?;
    Some(Event::Damage { src, dst: who(&rest[..i], me), amount, kind, crit, swing })
}

fn heal<'a>(s: &'a str, me: &'a str) -> Option<Event<'a>> {
    let s = s.strip_suffix(" hit points.").or_else(|| s.strip_suffix(" hit point."))?;
    // "Bob's Focus repairs Bob" mends a channeler's pet, not a person. ACT leaves it out as well.
    let (i, len) = [" heals ", " heal "].iter().filter_map(|v| s.find(v).map(|i| (i, v.len()))).min()?;
    let rest = &s[i + len..];
    let j = rest.rfind(" for ")?;
    let (crit, n) = crit_prefix(&rest[j + 5..]);
    Some(Event::Heal { src: source(&s[..i], me), dst: who(&rest[..j], me), amount: number(n)?, crit })
}

fn ward<'a>(s: &'a str, me: &'a str) -> Option<Event<'a>> {
    let (from, rest) = s.split_once(" absorbs ")?;
    let (n, rest) = rest.split_once(" point")?;
    let (_, rest) = rest.split_once(" of damage from being done to ")?;
    let end = [" with ", ". (", "."].iter().filter_map(|e| rest.find(e)).min()?;
    Some(Event::Ward { src: source(from, me), dst: who(&rest[..end], me), amount: number(n)? })
}

/// "Bob reduces the damage from a rat to Tank by 30706909.": a channeler's pet taking part of a hit. Counts like a ward.
fn intercept<'a>(s: &'a str, me: &'a str) -> Option<Event<'a>> {
    let (from, rest) = s.split_once(" reduces the damage from ").or_else(|| s.split_once(" reduce the damage from "))?;
    let (rest, n) = rest.rsplit_once(" by ")?;
    let (_, dst) = rest.rsplit_once(" to ")?;
    Some(Event::Ward { src: Source { name: who(from, me), ability: Some(INTERCEPT), pet: false }, dst: who(dst, me), amount: number(n)? })
}

fn avoid<'a>(s: &'a str, me: &'a str) -> Option<Event<'a>> {
    let (head, how) = s.strip_suffix('.')?.rsplit_once(", but ")?;
    let (from, rest) = if let Some(r) = head.strip_prefix("YOU try to ") { ("YOU", r) } else { head.split_once(" tries to ")? };
    let (_verb, target) = rest.split_once(' ')?;
    let (dst, spell) = match target.split_once(" with ") { Some((d, a)) => (d, Some(a)), None => (target, None) };
    let mut src = source(from, me);
    if src.ability.is_none() { src.ability = spell; }
    const HOW: [(&str, &str); 8] = [("resist", "resist"), ("parr", "parry"), ("dodge", "dodge"), ("block", "block"), ("ripost", "riposte"), ("deflect", "deflect"), ("miss", "miss"), ("reflect", "reflect")];
    // "but Grak parries the multi attack", also "the flurry attack" and "the aoe attack".
    let how = how.strip_suffix(" attack").and_then(|h| h.rsplit_once(" the ")).map_or(how, |x| x.0);
    let last = how.rsplit(' ').next()?;
    let how = HOW.iter().find(|(p, _)| last.starts_with(p)).map_or("other", |x| x.1);
    Some(Event::Avoid { src, dst: who(dst, me), how })
}

/// "Tank's Taunt increases THEIR hate with a rat for a critical of 26.6B threat.", "Tank's Taunt reduces THEIR hate position with a rat for 1 position."
fn hate<'a>(s: &'a str, me: &'a str) -> Option<Event<'a>> {
    let (from, rest) = [" increases ", " reduces ", " increase ", " reduce "].iter().filter_map(|v| s.find(v).map(|i| (i, v.len()))).min().map(|(i, n)| (&s[..i], &s[i + n..]))?;
    let (_, rest) = rest.split_once(" hate with ").or_else(|| rest.split_once(" hate position with "))?;
    let end = rest.rfind(" for ").or_else(|| rest.rfind(" by "))?;
    let src = source(from, me); src.ability?;
    Some(Event::Provoke { src, dst: who(&rest[..end], me), drain: false })
}

/// "Grak's Coil zaps Tank draining 3.5T points of power."
fn drain<'a>(s: &'a str, me: &'a str) -> Option<Event<'a>> {
    let (head, _) = s.split_once(" draining ")?;
    let (i, n) = [" slashes ", " slash ", " pierces ", " crushes ", " zaps ", " smites ", " confounds ", " burns ", " freezes ", " poisons ", " diseases "].iter().filter_map(|v| head.rfind(v).map(|i| (i, v.len()))).max()?;
    let src = source(&head[..i], me); src.ability?;
    Some(Event::Provoke { src, dst: who(&head[i + n..], me), drain: true })
}

fn cure<'a>(s: &'a str, me: &'a str) -> Option<Event<'a>> {
    let (from, rest) = s.strip_suffix('.')?.split_once(" relieves ")?;
    // "relieves Doom from Tank", but about yourself it can also be "relieves YOU of Doom".
    let (effect, dst) = match rest.strip_prefix("YOU of ") { Some(e) => (e, "YOU"), None => rest.rsplit_once(" from ")? };
    let src = source(from, me);
    let curse = src.ability.is_some_and(|a| a.starts_with("Cure Curse"));
    src.ability?;
    Some(Event::Cure { src, dst: who(dst, me), effect, curse })
}

/// `\aNPC 559591 a rat:a rat\/a says, "Hello."` -> its number, name, and `says, "Hello."`
fn npc(s: &str) -> Option<Event<'_>> {
    let (id, rest) = s.strip_prefix("\\aNPC ")?.split_once(' ')?;
    let (link, text) = rest.split_once("\\/a ")?;
    Some(Event::Say { id: id.parse().ok()?, who: link.split_once(':')?.0, text })
}
/// "wipe pls", "ok wipe it". Not "wipe?", "don't wipe" or "if we wipe again".
fn gave_up(s: &str) -> bool {
    let Some((_, said)) = s.split_once(" to the group, \"").or_else(|| s.split_once(" to the raid party, \"")) else { return false };
    let said = said.trim_end_matches('"').to_lowercase(); let words: Vec<&str> = said.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| !w.is_empty()).collect();
    words.len() <= 5 && !said.contains('?') && words.iter().any(|w| matches!(*w, "wipe" | "wiping")) && !words.iter().any(|w| matches!(*w, "don't" | "dont" | "not" | "no" | "if" | "almost" | "nearly" | "after" | "last" | "that" | "before" | "never" | "can't" | "cant" | "didn't" | "didnt"))
}

/// Reads the text after the time stamp. `me` is the character the log belongs to (it is only in the file name).
pub fn parse_line<'a>(s: &'a str, me: &'a str) -> Option<Event<'a>> {
    if let Some(r) = s.strip_prefix("\\#") {
        let (color, text) = (r.get(..6)?, r.get(6..)?);
        let shop = text.contains("\\aITEM") || text.contains(" bought ");      // market lines use colours too
        return (!shop && !text.is_empty()).then_some(Event::Message { color, text });
    }
    // Chat: anyone can type "X hits Y", so none of it is read as fighting.
    if s.starts_with("\\aNPC ") { return npc(s); }
    if s.starts_with("\\a") || s.starts_with("You say to the ") { return gave_up(s).then_some(Event::GaveUp); }
    if s.ends_with(" damage.") { return damage(s, me); }
    if s.contains(" hate ") && (s.ends_with(" threat.") || s.ends_with(" position.") || s.ends_with(" positions.")) { return hate(s, me); }
    if s.contains(" draining ") { return drain(s, me); }
    if s.contains(" absorbs ") { return ward(s, me); }
    if s.ends_with("hit points.") || s.ends_with("hit point.") { return heal(s, me); }
    if s.contains(" the damage from ") { return intercept(s, me); }
    if s.contains(", but ") { return avoid(s, me); }
    if s.contains(" relieves ") { return cure(s, me); }
    if let Some(z) = s.strip_prefix("You have entered ") { return Some(Event::Zone(z.trim_end_matches('.'))); }
    if s.starts_with("Reviving in ") { return Some(Event::Released); }
    if let Some(r) = s.strip_prefix("You cannot cast a spell ").or_else(|| s.strip_prefix("You cannot perform an art ")) { return r.strip_prefix("when ").or_else(|| r.strip_prefix("while "))?.strip_suffix('!').map(Event::Refused); }
    if let Some(w) = s.strip_prefix("You have killed ") { return Some(Event::Kill { by: me, who: w.strip_suffix('.')? }); }
    if let Some((by, w)) = s.split_once(" has killed ") { return Some(Event::Kill { by, who: who(w.strip_suffix('.')?, me) }); }
    // A death without a killer: damage over time, falling, or nobody saw it. Often, not always, a line that names one comes with it.
    if let Some(w) = s.strip_prefix("Alas, ") { let i = w.find(" has died").or_else(|| w.find(" have died"))?; return Some(Event::Kill { by: NOBODY, who: who(&w[..i], me) }); }
    if s.contains(" loot") || s.contains(" win") {
        let (_, w) = s.strip_suffix('.').and_then(|w| w.rsplit_once(" from the "))?; let (what, who) = w.split_once(" of ")?;
        return (what == "corpse" || what.ends_with(" Chest")).then_some(Event::Looted(who));
    }
    if matches!(s, "You have left the group." | "The group has disbanded.") { return Some(Event::Alone); }
    if let Some(n) = s.strip_prefix("You form a group with ") { return Some(Event::Joined(n.trim_end_matches('.'))); }
    if let Some(n) = s.strip_suffix(" has joined the group.") { return Some(Event::Joined(n)); }
    if let Some(n) = s.strip_suffix(" has left the group.").or_else(|| s.strip_suffix(" left the group.")) { return Some(Event::Left(n)); }
    if let Some((name, r)) = s.strip_prefix("Guildmate: ").and_then(|r| r.split_once(" has logged in ( ")) {
        return Some(Event::Class { name, class: r.split(' ').nth(1)? });
    }
    None
}
