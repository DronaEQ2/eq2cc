//! The spell table built by tools/make_spell_table.py.
use crate::learn::Rules;
use std::{collections::HashMap, sync::Arc};

#[derive(Debug, Clone)]
pub struct Spell { pub icon: i32, pub backdrop: i32, pub duration: f32, pub recast: f32, pub classes: Vec<String>,
    /// Whom a helpful spell is cast on: s for oneself, o for one person, g for the group, r for the raid. None if it helps nobody.
    pub helps: Option<char> }

/// The table, and what has been learned about abilities. Cheap to copy.
#[derive(Debug, Default, Clone)]
pub struct Spells { table: Arc<HashMap<String, Spell>>, pub rules: Arc<Rules> }

/// "Gut XIII" -> "Gut". Only a roman numeral after a space is a rank.
pub fn without_rank(s: &str) -> &str {
    match s.rsplit_once(' ') { Some((a, r)) if !r.is_empty() && r.bytes().all(|c| b"IVXL".contains(&c)) => a, _ => s }
}

impl Spells {
    pub fn load(tsv: &str) -> Self {
        Spells { rules: Arc::default(), table: Arc::new(tsv.lines().filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            let [name, icon, back, dur, recast, classes, ref more @ ..] = f[..] else { return None };
            Some((name.to_string(), Spell { icon: icon.parse().ok()?, backdrop: back.parse().ok()?, duration: dur.parse::<f32>().ok()? / 10.0, recast: recast.parse().ok()?,
                classes: classes.split(',').filter(|c| !c.is_empty()).map(String::from).collect(), helps: more.first().and_then(|h| h.chars().next()) }))
        }).collect()) }
    }
    pub fn with(&self, rules: Arc<Rules>) -> Self { Spells { table: self.table.clone(), rules } }
    pub fn get(&self, ability: &str) -> Option<&Spell> { self.table.get(ability).or_else(|| self.table.get(without_rank(ability))) }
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
