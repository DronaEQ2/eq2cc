//! Fights built from small made-up logs.
use eq2_parser::*;

const TSV: &str = "Gut\t1\t2\t0\t60\tassassin\nStab\t1\t2\t0\t60\tassassin,ranger\nMend\t3\t4\t0\t5\tdefiler\nHex\t3\t4\t0\t5\tdefiler\nClaw\t3\t4\t0\t5\tbeastlord\nBite\t3\t4\t0\t5\tbeastlord\nCure\t1\t1\t0\t0\tdefiler,mystic,fury\n";
/// What the meter would have learned by now. Tests must not lean on what some patch of the game does.
fn known(tsv: &str) -> Spells {
    Spells::load(tsv).with(std::sync::Arc::new(learn::Rules::from_lists("Smoke Bomb\nEarthquake\nTracing Wound\nImpale\nIce Comet\nImmolation\nQuick Strike", "Tracing Wound\t37\t9\nImpale\t25\t7\nElemental Toxicity\t25\t9\nSimple Minds\t13")))
}
/// Lines as (seconds, text). Runs them, then lets the clock run on so the last fight ends.
fn run(lines: &[(i64, &str)]) -> Vec<fight::Fight> {
    let mut t = Tracker::new("Hero"); let mut v: Vec<fight::Fight> = lines.iter().filter_map(|(s, l)| t.feed(1000 + s, l)).collect();
    v.extend(t.tick(9_999_999)); let mut kept = vec![]; for f in v { fight::keep(&mut kept, f) } kept
}
fn view(f: &fight::Fight) -> FightView { f.view(&Spells::load(TSV), false) }
fn who<'a>(v: &'a FightView, n: &str) -> &'a PlayerView { v.players.iter().find(|p| p.name == n).unwrap_or_else(|| panic!("{n} missing from {:?}", v.players.iter().map(|p| &p.name).collect::<Vec<_>>())) }

