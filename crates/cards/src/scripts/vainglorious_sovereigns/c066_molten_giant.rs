//! SPEC §8.16 VS #66 Molten Giant (R6063100, R55, R65, R290, R4285000, R767000).
//! Mulch Muncher's `cost` hook (C+ #64, R55): its printed cost less `discount` for each point its player's
//! hero stands below that hero's starting health (`starting_health_of`, R290: a handicap's or a Duos seat's
//! own), floored at 0, where a play takes it from (its hand, or its graveyard under its Radiant Flashback,
//! where a play costs at least (1), R4285000); elsewhere its printed cost (R65). The printed cost is the
//! definition's the game folds under (R767000). Flashback is catalog data.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-066";

pub fn script() -> CardScripts {
    let base = Script {
        cost: Some(cost_hook(|CostArgs { state, instance }| {
            let printed_cost = query_cost(def_of(Some(state), ID));
            let at = &instance.zone;
            let for_play = matches!(at, Zone::Hand { .. })
                || (matches!(at, Zone::Graveyard { .. }) && playable_from_graveyard(state, instance));
            if !for_play {
                return printed_cost;
            }
            let player = at.player();
            let missing = (starting_health_of(state, player) - hero_of(state, player).health).max(0);
            let discount = param(
                &HookArgs {
                    state,
                    self_: instance,
                    radiant: instance.radiant,
                },
                "discount",
            );
            (printed_cost - discount * missing).max(0)
        })),
        ..Script::default()
    };
    // The same hook: the Radiant face's Flashback is catalog data.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::P1;
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::scenario;

    const STOCKPILE: &str = "core-005"; // Stockpile

    fn held(radiant: bool, health: i32) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, STOCKPILE],
                "health": health,
                "library": crate::filler(4),
            },
            "p2": { "hand": [STOCKPILE], "library": crate::filler(4) },
        }))
    }

    fn cost_of(s: &Scenario) -> i32 {
        effective_cost(s.state(), s.card(ID), Default::default())
    }

    fn printed() -> i32 {
        query_cost(&crate::card_def(ID))
    }

    mod base {
        use super::*;

        #[test]
        fn r55_it_costs_1_less_for_each_health_your_hero_is_missing() {
            let s = held(false, HERO_HEALTH - 10);
            assert_eq!(cost_of(&s), printed() - 10);
        }

        #[test]
        fn r55_at_full_health_it_costs_its_printed_cost_and_above_it_no_more() {
            assert_eq!(cost_of(&held(false, HERO_HEALTH)), printed());
            assert_eq!(cost_of(&held(false, HERO_HEALTH + 5)), printed());
        }

        #[test]
        fn r55_the_cost_floors_at_0_and_it_is_played_for_free() {
            let mut s = held(false, 1);
            assert_eq!(cost_of(&s), 0);
            s.state_mut().players[P1].mana.current = 0;
            s.play(ID, json!({}));
            s.expect_in_zone(ID, "field");
            s.expect_stats(ID, json!({ "attack": 8, "health": 8 }));
        }

        #[test]
        fn r4587004_a_handicap_hero_counts_from_its_starting_health() {
            let mut s = held(false, 30);
            s.state_mut().players[P1].handicap = Some(Handicap {
                hero_health: Some(40),
                ..HUMAN_HANDICAP
            });
            assert_eq!(cost_of(&s), printed() - 10);
        }

        #[test]
        fn r65_in_the_graveyard_without_flashback_it_costs_its_printed_cost() {
            let s = scenario(json!({
                "p1": { "graveyard": [ID], "hand": [STOCKPILE], "health": 10, "library": crate::filler(4) },
                "p2": { "hand": [STOCKPILE], "library": crate::filler(4) },
            }));
            assert!(!has_flashback(s.state(), s.card(ID)));
            assert_eq!(cost_of(&s), printed());
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r55_the_radiant_face_is_discounted_the_same() {
            let s = held(true, HERO_HEALTH - 10);
            assert_eq!(cost_of(&s), printed() - 10);
        }

        #[test]
        fn r4285000_under_flashback_it_is_discounted_in_the_graveyard_too() {
            let s = scenario(json!({
                "p1": {
                    "graveyard": [{ "def": ID, "radiant": true }],
                    "hand": [STOCKPILE],
                    "health": HERO_HEALTH - 10,
                    "library": crate::filler(4),
                    "mana": 10,
                },
                "p2": { "hand": [STOCKPILE], "library": crate::filler(4) },
            }));
            assert!(has_flashback(s.state(), s.card(ID)));
            assert_eq!(cost_of(&s), printed() - 10);
            assert!(s.can_play(ID), "a graveyard play is offered");
        }
    }
}
