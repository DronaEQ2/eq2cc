//! The spell table built by tools/make_spell_table.py.
use crate::{buffs::{LASTS, RARE}, debuffs::named, learn::Rules};
use std::{collections::HashMap, sync::{Arc, OnceLock}};

#[derive(Debug, Clone)]
pub struct Spell { pub icon: i32, pub backdrop: i32, pub duration: f32, pub recast: f32, pub classes: Vec<String>,
    /// Whom a helpful spell is cast on: s for oneself, o for one person, g for the group, r for the raid. None if it helps nobody.
    pub helps: Option<char>,
    /// What it does to an enemy, if it weakens it. Its own times: a name can be of two spells.
    pub weakens: Option<Weakens> }
/// `does`: in plain words, from the game's own text. How long it lasts, until it can be cast again, and the seconds from tick to tick, 0 if it has none.
#[derive(Debug, Clone, PartialEq)]
pub struct Weakens { pub does: String, pub secs: f32, pub again: f32, pub beat: f32 }

/// The table, and what has been learned about abilities. Cheap to copy.
#[derive(Debug, Default, Clone)]
pub struct Spells { table: Arc<HashMap<String, Spell>>, /** Companions that are called for a while, by the small letters they have in the log. */ pets: Arc<HashMap<String, String>>, pub rules: Arc<Rules> }

/// "Gut XIII" -> "Gut". Only a roman numeral after a space is a rank.
pub fn without_rank(s: &str) -> &str {
    match s.rsplit_once(' ') { Some((a, r)) if !r.is_empty() && r.bytes().all(|c| b"IVXL".contains(&c)) => a, _ => s }
}

impl Spells {
    /// Short buffs of each class that are not among those `seen`. Either nobody cast them, or the game does not write them.
    pub fn unseen(&self, seen: &std::collections::HashSet<&str>) -> std::collections::BTreeMap<String, Vec<String>> {
        let mut by = std::collections::BTreeMap::<String, Vec<String>>::new();
        // What nearly every class has says nothing about one of them.
        for (n, s) in self.table.iter() { if s.weakens.is_none() && matches!(s.helps, Some('s' | 'g' | 'o')) && (5.0..=60.0).contains(&s.duration) && s.recast >= 30.0 && s.classes.len() <= 6 && !seen.contains(n.as_str()) { for c in &s.classes { by.entry(c.clone()).or_default().push(n.clone()); } } }
        for v in by.values_mut() { v.sort(); } by
    }
    pub fn load(tsv: &str) -> Self {
        let table: HashMap<String, Spell> = tsv.lines().filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            let [name, icon, back, dur, recast, classes, ref more @ ..] = f[..] else { return None };
            Some((name.to_string(), Spell { icon: icon.parse().ok()?, backdrop: back.parse().ok()?, duration: dur.parse::<f32>().ok()? / 10.0, recast: recast.parse().ok()?,
                classes: classes.split(',').filter(|c| !c.is_empty()).map(String::from).collect(), helps: more.first().and_then(|h| h.chars().next()),
                weakens: if let [_, does, secs, again, beat] = more { Some(Weakens { does: does.to_string(), secs: secs.parse().ok()?, again: again.parse().ok()?, beat: beat.trim().parse().ok()? }) } else { None } }))
        }).collect();
        // One that lasts longer than it takes to call another one is always there.
        let pets = table.iter().filter(|(_, s)| s.weakens.is_none() && matches!(s.helps, None | Some('s')) && LASTS.contains(&s.duration) && s.recast >= RARE && s.recast > s.duration).map(|(n, _)| (n.to_lowercase(), n.clone())).collect();
        Spells { rules: Arc::default(), table: Arc::new(table), pets: Arc::new(pets) }
    }
    /// The table that belongs to this version.
    pub fn built_in() -> &'static Spells { static ALL: OnceLock<Spells> = OnceLock::new(); ALL.get_or_init(|| Spells::load(include_str!("../../../data/spells.tsv"))) }
    /// The spell with its own name in the table, if it weakens an enemy.
    pub fn weakening(&self, ability: &str) -> Option<(&str, &Weakens)> { named(&self.table, ability).and_then(|(n, s)| Some((n, s.weakens.as_ref()?))) }
    pub fn with(&self, rules: Arc<Rules>) -> Self { Spells { table: self.table.clone(), pets: self.pets.clone(), rules } }
    pub fn get(&self, ability: &str) -> Option<&Spell> { self.table.get(ability).or_else(|| self.table.get(without_rank(ability))) }
    pub fn pets(&self) -> impl Iterator<Item = (&str, &str, &Spell)> { self.pets.iter().filter_map(|(c, n)| Some((c.as_str(), n.as_str(), self.table.get(n)?))) }
    pub fn all(&self) -> impl Iterator<Item = (&String, &Spell)> { self.table.iter() }
    pub fn len(&self) -> usize { self.table.len() }
    pub fn is_empty(&self) -> bool { self.table.is_empty() }

    /// The class whose own spells were used most. Only spells owned by one or two classes count, and two different ones are needed.
    pub fn class_of<'a>(&self, abilities: impl Iterator<Item = &'a str>) -> Option<String> {
        let mut votes: HashMap<&str, usize> = HashMap::new();
        for a in abilities {
            if let Some(s) = self.get(a) { if s.classes.len() <= 2 { for c in &s.classes { *votes.entry(c).or_default() += 1; } } }
        }
        let mut v: Vec<_> = votes.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        match v[..] { [(c, n), (_, m), ..] if n >= 2 && n > m => Some(c.into()), [(c, n)] if n >= 2 => Some(c.into()), _ => None }
    }
}
