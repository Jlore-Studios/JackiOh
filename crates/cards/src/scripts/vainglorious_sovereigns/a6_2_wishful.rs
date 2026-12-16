//! SPEC §8.16 VS #A6.2 Wishful, an Artifact (R6063414, R6063402, R6063204, R65, §2.4).
//! A cost aura from its zone on its seat's Wishing Wells, named by catalog id (Meditative #97.2, `CostRule.defIds`,
//! R6063402): they cost (0), a "costs (N)" set (R65). Start of game (R6063204): one Wishing Well added to its
//! seat's hand, Radiant on the Radiant face; a full hand burns it (§2.4).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-a6-2";

/// Wishing Well, Meditative #97.2.
const WISHING_WELL: &str = "meditative-097-2";
/// "Your Wishing Wells cost (0)."
const WELL_PRICE: i32 = 0;

fn wishful(radiant: bool) -> Script {
    Script {
        cost_aura: Some(read_hook(|_args: CostAuraArgs<'_>| -> Vec<CostAura> {
            vec![CostAura {
                rule: CostRule {
                    def_ids: Some(vec![WISHING_WELL.to_string()]),
                    set_to: Some(WELL_PRICE),
                    ..CostRule::default()
                },
                whose: CostAuraWhose::Yours,
                ban: None,
            }]
        })),
        start_of_game: Some(hook(move |_ctx| {
            vec![add_to_hand(AddToHandArgs {
                def_id: Some(WISHING_WELL.to_string()),
                radiant: Some(radiant),
                ..AddToHandArgs::default()
            })]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: wishful(false),
        radiant: wishful(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::{ID, WISHING_WELL};

    /// p1's Wishing Wells in hand: (Radiant, what it costs now).
    fn wells(s: &Scenario, player: PlayerId) -> Vec<(bool, i32)> {
        s.hand(player)
            .iter()
            .filter(|card| card.def_id == WISHING_WELL)
            .map(|card| (card.radiant, effective_cost(s.state(), card, CostOptions::default())))
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r6063414_start_of_game_adds_a_wishing_well_that_costs_0() {
            let s = crate::begun_with_artifacts("wishful", &[(ID, false)], &[]);
            assert_eq!(wells(&s, P1), vec![(false, 0)]);
            assert!(wells(&s, P2).is_empty(), "the opponent gets none");
        }

        #[test]
        fn r6063402_only_its_seats_wishing_wells_cost_0() {
            let s = crate::scenario(json!({
                "seed": "wishful-price",
                "p1": {
                    "hand": [WISHING_WELL, "core-005"],
                    "library": crate::filler(4),
                    "artifacts": [{ "def": ID }],
                },
                "p2": { "hand": [WISHING_WELL], "library": crate::filler(4) },
            }));
            assert_eq!(wells(&s, P1), vec![(false, 0)]);
            assert_eq!(wells(&s, P2), vec![(false, 1)], "the opponent's costs its (1)");
            let stockpile = must(s.hand(P1).into_iter().find(|card| card.def_id == "core-005"), "Stockpile");
            assert_eq!(effective_cost(s.state(), &stockpile, CostOptions::default()), 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r6063414_start_of_game_adds_a_radiant_wishing_well_that_costs_0() {
            let s = crate::begun_with_artifacts("wishful-radiant", &[(ID, true)], &[]);
            assert_eq!(wells(&s, P1), vec![(true, 0)]);
        }
    }
}