#[test] fn six_seconds_of_quiet_ends_a_fight() {
    let hit = "YOU hit Grak for 10 crushing damage.";
    assert_eq!(run(&[(0, hit), (6, hit)]).len(), 1); assert_eq!(run(&[(0, hit), (7, hit)]).len(), 2);
}
#[test] fn a_fight_is_not_lost_when_an_unknown_line_ends_it() {
    let mut t = Tracker::new("Hero"); assert!(t.feed(0, "YOU hit Grak for 10 crushing damage.").is_none());
    assert!(t.feed(60, "Hello there.").is_some());
}
#[test] fn zoning_ends_a_fight() {
    let v = run(&[(0, "You have entered Pit A [Heroic]."), (1, "YOU hit Grak for 10 crushing damage."), (3, "You have entered Pit B [Heroic]."), (4, "YOU hit Grak for 10 crushing damage.")]);
    assert_eq!(v.iter().map(|f| f.zone.as_str()).collect::<Vec<_>>(), ["Pit A [Heroic]", "Pit B [Heroic]"]);
}
#[test] fn dps_uses_the_whole_fight() {
    let v = view(&run(&[(0, "YOU hit Grak for 100 crushing damage."), (5, "Tank's Bash hits Grak for 50 crushing damage."), (10, "YOU hit Grak for 100 crushing damage.")])[0]);
    assert_eq!((v.secs, who(&v, "Hero").dps, who(&v, "Tank").dps), (10, 20.0, 5.0));
}
#[test] fn friends_are_found_from_who_helps_whom() {
    // Healer never does damage. Scout only gets hit. Both must be listed.
    let v = view(&run(&[(0, "YOU hit Grak for 10 crushing damage."), (1, "Healer's Mend heals YOU for 5 hit points."), (2, "Grak hits Scout for 7 crushing damage.")])[0]);
    assert_eq!((who(&v, "Healer").damage, who(&v, "Healer").healing, who(&v, "Scout").taken), (0.0, 5.0, 7.0)); assert_eq!(v.players.len(), 3); assert_eq!(v.title, "Grak");
}
#[test] fn friend_known_only_later_still_gets_early_damage() {
    let v = view(&run(&[(0, "Tank hits Grak for 40 crushing damage."), (2, "YOU hit Grak for 10 crushing damage."), (3, "Tank hits Grak for 2 crushing damage.")])[0]);
    assert_eq!(who(&v, "Tank").damage, 42.0);
}
#[test] fn healing_beats_a_stray_hit_between_friends() {
    let v = view(&run(&[(0, "YOUR Gut hits Tank for 1 crushing damage."), (1, "Healer's Mend heals YOU for 5 hit points."), (2, "Healer's Mend heals Tank for 5 hit points."), (3, "YOU hit Grak for 10 crushing damage.")])[0]);
    assert_eq!((v.title.as_str(), who(&v, "Hero").damage), ("Grak", 10.0)); who(&v, "Tank");
}
#[test] fn strangers_nearby_do_not_count() {
    assert!(run(&[(0, "Stranger hits a wolf for 10 crushing damage."), (1, "a wolf hits Stranger for 10 crushing damage.")]).iter().all(|f| view(f).players.iter().all(|p| p.damage == 0.0)));
    let far = [(0, "YOU hit Grak for 10 crushing damage."), (5, "Stranger hits Oozle for 10 crushing damage."), (10, "Stranger hits Oozle for 10 crushing damage."), (15, "Stranger hits Oozle for 10 crushing damage.")];
    let v = view(&run(&far)[0]); assert_eq!((v.secs, v.players.len()), (1, 1));
}
#[test] fn pets_belong_to_their_owner() {
    let v = view(&run(&[(0, "Hero's shadow hits Grak for 10 crushing damage."), (1, "Hero's shadow's mirror image hits Grak for 5 crushing damage."), (2, "Grak hits Hero's shadow for 99 crushing damage.")])[0]);
    assert_eq!((v.players.len(), who(&v, "Hero").damage, who(&v, "Hero").taken), (1, 15.0, 0.0));
}
#[test] fn a_pet_with_its_own_name_is_its_own_person() {
    let v = view(&run(&[(0, "YOU hit Grak for 1 crushing damage."), (1, "Rex hits Grak for 9 crushing damage.")])[0]); assert_eq!((who(&v, "Rex").damage, who(&v, "Hero").damage), (9.0, 1.0));
}
#[test] fn hit_by_the_area_makes_no_player() {
    let f = &run(&[(0, "YOU hit Grak for 10 crushing damage."), (1, "Grak is hit by mirror image for 5 piercing damage."), (2, "Tank's Mend heals YOU for 1 hit points."), (3, "Tank is hit by Fungal Drip for 7 poison damage."), (4, "YOU are hit by Fungal Drip for 8 poison damage.")])[0];
    let v = view(f); assert_eq!(v.players.iter().map(|p| (p.name.as_str(), p.damage, p.taken)).collect::<Vec<_>>(), [("Hero", 10.0, 8.0), ("Tank", 0.0, 7.0)]);
    assert_eq!(f.breakdown("Tank", &Spells::default()).damage_in[0].name, "Fungal Drip");
}
#[test] fn kill_wipe_and_ended() {
    let base = [(0, "YOU hit Grak for 10 crushing damage."), (1, "Grak hits Tank for 10 crushing damage.")];
    let with = |x: &[(i64, &'static str)]| view(&run(&[&base[..], x].concat())[0]).outcome;
    assert_eq!(with(&[(2, "Tank has killed Grak.")]), Outcome::Kill); assert_eq!(with(&[(2, "Grak has killed you.")]), Outcome::Wipe); assert_eq!(with(&[]), Outcome::Ended);
}
#[test] fn a_wipe_of_which_the_log_misses_deaths() {
    // Five of us. The log says of three that they died, and then you go to a revive point.
    let base: Vec<(i64, String)> = ["YOU hit", "Tank hits", "Healer hits", "Scout1 hits", "Bob hits"].iter().map(|w| (0, format!("{w} Grak for 10 crushing damage."))).chain(["YOU", "Tank", "Healer", "Scout1", "Bob"].iter().map(|w| (1, format!("Grak hits {w} for 10 crushing damage.")))).collect();
    let dead = |who: &[&str]| -> Vec<(i64, String)> { who.iter().map(|w| (3, format!("Grak has killed {w}."))).collect() }; let gone = "Reviving in Pit [Heroic] at Old Hall."; let how = |v: &[fight::Fight]| v.iter().map(|f| view(f).outcome).collect::<Vec<_>>();
    let three = ["you", "Scout1", "Bob"]; let hit = |t: i64| say(t, "Grak hits Tank for 10 crushing damage.");
    for t in [5, 20, 200] { assert_eq!(how(&play(&[base.clone(), dead(&three), hit(4), say(t, gone)])), [Outcome::Wipe], "{t}"); }
    // The very line that ends the fight, and one after a fight with something else.
    assert_eq!(how(&play(&[base.clone(), dead(&three), hit(4), say(11, gone), say(12, "Something stirs.")])), [Outcome::Wipe]);
    // Not: nobody went anywhere, or only you died, or somebody else did and not you, or the others fought on, or much later, or in another zone.
    assert_eq!(how(&play(&[base.clone(), dead(&three), hit(4)])), [Outcome::Ended]); assert_eq!(how(&play(&[base.clone(), dead(&["you"]), hit(4), say(20, gone)])), [Outcome::Ended]);
    assert_eq!(how(&play(&[base.clone(), dead(&["Healer", "Scout1", "Bob"]), hit(4), say(20, gone)])), [Outcome::Ended]);
    assert_eq!(how(&play(&[base.clone(), dead(&three), hit(4), say(5, gone), hit(9), hit(14)])), [Outcome::Ended]);
    assert_eq!(how(&play(&[base.clone(), dead(&three), hit(4), say(900, gone)])), [Outcome::Ended]); assert_eq!(how(&play(&[base.clone(), dead(&three), hit(4), say(20, "You have entered Hall."), say(30, gone)])), [Outcome::Ended]);
    // They won after all: its death, or its chest, counts for more.
    assert_eq!(how(&play(&[base.clone(), dead(&three), hit(4), say(5, gone), say(6, "Tank has killed Grak.")])), [Outcome::Kill]);
    assert_eq!(how(&play(&[base.clone(), dead(&three), hit(4), say(20, gone), say(60, "Tank loots \\aITEM 1 -2:Old Helm\\/a from the Exquisite Chest of Grak.")])), [Outcome::Kill]);
}
#[test] fn title_prefers_a_named_mob() {
    let v = view(&run(&[(0, "YOU hit a rat for 1000 crushing damage."), (1, "YOU hit umbral thinker for 900 crushing damage."), (2, "YOU hit Grak the Bold for 5 crushing damage.")])[0]); assert_eq!((v.title.as_str(), v.named), ("Grak the Bold", true));
    let v = view(&run(&[(0, "YOU hit a rat for 1000 crushing damage.")])[0]); assert_eq!((v.title.as_str(), v.named), ("a rat", false));
}
#[test] fn cures_count_but_dispels_do_not() {
    let f = &run(&[(0, "YOU hit Grak for 10 crushing damage."), (1, "Healer's Cure relieves Doom from YOU."), (2, "Healer's Cure Curse relieves Hex from YOU."), (3, "Healer's Mend heals YOU for 1 hit point."), (4, "Healer's Absorb Magic relieves Rage from Grak.")])[0];
    let v = view(f); assert_eq!((who(&v, "Healer").det, who(&v, "Healer").curse), (1, 1)); assert_eq!(f.breakdown("Healer", &Spells::default()).cures.len(), 2);
}
#[test] fn class_comes_from_the_spells_used() {
    let v = view(&run(&[(0, "Guildmate: Scout has logged in ( 135 Mystic / 135 Provisioner )."), (1, "Scout's Claw hits Grak for 10 crushing damage."), (2, "YOU hit Grak for 10 crushing damage."), (3, "Scout's Bite XII hits Grak for 10 crushing damage.")])[0]);
    assert_eq!((who(&v, "Scout").class.as_str(), who(&v, "Hero").class.as_str()), ("beastlord", ""));
}
#[test] fn breakdown_numbers() {
    let f = &run(&[(0, "YOUR Gut hits Grak for a Fabled critical of 30 crushing damage."), (1, "YOUR Gut hits Grak for 10 crushing damage."), (2, "YOUR Gut hits Grak but fails to inflict any damage."), (3, "YOU try to crush Grak with Gut, but Grak resists."), (4, "YOU hit Grak for 60 crushing damage.")])[0];
    let b = f.breakdown("Hero", &Spells::default()); let g = b.damage_out.iter().find(|r| r.name == "Gut").unwrap();
    assert_eq!((g.total, g.pct, g.per_sec, g.hits, g.avoided, g.to_hit, g.avg, g.min, g.max, g.fabled), (40.0, 40.0, 10.0, 3, 1, 75.0, 20.0, 10.0, 30.0, 1)); assert!((g.crit - 33.333).abs() < 0.01);
    assert!(b.damage_out[0].auto);
}
#[test] fn incoming_names_the_attacker() {
    let b = run(&[(0, "Grak's Smash hits YOU for 10 crushing damage."), (1, "a rat hits YOU for 5 slashing damage."), (2, "YOU hit Grak for 1 crushing damage.")])[0].breakdown("Hero", &Spells::default());
    assert_eq!(b.damage_in.iter().map(|r| (r.from.as_deref().unwrap(), r.name.as_str())).collect::<Vec<_>>(), [("Grak", "Smash"), ("a rat", "Auto Attack")]);
}
#[test] fn boss_messages_and_cast_times_are_kept_and_survive_saving() {
    let f = &run(&[(0, "YOU hit Grak for 1 crushing damage."), (2, "\\#00FFFFTAKE COVER!"), (5, "Grak's Smash hits YOU for 10 crushing damage.")])[0];
    let g: fight::Fight = serde_json::from_str(&serde_json::to_string(f).unwrap()).unwrap();
    assert_eq!(g.messages, [(2, "00FFFF".into(), "TAKE COVER!".into())]); assert_eq!(g.casts.values().next().unwrap(), &[5]);
    assert_eq!(serde_json::to_value(view(f)).unwrap(), serde_json::to_value(view(&g)).unwrap());
}
#[test] fn double_casts() {
    let hit = |a: &str, v: &str, t: &str| format!("YOUR {a} {v} {t} for 10 crushing damage.");
    let l = [
        (0, hit("Smoke Bomb", "hits", "Grak")), (0, hit("Smoke Bomb", "hits", "Grak")), (0, hit("Smoke Bomb", "hits", "Grak")), (0, hit("Smoke Bomb", "multi attacks", "Grak")), // one cast: three hits and a double
        (3, hit("Smoke Bomb", "multi attacks", "Grak")), (3, hit("Smoke Bomb", "hits", "Grak")),    // a doubled tick is written double first
        (5, hit("Smoke Bomb", "hits", "Grak")), (5, hit("Smoke Bomb", "hits", "a rat")),             // two targets, neither doubled
        (6, hit("Poke", "hits", "Grak")),
        (7, "YOU multi attack Grak for 10 crushing damage.".into()), (7, "YOUR shadow multi attacks Grak for 10 crushing damage.".into()), // weapon kind, not a double cast
    ];
    let l: Vec<(i64, &str)> = l.iter().map(|(t, s)| (*t, s.as_str())).collect();
    let b = run(&l)[0].breakdown("Hero", &known("")); let row = |n: &str| b.damage_out.iter().find(|r| r.name == n).unwrap();
    assert_eq!((row("Smoke Bomb").hits, row("Smoke Bomb").doubles, row("Smoke Bomb").adc), (8, 2, Some(50.0)));
    for n in ["Poke", "Auto Attack", "shadow"] { assert_eq!((row(n).doubles, row(n).adc), (0, None), "{n}"); }
    assert_eq!((b.totals.hits, b.totals.doubles, b.totals.adc), (11, 2, Some(50.0)));
}

