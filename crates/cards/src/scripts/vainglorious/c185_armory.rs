//! SPEC §8.16 VG #185 Armory (R7776006, R7772001, R7776000, R5865100, R9131017, R767000).
//! Aura: its controller's Units, itself included, have Armor `armor` (§10.4 layer 5, summed with every other
//! Armor). It has Indestructible while another friendly Unit shares its lane (`shares_lane_with_ally`,
//! R9131017); before #9131 (`script_before_9131`) that was E30's `laneWard` (R7772001), its controller's other
//! Units Immune instead. Its hero's immunity a hero guard capping each hit at 0
//! while `standing_named` counts `HERO_IMMUNE_AT` Armories. Death: one random Minion (`summon_random_minions`),
//! Radiant on the Radiant face.

use jackioh_engine::prelude::*;

use crate::live_counts::{anywhere, of_goal};
use crate::minions::summon_random_minions;

pub const ID: &str = "vainglorious-185";

/// "While you have 3 or more Armories".
const HERO_IMMUNE_AT: i32 = 3;

/// R7772001: its controller's hero Immune to damage while they have `HERO_IMMUNE_AT` Armories acting.
fn hero_immune() -> HeroGuardHook {
    read_hook(|args: HookArgs<'_>| {
        if standing_named(args.state, args.self_.controller, ID) < param_or(&args, "armoriesHeld", HERO_IMMUNE_AT) {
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
        preview: Some(anywhere(|ctx| {
            let armories = standing_named(ctx.state, ctx.controller, ID);
            [of_goal("or more", armories, param_or(ctx, "armoriesHeld", HERO_IMMUNE_AT))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, false),
        radiant: face(true, false),
    }
}

pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: face(false, true),
        radiant: face(true, true),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, script_before_9131};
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
        for (radiant, armor) in [(false, 1), (true, 2)] {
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
        assert_eq!(armor_of(&s, P1, 3), 2);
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

    const STURDY: &str = "stand-in (1) 1/20";

    /// An Armory in backrow `armory_lane` beside its controller's 1/20 Units in lanes 2 and 3.
    fn beside(radiant: bool, armory_lane: i32) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "field": [{ "def": ID, "radiant": radiant }, STURDY, STURDY], "hand": [FILLER], "library": filler(4) },
            "p2": { "hand": [HIT_JOB], "library": filler(4), "mana": 10 },
        }));
        let armory = s.card(ID).id.clone();
        crate::stand_in_backrow(&mut s, &armory, armory_lane);
        s
    }

    fn indestructible(s: &Scenario) -> bool {
        has_keyword(&s.stats(ID).keywords, KeywordKind::Indestructible)
    }

    /// Marks `id` destroyed, then ends the turn, whose death check settles it (§4.5 step 1).
    fn destroy_and_settle(s: &mut Scenario, id: &str) {
        run_as(
            s,
            jackioh_engine::effects::destroy(json_as(json!({ "target": { "of": "instance", "instanceId": id } }))),
            P2,
        );
        s.end_turn();
    }

    fn destroy_armory(s: &mut Scenario) {
        let armory = s.card(ID).id.clone();
        destroy_and_settle(s, &armory);
    }

    /// The damage its lane 2 and 3 Units take from 10 each.
    fn hit_for_10(s: &mut Scenario) -> [i32; 2] {
        [2, 3].map(|lane| {
            let body = s.unit_at(P1, lane).id;
            run_as(
                s,
                jackioh_engine::effects::damage(json_as(json!({
                    "to": { "of": "instance", "instanceId": body },
                    "amount": 10,
                }))),
                P2,
            );
            s.card(&body).damage
        })
    }

    #[test]
    fn r9131017_it_is_indestructible_while_a_friendly_unit_shares_its_lane() {
        for radiant in [false, true] {
            let mut s = beside(radiant, 2);
            assert!(indestructible(&s), "radiant {radiant}");
            destroy_armory(&mut s);
            assert_eq!(s.card(ID).damage, 0);
            assert!(s.backrow(P1, 2).is_some_and(|card| card.def_id == ID), "radiant {radiant}: it survives");
            let mut s = beside(radiant, 1);
            assert!(!indestructible(&s), "radiant {radiant}: lane 1 holds no friend");
            destroy_armory(&mut s);
            s.expect_in_zone(ID, "graveyard");
        }
    }

    #[test]
    fn r9131017_losing_the_friend_ends_it_and_an_enemy_unit_is_none() {
        let mut s = beside(false, 2);
        let friend = s.unit_at(P1, 2).id;
        destroy_and_settle(&mut s, &friend);
        s.expect_in_zone(&friend, "graveyard");
        assert!(!indestructible(&s));
        let s = scenario(json!({
            "p1": { "field": [ID], "hand": [FILLER], "library": filler(4) },
            "p2": { "field": [BODY], "hand": [FILLER], "library": filler(4) },
        }));
        assert!(!indestructible(&s), "an enemy Unit across from it");
    }

    #[test]
    fn r9131017_two_armories_in_one_lane_guard_each_other() {
        let mut s = scenario(json!({
            "p1": { "field": [ID, ID], "hand": [FILLER], "library": filler(4) },
            "p2": idle(),
        }));
        let (first, second) = (s.unit_at(P1, 1).id, s.unit_at(P1, 2).id);
        let guarded = |s: &Scenario, id: &str| has_keyword(&s.stats(id).keywords, KeywordKind::Indestructible);
        assert!(!guarded(&s, &first) && !guarded(&s, &second));
        crate::stand_in_backrow(&mut s, &second, 1);
        assert!(guarded(&s, &first) && guarded(&s, &second));
    }

    #[test]
    fn r9131017_its_controllers_other_units_are_no_longer_immune() {
        for (radiant, armor) in [(false, 1), (true, 2)] {
            assert_eq!(hit_for_10(&mut beside(radiant, 2)), [10 - armor; 2], "radiant {radiant}");
        }
    }

    #[test]
    fn r7772001_r767000_the_kept_script_makes_its_other_units_immune_with_a_friendly_unit_in_its_lane() {
        crate::under_kept(ID, script_before_9131(), || {
            for (radiant, armor) in [(false, 1), (true, 2)] {
                let mut s = beside(radiant, 2);
                assert!(!indestructible(&s), "radiant {radiant}");
                assert_eq!(hit_for_10(&mut s), [0, 0], "Immune, the one beyond its lane too");
                destroy_armory(&mut s);
                s.expect_in_zone(ID, "graveyard");
                assert_eq!(hit_for_10(&mut beside(radiant, 1)), [10 - armor; 2], "none in its lane");
            }
        });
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
