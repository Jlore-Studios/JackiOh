//! S #12 Otherworldly Nightmare (SPEC §8.10 row S 12; §2.4, ST8, R1837000).
//! Three `add_to_hand`s in `TOKENS` order, a full hand burning what does not fit (§2.4); the Radiant face
//! adds all three Radiant, ST8's fix of the designer's copy of C+ #32's line, never Execute, Brawl or
//! Blade Storm (R275).

use jackioh_engine::effects::add_to_hand;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-012";

/// S #12.1, #12.2 and #12.3, in the order added.
const TOKENS: [&str; 3] = ["stinkyscape-012-1", "stinkyscape-012-2", "stinkyscape-012-3"];

fn otherworldly_nightmare(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            TOKENS
                .iter()
                .map(|def_id| {
                    let mut args = json!({ "defId": def_id });
                    if radiant {
                        args["radiant"] = json!(true);
                    }
                    add_to_hand(json_as(args))
                })
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: otherworldly_nightmare(false),
        radiant: otherworldly_nightmare(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    use crate::{def_ids, scenario};

    const P1: PlayerId = PlayerId::P1;

    const NIGHTMARE: &str = "stinkyscape-012";
    const DEATH: &str = "stinkyscape-012-1";
    const PAIN: &str = "stinkyscape-012-2";
    const SCREAM: &str = "stinkyscape-012-3";
    const FILLER: &str = "core-005";

    #[test]
    fn it_costs_4_on_both_faces() {
        for radiant in [false, true] {
            let s = scenario(json!({
                "p1": { "hand": [{ "def": NIGHTMARE, "radiant": radiant }] },
                "p2": { "hand": [FILLER] },
            }));
            assert_eq!(effective_cost(s.state(), s.card(NIGHTMARE), Default::default()), 4, "radiant {radiant}");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn adds_a_death_a_pain_and_a_scream_in_that_order() {
            let mut s = scenario(json!({ "p1": { "hand": [NIGHTMARE, FILLER] }, "p2": { "hand": [FILLER] } }));

            s.play(NIGHTMARE, json!({}));

            assert_eq!(def_ids(&s.hand(P1)), [FILLER, DEATH, PAIN, SCREAM]);
            assert!(s.hand(P1).iter().all(|card| !card.radiant));
        }

        #[test]
        fn r4_a_full_hand_burns_them() {
            crate::register_all();
            let mut hand = vec![json!(NIGHTMARE)];
            hand.extend((0..9).map(|_| json!(FILLER)));
            let mut s = scenario(json!({ "p1": { "hand": hand }, "p2": { "hand": [FILLER] } }));

            s.play(NIGHTMARE, json!({}));

            let held = def_ids(&s.hand(P1));
            assert_eq!(held.len(), 10);
            assert_eq!(held[9], DEATH);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn adds_all_three_radiant_and_no_execute_brawl_or_blade_storm() {
            let mut s = scenario(json!({
                "p1": { "hand": [{ "def": NIGHTMARE, "radiant": true }, FILLER] },
                "p2": { "hand": [FILLER] },
            }));

            s.play(NIGHTMARE, json!({}));

            let fresh: Vec<CardInstance> =
                s.hand(P1).into_iter().filter(|card| card.def_id != FILLER).collect();
            let ids: Vec<String> = fresh.iter().map(|card| card.def_id.clone()).collect();
            assert_eq!(ids, [DEATH, PAIN, SCREAM]);
            assert!(fresh.iter().all(|card| card.radiant));
            for id in ["classicplus-032-1", "classicplus-032-2", "classicplus-032-3"] {
                assert!(!ids.contains(&id.to_string()), "no {id}");
            }
        }
    }
}