// ---- When a fight starts and ends: docs/FIGHT-RULES.md
fn times(f: &fight::Fight) -> (i64, i64) { (f.start - 1000, f.last - 1000) }
const ME: &str = "YOU hit Grak for 10 crushing damage.";
#[test] fn heals_and_wards_neither_start_nor_lengthen_a_fight() {
    let f = run(&[(0, "Healer's Mend heals YOU for 5 hit points."), (3, ME), (5, ME), (9, "Healer's Mend heals YOU for 5 hit points."), (10, "YOUR Shell absorbs 342 points of damage from being done to YOURSELF.")]); assert_eq!(times(&f[0]), (3, 5));
}
#[test] fn a_miss_starts_a_fight() { let f = run(&[(0, "Grak tries to slash YOU, but misses."), (4, ME)]); assert_eq!(times(&f[0]), (0, 4)); }
#[test] fn falling_neither_starts_nor_lengthens_a_fight() {
    let f = run(&[(0, "YOU are hit for 5 falling damage."), (4, ME), (6, ME), (10, "YOU are hit for 5 falling damage."), (13, "YOU are hit by Lava Burn for 7 heat damage.")]);
    assert_eq!((f.len(), times(&f[0])), (1, (4, 6))); assert_eq!(who(&view(&f[0]), "Hero").taken, 5.0);        // during the quiet seconds it still counts as damage taken
}
#[test] fn the_group_is_remembered_after_zoning() {
    // Tank pulls in the new zone long before anyone else does a thing.
    let f = run(&[(0, "Healer's Mend heals Tank for 5 hit points."), (0, "Healer's Mend heals YOU for 5 hit points."), (1, "Healer's Mend heals Tank for 5 hit points."), (2, ME), (20, "You have entered Pit B [Heroic]."), (30, "Tank hits Oozle for 100 crushing damage."), (35, "Tank hits Oozle for 100 crushing damage."), (40, "YOU hit Oozle for 10 crushing damage.")]);
    assert_eq!((times(&f[1]), who(&view(&f[1]), "Tank").damage), ((30, 40), 200.0));
}
#[test] fn someone_who_left_the_group_is_forgotten_after_zoning() {
    let f = run(&[(0, "Scout has joined the group."), (1, ME), (10, "Scout left the group."), (20, "You have entered Pit B [Heroic]."), (30, "Scout hits Oozle for 100 crushing damage."), (33, ME)]); assert_eq!((times(&f[1]).0, view(&f[1]).players.len()), (33, 1));
}
#[test] fn a_friend_found_late_moves_the_start_back() {
    // Nobody knows Tank until the heal at 12. The fight began when Tank pulled, with everything after it counted.
    let l = [(0, "Tank hits Oozle for 100 crushing damage."), (1, "\\#00FFFFGET READY!"), (5, "Oozle hits Tank for 40 crushing damage."), (10, "Tank hits Oozle for 100 crushing damage."), (11, "YOU hit Grak for 10 crushing damage."), (12, "Healer's Mend heals YOU for 5 hit points."), (12, "Healer's Mend heals Tank for 5 hit points."), (15, "Tank hits Oozle for 100 crushing damage.")];
    let f = run(&l); let v = view(&f[0]); assert_eq!((f.len(), times(&f[0]), who(&v, "Tank").damage, who(&v, "Tank").taken, f[0].messages[0].0), (1, (0, 15), 300.0, 40.0, 1));
}
#[test] fn pieces_of_one_fight_are_joined() {
    // Our own part closes twice before Tank turns out to be a friend who never stopped fighting.
    let tank = "Tank hits Oozle for 100 crushing damage.";
    let l = [(0, ME), (3, tank), (8, tank), (13, tank), (14, ME), (19, tank), (24, tank), (28, ME), (29, "Healer's Mend heals YOU for 5 hit points."), (29, "Healer's Mend heals Tank for 5 hit points."), (30, tank)];
    let f = run(&l); let v = view(&f[0]); assert_eq!((f.len(), times(&f[0]), who(&v, "Tank").damage, who(&v, "Hero").damage), (1, (0, 30), 600.0, 30.0));
}
#[test] fn a_real_break_still_makes_two_fights() {
    let f = run(&[(0, ME), (7, ME), (8, "Healer's Mend heals YOU for 5 hit points.")]); assert_eq!(f.iter().map(times).collect::<Vec<_>>(), [(0, 0), (7, 7)]);
}
#[test] fn late_joiners() {
    let mut l = vec![]; for t in (0..=100).step_by(5) { l.push((t, ME)); }
    l.extend([(50, "Scout hits Grak for 500 crushing damage."), (60, "Scout hits Grak for 500 crushing damage."), (9, "Tank hits Grak for 5 crushing damage.")]); l.sort_by_key(|x| x.0);
    let f = run(&l); let v = view(&f[0]); let s = who(&v, "Scout");
    // Stopping at 60 does not raise the number: it runs to the end of the fight.
    assert_eq!((v.secs, s.dps, s.joined, s.joined_dps), (100, 10.0, Some(50), 20.0)); assert_eq!((who(&v, "Tank").joined, who(&v, "Hero").joined), (None, None));
}
#[test] fn damage_to_a_channelers_pet_is_not_damage_to_the_channeler() {
    let f = &run(&[(0, ME), (1, "Archer reduces the damage from Grak to YOU by 30."), (1, "Grak hits Archer for 9 focus damage."), (2, "Grak hits Archer for 4 crushing damage."), (3, "Grak hits YOU for 6 focus damage.")])[0]; let v = view(f);
    assert_eq!((who(&v, "Archer").healing, who(&v, "Archer").taken, who(&v, "Hero").taken), (30.0, 4.0, 6.0));     // the 30 stopped at second 1 had no hit on Hero in that second
}
#[test] fn a_hit_on_a_vanished_mob_counts() {
    let v = view(&run(&[(0, "YOU hit a rat for 10 crushing damage."), (1, "YOUR Gut hits  for 90 crushing damage.")])[0]); assert_eq!((v.title.as_str(), v.players.len(), who(&v, "Hero").damage), ("a rat", 1, 100.0));
}
#[test] fn a_taunt_or_a_drain_starts_a_fight() {
    let f = run(&[(0, "YOUR Taunt increases YOUR hate with Grak for 5 threat."), (4, "Grak's Coil zaps YOU draining 3 points of power."), (8, ME)]); let v = view(&f[0]);
    assert_eq!((times(&f[0]), who(&v, "Hero").damage, v.title.as_str()), ((0, 8), 10.0, "Grak"));
}
#[test] fn hits_count_in_full_when_a_ward_stops_part_of_them() {
    let ward = |n: u32, who: &str| format!("Healer's Shell absorbs {n} points of damage from being done to {who} with 5 points of damage bleeding through.");
    let l: Vec<(i64, String)> = vec![(0, ME.into()), (1, ward(60, "YOURSELF")), (1, ward(7, "Tank")), (1, ward(30, "YOURSELF")), (1, "Grak hits YOU for 10 crushing damage.".into()), (1, "Grak hits YOU for 3 crushing damage.".into()),
        (2, ward(50, "YOURSELF")), (2, "Grak hits YOU but fails to inflict any damage.".into()), (3, ward(500, "YOURSELF")), (4, "Grak hits YOU for 1 crushing damage.".into())];
    let l: Vec<(i64, &str)> = l.iter().map(|(t, s)| (*t, s.as_str())).collect(); let f = &run(&l)[0]; let v = view(f); let me = who(&v, "Hero");
    // 60 + 30 + 10, then 3, then 50, then 1. The 500 had no hit in its second. Tank's 7 is not ours.
    assert_eq!((me.taken, me.stopped), (154.0, 140.0)); let r = &f.breakdown("Hero", &Spells::default()).damage_in[0]; assert_eq!((r.max, r.hits), (100.0, 4)); assert!((r.stopped - 90.909).abs() < 0.01);
}
#[test] fn a_ward_that_stops_a_power_drain_is_not_a_hit() {
    let f = run(&[(0, ME), (1, "Healer's Shell absorbs 900 points of damage from being done to YOURSELF."), (1, "Grak's Coil zaps YOU draining 3 points of power."), (1, "Grak hits YOU for 10 crushing damage.")]); let v = view(&f[0]);
    assert_eq!((who(&v, "Hero").taken, who(&v, "Hero").stopped), (10.0, 0.0));
}
#[test] fn a_ward_stays_with_its_hit_when_the_person_is_known_late() {
    let ward = |n: u32| format!("Bobby's Shell absorbs {n} points of damage from being done to Bobby.");
    let l: Vec<(i64, String)> = vec![(0, ME.into()), (1, ward(60)), (1, "Brute hits Bobby for 10 crushing damage.".into()), (2, ward(50)), (2, "Brute hits Bobby but fails to inflict any damage.".into()), (3, "YOUR Mend heals Bobby for 5 hit points.".into()), (4, ME.into())];
    let l: Vec<(i64, &str)> = l.iter().map(|(t, s)| (*t, s.as_str())).collect(); let v = view(&run(&l)[0]);
    assert_eq!((who(&v, "Bobby").taken, who(&v, "Bobby").stopped), (120.0, 110.0));
}
fn recaps(f: &fight::Fight, n: &str) -> Vec<Recap> { f.breakdown(n, &Spells::load(TSV)).recaps }
#[test] fn a_death_shows_the_last_ten_seconds() {
    let f = &run(&[(0, ME), (1, "Grak hits YOU for 900 crushing damage."), (6, ME), (8, "Grak hits YOU for 7 crushing damage."),
        (10, "Healer's Shell absorbs 60 points of damage from being done to YOURSELF."), (10, "Grak's Slam hits YOU for 40 heat damage."),
        // This ward stopped a power drain, so it did not help against the hits.
        (11, "Healer's Shell absorbs 500 points of damage from being done to YOURSELF."), (11, "Grak's Coil zaps YOU draining 3 points of power."),
        (12, "Healer's Mend heals YOU for 30 hit points."), (12, "Grak hits YOU for 20 crushing damage."), (12, "Grak hits YOU for 25 crushing damage."),
        (12, "Grak has killed you."), (12, "Grak hits YOU for 1000 crushing damage.")])[0];
    let r = &recaps(f, "Hero"); assert_eq!(r.len(), 1); let r = &r[0];
    assert_eq!((r.at, r.by.as_str(), r.seconds.len()), (12, "Grak", 11));
    let s: Vec<_> = r.seconds.iter().map(|s| (s.through, s.stopped, s.healed, s.hits)).collect();
    // The 900 is 11 seconds back, the 1000 came after the death.
    assert_eq!((s[6], s[8], s[9], s[10]), ((7.0, 0.0, 0.0, 1), (40.0, 60.0, 0.0, 1), (0.0, 0.0, 0.0, 0), (45.0, 0.0, 30.0, 2)));
    assert_eq!(s.iter().map(|x| x.3).sum::<u32>(), 4); assert_eq!(r.last, [(20.0, 0.0), (25.0, 0.0)]);
    assert_eq!(r.hits.iter().map(|h| (h.name.as_str(), h.through, h.stopped, h.max, h.hits)).collect::<Vec<_>>(), [("Auto Attack", 52.0, 0.0, 25.0, 3), ("Slam", 40.0, 60.0, 40.0, 1)]);
    assert_eq!(r.help.iter().map(|h| (h.name.as_str(), h.total, h.ward)).collect::<Vec<_>>(), [("Shell", 60.0, true), ("Mend", 30.0, false)]);
    let v = view(f); assert_eq!(v.died.iter().map(|d| (d.at, d.who.as_str())).collect::<Vec<_>>(), [(12, "Hero")]);
}
#[test] fn a_second_death_starts_after_the_first() {
    let r = recaps(&run(&[(0, ME), (3, "Grak hits YOU for 50 crushing damage."), (3, "Grak has killed you."), (6, "Grak hits YOU for 9 crushing damage."), (7, "Brute has killed you."), (7, ME)])[0], "Hero");
    assert_eq!(r.iter().map(|r| (r.at, r.by.as_str(), r.seconds.iter().map(|s| s.through).sum::<f64>(), r.last.len())).collect::<Vec<_>>(), [(3, "Grak", 50.0, 1), (7, "Brute", 9.0, 0)]);
}
#[test] fn a_death_is_kept_when_the_person_is_known_late() {
    // Bobby dies before anything ties him to us. A long quiet stretch on his side must not lose it either.
    let mut l = vec![(0, ME), (2, "Brute hits Bobby for 10 crushing damage."), (3, "Brute hits Bobby for 80 crushing damage."), (3, "Brute has killed Bobby.")];
    for t in (5..60).step_by(5) { l.push((t, ME)); } l.push((60, "YOUR Mend heals Bobby for 5 hit points.")); l.push((61, ME));
    let f = &run(&l)[0]; let r = recaps(f, "Bobby");
    assert_eq!(r.iter().map(|r| (r.at, r.seconds.iter().map(|s| s.through).sum::<f64>(), r.last.clone())).collect::<Vec<_>>(), [(3, 90.0, vec![(80.0, 0.0)])]);
}
#[test] fn curse_cures_are_remembered_between_fights() {
    let mut t = Tracker::new("Hero"); assert_eq!(t.last_curse("Healer"), None);
    for (s, l) in [(5, "Healer's Cure Curse relieves Doom from Bobby."), (9, "Healer's Cure relieves Rot from Bobby."), (60, ME), (70, "YOUR Cure Curse relieves YOU of Doom.")] { t.feed(s, l); }
    assert_eq!((t.last_curse("Healer"), t.last_curse("Hero")), (Some(5), Some(70)));
}
#[test] fn the_dead_stay_dead_until_something_happens_to_them() {
    let mut t = Tracker::new("Hero"); let mut at = |s: i64, l: &str| { t.feed(s, l); (t.is_down("Hero"), t.is_down("Healer")) };
    at(0, ME); at(1, "Healer's Mend heals YOU for 5 hit points.");
    assert_eq!(at(2, "Grak has killed Healer."), (false, true));
    // What they cast before goes on, and more hits can land in the second they died.
    assert_eq!(at(2, "Grak hits Healer for 9 crushing damage."), (false, true)); assert_eq!(at(3, "Healer's Hex hits Grak for 9 disease damage."), (false, true));
    assert_eq!(at(4, "Healer's Shell absorbs 6 points of damage from being done to YOURSELF."), (false, true));
    assert_eq!(at(5, "YOUR Mend heals Healer for 5 hit points."), (false, false));
    assert_eq!(at(6, "Grak has killed you."), (true, false)); assert_eq!(at(9, "Grak tries to crush YOU, but YOU parry."), (false, false));
}
#[test] fn the_adc_of_everything_counts_what_did_not_double() {
    // Both of these can double. One did, the other did not in three uses: 1 of 4, not 100%.
    let b = &run(&[(0, "YOUR Smoke Bomb hits Grak for 10 heat damage."), (0, "YOUR Smoke Bomb multi attacks Grak for 10 heat damage."), (2, "YOUR Earthquake hits Grak for 10 heat damage."),
        (4, "YOUR Earthquake hits Grak for 10 heat damage."), (6, "YOUR Earthquake hits Grak for 10 heat damage."), (7, "YOUR Swipe hits Grak for 10 heat damage.")])[0].breakdown("Hero", &known(""));
    let adc = |n: &str| b.damage_out.iter().find(|r| r.name == n).unwrap().adc;
    assert_eq!((adc("Smoke Bomb"), adc("Earthquake"), adc("Swipe")), (Some(100.0), Some(0.0), None)); assert_eq!((b.totals.doubled, b.totals.uses, b.totals.adc), (1, 4, Some(25.0)));
}
#[test] fn a_miss_may_have_been_the_double() {
    let (hit, multi, miss) = ("YOUR Smoke Bomb hits Grak for 10 heat damage.", "YOUR Smoke Bomb multi attacks Grak for 10 heat damage.", "YOU try to burn Grak with Smoke Bomb, but Grak resists.");
    // The hit may come before or after the miss. A use that is seen to be doubled counts as little, or the rate would go up.
    for l in [vec![(0, hit), (0, miss)], vec![(0, miss), (0, hit)], vec![(0, hit), (0, multi), (0, miss)], vec![(0, miss), (0, hit), (0, multi)]] {
        let mut l = l; l.push((3, hit)); l.push((3, multi)); l.push((5, hit));
        let b = run(&l)[0].breakdown("Hero", &known("")); let r = &b.damage_out[0]; assert_eq!((r.doubled, r.uses, r.adc), (1, 2, Some(50.0)), "{l:?}");
    }
}
#[test] fn why_a_double_cast_cannot_be_known() {
    let hit = "YOUR Smoke Bomb hits Grak for 10 heat damage."; let swipe = (0, "YOUR Swipe hits Grak for 10 heat damage.");
    let see = |l: &[(i64, &str)]| { let b = run(l)[0].breakdown("Hero", &known("")); let r = |n: &str| b.damage_out.iter().find(|r| r.name == n).map(|r| (r.adc, r.unjudged)); (r("Smoke Bomb").unwrap(), r("Swipe").unwrap(), (b.totals.adc, b.totals.unjudged)) };
    let not = |why| (None, Some(why)); let never = (None, None);
    // Swipe never doubles, so there is nothing to explain. The sum of everything has the same reason as its only part.
    assert_eq!(see(&[swipe, (5, hit), (5, hit), (5, "You have killed Grak.")]), (not("target died"), never, not("target died")), "even with two hits in the log");
    assert_eq!(see(&[swipe, (5, hit), (5, "YOU try to burn Grak with Smoke Bomb, but Grak resists.")]), (not("resisted"), never, not("resisted")));
    assert_eq!(see(&[swipe, (5, "YOU try to burn Grak with Smoke Bomb, but Grak parries.")]), (not("parried"), never, not("parried")), "it never landed");
    // One that can be judged is enough for a rate.
    let rate = (Some(0.0), None); assert_eq!(see(&[swipe, (2, hit), (5, hit), (5, "You have killed Grak.")]), (rate, never, rate));
    // Nothing that can double was used.
    let b = run(&[swipe])[0].breakdown("Hero", &known("")); assert_eq!((b.totals.adc, b.totals.unjudged), never);
}
/// 1 hit a second on `who` from `from` to `to`, and so many other lines that the log is as busy as with a group.
fn beat(who: &str, from: i64, to: i64) -> Vec<(i64, String)> { (from..=to).flat_map(|i| std::iter::once((i, format!("YOU hit {who} for 10 crushing damage."))).chain((0..20).map(move |_| (i, "Something stirs.".into())))).collect() }
fn play(parts: &[Vec<(i64, String)>]) -> Vec<fight::Fight> { let l = parts.concat(); run(&l.iter().map(|(t, s)| (*t, s.as_str())).collect::<Vec<_>>()) }
fn say(t: i64, s: &str) -> Vec<(i64, String)> { vec![(t, s.into())] }
fn sum(v: &[fight::Fight]) -> Vec<(String, i64, Outcome)> { v.iter().map(|f| { let w = view(f); (w.title, w.secs, w.outcome) }).collect() }

