//! One test per rule and trap in docs/LOG-RULES.md. Every name is made up.
use eq2_parser::line::{number, split_time};
use eq2_parser::*;

fn p(s: &str) -> Event<'_> { parse_line(s, "Hero").unwrap_or_else(|| panic!("not read: {s}")) }
fn dmg(s: &str) -> (String, Option<String>, String, f64, String, Crit, Swing) {
    match p(s) { Event::Damage { src, dst, amount, kind, crit, swing } => (src.name.into(), src.ability.map(Into::into), dst.into(), amount, kind.into(), crit, swing), e => panic!("{e:?}") }
}
fn close(a: f64, b: f64) { assert!((a - b).abs() <= b.abs() * 1e-9, "{a} is not {b}"); }

#[test] fn numbers() {
    for (s, v) in [("80,657", 80657.0), ("39.9T", 39.9e12), ("1.0Q", 1e15), ("716.3M", 716.3e6), ("0", 0.0)] { close(number(s).unwrap(), v); }
    assert_eq!(number("damage"), None);
}
#[test] fn time_stamp() {
    assert_eq!(split_time("(1797800091)[Sun Dec 20 20:54:51 2026] YOU hit a rat.\r\n"), Some((1797800091, "YOU hit a rat.")));
    assert_eq!(split_time("garbage"), None);
}
#[test] fn your_spell() {
    let d = dmg("YOUR Gut hits Grak'Vix Prime for a critical of 39.9T crushing damage.");
    assert_eq!((d.0.as_str(), d.1.as_deref(), d.2.as_str(), d.4.as_str(), d.5, d.6), ("Hero", Some("Gut"), "Grak'Vix Prime", "crushing", Crit::Normal, Swing::Hit)); close(d.3, 39.9e12);
}
#[test] fn auto_attacks() {
    for (s, w) in [("YOU hit a rat for 5 crushing damage.", Swing::Hit), ("YOU multi attack a rat for 5 crushing damage.", Swing::Multi), ("YOU flurry a rat for 5 crushing damage.", Swing::Flurry), ("Tank multi attacks a rat for 5 crushing damage.", Swing::Multi), ("Tank flurries a rat for 5 crushing damage.", Swing::Flurry), ("Tank aoe attacks a rat for 5 crushing damage.", Swing::Aoe)] {
        let d = dmg(s); assert_eq!((d.1, d.2.as_str(), d.6), (None, "a rat", w), "{s}");
    }
}
#[test] fn crit_tiers() {
    for (w, c) in [("a critical of ", Crit::Normal), ("a Legendary critical of ", Crit::Legendary), ("a Fabled critical of ", Crit::Fabled), ("a Mythical critical of ", Crit::Mythical), ("", Crit::No)] {
        assert_eq!(dmg(&format!("Tank's Bash hits a rat for {w}1.0K crushing damage.")).5, c);
    }
}
#[test] fn several_amounts_are_added() { close(dmg("Medusa hits Tank for 35.7M focus and 1.2M focus damage.").3, 36.9e6); close(dmg("Medusa hits Tank for 1K cold, 2K heat and 3K magic damage.").3, 6000.0); }
#[test] fn no_damage_is_still_a_hit() { let d = dmg("Tank hits a rat but fails to inflict any damage."); assert_eq!((d.2.as_str(), d.3), ("a rat", 0.0)); assert_eq!(dmg("YOU hit a rat but fail to inflict any damage.").2, "a rat"); }
#[test] fn owner_is_the_first_possessive() {
    let d = dmg("Hero's shadow's mirror image hits a rat for 1 piercing damage."); assert_eq!((d.0.as_str(), d.1.as_deref()), ("Hero", Some("shadow's mirror image")));
    let d = dmg("Tray'Lok Prime's Metal Gouges hits YOU for 1 piercing damage."); assert_eq!((d.0.as_str(), d.2.as_str()), ("Tray'Lok Prime", "Hero"));
}
#[test] fn names_ending_in_s() {
    let d = dmg("Dorys' Moon's Retaliation hits a rat for 1 cold damage."); assert_eq!((d.0.as_str(), d.1.as_deref()), ("Dorys", Some("Moon's Retaliation")));
}
#[test] fn pet_or_spell() {
    let pet = |s| match p(s) { Event::Damage { src, .. } => src.pet, e => panic!("{e:?}") };
    assert!(pet("Hero's shadow hits a rat for 1 crushing damage.")); assert!(!pet("Hero's Shadow Strike hits a rat for 1 crushing damage."));
}
#[test] fn avoided() {
    let a = |s| match p(s) { Event::Avoid { src, dst, how } => (src.name.to_string(), src.ability.map(String::from), dst.to_string(), how.to_string()), e => panic!("{e:?}") };
    let x = |n: &str, ab: Option<&str>, d: &str, h: &str| (n.to_string(), ab.map(String::from), d.to_string(), h.to_string());
    assert_eq!(a("a rat tries to slash Tank, but Tank parries."), x("a rat", None, "Tank", "parry"));
    assert_eq!(a("a rat tries to pierce YOU, but YOU parry."), x("a rat", None, "Hero", "parry"));
    assert_eq!(a("YOU try to crush a rat with Smoke Bomb, but a rat resists."), x("Hero", Some("Smoke Bomb"), "a rat", "resist"));
    assert_eq!(a("Tank tries to slash a rat, but their multi attack misses."), x("Tank", None, "a rat", "miss"));
    assert_eq!(a("Tank tries to slash a rat, but a rat parries the multi attack."), x("Tank", None, "a rat", "parry"));
    assert_eq!(a("Tank tries to slash Rifki the Bad, but Rifki the Bad ripostes the flurry attack."), x("Tank", None, "Rifki the Bad", "riposte"));
}
#[test] fn heals_and_repairs() {
    // A channeler mending their own pet heals nobody.
    assert_eq!(parse_line("Archer's Focus repairs Archer for 12566822 hit points.", "Hero"), None);
    for s in ["Healer's Mend heals YOU for a critical of 2.1B hit points."] {
        match p(s) { Event::Heal { src, dst, amount, crit } => { assert_eq!((src.name, src.ability, dst, crit), ("Healer", Some("Mend"), "Hero", Crit::Normal)); close(amount, 2.1e9); } e => panic!("{e:?}") }
    }
}
#[test] fn wards() {
    for (s, d) in [("YOUR Shell absorbs 342 points of damage from being done to YOURSELF. (9315731456 points remaining)", "Hero"), ("YOUR Shell absorbs 342 points of damage from being done to Tank with 50325832 points of damage bleeding through. (11320957952 points remaining)", "Tank"), ("YOUR Shell absorbs 342 points of damage from being done to Tank with 5 points of damage bleeding through.", "Tank")] {
        match p(s) { Event::Ward { src, dst, amount } => { assert_eq!((src.name, dst), ("Hero", d), "{s}"); close(amount, 342.0); } e => panic!("{e:?}") }
    }
}
#[test] fn cures() {
    let c = |s| match p(s) { Event::Cure { effect, dst, curse, .. } => (effect.to_string(), dst.to_string(), curse), e => panic!("{e:?}") };
    assert_eq!(c("Healer's Cure relieves Tapped from Tank."), ("Tapped".into(), "Tank".into(), false));
    assert_eq!(c("Healer's Cure Curse relieves Tagged for Slaughter from YOU."), ("Tagged for Slaughter".into(), "Hero".into(), true));
    assert_eq!(c("YOUR Aura relieves YOU of Watch Your Fingers."), ("Watch Your Fingers".into(), "Hero".into(), false));
}
#[test] fn boss_message_but_not_the_market() {
    assert_eq!(p("\\#00FFFFTAKE COVER! The boss is angry!"), Event::Message { color: "00FFFF", text: "TAKE COVER! The boss is angry!" });
    assert_eq!(parse_line("\\#C7CFC712/21/2026 10:54 AM Someone bought 1 \\#FFFFFF\\aITEM 1 2:Bag\\/a", "Hero"), None);
}
#[test] fn chat_cannot_fake_a_hit() { assert_eq!(parse_line("\\aPC 1 Tank:Tank\\/a says to the group, \"x hits y for 5 crushing damage.", "Hero"), None); }
#[test] fn the_rest() {
    assert_eq!(p("You have entered The Pit: Lower Hall [Heroic]."), Event::Zone("The Pit: Lower Hall [Heroic]"));
    assert_eq!(p("You have killed a rat."), Event::Kill { by: "Hero", who: "a rat" });
    assert_eq!(p("The Boss has killed you."), Event::Kill { by: "The Boss", who: "Hero" });
    for s in ["You loot \\aITEM 1 -2:Old Helm\\/a from the Exquisite Chest of Grak of Pit.", "Bobby loots \\aITEM 1 -2:Helm of Grak\\/a from the corpse of Grak of Pit.", "You win the lotto for \\aITEM 1 -2:Old Helm\\/a from the Ornate Chest of Grak of Pit."] { assert_eq!(p(s), Event::Looted("Grak of Pit"), "{s}"); }
    for s in ["Bobby disarms the trap on Ornate Chest.", "You win 5 Gold from the A Reliquary of Pit.", "Your share of 5 Gold from the Ornate Chest is 1 Gold."] { assert!(parse_line(s, "Hero").is_none(), "{s}"); }
    assert_eq!(p("Alas, you have died from pain and suffering."), Event::Kill { by: "Unknown", who: "Hero" }); assert_eq!(p("Alas, Bobby has died from pain and suffering."), Event::Kill { by: "Unknown", who: "Bobby" });
    assert_eq!(p("Scout has joined the group."), Event::Joined("Scout")); assert_eq!(p("You form a group with Elna Sharptooth."), Event::Joined("Elna Sharptooth"));
    for s in ["The group has disbanded.", "You have left the group."] { assert_eq!(p(s), Event::Alone); }
    assert_eq!(p("Guildmate: Scout has logged in ( 135 Beastlord / 135 Provisioner )."), Event::Class { name: "Scout", class: "Beastlord" });
    for s in ["A rat takes reprisal damage!", "Your target's stoneskin absorbed 1,556,067,559 points of damage!", "Hello there."] { assert_eq!(parse_line(s, "Hero"), None, "{s}"); }
}
#[test] fn hit_with_no_attacker() {
    let d = dmg("Tank is hit for 9.3B falling damage."); assert_eq!((d.0.as_str(), d.1.as_deref(), d.2.as_str()), ("Unknown", Some("falling"), "Tank")); close(d.3, 9.3e9);
    assert_eq!(dmg("YOU are hit for 5 falling damage.").2, "Hero"); assert_eq!(dmg("Tank is hit by Fungal Drip for 7 poison damage.").1.as_deref(), Some("Fungal Drip"));
}
#[test] fn channeler_takes_part_of_a_hit() {
    for (s, d) in [("Archer reduces the damage from a rat to Tank by 30706909.", "Tank"), ("Archer reduces the damage from Lord of the Pit to YOU by 30706909.", "Hero")] {
        match p(s) { Event::Ward { src, dst, amount } => { assert_eq!((src.name, src.ability, dst), ("Archer", Some("Interception"), d)); close(amount, 30706909.0); } e => panic!("{e:?}") }
    }
}
#[test] fn a_target_that_vanished_has_no_name() { let d = dmg("Tank's Bash hits  for a critical of 5.0T crushing damage."); assert_eq!((d.0.as_str(), d.2.as_str()), ("Tank", "Unknown")); close(d.3, 5e12); }
#[test] fn taunts_and_drains() {
    let f = |s| match p(s) { Event::Provoke { src, dst, .. } => (src.name.to_string(), src.ability.unwrap().to_string(), dst.to_string()), e => panic!("{e:?}") };
    let x = |a: &str, b: &str, c: &str| (a.to_string(), b.to_string(), c.to_string());
    assert_eq!(f("Tank's Taunt increases THEIR hate with a rat for a critical of 26.6B threat."), x("Tank", "Taunt", "a rat"));
    assert_eq!(f("Tank's Slip reduces THEIR hate position with Lord of the Pit for 1 position."), x("Tank", "Slip", "Lord of the Pit"));
    assert_eq!(f("YOUR Evade reduces YOUR hate with a rat for a critical of 1.5B threat."), x("Hero", "Evade", "a rat"));
    assert_eq!(f("Grak's Mortal Coil zaps YOU draining 3.5T points of power."), x("Grak", "Mortal Coil", "Hero"));
    assert_eq!(f("YOUR Siphon freezes a rat draining 1.9B points of power."), x("Hero", "Siphon", "a rat"));
}
