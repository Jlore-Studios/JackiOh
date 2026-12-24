//! SPEC §8.16 VG #185 Armory (R7776006, R7772001, R7776000, R5865100, R9131017, R767000).
//! Aura: its controller's Units, itself included, have Armor `armor` (§10.4 layer 5, summed with every other
//! Armor). It has Indestructible while another friendly Unit shares its lane (`shares_lane_with_ally`,
//! R9131017); before #9131 (`script_before_9131`) that was E30's `laneWard` (R7772001), its controller's other
//! Units Immune instead. Its hero's immunity a hero guard capping each hit at 0
//! while `standing_named` counts `HERO_IMMUNE_AT` Armories. Death: one random Minion (`summon_random_minions`),
//! Radiant on the Radiant face.

use jackioh_engine::prelude::*;

use crate::minions::summon_random_minions;

pub const ID: &str = "vainglorious-185";

/// "While you have 3 or more Armories".
const HERO_IMMUNE_AT: i32 = 3;

/// R7772001: its controller's hero Immune to damage while they have `HERO_IMMUNE_AT` Armories acting.
fn hero_immune() -> HeroGuardHook {
    read_hook(|args: HookArgs<'_>| {
        if standing_named(args.state, args.self_.controller, ID) < HERO_IMMUNE_AT {
            return Vec::new();
        }
        vec![HeroGuard {
            cap: Some(0),
            ..HeroGuard::default()
        }]
    })
}

/// R9131017: Indestructible while a friendly Unit shares its lane.
fn guarded() -> ConditionalKeywordsHook {
    read_hook(|args: HookArgs<'_>| {
        if shares_lane_with_ally(args.state, args.self_) {
            vec![Keyword::Indestructible]
        } else {
            vec![]
        }
    })
}

/// R7776006: Armor `armor` on its controller's Units in their units row or standing in a backrow.
fn armor_aura() -> AuraHook {
    aura_hook(|args| {
        let armor = param(&args, "armor");
        vec![AuraEntry {
            applies: Box::new(move |unit: &CardInstance| {
                unit.controller == args.self_.controller && in_units_row_or_standing(args.state, unit)
            }),
            mod_: StatMod {
                keywords: Some(vec![Keyword::Armor { n: armor }]),
                ..StatMod::default()
            },
        }]
    })
}

fn face(radiant: bool, wards: bool) -> Script {
    Script {
        aura: Some(armor_aura()),
        static_flags: wards.then(|| StaticFlags {
            lane_ward: Some(true),
            ..StaticFlags::default()
        }),
        conditional_keywords: (!wards).then(guarded),
        hero_guard: Some(hero_immune()),
        death: Some(hook(move |ctx| summon_random_minions(ctx, 1, radiant, 0))),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, false),
        radiant: face(true, false),
    }
}