#[test] fn the_chest_of_a_boss_says_that_it_died() {
    let chest = "You loot \\aITEM 1 -2:Old Helm\\/a from the Exquisite Chest of Grak."; let kill = |n: &str, s, o| (n.to_string(), s, o);
    // While the fight is still open, and long after it, with a fight against something else in between. That one must stay.
    assert_eq!(sum(&play(&[beat("Grak", 0, 20), say(24, chest)])), [kill("Grak", 20, Outcome::Kill)]);
    let v = play(&[beat("Grak", 0, 20), beat("a rat", 40, 45), say(45, "You have killed a rat."), say(60, chest)]);
    assert_eq!(sum(&v), [kill("Grak", 20, Outcome::Kill), kill("a rat", 5, Outcome::Kill)]);
    // The very line that ends the next fight.
    assert_eq!(sum(&play(&[beat("Grak", 0, 20), beat("a rat", 40, 45), say(52, chest), say(53, "Something stirs.")])), [kill("Grak", 20, Outcome::Kill), kill("a rat", 5, Outcome::Ended)]);
    // Somebody else's loot, a corpse, and winning it in a roll.
    for s in ["Healer loots \\aITEM 1 -2:Old Helm\\/a from the corpse of Grak.", "Healer wins the lotto for \\aITEM 1 -2:Old Helm\\/a from the Ornate Chest of Grak."] { assert_eq!(sum(&play(&[beat("Grak", 0, 20), say(50, s)]))[0].2, Outcome::Kill, "{s}"); }
    // Not: another boss, much later, after changing zone, or somebody writing about it. And one that is known to be dead does not die twice.
    for (t, s) in [(50, "You loot \\aITEM 1 -2:Old Helm\\/a from the Exquisite Chest of Brun."), (900, chest), (50, "\\aPC -1 Healer:Healer\\/a says to the group, \"I got a win from the Exquisite Chest of Grak.\"")] { assert_eq!(sum(&play(&[beat("Grak", 0, 20), say(t, s)]))[0].2, Outcome::Ended, "{s}"); }
    assert_eq!(sum(&play(&[beat("Grak", 0, 20), say(30, "You have entered Pit."), say(50, chest)]))[0].2, Outcome::Ended);
    let v = play(&[beat("Grak", 0, 20), say(20, "You have killed Grak."), say(23, chest), say(40, chest)]); assert_eq!(sum(&v), [kill("Grak", 20, Outcome::Kill)]);
}
#[test] fn the_game_stops_for_a_while_in_the_middle_of_a_fight() {
    // Nothing at all for 9 seconds, and the same boss is still alive: one fight, and those seconds belong to it.
    let v = play(&[beat("Grak", 0, 20), beat("Grak", 29, 40)]); assert_eq!(sum(&v), [("Grak".into(), 40, Outcome::Ended)]); assert_eq!(view(&v[0]).players[0].damage, 330.0);
    // The first blow after it is about something new, the next one about the boss. Twice in one fight.
    let v = play(&[beat("Grak", 0, 20), beat("a rat", 29, 29), beat("Grak", 30, 40), beat("Grak", 48, 50), say(50, "You have killed Grak.")]); assert_eq!(sum(&v), [("Grak".into(), 50, Outcome::Kill)]);
    // Two fights after all: a line in between, it was dead, something else, or much too long.
    let two = |parts: &[Vec<(i64, String)>]| assert_eq!(play(parts).len(), 2);
    two(&[beat("Grak", 0, 20), say(25, "Something stirs."), beat("Grak", 29, 40)]);
    two(&[beat("a rat", 0, 20), say(20, "You have killed a rat."), beat("a rat", 29, 40)]); two(&[beat("Grak", 0, 20), beat("Brun", 29, 40)]); two(&[beat("Grak", 0, 20), beat("Grak", 60, 70)]);
    // Alone the log is quiet anyway.
    let alone = |a, b| (a..=b).map(|i| (i, "YOU hit Grak for 10 crushing damage.".to_string())).collect::<Vec<_>>(); two(&[alone(0, 20), alone(29, 40)]);
}
#[test] fn three_lines_for_one_death() {
    let (alas, kill) = ("Alas, Healer has died from pain and suffering.", "Grak has killed Healer."); let heal = say(0, "Healer's Mend heals YOU for 5 hit points.");
    for l in [[alas, alas, kill], [kill, alas, alas], [alas, kill, alas], [kill, kill, alas]] {
        let v = play(&[beat("Grak", 0, 5), heal.clone(), l.iter().map(|s| (5, s.to_string())).collect(), beat("Grak", 6, 9)]); let r = v[0].breakdown("Healer", &known("")).recaps;
        assert_eq!((view(&v[0]).deaths, r.len(), r[0].by.as_str()), (1, 1, "Grak"), "{l:?}");
    }
    // Later it is another death, and two rats are two rats.
    assert_eq!(view(&play(&[beat("Grak", 0, 5), heal.clone(), say(5, kill), beat("Grak", 6, 9), say(9, kill)])[0]).deaths, 2);
}
#[test] fn the_class_from_the_fight_before() {
    let table = "Mend\t1\t1\t0\t0\twarden\nBloom\t1\t1\t0\t0\twarden"; let spells = known(table); let mut t = Tracker::new("Hero").knowing(&spells); let mut v = vec![];
    for (s, l) in [(0, "YOU hit Grak for 10 crushing damage."), (1, "Healer's Mend heals YOU for 5 hit points."), (2, "Healer's Bloom heals YOU for 5 hit points."), (3, "You have killed Grak."), (50, "YOU hit Brun for 10 crushing damage."), (51, "Healer's Mend heals YOU for 5 hit points.")] { v.extend(t.feed(1000 + s, l)); }
    v.extend(t.tick(9_999)); let class = |f: &fight::Fight| f.view(&spells, false).players.iter().find(|p| p.name == "Healer").unwrap().class.clone(); assert_eq!((class(&v[0]).as_str(), class(&v[1]).as_str()), ("warden", "warden"));
}
#[test] fn all_ticks_of_one_cast_count_once() {
    let (d, n, m) = ("YOUR Tracing Wound hits Grak for 10 heat damage.", "YOUR Tracing Wound hits Grak for 10 heat damage.", "YOUR Tracing Wound multi attacks Grak for 10 heat damage.");
    let count = |l: &[(i64, &str)]| { let b = run(l)[0].breakdown("Hero", &known("")); let r = b.damage_out.iter().find(|r| r.name == "Tracing Wound").unwrap().clone(); (r.doubled, r.uses, r.doubles) };
    let ticks = |from: i64, times: i64, double: bool| -> Vec<(i64, &str)> { (0..times).flat_map(|i| if double { vec![(from + i * 9 / 2, d), (from + i * 9 / 2, m)] } else { vec![(from + i * 9 / 2, n)] }).collect() };
    let with = |parts: &[Vec<(i64, &'static str)>]| count(&parts.concat());
    let t = |a, b, c| ticks(a, b, c).into_iter().map(|(t, s)| (t, if s == m { "YOUR Tracing Wound multi attacks Grak for 10 heat damage." } else { "YOUR Tracing Wound hits Grak for 10 heat damage." })).collect::<Vec<(i64, &'static str)>>();
    assert_eq!(with(&[t(0, 9, false)]), (0, 1, 0), "nine ticks, one unlucky cast"); assert_eq!(with(&[t(0, 9, true)]), (1, 1, 9), "nine ticks, one lucky cast");
    assert_eq!(with(&[t(0, 9, true), t(41, 9, true)]), (2, 2, 18), "cast again at once: two casts, not one");
    assert_eq!(with(&[t(0, 4, true), t(18, 9, false), t(59, 9, true)]), (2, 3, 13), "a change means a new cast");
    // In between, something else keeps the fight going. The next tick comes too late to be of the same cast.
    assert_eq!(with(&[t(0, 2, true), vec![(10, "YOU hit Grak for 1 crushing damage.")], t(15, 2, true)]), (2, 2, 4));
    // The target dies in the last tick: the cast is known by its other ticks. If there are none, it does not count.
    assert_eq!(with(&[t(0, 2, true), vec![(10, d), (10, "You have killed Grak.")]]), (1, 1, 2)); assert_eq!(with(&[vec![(0, d), (0, "You have killed Grak.")]]).1, 0);
}
#[test] fn ticks_and_the_casts_they_came_from() {
    let hit = |a: &str, t: &str| format!("YOUR {a} hits {t} for 10 heat damage."); let multi = |a: &str, t: &str| format!("YOUR {a} multi attacks {t} for 10 heat damage.");
    let see = |l: &[(i64, String)], a: &str| { let mut l = l.to_vec(); l.sort_by_key(|x| x.0); let l: Vec<(i64, &str)> = l.iter().map(|(t, s)| (*t, s.as_str())).collect();
        let b = run(&l)[0].breakdown("Hero", &known("Impale\t376\t315\t24\t20\tassassin")); b.damage_out.iter().find(|r| r.name == a).unwrap().ticks.clone() };
    // Seven ticks, every 4 seconds, and all doubled. A double is not another tick.
    let full: Vec<(i64, String)> = (0..7).flat_map(|i| [(i * 4, hit("Impale", "Grak")), (i * 4, multi("Impale", "Grak"))]).collect();
    let t = see(&full, "Impale").unwrap(); assert_eq!((t.ticks, t.casts, t.full, t.most, t.doubled, t.each, t.cast), (7, 1, 7, 7, Some((7, 7)), vec![(1, 7)], true));
    // Cast again after it ended, and that one is cut short.
    let mut l = full.clone(); l.extend([30, 34, 38].map(|t| (t, hit("Impale", "Grak"))));
    let t = see(&l, "Impale").unwrap(); assert_eq!((t.ticks, t.casts, t.most, t.doubled, t.each), (10, 2, 14, Some((7, 10)), vec![(1, 7), (2, 3)]));
    // On two enemies at once it is one cast, with the ticks of both.
    let mut l = full.clone(); l.extend((0..5).map(|i| (i * 4 + 1, hit("Impale", "Brak"))));
    let t = see(&l, "Impale").unwrap(); assert_eq!((t.ticks, t.casts, t.most, t.each), (12, 1, 14, vec![(1, 7), (1, 5)]));
    // Begun on five in the same second: always in the same order, the longest first.
    let l: Vec<(i64, String)> = ["Arak", "Brak", "Crak", "Drak", "Erak"].iter().enumerate().flat_map(|(n, m)| (0..=n as i64).map(move |i| (i * 4, hit("Impale", m)))).collect();
    for _ in 0..20 { assert_eq!(see(&l, "Impale").unwrap().each, vec![(1, 5), (1, 4), (1, 3), (1, 2), (1, 1)]); }
    // They die in the third tick, whose double may be missing. It still is a tick, and of the same cast.
    let mut l = full[..4].to_vec(); l.push((8, hit("Impale", "Grak"))); l.push((8, "You have killed Grak.".into()));
    let t = see(&l, "Impale").unwrap(); assert_eq!((t.ticks, t.casts, t.each), (3, 1, vec![(1, 3)]));
    // They die in the only tick on them: nobody knows whether that one was doubled, so it is not held against it.
    let mut l = full.clone(); l.push((1, hit("Impale", "Brak"))); l.push((1, "You have killed Brak.".into())); assert_eq!(see(&l, "Impale").unwrap().doubled, Some((7, 7)));
    // Eleven ticks in the time others get nine: one cast, and if that is usual for them, a full one.
    let fast = |from: i64| (0..11).map(move |i| (from + i * 5 / 2, hit("Elemental Toxicity", "Grak")));
    let t = see(&fast(0).collect::<Vec<_>>(), "Elemental Toxicity").unwrap(); assert_eq!((t.ticks, t.casts, t.full, t.most), (11, 1, 9, 11));
    let t = see(&fast(0).chain(fast(30)).chain([(60, hit("Elemental Toxicity", "Grak"))]).collect::<Vec<_>>(), "Elemental Toxicity").unwrap(); assert_eq!((t.ticks, t.casts, t.full, t.most, t.cast), (23, 3, 11, 33, false));
    // Not known to work over time, or seen too seldom to say how long: nothing rather than a guess.
    assert_eq!(see(&[(0, hit("Swipe", "Grak")), (3, hit("Swipe", "Grak"))], "Swipe"), None); assert_eq!(see(&[(0, hit("Simple Minds", "Grak")), (3, hit("Simple Minds", "Grak"))], "Simple Minds"), None);
}
/// Ice Comet did not double here but can; the ticks of Immolation are in the game's own words.
#[test] fn a_wizards_spells() {
    let hit = |a: &str| format!("YOUR {a} hits Grak for 10 heat damage."); let two = |a: &str| hit(a).replace("hits", "multi attacks");
    let l = [(0, hit("Ice Comet")), (2, hit("Immolation")), (2, two("Immolation")), (4, two("Immolation")), (4, hit("Immolation")), (6, hit("Immolation")), (6, two("Immolation")), (11, hit("Immolation")), (13, hit("Immolation"))];
    let l: Vec<(i64, &str)> = l.iter().map(|(t, s)| (*t, s.as_str())).collect(); let b = run(&l)[0].breakdown("Hero", &known("")); let row = |a: &str| b.damage_out.iter().find(|r| r.name == a).unwrap();
    assert_eq!(row("Ice Comet").adc, Some(0.0)); let r = row("Immolation"); assert_eq!((r.doubled, r.uses), (1, 2)); let t = r.ticks.as_ref().unwrap(); assert_eq!((t.ticks, t.casts, t.full), (5, 2, 5));
}
#[test] fn ticks_of_heals_over_time() {
    let heal = |a: &str, who: &str| format!("YOUR {a} heals {who} for 10 hit points.");
    let see = |l: &[(i64, String)], a: &str| { let mut l = l.to_vec(); l.push((0, ME.into())); l.extend((1..12).map(|i| (i * 5, ME.to_string()))); l.sort_by_key(|x| x.0); let l: Vec<(i64, &str)> = l.iter().map(|(t, s)| (*t, s.as_str())).collect();
        let b = run(&l)[0].breakdown("Hero", &Spells::default()); assert!(b.heal_in.iter().all(|r| r.ticks.is_none())); let r = b.heal_out.iter().find(|r| r.name == a).unwrap().clone(); (r.hits, r.ticks.map(|t| (t.ticks, t.casts, t.full, t.most, t.doubled, t.each))) };
    // On everybody at once, every 4 seconds: one tick, however many it heals. Whoever has full health is not in the log, and at 8 nobody is.
    let group = [(0, heal("Nightmares", "Bobby")), (0, heal("Nightmares", "YOU")), (4, heal("Nightmares", "Bobby")), (12, heal("Nightmares", "YOU")), (24, heal("Nightmares", "Bobby"))];
    assert_eq!(see(&group, "Nightmares"), (5, Some((4, 1, 7, 7, None, vec![(1, 4)]))));
    // Nothing for longer than any tick takes, but still the same cast. After its 25 seconds it is another one.
    assert_eq!(see(&[(0, heal("Nightmares", "Bobby")), (20, heal("Nightmares", "Bobby")), (28, heal("Nightmares", "Bobby"))], "Nightmares").1.unwrap().5, vec![(1, 2), (2, 1)]);
    // On one person each: two at the same time are two casts.
    let one = [(0, heal("Torpor", "Bobby")), (2, heal("Torpor", "Bobby")), (3, heal("Torpor", "YOU")), (4, heal("Torpor", "Bobby")), (5, heal("Torpor", "YOU"))];
    assert_eq!(see(&one, "Torpor"), (5, Some((5, 2, 7, 14, None, vec![(1, 3), (2, 2)])))); assert_eq!(see(&[(0, heal("Mend", "Bobby")), (4, heal("Mend", "Bobby"))], "Mend"), (2, None));
}
#[test] fn every_kind_of_miss_is_counted() {
    let l = ["YOU try to slash Grak, but Grak parries.", "YOU try to slash Grak, but Grak parries the multi attack.", "YOU try to slash Grak, but Grak ripostes the flurry attack.", "YOU try to slash Grak, but Grak dodges the aoe attack.",
        "YOU try to slash Grak, but Grak blocks.", "YOU try to slash Grak, but miss.", "YOU try to slash Grak, but YOUR multi attack misses.", "YOU try to slash Grak, but Grak reflects.", "YOU hit Grak for 10 crushing damage.", "YOU hit Grak but fail to inflict any damage.",
        "Grak tries to slash YOU, but YOU dodge.", "Grak hits YOU but fails to inflict any damage."].map(|s| (0, s));
    let b = &run(&l)[0].breakdown("Hero", &Spells::default()); let r = &b.damage_out[0];
    // resisted, parried, riposted, dodged, blocked, missed, other
    assert_eq!((r.missed, r.avoided, r.hits, r.zero), ([0, 2, 1, 1, 1, 2, 1], 8, 2, 1)); let r = &b.damage_in[0]; assert_eq!((r.missed, r.avoided, r.hits, r.zero), ([0, 0, 0, 1, 0, 0, 0], 1, 1, 1));
    let b = &run(&[(0, "YOU hit Grak for 10 crushing damage."), (0, "YOU try to burn Grak with Smoke Bomb, but Grak resists.")])[0].breakdown("Hero", &Spells::default()); assert_eq!(b.damage_out.iter().find(|r| r.name == "Smoke Bomb").unwrap().missed, [1, 0, 0, 0, 0, 0, 0]);
}
#[test] fn direct_attacks_write_a_double_cast_as_more_hits() {
    let hit = |a: &str, t: &str| format!("YOUR {a} hits {t} for 10 crushing damage.");
    let miss = |a: &str| format!("YOU try to crush Grak with {a}, but Grak resists.");
    let l = [
        (0, hit("Gut", "Grak")), (0, hit("Gut", "Grak")), (3, hit("Gut", "Grak")),                                            // doubled, single
        (4, hit("Assassinate", "Grak")), (4, hit("Assassinate", "Grak")),                                                       // two hits are one normal cast of this
        (5, hit("Assassinate", "Grak")), (5, hit("Assassinate", "Grak")), (5, hit("Assassinate", "Grak")), (5, miss("Assassinate")), // doubled, one part resisted
        (6, hit("Bash", "Grak")), (7, miss("Bash")),                                                                            // known, never doubled: 0%
        (8, hit("Gut", "a rat")), (8, "You have killed a rat.".into()),                                                         // died: we cannot know
        (9, hit("Quick Strike", "Grak")), (9, hit("Quick Strike", "Grak")), (11, hit("Quick Strike", "Grak").replace("hits", "multi attacks")), (11, hit("Quick Strike", "Grak")), (13, hit("Quick Strike", "Grak")), (15, hit("Quick Strike", "Grak")),
        (15, miss("Hilt Strike")), (15, hit("Hilt Strike", "Grak")),                                                                // doubled, the first part resisted
        (16, hit("Massacre", "Grak")), (16, hit("Massacre", "Grak")),                                               // not listed: always lands two hits
    ];
    let l: Vec<(i64, &str)> = l.iter().map(|(t, s)| (*t, s.as_str())).collect();
    let b = run(&l)[0].breakdown("Hero", &known("")); let row = |n: &str| { let r = b.damage_out.iter().find(|r| r.name == n).unwrap(); (r.doubled, r.uses, r.adc) };
    assert_eq!(row("Gut"), (1, 2, Some(50.0))); assert_eq!(row("Assassinate"), (1, 2, Some(50.0))); assert_eq!(row("Bash"), (0, 1, Some(0.0)));
    assert_eq!(row("Quick Strike"), (2, 4, Some(50.0))); assert_eq!(row("Hilt Strike"), (1, 1, Some(100.0))); assert_eq!(row("Massacre"), (0, 1, None));
    assert_eq!((b.totals.doubled, b.totals.uses), (5, 10));
}
#[test] fn a_death_without_a_killer() {
    let f = &run(&[(0, ME), (1, "Grak hits YOU for 5 crushing damage."), (3, "YOU are hit by Fungal Drip for 40 poison damage."), (3, "Alas, you have died from pain and suffering."), (4, ME)])[0];
    let v = view(f); assert_eq!((v.deaths, v.outcome), (1, Outcome::Wipe)); let r = recaps(f, "Hero"); assert_eq!((r.len(), r[0].at, r[0].by.as_str()), (1, 3, "Unknown")); assert_eq!(r[0].last, [(40.0, 0.0)]);
}
#[test] fn one_death_in_two_lines_is_one() {
    let alas = "Alas, Bobby has died from pain and suffering."; let kill = "Grak has killed Bobby."; let base = [(0, ME), (1, "Grak hits Bobby for 5 crushing damage."), (1, "Bobby hits Grak for 5 crushing damage.")];
    let with = |x: &[(i64, &'static str)]| { let f = run(&[&base[..], x, &[(30, ME)]].concat()).remove(0); (view(&f).deaths, recaps(&f, "Bobby").iter().map(|r| (r.at, r.by.clone())).collect::<Vec<_>>()) }; let grak = |t: i64| (t, "Grak".to_string()); let none = |t: i64| (t, "Unknown".to_string());
    let go = |at: i64| (at, ME);
    assert_eq!(with(&[(3, alas), (3, kill), go(6), go(12), go(18), go(24)]), (1, vec![grak(3)])); assert_eq!(with(&[(3, kill), (3, alas), go(6), go(12), go(18), go(24)]), (1, vec![grak(3)]));
    assert_eq!(with(&[(3, alas), (4, kill), go(6), go(12), go(18), go(24)]), (1, vec![grak(4)]));
    // Really twice: later, or the same kind of line again, or a third line after a pair.
    assert_eq!(with(&[(3, kill), go(6), go(12), (15, alas), go(18), go(24)]), (2, vec![grak(3), none(15)])); assert_eq!(with(&[(3, alas), go(6), (9, alas), go(12), go(18), go(24)]), (2, vec![none(3), none(9)]));
    assert_eq!(with(&[(3, alas), (3, kill), go(6), (8, kill), go(12), go(18), go(24)]).0, 2);
}
#[test] fn a_boss_may_die_without_a_killer() { let f = &run(&[(0, ME), (2, "Alas, Grak has died from pain and suffering.")])[0]; assert_eq!((view(f).outcome, view(f).deaths), (Outcome::Kill, 0)); }

#[test]
fn every_second_of_everybody() {
    use eq2_parser::story::{summary, What};
    let none = Spells::default(); let log = [(0, "YOU hit Grak for 10 crushing damage."), (0, "Healer's Mend heals YOU for 7 hit points."), (1, r#"\\aNPC 5 Grak:Grak\\/a says, "Down with you!""#), (2, "YOU hit Grak for 30 crushing damage."),
        (2, "Grak's Smash hits YOU for 20 crushing damage."), (2, "Grak's Smash hits Healer for 40 crushing damage."), (4, "Grak has killed Healer."), (6, "YOU hit Grak for 5 crushing damage."), (6, "You have killed Grak."), (20, "Something stirs.")];
    let f = run(&log.map(|(t, s)| (t, s.replace("\\\\", "\\"))).iter().map(|(t, s)| (*t, s.as_str())).collect::<Vec<_>>()).remove(0); let s = summary(&f, &[], &none, &[]);
    let me = s.people.iter().find(|p| p.me).unwrap(); let healer = s.people.iter().find(|p| p.name == "Healer").unwrap();
    assert_eq!(me.dealt, [10.0, 0.0, 30.0, 0.0, 0.0, 0.0, 5.0]); assert_eq!((healer.healed[0], healer.taken[2], me.taken[2]), (7.0, 40.0, 20.0));
    assert_eq!((s.attacks[0].name.as_str(), s.attacks[0].at.as_slice(), s.attacks[0].share), ("Smash", &[2][..], 1.0));
    let told: Vec<String> = s.story.iter().map(|t| format!("{} {}", t.at, match &t.what { What::Warning { who, text, boss, .. } => format!("{who} {text} {boss}"), What::Attack { name, people, sum, .. } => format!("{name} on {people} for {sum}"), What::Died { who, by } => format!("{} by {by}", who.join(",")), What::End { outcome, .. } => format!("{outcome:?}"), w => format!("{w:?}") })).collect();
    assert_eq!(told, ["1 Grak says, \"Down with you!\" true", "2 Smash on 2 for 60", "4 Healer by Grak", "6 Kill"]);
}
#[test]
fn what_was_written_after_a_stop_is_shared_out() {
    use eq2_parser::story::{summary, What};
    let mut l = beat("Grak", 0, 10); l.push((18, "YOU hit Grak for 80 crushing damage.".into())); l.extend(beat("Grak", 19, 21)); l.extend(say(22, "You have killed Grak.")); l.extend(say(60, "Something stirs."));
    let f = play(&[l]).remove(0); let s = summary(&f, &[], &Spells::default(), &[]);
    assert_eq!(s.froze, [(10, 18)]); assert_eq!(s.people[0].dealt[10..=19], [10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0]);
    assert!(s.story.iter().any(|t| t.at == 10 && t.what == What::Froze { until: 18 })); assert_eq!(s.people[0].dealt.iter().sum::<f64>(), view(&f).players[0].damage);
}
/// A direct attack lands two hits a cast. The card lists each cast, and why one is left out.
#[test]
fn how_the_double_cast_rate_came_about() {
    let hit = |t: i64, who: &str| (t, format!("YOUR Assassinate hits {who} for 9 crushing damage.")); let mut l = vec![(0, "YOU hit Grak for 1 crushing damage.".to_string()), hit(0, "a rat"), (0, "You have killed a rat.".into())];
    for t in [4, 4, 4, 4, 8, 8] { l.push(hit(t, "Grak")); } l.extend([(12, "YOU hit Grak for 1 crushing damage.".into()), (30, "Something stirs.".into())]);
    let f = play(&[l]).remove(0); let b = f.breakdown("Hero", &Spells::default()); let r = b.damage_out.iter().find(|r| r.name == "Assassinate").unwrap();
    let c: Vec<_> = r.casts.iter().map(|c| (c.at, c.on.as_str(), c.hits, c.doubled, c.why)).collect();
    assert_eq!(c, [(0, "a rat", 1, None, Some("target died")), (4, "Grak", 4, Some(true), None), (8, "Grak", 2, Some(false), None)]); assert_eq!((r.lines, r.doubled, r.uses), (Some(2), 1, 2));
    let g = &run(&[(0, "YOU hit Grak for 1 crushing damage."), (4, "YOUR Gut hits Grak for 9 crushing damage."), (4, "YOUR Gut multi attacks Grak for 9 crushing damage."), (4, "YOU try to crush Grak with Gut, but Grak resists."), (30, "Something stirs.")])[0];
    let b = g.breakdown("Hero", &Spells::default()); let c = &b.damage_out.iter().find(|r| r.name == "Gut").unwrap().casts[0]; assert!(c.missed && c.hits == 3, "{c:?}");
}
#[test] fn buffs_belong_to_one_fight_each() {
    let spells = Spells::load("Aid of Grom\t1\t2\t200\t600\tinquisitor\to\nLoudest Hymn\t1\t2\t300\t15\tdirge\tg\n"); let mut t = Tracker::new("Hero").knowing(&spells); let hymn = "Your group is protected by Bard's Loudest Hymn!"; let mut all = vec![];
    for (at, s) in [(100, "YOU hit Grak for 5B crushing damage."), (103, hymn), (105, "YOU hit Grak for 5B crushing damage."), (160, hymn), (200, "YOU hit Grak for 5B crushing damage."), (205, "Hero is protected from death by Aid of Grom!"), (206, "Grak hits YOU for 5B crushing damage."), (600, hymn), (900, "YOU hit Grak for 5B crushing damage.")] { all.extend(t.feed(at, s)); } all.extend(t.tick(2000));
    assert_eq!(all.iter().map(|f| f.buffs.iter().map(|b| b.at).collect::<Vec<_>>()).collect::<Vec<_>>(), [vec![103], vec![160, 205], vec![]], "in it, or shortly before the pull, and never in two");
}
#[test] fn what_somebody_casts_on_themselves_stays_theirs() {
    let spells = Spells::load("Red Rage\t1\t2\t280\t120\tberserker\ts\nTrue Belief\t1\t2\t160\t120\t\tg\nHead Crush\t1\t2\t0\t20\tberserker\t\nKnee Break\t1\t2\t0\t20\tberserker\t\n"); let mut t = Tracker::new("Hero").knowing(&spells); let mut all = vec![];
    for (at, s) in [(100, "YOU hit Grak for 5B crushing damage."), (100, "Tank1 hits Grak for 5 crushing damage."), (100, "Scout1 hits Grak for 5 crushing damage."), (101, "Grak hits Tank1 for 5 crushing damage."), (101, "Tank1's Red Rage heals Tank1 for 5 hit points."), (102, "Tank1's Head Crush hits Grak for 5 crushing damage."), (102, "Tank1's Knee Break hits Grak for 5 crushing damage."),
        (103, "Scout1's Red Rage heals Scout1 for 5 hit points."), (104, "Tank1's True Belief heals Hero for 5 hit points."), (106, "YOU hit Grak for 5B crushing damage."), (110, "Tank1's Red Rage heals Tank1 for 5 hit points."), (112, "YOU hit Grak for 5B crushing damage.")] { all.extend(t.feed(at, s)); } all.extend(t.tick(2000));
    assert_eq!(all[0].buffs.iter().map(|b| (&*b.spell, b.by.as_deref(), b.on.as_deref(), b.secs)).collect::<Vec<_>>(), [("Red Rage", Some("Tank1"), Some("Tank1"), Some(9)), ("True Belief", Some("Tank1"), None, None)], "nobody else is taken for the caster, and the scout can have no Red Rage");
}

