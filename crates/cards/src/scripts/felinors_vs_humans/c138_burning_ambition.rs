//! SPEC §8.14 FvH #138 Plagiarized: Burning Ambition (R2195003, R4577000, R68, §2.2, §2.3, §6.2, §8.13).
//! A copy of IA #67 as of the set's founding (FV4), not a re-export; no change. Core #6 Mana Well's shape with a
//! price: at its controller's start of turn (§2.2, §6.2, R68) `damage` to its hero, then `mana` gained this
//! turn (`gain_mana`, §2.3), in the text's order.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-138";

pub fn script() -> CardScripts {
    let base = Script {
        start_of_turn: Some(hook(|ctx| {
            vec![
                damage(json_as(
                    json!({ "to": { "of": "selfHero" }, "amount": param(&*ctx, "damage") }),
                )),
                gain_mana(json_as(json!({ "amount": param(&*ctx, "mana") }))),
            ]
        })),
        ..Script::default()
    };
    // Same script: the Radiant face's 2 is its declared `mana`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

// FvH #138 — SPEC §8.14 row 138; IA #67's tests (SPEC §8.13 row 67), on this card.
#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use crate::scenario;

    fn turn_starts(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "backrow": [{ "def": ID, "radiant": radiant }],
                "library": crate::filler(2),
            },
            "p2": { "library": crate::filler(2) },
        }));
        s.start_turn();
        s
    }

    mod base {
        use super::*;

        #[test]
        fn at_your_start_of_turn_2_to_your_hero_and_1_mana() {
            let mut s = turn_starts(false);
            s.expect_health(P1, HERO_HEALTH - 2);
            s.expect_health(P2, HERO_HEALTH);
            s.expect_mana(P1, 5);
        }

        #[test]
        fn r68_nothing_at_the_opponents_start_of_turn() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [ID], "library": crate::filler(2) },
                "p2": { "library": crate::filler(2) },
            }));
            s.start_turn();
            s.expect_health(P1, HERO_HEALTH);
            s.expect_mana(P1, 4);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn at_your_start_of_turn_2_to_your_hero_and_2_mana() {
            let mut s = turn_starts(true);
            s.expect_health(P1, HERO_HEALTH - 2);
            s.expect_mana(P1, 6);
        }
    }
}
