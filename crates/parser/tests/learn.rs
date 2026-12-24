//! What the meter teaches itself, and that it notices when a patch changes the game. All days, people and spells are made up.
use eq2_parser::{fight::Fight, learn::Book, *};
const DAY: i64 = 86_400; const D0: i64 = 1_797_811_200;
fn hit(a: &str) -> String { format!("YOUR {a} hits Grak for 10 heat damage.") }
fn two(a: &str) -> String { format!("YOUR {a} multi attacks Grak for 10 heat damage.") }
/// One fight on a day, from lines and when they came. The enemy goes on for a while, so that nothing is cut short.
fn fight(day: i64, at: i64, mut l: Vec<(i64, String)>) -> Fight {
    let end = l.iter().map(|x| x.0).max().unwrap() + 12; l.extend((0..=end / 4).map(|i| (i * 4, "YOU hit Grak for 1 crushing damage.".to_string()))); l.sort_by_key(|x| x.0);
    let mut t = Tracker::new("Hero"); for (s, x) in &l { assert!(t.feed(D0 + day * DAY + at + s, x).is_none()); } t.tick(D0 + (day + 9) * DAY).unwrap()
}
/// `n` casts of each, `of` ten of them doubled.
fn casts(n: i64, all: &[(&str, i64)]) -> Vec<(i64, String)> {
    (0..n).flat_map(|i| all.iter().flat_map(move |&(a, of)| if (i * 7 + 3) % 10 < of { vec![(i * 9, two(a)), (i * 9, hit(a))] } else { vec![(i * 9, hit(a))] })).collect()
}
fn ticks(from: i64, secs: i64, every: i64, a: &str, double: bool) -> Vec<(i64, String)> { (0..=secs / every).flat_map(|i| if double { vec![(from + i * every, two(a)), (from + i * every, hit(a))] } else { vec![(from + i * every, hit(a))] }).collect() }
fn book(f: &[Fight]) -> Book { let mut b = Book::default(); f.iter().for_each(|x| b.add(x)); b }
fn row(b: &Book, f: &Fight, a: &str) -> AbilityRow { let s = Spells::default(); f.breakdown("Hero", &s.with(b.rules(f.start, &s))).damage_out.into_iter().find(|r| r.name == a).unwrap() }

