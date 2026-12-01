//! C+ #13 Mommy Barker (SPEC §8.7 row 13, R8, R97, R60, R386, §4.5).
//! The pool is C+ #12's eight Pancake tokens, on their base faces; a full hand burns it. Radiant's Death
//! fires on both deaths.

use jackioh_engine::effects::add_random_from_catalog;
use jackioh_engine::prelude::*;

pub const ID: &str = "classicplus-013";

pub fn script() -> CardScripts {
    let base = Script {
        death: Some(hook(|ctx| {
            vec![add_random_from_catalog(json_as(json!({
                "query": { "tags": ["Pancake", "Token"] },
                "count": param(&*ctx, "tokens"),
            })))]
        })),
        ..Script::default()
    };
    CardScripts {
        // Same script on both faces.
        radiant: base.clone(),
        base,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::testkit::*;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const MOMMY: &str = "classicplus-013";
    const MENACE: &str = "core-019"; // Midrange Menace
    const FLOOD: &str = "core-017"; // Flood
    const COLLATERAL: &str = "core-034"; // Collateral Damage
    const FILLER: &str = "core-005";

    use crate::scenario;

    use crate::js;

    fn pancake_tokens() -> Vec<String> {
        (1..=8).map(|k| format!("classicplus-012-{k}")).collect()
    }

    fn names_a_pancake_token(text: &str) -> bool {
        (0..=9).any(|digit| text.contains(&format!("classicplus-012-{digit}")))
    }

    fn pancakes_in(s: &Scenario) -> Vec<String> {
        let tokens = pancake_tokens();
        s.hand(P1)
            .into_iter()
            .map(|card| card.def_id)
            .filter(|id| tokens.contains(id))
            .collect()
    }

    fn dies_attacking(radiant: bool, hand: Vec<&str>) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": hand, "field": [{ "def": MOMMY, "radiant": radiant }], "library": [FILLER] },
            "p2": { "hand": [FILLER], "field": [MENACE] },
        }));
        s.attack(MOMMY, MENACE);
        s
    }

    mod base {
        use super::*;

        #[test]
        fn death_adds_one_random_pancake_token_to_your_hand() {
            let mut s = dies_attacking(false, vec![FILLER]);
            s.expect_in_zone(MOMMY, "graveyard");
            assert_eq!(pancakes_in(&s).len(), 1);
        }

        #[test]
        fn r97_the_token_is_hidden_from_the_opponent() {
            let s = dies_attacking(false, vec![FILLER]);
            assert!(!names_a_pancake_token(&js(&s.view(P2)).to_string()));
        }

        #[test]
        fn a_bounce_adds_nothing() {
            let mut s = scenario(json!({
                "p1": { "hand": [FLOOD, FILLER], "field": [MOMMY], "library": [FILLER] },
                "p2": { "hand": [FILLER] },
            }));
            s.play(FLOOD, json!({}));
            s.expect_in_zone(MOMMY, "hand");
            assert!(pancakes_in(&s).is_empty());
        }

        #[test]
        fn exile_adds_nothing_it_never_dies() {
            let mut s = scenario(json!({
                "p1": { "hand": [COLLATERAL, FILLER], "field": [MOMMY], "library": [FILLER], "mana": 8 },
                "p2": { "hand": [FILLER], "library": [FILLER] },
            }));
            let mommy = s.card(MOMMY).id.clone();
            s.play(COLLATERAL, json!({ "targets": [{ "pick": "instance", "instanceId": mommy }] }));
            s.expect_in_zone(MOMMY, "exile");
            assert!(pancakes_in(&s).is_empty());
        }

        #[test]
        fn a_full_hand_burns_it() {
            let s = dies_attacking(false, vec![FILLER; HAND_CAP as usize]);
            assert!(pancakes_in(&s).is_empty());
            let tokens = pancake_tokens();
            assert!(
                s.events()
                    .iter()
                    .any(|event| matches!(event, GameEvent::Burned { def_id, .. } if tokens.contains(def_id)))
            );
        }

        #[test]
        fn r386_the_count_reads_through_param_an_upgrade_adds_2() {
            let mut s = scenario(json!({
                "p1": { "hand": [FILLER], "field": [MOMMY], "library": [FILLER] },
                "p2": { "hand": [FILLER], "field": [MENACE] },
            }));
            step_param(s.card_mut(MOMMY), "tokens", 1);
            s.attack(MOMMY, MENACE);
            assert_eq!(pancakes_in(&s).len(), 2);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn four_2_with_reborn_a_token_on_each_of_both_deaths_r8() {
            let mut s = scenario(json!({
                "p1": { "hand": [FILLER], "field": [{ "def": MOMMY, "radiant": true }], "library": [FILLER] },
                "p2": { "hand": [FILLER], "field": [MENACE] },
            }));
            s.expect_stats(MOMMY, json!({ "attack": 4, "health": 2 }));
            assert!(s.stats(MOMMY).keywords.contains(&Keyword::Reborn));
            s.attack(MOMMY, MENACE); // first death: Reborn brings it back
            assert_eq!(pancakes_in(&s).len(), 1);
            assert_eq!(s.unit(P1, 1).map(|card| card.def_id).as_deref(), Some(MOMMY));
            s.end_turn().end_turn();
            let reborn = s.unit(P1, 1).map(|card| card.id).unwrap_or_else(|| MOMMY.to_string());
            s.attack(&reborn, MENACE); // second death
            assert_eq!(pancakes_in(&s).len(), 2);
            // §5.1: added on their base faces.
            let tokens = pancake_tokens();
            assert!(
                s.hand(P1)
                    .iter()
                    .filter(|card| tokens.contains(&card.def_id))
                    .all(|card| !card.radiant)
            );
        }
    }
}