/// Who is in the group after these lines, without oneself.
fn group(lines: &[&str]) -> Vec<String> { let mut t = fight::Tracker::new("Hero"); for (i, l) in lines.iter().enumerate() { t.feed(100 + i as i64, l); } t.group().into_iter().skip(1).map(|p| p.0).collect() }
const OPEN: &str = "You have entered Pit.";
const OWN: &str = "You have entered Pit [Heroic].";
const BESIDE: &str = "Scout hits a rat for 100 crushing damage.";
#[test]
fn a_stranger_who_fights_nearby_is_not_in_the_group() {
    assert!(group(&[OPEN, "Hero hits a rat for 5 crushing damage.", BESIDE]).is_empty());
    assert!(group(&["Scout has joined the group.", OPEN, "Hero hits a rat for 5 crushing damage.", "The group has disbanded.", BESIDE]).is_empty());
    assert_eq!(group(&["You form a group with Elna Sharptooth.", OPEN, "Scout's Balm heals Hero for 5 hit points."]), ["Elna Sharptooth"], "the log names everybody who comes to one's own group");
}
#[test]
fn the_group_is_who_came_who_writes_in_it_and_who_is_in_a_zone_of_its_own() {
    assert_eq!(group(&["Scout has joined the group.", "Tank has joined the group.", "Tank left the group."]), ["Scout"]);
    assert_eq!(group(&["You have joined the group.", "\\aPC 7 Scout:Scout\\/a says to the group, \"hi\"", "\\aPC 8 Tank:Tank\\/a says to the guild, \"hi\"", OPEN, "Healer's Balm heals Scout for 5 hit points."]), ["Healer", "Scout"]);
    assert_eq!(group(&["You have joined the group.", OWN, "Hero hits a rat for 5 crushing damage.", BESIDE, OPEN]), ["Scout"], "and still after leaving the zone");
    assert!(group(&["You have joined the group.", OWN, "Hero hits a rat for 5 crushing damage.", BESIDE, "The group has disbanded.", BESIDE]).is_empty(), "the others may go on fighting there");
    assert!(group(&["You have joined the group.", OWN, "Hero hits a rat for 5 crushing damage.", BESIDE, "Scout left the group.", BESIDE]).is_empty());
}
#[test]
fn after_a_login_nobody_is_in_the_group_until_the_log_says_so() {
    let login = "Logging to 'logs/Server/eq2log_Hero.txt' is now *ON*";
    assert!(group(&["Scout has joined the group.", login, OPEN, "Hero hits a rat for 5 crushing damage.", BESIDE]).is_empty());
    assert_eq!(group(&["Scout has joined the group.", login, OWN, "Hero hits a rat for 5 crushing damage.", BESIDE]), ["Scout"], "back in the zone of the group");
}
