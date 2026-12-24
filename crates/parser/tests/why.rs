//! Reasons for a wipe, from small made-up fights. Each rule has one that must be found and one that must not be claimed.
use eq2_parser::{fight::{keep, same_place, Fight}, parse_line, why::{report, Reason, Report}, Event, Outcome, Spells, Tracker};

type Lines = Vec<(i64, String)>;
fn fight(mut l: Lines) -> Fight {
    l.sort_by_key(|x| x.0); let mut t = Tracker::new("Hero"); let mut all = vec![];
    for (at, s) in &l { if let Some(f) = t.feed(1000 + at, s) { keep(&mut all, f) } } if let Some(f) = t.tick(9_999_999) { keep(&mut all, f) }
    assert_eq!(all.len(), 1, "one fight"); all.remove(0)
}
/// Both of us hit Grak every second for `n` seconds.
fn base(n: i64) -> Lines { (0..n).flat_map(|t| [(t, "YOU hit Grak for 100 crushing damage.".into()), (t, "Healer hits Grak for 100 crushing damage.".into()), (t, "Healer's Mend heals YOU for 5 hit points.".into())]).collect() }
fn won(mut l: Lines, at: i64) -> Fight { l.push((at, "You have killed Grak.".into())); let f = fight(l); assert_eq!(f.outcome(), Outcome::Kill); f }
fn lost(mut l: Lines, at: i64) -> Fight { l.push((at, "Grak hits YOU for 50 crushing damage.".into())); l.push((at, "Grak has killed you.".into())); let f = fight(l); assert_eq!(f.outcome(), Outcome::Wipe); f }
fn says(t: i64, id: i64, who: &str, what: &str) -> (i64, String) { (t, format!("\\aNPC {id} {who}:{who}\\/a says, \"{what}\"")) }
fn ask(f: &Fight, kills: &[Fight]) -> Report { report(f, kills, &Spells::default()) }

#[test] fn what_enemies_say_is_read_with_their_number() {
    assert_eq!(parse_line(r#"\aNPC 5595 a rat:a rat\/a says, "Hello.""#, "Hero"), Some(Event::Say { id: 5595, who: "a rat", text: r#"says, "Hello.""# }));
}
#[test] fn giving_up_is_noticed_and_nothing_else_people_write_is() {
    let you = |s: &str| parse_line(&format!("You say to the group, \"{s}\""), "Hero") == Some(Event::GaveUp);
    let they = |s: &str| parse_line(&format!("\\aPC 7 Tank:Tank\\/a says to the group, \"{s}\""), "Hero") == Some(Event::GaveUp);
    for s in ["wipe pls", "wipe", "ok wipe it", "Wiping!"] { assert_eq!((you(s), they(s)), (true, true), "{s}"); }
    for s in ["wipe?", "dont wipe", "don't wipe now", "if we wipe", "we almost wiped", "that was a wipe", "swipe left", "you can go and wipe the floor with this one", "pull"] { assert_eq!((you(s), they(s)), (false, false), "{s}"); }
    assert_eq!(parse_line(r#"\aPC 7 Tank:Tank\/a says to the guild, "wipe""#, "Hero"), None, "only our group");
}

/// Two rats every 20 seconds. Each dies `life` seconds after it came, if the fight lasts that long.
fn rats(n: i64, life: i64) -> Lines {
    let mut l = base(n); let mut id = 0;
    for t in (5..n).step_by(20) { for _ in 0..2 { id += 1; l.push((t, format!("\\aNPC {id} a rat:a rat\\/a squeaks."))); l.push((t, "YOU hit a rat for 1 crushing damage.".into())); if t + life < n { l.push((t + life, "You have killed a rat.".into())); } } } l
}
#[test] fn adds_that_pile_up() {
    let (w, k) = (lost(rats(200, 90), 200), won(rats(150, 10), 150)); let r = ask(&w, &[k]);
    let [Reason::Adds { name, wave, life, life_kill, alive, alive_kill, .. }] = &r.reasons[..] else { panic!("{:?}", r.reasons) };
    assert_eq!((name.as_str(), *wave, *life, *life_kill, *alive_kill), ("a rat", Some((2, 20)), 90, 10, 2)); assert_eq!(*alive, 10);
    let c = r.chart.unwrap(); assert_eq!((c.this.len(), c.kill.len(), c.this[5], c.this[30]), (201, 150, 2, 4));
}
#[test] fn adds_killed_as_fast_as_in_the_kill_are_no_reason() { let r = ask(&lost(rats(200, 12), 200), &[won(rats(150, 10), 150)]); assert!(r.reasons.is_empty() && r.chart.is_none(), "{:?}", r.reasons); }
#[test] fn adds_without_numbers_that_add_up_are_not_counted() {
    // In this kill half of the rats never died, so who is alive cannot be told.
    let mut k = rats(150, 10); let mut n = 0; k.retain(|x| { n += usize::from(x.1.contains("killed a rat")); !x.1.contains("killed a rat") || n % 2 == 0 });
    assert!(ask(&lost(rats(200, 90), 200), &[won(k, 150)]).reasons.is_empty());
}

