//! SPEC §8.16 VG #161 Ocean Tracenami (R7778004, R7778003, R31).
//! The Cry discards its controller's hand (R31), then adds as many random cards of the Traces pool
//! (`query::traces`) as the hand held as the Cry began; the Radiant face's are Radiant.

use jackioh_engine::prelude::*;
use jackioh_engine::query::zone_count;
use jackioh_engine::zones::OffFieldZone;

pub const ID: &str = "vainglorious-161";

fn tracenami(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let held = zone_count(ctx.state, ctx.controller, OffFieldZone::Hand);
            if held == 0 {
                return Vec::new();
            }
            vec![
                discard_hand(json_as(json!({}))),
                add_random_from_catalog(json_as(json!({
                    "query": crate::query::traces(),
                    "count": held,
                    "radiant": radiant,
                }))),
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: tracenami(false),
        radiant: tracenami(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn played(radiant: bool, hand: Value) -> Scenario {
        let mut cards = vec![card_spec(ID, radiant)];
        cards.extend(hand.as_array().cloned().unwrap_or_default());
        let mut s = scenario(json!({
            "p1": { "hand": cards, "library": filler(4), "mana": 10 },
            "p2": idle(),
        }));
        s.play(ID, json!({ "zone": 1 }));
        s
    }

    #[test]
    fn r7778004_the_hand_is_discarded_and_replaced_card_for_card_with_traces() {
        for radiant in [false, true] {
            let s = played(radiant, json!([FILLER, FILLER, MANA_WELL]));
            assert_eq!(s.pile(P1, "graveyard").len(), 3, "radiant {radiant}");
            let hand = s.hand(P1);
            assert_eq!(hand.len(), 3);
            for card in nonempty(hand.clone(), "the Traces") {
                assert!(card_def(&card.def_id).tags.contains(&Tag::Trace), "{}", card.def_id);
                assert_eq!(card.radiant, radiant);
            }
        }
    }

    #[test]
    fn r7778004_an_empty_hand_gains_no_trace() {
        let s = played(false, json!([]));
        assert!(s.hand(P1).is_empty());
    }
}
