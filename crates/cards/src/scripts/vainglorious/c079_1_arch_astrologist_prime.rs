//! SPEC §8.16 VG #79.1 Arch Astrologist Prime (R5865100, R5865753, R380, R81).
//! The Cry: `discard_hand`, then after its state check (`after_state_check`) as many Other-Origins tokens of
//! the pool's sets (R380) as the hand has room for then (`room_in`, R5865753); played Embiggened (R81) each
//! costs (2) less (`costMod`). The Radiant face adds them Radiant.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-079-1";

/// "They cost (2) less", played Embiggened.
const DISCOUNT: i32 = 2;

fn prime(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let discount = if ctx.embiggened { DISCOUNT } else { 0 };
            vec![
                discard_hand(json_as(json!({}))),
                after_state_check(move |after| {
                    // R5865753: the room left once the discard and what it set off resolved.
                    let room = room_in(&*after.state, after.controller, OffFieldZone::Hand);
                    if room <= 0 {
                        return Vec::new();
                    }
                    let mut args = json!({
                        "query": { "tags": ["Other-Origins"], "token": true },
                        "count": room,
                        "radiant": radiant,
                    });
                    if discount > 0 {
                        args["costMod"] = json!(-discount);
                    }
                    vec![add_random_from_catalog(json_as(args))]
                }),
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts { base: prime(false), radiant: prime(true) }
}

#[cfg(test)]
mod tests {
    use super::{DISCOUNT, ID};
    use crate::testing::*;

    fn other_origins(card: &CardInstance) -> bool {
        card_def(&card.def_id).tags.contains(&Tag::OtherOrigins)
    }

    fn primed(radiant: bool, embiggen: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": "prime",
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER, FILLER, FILLER], "mana": 10 },
            "p2": { "hand": [FILLER] },
        }));
        s.play(ID, json!({ "embiggen": embiggen }));
        s
    }

    fn fills_the_hand(radiant: bool) {
        let s = primed(radiant, false);
        let hand = s.hand(P1);
        assert_eq!(hand.len(), HAND_CAP as usize, "radiant {radiant}: a full hand");
        assert!(hand.iter().all(other_origins), "every card Other-Origins");
        assert!(hand.iter().all(|card| card.radiant == radiant));
        assert_eq!(s.pile(P1, "graveyard").iter().filter(|card| card.def_id == FILLER).count(), 3, "the hand discarded");
    }

    fn embiggened_discount(radiant: bool) {
        let s = primed(radiant, true);
        for card in s.hand(P1) {
            let printed = query_cost(&card_def(&card.def_id));
            let now = effective_cost(s.state(), &card, Default::default());
            assert_eq!(now, (printed - DISCOUNT).max(0), "{}", card.def_id);
        }
    }

    #[test]
    fn r5865753_a_larger_hand_size_fills_to_it() {
        let mut s = scenario(json!({
            "seed": "prime",
            "p1": { "hand": [ID, FILLER], "mana": 10 },
            "p2": { "hand": [FILLER] },
        }));
        s.state_mut().players[P1].hand_cap = Some(12);
        s.play(ID, json!({}));
        assert_eq!(s.hand(P1).len(), 12);
    }

    mod base {
        use super::*;

        #[test]
        fn discards_the_hand_and_fills_it_with_other_origins_cards() {
            fills_the_hand(false);
        }

        #[test]
        fn embiggened_they_cost_2_less() {
            embiggened_discount(false);
        }

        #[test]
        fn not_embiggened_they_cost_as_printed() {
            let s = primed(false, false);
            for card in s.hand(P1) {
                let printed = query_cost(&card_def(&card.def_id));
                assert_eq!(effective_cost(s.state(), &card, Default::default()), printed);
            }
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn discards_the_hand_and_fills_it_with_radiant_other_origins_cards() {
            fills_the_hand(true);
        }

        #[test]
        fn embiggened_they_cost_2_less() {
            embiggened_discount(true);
        }
    }
}