/// Grak hits somebody every second, as in any real fight. Without that the one hit that ends a lost fight looks like an attack no kill has.
fn hit_back(n: i64) -> Lines { let mut l = base(n); l.extend((0..n).map(|t| (t, "Grak hits YOU for 10 crushing damage.".to_string()))); l }
/// Four imps every `every` seconds. They are hardly ever hit and never die.
fn imps(n: i64, every: i64) -> Lines { let mut l = hit_back(n); let mut id = 0; for t in (5..n).step_by(every as usize) { for _ in 0..4 { id += 1; l.push((t, format!("\\aNPC {id} an imp:an imp\\/a squeaks."))); } l.push((t, "YOU hit an imp for 1 crushing damage.".into())); } l }
#[test] fn adds_that_come_and_do_not_die_in_kills_either() {
    let r = ask(&lost(imps(200, 30), 200), &[won(imps(50, 30), 50), won(imps(20, 30), 20)]);
    let [Reason::Crowd { kinds, most_kill }] = &r.reasons[..] else { panic!("{:?}", r.reasons) }; assert_eq!((&kinds[..], *most_kill), (&[("an imp".to_string(), 28, 0)][..], 8));
    let c = r.chart.unwrap(); assert_eq!((c.name, c.this[199], c.kill.len(), c.kill[40]), (None, 28, 50, 8), "beside the kill with the most of them");
}
#[test] fn as_many_adds_as_in_a_kill_are_no_reason() { let r = ask(&lost(imps(100, 30), 100), &[won(imps(100, 30), 100), won(imps(20, 30), 20)]); assert!(r.reasons.is_empty() && r.chart.is_none(), "{:?}", r.reasons); }

fn weaker(l: Lines, to: i64) -> Lines { l.into_iter().map(|(t, s)| (t, s.replace("for 100 ", &format!("for {to} ")))).collect() }
#[test] fn much_less_damage_at_the_start_than_in_every_kill() {
    let kills = [won(hit_back(60), 60), won(weaker(hit_back(60), 80), 60), won(weaker(hit_back(20), 200), 20)];
    let r = ask(&lost(weaker(hit_back(100), 50), 100), &kills); let [Reason::Slow { secs, dps, kills: (a, b) }] = &r.reasons[..] else { panic!("{:?}", r.reasons) };
    assert_eq!(*secs, 30); assert!((dps / a - 50.0 / 80.0).abs() < 0.01 && b > a, "{dps} {a} {b}");
    assert!(ask(&lost(weaker(hit_back(100), 70), 100), &kills).reasons.is_empty(), "a kill was nearly as slow"); assert!(ask(&lost(weaker(hit_back(100), 50), 100), &kills[..2]).reasons.is_empty(), "two kills are too few");
}
#[test] fn less_damage_because_somebody_died_at_once_is_not_called_slow() {
    let mut l = weaker(hit_back(100), 50); l.push((10, "Grak has killed Healer.".into())); let kills = [won(hit_back(60), 60), won(hit_back(70), 70), won(hit_back(80), 80)]; assert!(ask(&lost(l, 100), &kills).reasons.is_empty());
}

