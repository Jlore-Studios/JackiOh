//! S #3 Meteor (SPEC §8.10 row S 3; §3.1, §4.4, §6.3 Lock, R81, R1848001, R4453000, R5691005, R767000,
//! R9386000).
//! One `damage` whose `trampleOnto` sends the excess onto the Units beside the target in its row on its
//! side (§3.1), the first drawn from the match rng when there are two, each taking only up to its
//! Health; a neighbour Immune to Spells is passed by, one that takes the hit whole stops the rest, and
//! with none the excess is lost. The Radiant `adjacentAndHero` sends what passes on to the target's
//! controller's hero. Then `lock` on every zone the target fills in its row: a target the hit killed still stands there
//! until the state check.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-003";

/// R81.
fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }))]
}

/// R1848001.
fn meteor(onto: &'static str) -> Script {
    Script {
        targets: targets(),
        cry: Some(hook(move |ctx| {
            vec![
                damage(json_as(json!({
                    "to": { "of": "chosen" },
                    "amount": param(&*ctx, "damage"),
                    "trampleOnto": onto,
                }))),
                lock(json_as(json!({ "zone": { "of": "chosen" } }))),
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: meteor("adjacent"),
        radiant: meteor("adjacentAndHero"),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const METEOR: &str = "stinkyscape-003";
    const GENN: &str = "stand-in (4) 14/14 R42/42";
    const JILLIAX: &str = "core-056"; // Jilliax: Divine Shield

    fn hero_health(s: &Scenario, player: PlayerId) -> i32 {
        s.state().players[player].hero.health
    }

    fn has_divine_shield(s: &Scenario, card: &CardInstance) -> bool {
        s.stats(card)
            .keywords
            .iter()
            .any(|keyword| keyword.kind() == KeywordKind::DivineShield)
    }

    fn meteor_board(radiant: bool, units: Value) -> Scenario {
        scenario(json!({
            "p1": { "hand": [card_spec(METEOR, radiant), FILLER] },
            "p2": { "hand": [FILLER], "field": units, "library": filler(4) },
        }))
    }

    /// R4453000: three Vanillas, lane 1 stamped Dormant white-box (as the engine's tests do); returned in
    /// lane order.
    fn dormant_board(seed: &str, radiant: bool) -> (Scenario, [CardInstance; 3]) {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [card_spec(METEOR, radiant), FILLER] },
            "p2": { "hand": [FILLER], "field": [VANILLA, VANILLA, VANILLA], "library": filler(4) },
        }));
        let units = [1, 2, 3].map(|lane| s.unit_at(P2, lane));
        s.card_mut(&units[0]).slumber = Some(Slumber { turns: Some(2) });
        (s, units)
    }

    mod base {
        use super::*;

        #[test]
        fn r1848001_12_tramples_onto_both_neighbours() {
            let mut s = meteor_board(false, json!([VANILLA, VANILLA, VANILLA]));
            let units: Vec<CardInstance> = (1..=3).map(|lane| s.unit_at(P2, lane)).collect();

            s.play(METEOR, json!({ "targets": pick::instance(&units[1]) }));

            // 4 to the target and 4 to each neighbor: the 12 spent whole.
            for unit in &units {
                s.expect_in_zone(unit, "graveyard");
            }
            assert_eq!(hero_health(&s, P2), HERO_HEALTH);
        }

        #[test]
        fn a_divine_shield_neighbour_stops_it() {
            let mut s = meteor_board(
                false,
                json!([
                    { "def": VANILLA, "lane": 1 },
                    { "def": JILLIAX, "lane": 2 },
                    { "def": VANILLA, "lane": 3 },
                ]),
            );
            let target = s.unit_at(P2, 1);
            let shielded = s.unit_at(P2, 2);
            let past_it = s.unit_at(P2, 3);

            s.play(METEOR, json!({ "targets": pick::instance(&target) }));

            s.expect_in_zone(&target, "graveyard");
            s.expect_in_zone(&shielded, "field");
            assert_eq!(s.card(&shielded).damage, 0, "its shield takes the hit whole");
            assert!(!has_divine_shield(&s, &shielded));
            assert_eq!(s.card(&past_it).damage, 0, "lane 3 is beside lane 2, not the target");
        }

        #[test]
        fn an_immune_neighbour_is_passed_by() {
            let mut s = meteor_board(false, json!([VANILLA, VANILLA, VANILLA]));
            let immune = s.unit_at(P2, 1);
            let target = s.unit_at(P2, 2);
            let other = s.unit_at(P2, 3);
            s.card_mut(&immune).granted_keywords.push(Keyword::ImmuneToSpells);

            s.play(METEOR, json!({ "targets": pick::instance(&target) }));

            s.expect_in_zone(&target, "graveyard");
            s.expect_in_zone(&immune, "field");
            assert_eq!(s.card(&immune).damage, 0);
            s.expect_in_zone(&other, "graveyard");
        }

        #[test]
        fn r4453000_a_dormant_neighbour_is_passed_by() {
            // §6.1 Dormant: no neighbour, so on every seed the 11 left go on to lane 3.
            for n in 0..8 {
                let (mut s, [sleeper, target, other]) = dormant_board(&format!("meteor-dormant-{n}"), false);
                s.play(METEOR, json!({ "targets": pick::instance(&target) }));
                s.expect_in_zone(&target, "graveyard");
                s.expect_in_zone(&other, "graveyard");
                s.expect_in_zone(&sleeper, "field");
                assert_eq!(s.card(&sleeper).damage, 0, "seed {n}");
            }
        }

        #[test]
        fn with_no_neighbour_the_excess_is_lost() {
            let mut s = meteor_board(false, json!([{ "def": VANILLA, "lane": 3 }]));
            let target = s.unit_at(P2, 3);

            s.play(METEOR, json!({ "targets": pick::instance(&target) }));

            s.expect_in_zone(&target, "graveyard");
            assert_eq!(hero_health(&s, P2), HERO_HEALTH);
        }

        fn no_play_into(s: &Scenario, lane: i32) -> bool {
            let plays: Vec<Option<ZoneChoice>> = s
                .plays_of(VANILLA)
                .iter()
                .filter_map(|action| match action {
                    ActionBody::Play { zone, .. } => Some(*zone),
                    _ => None,
                })
                .collect();
            assert!(!plays.is_empty(), "the Unit has other zones to go to");
            plays
                .iter()
                .all(|zone| {
                    *zone
                        != Some(ZoneChoice {
                            row: Row::Units,
                            lane,
                            player: None,
                            place: None,
                        })
                })
        }

        fn locked_event(s: &Scenario, lane: i32) -> bool {
            s.last_events().iter().any(|event| {
                matches!(
                    event,
                    GameEvent::Locked { player: P2, row: Row::Units, lane: at } if *at == lane
                )
            })
        }

        #[test]
        fn the_zone_is_locked_whether_it_died_or_not() {
            let mut s = scenario(json!({
                "p1": { "hand": [METEOR, FILLER], "library": filler(4) },
                "p2": { "hand": [VANILLA, FILLER], "field": [{ "def": VANILLA, "lane": 2 }], "library": filler(4) },
            }));
            let killed = s.unit_at(P2, 2);
            s.play(METEOR, json!({ "targets": pick::instance(&killed) }));
            s.expect_in_zone(&killed, "graveyard");
            assert!(locked_event(&s, 2));
            s.end_turn();
            assert_eq!(s.state().active, P2);
            assert!(no_play_into(&s, 2));

            let mut s = scenario(json!({
                "p1": { "hand": [METEOR, FILLER] },
                "p2": { "hand": [FILLER], "field": [{ "def": GENN, "radiant": true, "lane": 4 }] },
            }));
            let survivor = s.unit_at(P2, 4);
            s.play(METEOR, json!({ "targets": pick::instance(&survivor) }));
            s.expect_in_zone(&survivor, "field");
            // 12 since issue #5691 (R5691005).
            assert_eq!(s.card(&survivor).damage, 12);
            assert!(locked_event(&s, 4));
            assert!(is_locked(
                s.state(),
                ZoneSlot {
                    player: P2,
                    row: Row::Units,
                    lane: 4,
                }
            ));
        }

        /// Meteor on the Unit `def` in lane 2 of p2, made GIGA or wide by `stamp`, then p2's turn.
        fn on_a_big_unit(def: &str, stamp: fn(&mut Scenario, &str)) -> Scenario {
            let mut s = scenario(json!({
                "p1": { "hand": [METEOR, FILLER], "library": filler(4) },
                "p2": { "hand": [VANILLA, FILLER], "field": [{ "def": def, "lane": 2 }], "library": filler(4) },
            }));
            let target = s.unit_at(P2, 2);
            stamp(&mut s, &target.id);
            s.play(METEOR, json!({ "targets": pick::instance(&target) }));
            s.expect_in_zone(&target, "graveyard");
            s
        }

        #[test]
        fn r9386000_a_giga_it_kills_leaves_both_zones_locked() {
            let mut s = on_a_big_unit(VANILLA, crate::stamp_giga);
            assert_eq!(crate::lock_events(&s), ["p2 units 2", "p2 units 3"]);
            assert_eq!(crate::locked_zones(&s), ["p2 units 2", "p2 units 3"], "no backrow zone");
            s.end_turn();
            assert_eq!(s.state().active, P2);
            assert!(no_play_into(&s, 2));
            assert!(no_play_into(&s, 3));
            assert!(!no_play_into(&s, 4));
        }

        #[test]
        fn r9386000_mr_wide_locks_all_three() {
            const MR_WIDE: &str = "vainglorious-071";
            let s = on_a_big_unit(MR_WIDE, crate::stamp_wide);
            assert_eq!(crate::lock_events(&s), ["p2 units 2", "p2 units 3", "p2 units 4"]);
            assert_eq!(crate::locked_zones(&s), ["p2 units 2", "p2 units 3", "p2 units 4"]);
        }

        #[test]
        fn damage_reads_through_param() {
            let mut s = meteor_board(false, json!([{ "def": VANILLA, "lane": 1 }, { "def": GENN, "lane": 2 }]));
            // 12 less its step of 4 (R5691005).
            assert_eq!(degrade_number(&mut s, METEOR, "damage"), 8);
            let target = s.unit_at(P2, 1);
            let genn = s.unit_at(P2, 2);

            s.play(METEOR, json!({ "targets": pick::instance(&target) }));

            s.expect_in_zone(&target, "graveyard");
            // The 4 past the Vanilla's 4 Health trample on.
            assert_eq!(s.stats(&genn).health, 10);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r1848001_12_and_the_rest_hits_its_controllers_hero() {
            const THREE: &str = "stand-in (1) 3/3";
            let mut s = meteor_board(true, json!([THREE, THREE, THREE]));
            let units: Vec<CardInstance> = (1..=3).map(|lane| s.unit_at(P2, lane)).collect();

            s.play(METEOR, json!({ "targets": pick::instance(&units[1]) }));

            for unit in &units {
                s.expect_in_zone(unit, "graveyard");
            }
            // 12 (R5691005) less 3 for each of the three is 3 on their hero.
            assert_eq!(hero_health(&s, P2), HERO_HEALTH - 3);
            assert_eq!(hero_health(&s, P1), HERO_HEALTH);
        }

        #[test]
        fn r4453000_radiant_sends_the_rest_to_the_hero() {
            // 12 less 4 and 4 is 4 on their hero; the Dormant lane 1 takes none.
            for n in 0..8 {
                let (mut s, [sleeper, target, _]) = dormant_board(&format!("meteor-dormant-radiant-{n}"), true);
                s.play(METEOR, json!({ "targets": pick::instance(&target) }));
                assert_eq!(hero_health(&s, P2), HERO_HEALTH - 4, "seed {n}");
                assert_eq!(s.card(&sleeper).damage, 0, "seed {n}");
            }
        }
    }
}
