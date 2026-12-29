//! SPEC §8.17 PB #37 Flipside (R9983011, R73, R3546003).

use jackioh_engine::effects::{grant_keyword_cards, swap};
use jackioh_engine::prelude::*;

pub const ID: &str = "puzzlebox-037";

fn flip(rush: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            let rushing = rush.then(|| {
                grant_keyword_cards(json_as(json!({
                    "scope": { "side": "self", "zones": ["field"], "types": ["Unit"] },
                    "keyword": { "kind": "Rush" },
                })))
            });
            [swap(json_as(json!({ "what": "board" })))].into_iter().chain(rushing).collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: flip(false),
        radiant: flip(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn flipped(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "field": ["stand-in (1) 1/1"],
                "lockedUnits": [3],
                "hand": [card_spec(ID, radiant), FILLER],
                "library": filler(2),
                "mana": 5,
            },
            "p2": { "field": [{ "def": "felinorsvshumans-089", "lane": 3 }], "library": filler(2) },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        s.play(ID, json!({}));
        s
    }

    #[test]
    fn r9983011_each_card_keeps_its_lane_and_a_giga_unit_swaps_whole() {
        let mut s = flipped(false);
        let giga = s.unit_at(P1, 3);
        assert_eq!((giga.controller, lanes_of(&giga)), (P1, vec![3, 4]));
        assert!(s.unit(P2, 1).is_some());
        s.expect_refused(|s| s.attack(&giga, s.unit_at(P2, 1)));
    }

    #[test]
    fn radiant_gives_your_units_rush() {
        let mut s = flipped(true);
        let giga = s.unit_at(P1, 3);
        s.attack(&giga, s.unit_at(P2, 1));
        assert!(s.unit(P2, 1).is_none());
    }
}
