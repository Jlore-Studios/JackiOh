//! SPEC §8.16 VG #138 Big Haul (R5865100, R380, R382, R5238000).
//! `add_random_from_catalog` of the declared `items` non-token cards carrying the Consumable-Item tag from the
//! pool's sets (R380, R382), each its own draw; the base face gives each Temporary 1 in hand
//! (`temporaryCount`, R5238000), the Radiant face none.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-138";

fn face(temporary: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let mut args = json!({ "query": { "tags": ["Consumable-Item"] }, "count": param(&*ctx, "items") });
            if temporary {
                args["temporaryCount"] = json!(1);
            }
            vec![add_random_from_catalog(json_as(args))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(true),
        radiant: face(false),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::SetName;

    fn haul(seed: &str, radiant: bool) -> Scenario {
        let _held = preview_sets(&[SetName::Vainglorious]);
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [card_spec(ID, radiant)], "library": filler(4) },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        s.play(ID, json!({}));
        s
    }

    fn three_consumables(radiant: bool) -> Scenario {
        let s = haul(&format!("big-haul-{radiant}"), radiant);
        let hand = s.hand(P1);
        assert_eq!(hand.len(), 3);
        for card in &hand {
            let def = card_def(&card.def_id);
            assert!(def.tags.contains(&Tag::ConsumableItem) && !def.token, "{}", def.id);
            assert!(!card.radiant, "{}", def.id);
        }
        s
    }

    mod base {
        use super::*;

        /// R5238000: Temporary 1, so the three are discarded at its controller's end of turn.
        #[test]
        fn r5238000_adds_3_random_consumable_items_each_temporary_1() {
            let mut s = three_consumables(false);
            for card in s.hand(P1) {
                assert!(
                    card_keywords(s.state(), &card).iter().any(|keyword| keyword.kind() == KeywordKind::Temporary),
                    "{}",
                    card.def_id
                );
            }
            s.end_turn();
            assert!(s.hand(P1).is_empty(), "Temporary 1 left at its end of turn");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn adds_3_random_consumable_items_that_stay() {
            let mut s = three_consumables(true);
            for card in s.hand(P1) {
                assert!(
                    !card_keywords(s.state(), &card).iter().any(|keyword| keyword.kind() == KeywordKind::Temporary),
                    "{}",
                    card.def_id
                );
            }
            s.end_turn();
            assert_eq!(s.hand(P1).len(), 3, "kept past its end of turn");
        }
    }
}