/// R767000: before #9131.
pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: face(false, true),
        radiant: face(true, true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const MINIONS: [&str; 4] = [
        "vainglorious-180-1",
        "vainglorious-180-2",
        "vainglorious-180-3",
        "vainglorious-180-4",
    ];
    const BODY: &str = "stand-in (1) 1/1";
    const ARMORED: &str = "stand-in (1) 1/1 Armor 1";

    fn armor_of(s: &Scenario, player: PlayerId, lane: i32) -> i32 {
        let unit = s.unit(player, lane).expect("a unit");
        s.stats(&unit.id)
            .keywords
            .iter()
            .map(|keyword| match keyword {
                Keyword::Armor { n } => *n,
                _ => 0,
            })
            .sum()
    }

    #[test]
    fn r7776006_its_aura_gives_its_controllers_units_and_itself_the_armor() {
        for (radiant, armor) in [(false, 2), (true, 4)] {
            let s = scenario(json!({
                "p1": { "field": [{ "def": ID, "radiant": radiant }, BODY, ARMORED], "hand": [FILLER], "library": filler(4) },
                "p2": { "field": [BODY], "hand": [FILLER], "library": filler(4) },
            }));
            assert_eq!(armor_of(&s, P1, 1), armor, "itself");
            assert_eq!(armor_of(&s, P1, 2), armor);
            assert_eq!(armor_of(&s, P1, 3), armor + 1, "summed with printed Armor");
            assert_eq!(armor_of(&s, P2, 1), 0, "not the enemy's");
        }
    }

    #[test]
    fn r7776006_two_armories_add_their_armor() {
        let s = scenario(json!({
            "p1": { "field": [ID, ID, BODY], "hand": [FILLER], "library": filler(4) },
            "p2": idle(),
        }));
        assert_eq!(armor_of(&s, P1, 3), 4);
    }

    #[test]
    fn r7776000_its_death_summons_a_random_minion() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [HIT_JOB], "library": filler(4), "mana": 10 },
                "p2": { "field": [{ "def": ID, "radiant": radiant }], "hand": [FILLER], "library": filler(4) },
            }));
            let armory = s.card(ID).clone();
            s.play(HIT_JOB, pick::targets(pick::instance(&armory)));
            let minions: Vec<CardInstance> = units_on_field_of(s.state(), P2)
                .into_iter()
                .filter(|unit| MINIONS.contains(&unit.def_id.as_str()))
                .cloned()
                .collect();
            assert_eq!(minions.len(), 1);
            assert_eq!(minions[0].radiant, radiant);
        }
    }

    const RUPTURE: &str = "vainglorious-191-1"; // Rupture Cascade: the damage

    fn cascade_over(armory_lane: i32) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "field": [ID, BODY, BODY], "hand": [FILLER], "library": filler(4) },
            "p2": { "hand": [{ "def": RUPTURE, "radiant": true }], "library": filler(4), "mana": 10 },
        }));
        let armory = s.card(ID).id.clone();
        crate::stand_in_backrow(&mut s, &armory, armory_lane);
        s.end_turn();
        s.play(RUPTURE, json!({}));
        s
    }

    #[test]
    fn r7772001_with_a_friendly_unit_in_its_lane_its_other_units_are_immune() {
        let s = cascade_over(2);
        assert!(
            s.unit(P1, 2).is_some() && s.unit(P1, 3).is_some(),
            "both Immune, the one beyond its lane too"
        );
        let armory = s.stats(ID);
        assert_eq!(
            armory.max_health - armory.health,
            2,
            "the Armory itself is not warded"
        );
    }

    #[test]
    fn r7772001_with_no_friendly_unit_in_its_lane_none_is_immune() {
        let s = cascade_over(1);
        assert!(
            s.unit(P1, 2).is_none() && s.unit(P1, 3).is_none(),
            "2 past Armor 2 kills a 1/1"
        );
    }

    /// A Radiant Armory in backrow `armory_lane`, its 1/20 Units in lanes 2 and 3 each hit for 10.
    fn radiant_ward_over(armory_lane: i32) -> Scenario {
        let sturdy = "stand-in (1) 1/20";
        let mut s = scenario(json!({
            "p1": { "field": [{ "def": ID, "radiant": true }, sturdy, sturdy], "hand": [FILLER], "library": filler(4) },
            "p2": idle(),
        }));
        let armory = s.card(ID).id.clone();
        crate::stand_in_backrow(&mut s, &armory, armory_lane);
        let bodies: Vec<String> = [2, 3].iter().map(|lane| s.unit_at(P1, *lane).id).collect();
        for body in bodies {
            run_as(
                &mut s,
                jackioh_engine::effects::damage(json_as(json!({
                    "to": { "of": "instance", "instanceId": body },
                    "amount": 10,
                }))),
                P2,
            );
        }
        s
    }

    #[test]
    fn r7772001_radiant_with_a_friendly_unit_in_its_lane_its_other_units_are_immune() {
        let s = radiant_ward_over(2);
        for lane in [2, 3] {
            assert_eq!(s.unit_at(P1, lane).damage, 0, "lane {lane}: Immune, the one beyond its lane too");
        }
    }

    #[test]
    fn r7772001_radiant_with_no_friendly_unit_in_its_lane_none_is_immune() {
        let s = radiant_ward_over(1);
        for lane in [2, 3] {
            assert!(s.unit_at(P1, lane).damage > 0, "lane {lane}: 10 is past Armor 4");
        }
    }

    #[test]
    fn r7772001_three_radiant_armories_make_their_hero_immune_and_two_do_not() {
        for (armories, immune) in [(3, true), (2, false)] {
            let mut s = scenario(json!({
                "p1": {
                    "field": vec![json!({ "def": ID, "radiant": true }); armories],
                    "hand": [FILLER],
                    "library": filler(4),
                },
                "p2": idle(),
            }));
            let before = hero_of(s.state(), P1).health;
            run_as(
                &mut s,
                jackioh_engine::effects::damage(json_as(json!({ "to": { "of": "enemyHero" }, "amount": 5 }))),
                P2,
            );
            assert_eq!(
                hero_of(s.state(), P1).health == before,
                immune,
                "{armories} Radiant Armories"
            );
        }
    }

    #[test]
    fn r7772001_three_armories_make_their_hero_immune_and_two_do_not() {
        for (armories, immune) in [(3, true), (2, false)] {
            let mut s = scenario(json!({
                "p1": { "field": vec![ID; armories], "hand": [FILLER], "library": filler(4) },
                "p2": idle(),
            }));
            let before = hero_of(s.state(), P1).health;
            run_as(
                &mut s,
                jackioh_engine::effects::damage(json_as(json!({ "to": { "of": "enemyHero" }, "amount": 5 }))),
                P2,
            );
            assert_eq!(
                hero_of(s.state(), P1).health == before,
                immune,
                "{armories} Armories"
            );
        }
    }
}