/// Grak drains the power of both of us from second 20 to 80. Healer's cure frees Healer every 10 seconds, and me only if `all`.
fn drained(n: i64, all: bool) -> Lines {
    let mut l = base(n); for t in 20..80.min(n) { for who in ["YOU", "Healer"] { l.push((t, format!("Grak's Mind Rot zaps {who} draining 5M points of power."))); } }
    for t in (25..80.min(n)).step_by(10) { l.push((t, "Healer's Wash relieves Mind Rot from Healer.".into())); if all { l.push((t, "Healer's Wash relieves Mind Rot from YOU.".into())); } } l
}
#[test] fn cures_that_free_the_others_and_not_you() {
    let r = ask(&lost(drained(100, false), 100), &[won(drained(90, true), 90)]); let [Reason::Passed { name, who }] = &r.reasons[..] else { panic!("{:?}", r.reasons) };
    assert_eq!((name.as_str(), who.len(), who[0].who.as_str(), who[0].times, who[0].from, who[0].to), ("Mind Rot", 1, "Hero", 6, 25, 75));
    assert!(ask(&lost(drained(100, true), 100), &[won(drained(90, true), 90)]).reasons.is_empty(), "both were freed"); assert!(ask(&lost(drained(100, false), 100), &[won(drained(90, false), 90)]).reasons.is_empty(), "the same in the kill");
    let mut l = drained(100, false); l.retain(|x| !x.1.contains("zaps YOU")); assert!(ask(&lost(l, 100), &[]).reasons.is_empty(), "nothing shows that you had it");
}
#[test] fn the_game_does_not_let_you_cast() {
    let stunned = |n: i64, times: i64| { let mut l = base(n); for i in 0..times { l.push((40 + i, "You cannot cast a spell when stunned!".into())); } l };
    let r = ask(&lost(stunned(100, 4), 100), &[won(stunned(90, 1), 90)]); let [Reason::Refused { why, times, from, to }] = &r.reasons[..] else { panic!("{:?}", r.reasons) }; assert_eq!((why.as_str(), *times, *from, *to), ("stunned", 4, 40, 43));
    assert!(ask(&lost(stunned(100, 2), 100), &[]).reasons.is_empty() && ask(&lost(stunned(100, 4), 100), &[won(stunned(90, 4), 90)]).reasons.is_empty());
    assert_eq!(parse_line("You cannot perform an art while feared!", "Hero"), Some(Event::Refused("feared")));
}

/// Grak calls a curse every 30 seconds. It is cured 4 seconds later, except when `miss` says no.
fn cursed(n: i64, miss: &[i64]) -> Lines {
    let mut l = base(n); for t in (10..n - 12).step_by(30) { l.push(says(t, 1, "Grak", "Be cursed.")); if !miss.contains(&t) { l.push((t + 4, "Healer's Cure Curse relieves Doom from YOU.".into())); } } l
}
#[test] fn a_missed_curse_and_the_death_after_it() {
    let mut l = cursed(200, &[100]); l.push((110, "Grak hits Healer for 50 crushing damage.".into())); l.push((110, "Grak has killed Healer.".into()));
    let r = ask(&lost(l, 200), &[won(cursed(150, &[]), 150)]);
    let [Reason::Curse { name, missed, of }] = &r.reasons[..] else { panic!("{:?}", r.reasons) };
    assert_eq!((name.as_str(), *of, missed.len(), missed[0].at, missed[0].died, missed[0].who.as_deref()), ("Doom", 6, 1, 100, Some(110), Some("Healer")));
    assert_eq!(r.rows.iter().map(|x| (x.at, x.who.as_str(), x.curse)).collect::<Vec<_>>(), [(110, "Healer", Some(100)), (200, "Hero", None)]);
}
#[test] fn curses_that_were_all_cured_are_no_reason() { assert!(ask(&lost(cursed(200, &[]), 200), &[won(cursed(150, &[]), 150)]).reasons.is_empty()); }
#[test] fn something_said_at_other_times_too_is_not_the_call_of_the_curse() {
    let mut l = cursed(200, &[]); for t in [25, 55, 85, 115, 145, 175] { l.push(says(t, 1, "Grak", "Ha!")); }
    assert!(ask(&lost(l, 200), &[won(cursed(150, &[]), 150)]).reasons.is_empty());
}

/// The boss is shielded for `on` of every 40 seconds.
fn shielded(n: i64, on: i64, dim: bool) -> Lines {
    let mut l: Lines = base(n).into_iter().map(|(t, s)| if dim && t % 40 >= 5 && t % 40 < 5 + on { (t, s.replace("for 100 ", "for 10 ")) } else { (t, s) }).collect();
    for t in (0..n).step_by(40) { l.push(says(t + 5, 1, "Grak", "Shield me.")); if t + 5 + on < n { l.push(says(t + 5 + on, 1, "Grak", "It breaks!")); } } l
}
#[test] fn a_shield_that_was_on_for_longer() {
    let r = ask(&lost(shielded(200, 28, true), 200), &[won(shielded(160, 14, true), 160)]);
    let [Reason::Shield { on, off, left, share, kills }] = &r.reasons[..] else { panic!("{:?}", r.reasons) };
    assert_eq!((on.as_str(), off.as_str()), ("Shield me.", "It breaks!")); assert!((left - 0.1).abs() < 0.01 && *share > 0.6 && kills[0] < 0.4, "{left} {share} {kills:?}");
}
#[test] fn words_alone_are_no_shield() { assert!(ask(&lost(shielded(200, 28, false), 200), &[won(shielded(160, 14, false), 160)]).reasons.is_empty()); }
#[test] fn a_shield_seen_in_one_fight_only_is_not_claimed() { assert!(ask(&lost(shielded(200, 28, true), 200), &[won(shielded(160, 14, false), 160)]).reasons.is_empty()); }
#[test] fn a_shield_as_long_as_in_the_kill_is_no_reason() { assert!(ask(&lost(shielded(200, 14, true), 200), &[won(shielded(160, 14, true), 160)]).reasons.is_empty()); }

