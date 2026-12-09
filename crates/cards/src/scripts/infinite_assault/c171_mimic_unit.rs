//! SPEC §8.13 IA #171 Mimic Unit (R4577000, R4592000, R4592006).

use jackioh_engine::effects::{GainKeywordsOfArgs, gain_keywords_of};
use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-171";

fn mimic(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            vec![gain_keywords_of(GainKeywordsOfArgs {
                every: if radiant { Some(true) } else { None },
            })]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: mimic(false),
        radiant: mimic(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::testkit::PlayerId::P1;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const FILLER: &str = "core-005";
    const TAUNT_UNIT: &str = "core-019"; // Midrange Menace: Taunt
    const RUSH_UNIT: &str = "core-032"; // Prem Panther: Rush

    /// A Taunt enemy and a Rush enemy: which of the two keywords the Mimic gained.
    fn mimicked_from_two(radiant: bool) -> (bool, bool) {
        let mut s = board(
            radiant,
            json!([{ "def": TAUNT_UNIT, "lane": 1 }, { "def": RUSH_UNIT, "lane": 2 }]),
        );
        s.play(ID, json!({ "zone": 1 }));
        let keywords = s.stats(s.unit_at(P1, 1)).keywords;
        (has_keyword(&keywords, KeywordKind::Taunt), has_keyword(&keywords, KeywordKind::Rush))
    }

    fn board(radiant: bool, enemy_field: Value) -> Scenario {
        scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "mana": 10 },
            "p2": { "hand": [FILLER], "field": enemy_field },
        }))
    }

    mod base {
        use super::*;

        #[test]
        fn r4592006_gains_keywords_of_random_enemy_unit() {
            let mut s = board(false, json!([{ "def": TAUNT_UNIT, "lane": 1 }]));
            s.play(ID, json!({ "zone": 1 }));
            let unit = s.unit_at(P1, 1);
            s.expect_stats(&unit, json!({ "attack": 3, "health": 3 }));
            assert!(has_keyword(&s.stats(&unit).keywords, KeywordKind::Taunt));
        }

        #[test]
        fn r4592006_of_two_enemy_units_takes_one_units_keywords() {
            let (taunt, rush) = mimicked_from_two(false);
            assert!(taunt != rush, "one random enemy Unit's keywords, not both: taunt {taunt}, rush {rush}");
        }

        #[test]
        fn with_no_enemy_units_cry_does_nothing() {
            let mut s = board(false, json!([]));
            s.play(ID, json!({ "zone": 1 }));
            s.expect_stats(s.unit_at(P1, 1), json!({ "attack": 3, "health": 3 }));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4592006_is_6_6_and_gains_keywords_of_every_enemy_unit() {
            let mut s = board(true, json!([{ "def": TAUNT_UNIT, "lane": 1 }]));
            s.play(ID, json!({ "zone": 1 }));
            let unit = s.unit_at(P1, 1);
            s.expect_stats(&unit, json!({ "attack": 6, "health": 6 }));
            assert!(has_keyword(&s.stats(&unit).keywords, KeywordKind::Taunt));
        }

        #[test]
        fn r4592006_radiant_takes_every_enemy_units_keywords() {
            assert_eq!(mimicked_from_two(true), (true, true), "Taunt and Rush both");
        }
    }
}