#[test] fn seen_once_it_is_known_and_0_is_not_a_dash() {
    let (a, b, c) = (fight(0, 0, casts(3, &[("New Spell", 0), ("Plain Thing", 0)])), fight(3, 0, casts(9, &[("New Spell", 5), ("Other", 5), ("Third", 5)])), fight(4, 0, casts(3, &[("New Spell", 0)])));
    let none = book(&[a.clone()]); assert_eq!(row(&none, &a, "New Spell").adc, None, "nobody can know yet");
    let k = book(&[a.clone(), b, c.clone()]); assert_eq!(row(&k, &c, "New Spell").adc, Some(0.0)); assert_eq!(row(&k, &a, "New Spell").adc, Some(0.0), "older fights profit too"); assert_eq!(row(&k, &a, "Plain Thing").adc, None);
}
#[test] fn a_patch_takes_the_double_away_and_gives_it_to_another() {
    let rest = [("One", 6), ("Two", 6), ("Three", 6)]; let day = |d: i64, lost: i64, won: i64| fight(d, 0, casts(30, &[&rest[..], &[("Lost", lost), ("Won", won)]].concat()));
    let all: Vec<Fight> = (0..14).map(|d| if d < 10 { day(d, 6, 0) } else { day(d, 0, 6) }).collect(); let b = book(&all); let last = |a| row(&b, &all[13], a).adc; let first = |a| row(&b, &all[0], a).adc;
    assert_eq!((first("Lost").is_some(), first("Won")), (true, None), "before the patch, by the rules of that time"); assert_eq!((last("Lost"), last("Won").is_some()), (None, true));
    assert_eq!(row(&b, &all[10], "Lost").adc, None, "from the first day on");
}
#[test] fn what_hardly_ever_doubles_does_not_pull_the_total_down() {
    let f = fight(0, 0, casts(100, &[("One", 10), ("Two", 10), ("Three", 10)]).into_iter().chain(casts(100, &[("Some Part", 0)])).chain([(4, two("Some Part")), (4, hit("Some Part"))]).collect());
    let b = book(&[f.clone()]); let s = Spells::default(); let t = f.breakdown("Hero", &s.with(b.rules(f.start, &s))).totals; assert_eq!((t.adc, t.uses), (Some(100.0), 300));
}
/// A shadowknight's: three always double, most others in 3 of 10. Next to the sum of all, those once looked like exceptions and were left out.
#[test] fn a_few_that_always_double_do_not_hide_the_rest() {
    let most = ["A", "B", "C", "D", "E", "F", "G"]; let mut v: Vec<(&str, i64)> = most.iter().map(|a| (*a, 3)).collect(); v.extend([("X", 10), ("Y", 10), ("Z", 10)]);
    let mut l = casts(40, &v); l.extend((0..200).map(|i| (i, hit("X"))).chain((0..200).map(|i| (i, two("X"))))); let f = fight(0, 0, l); let b = book(&[f.clone()]);
    for a in most { assert_eq!(row(&b, &f, a).adc, Some(30.0), "{a}"); } assert_eq!(row(&b, &f, "X").adc, Some(100.0));
}
#[test] fn how_long_a_spell_works_is_learned_and_learned_again() {
    // 24 seconds, every 4. From day 10 on it is 12 seconds. Cast again as soon as it is over, with a break now and then.
    let day = |d: i64, secs: i64| fight(d, 0, (0..20).flat_map(|i| ticks(i * (secs + 8), secs, 4, "Slow Burn", i % 3 > 0)).chain(casts(20, &[("One", 6), ("Two", 6), ("Three", 6)])).collect());
    let all: Vec<Fight> = (0..14).map(|d| day(d, if d < 10 { 24 } else { 12 })).collect(); let b = book(&all); let see = |d: usize| { let t = row(&b, &all[d], "Slow Burn").ticks.unwrap(); (t.casts, t.full, t.ticks) };
    assert_eq!(see(0), (20, 7, 140)); assert_eq!(see(9), (20, 7, 140)); assert_eq!(see(10), (20, 4, 80), "the first evening after the patch"); assert_eq!(see(13), (20, 4, 80));
    // ADC counts casts, not ticks.
    let r = row(&b, &all[0], "Slow Burn"); assert_eq!((r.doubled, r.uses), (13, 20));
}
#[test] fn those_who_die_fast_do_not_make_a_spell_look_short() {
    let mut l = vec![]; for i in 0..60 { l.extend(ticks(i * 10, 4, 2, "Slow Burn", true)); l.push((i * 10 + 4, "You have killed Grak.".into())); } for i in 0..12 { l.extend(ticks(700 + i * 30, 20, 2, "Slow Burn", true)); }
    let f = fight(0, 0, l); assert_eq!(row(&book(&[f.clone()]), &f, "Slow Burn").ticks.unwrap().full, 11);
}
#[test] fn the_games_own_words_give_way_to_what_is_seen() {
    let say = |secs| fight(0, 0, (0..20).flat_map(|i| ticks(i * (secs + 8), secs, 2, "Immolation", i % 2 > 0)).collect()); let f = say(8); assert_eq!(row(&Book::default(), &f, "Immolation").ticks.unwrap().full, 5);
    let f = say(16); let none = row(&Book::default(), &f, "Immolation").ticks.unwrap(); assert_eq!((none.full, none.casts), (5, 40), "by the words alone every cast is two"); let t = row(&book(&[f.clone()]), &f, "Immolation").ticks.unwrap(); assert_eq!((t.full, t.casts), (9, 20));
}
#[test] fn a_direct_attack_that_changed_shows_a_dash() {
    // Gut lands once per cast, twice if doubled. After the patch it always lands three times.
    let day = |d: i64, n: i64| fight(d, 0, casts(30, &[("One", 6), ("Two", 6), ("Three", 6)]).into_iter().chain((0..60).flat_map(|i| (0..if n == 1 && (i * 7 + 3) % 10 < 6 { 2 } else { n }).map(move |_| (i * 4, hit("Gut"))))).collect());
    let all: Vec<Fight> = (0..6).map(|d| day(d, if d < 3 { 1 } else { 3 })).collect(); let b = book(&all); assert_eq!(row(&b, &all[0], "Gut").adc, Some(60.0)); assert_eq!(row(&b, &all[5], "Gut").adc, None);
}
#[test] fn heals_whose_ticks_come_differently_show_none() {
    let day = |d: i64, every: i64| fight(d, 0, (0..60).map(|i| (i * every, "YOUR Torpor heals Bobby for 10 hit points.".to_string())).collect()); let see = |f: &Fight| { let s = Spells::default(); f.breakdown("Hero", &s.with(book(&[f.clone()]).rules(f.start, &s))).heal_out.into_iter().find(|r| r.name == "Torpor").unwrap().ticks };
    assert!(see(&day(0, 2)).is_some()); assert_eq!(see(&day(0, 6)), None);
}
#[test] fn fights_a_month_away_do_not_count() {
    let (a, z) = (fight(0, 0, casts(30, &[("One", 6), ("Two", 6), ("Three", 6)])), fight(45, 0, casts(3, &[("One", 0)]))); assert_eq!(row(&book(&[a, z.clone()]), &z, "One").adc, None);
}
#[test] fn what_was_seen_is_saved_with_the_fight() {
    let f = fight(0, 0, casts(9, &[("One", 6), ("Two", 6), ("Three", 6)])); let g: Fight = serde_json::from_str(&serde_json::to_string(&f).unwrap()).unwrap(); assert_eq!(format!("{:?}", row(&book(&[f.clone()]), &f, "One")), format!("{:?}", row(&book(&[g.clone()]), &g, "One")));
    // A fight saved before 0.11 has only the numbers. They are shown as they are.
    let old = serde_json::to_string(&f).unwrap(); let i = old.find("\"seen\":[[").unwrap(); let j = i + old[i..].find("]]").unwrap() + 2; let old: Fight = serde_json::from_str(&format!("{}\"uses\":7,\"doubled\":3{}", &old[..i], &old[j..])).unwrap();
    assert_eq!(old.breakdown("Hero", &Spells::default()).damage_out.iter().filter(|r| (r.uses, r.doubled) == (7, 3)).count(), 1);
}