#[test] fn an_attack_that_never_lands_in_a_kill() {
    let blast = |n: i64, hits: i64| { let mut l = base(n); l.extend((0..n).map(|t| (t, "Grak hits Healer for 10 crushing damage.".to_string()))); for i in 0..hits { l.push((n - 5 + i, "Grak's Blast hits YOU for 5000 heat damage.".into())); } l };
    let (w, a, b) = (lost(blast(60, 2), 60), won(blast(60, 0), 60), won(blast(80, 0), 80));
    let r = ask(&w, &[a.clone(), b]); let [Reason::Attack { name, hits, hits_kill, deaths, .. }] = &r.reasons[..] else { panic!("{:?}", r.reasons) };
    assert_eq!((name.as_str(), *hits, *hits_kill, *deaths), ("Blast", 2, 0, 1));
    assert!(ask(&w, &[a.clone()]).reasons.is_empty(), "one kill is too few to say never"); assert!(ask(&w, &[a, won(blast(60, 2), 60)]).reasons.is_empty(), "it lands in a kill too");
}
#[test] fn an_attack_that_only_comes_once_the_fight_is_lost_is_no_reason() {
    // Healer dies of something ordinary, is brought back, and only then the huge one lands.
    let end = || { let mut l = base(60); l.extend((0..60).map(|t| (t, "Grak hits Healer for 10 crushing damage.".to_string()))); l.push((40, "Grak has killed Healer.".into())); l.push((55, "Grak's Coil hits Healer for 9000T magic damage.".into())); l.push((55, "Grak has killed Healer.".into())); l };
    let kill = |n: i64| { let mut l = base(n); l.extend((0..n).map(|t| (t, "Grak hits Healer for 10 crushing damage.".to_string()))); won(l, n) };
    let r = ask(&lost(end(), 60), &[kill(60), kill(80)]); assert!(r.reasons.is_empty(), "{:?}", r.reasons); assert_eq!(r.rows.len(), 3);
}
#[test] fn deaths_after_giving_up_are_marked() {
    let mut l = base(100); l.push((50, "Grak has killed Healer.".into())); l.push((80, r#"You say to the group, "wipe pls""#.into()));
    let r = ask(&lost(l, 100), &[]); assert_eq!((r.gave_up, r.rows.iter().map(|x| (x.at, x.late)).collect::<Vec<_>>()), (Some(80), vec![(50, false), (100, true)]));
}
#[test] fn numbered_copies_of_a_zone_are_one_place() { assert!(same_place("Pit [Heroic]", "Pit [Heroic] 2") && same_place("Pit 3", "Pit")); assert!(!same_place("Pit [Heroic]", "Pit [Solo]")); }
#[test] fn a_zone_adds_up_without_the_time_between() {
    let mut t = Tracker::new("Hero"); let mut all = vec![]; for at in (0..=10).chain(100..=120) { if let Some(f) = t.feed(at, "YOU hit Grak for 10 crushing damage.") { all.push(f) } } all.extend(t.tick(999));
    let v = Fight::whole("Pit", all).unwrap().view(&Spells::default(), false); assert_eq!((v.title.as_str(), v.secs, v.players[0].damage, v.outcome), ("Pit", 30, 320.0, Outcome::Ended));
}
#[test] fn a_saved_fight_still_knows_its_reasons() {
    let (w, k) = (lost(rats(200, 90), 200), won(rats(150, 10), 150)); let again = |f: &Fight| serde_json::from_str::<Fight>(&serde_json::to_string(f).unwrap()).unwrap();
    assert_eq!(serde_json::to_string(&ask(&w, &[k.clone()])).unwrap(), serde_json::to_string(&ask(&again(&w), &[again(&k)])).unwrap());
}
