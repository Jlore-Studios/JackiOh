//! SPEC §8.16 VG #128 Ultimate Bravery (R5865100, R380, R382).
//! The list's "Cry:" on a Spell is its text (VG2). One `add_random_from_catalog` per Item kind, in the printed
//! order (Defense, Power, Crystal, Utility, Consumable), each a non-token Common card of that kind's tag from
//! the pool's sets (R380, R382), its price set to (0) (`costOverride`); Radiant: each made Radiant. A kind
//! with no Common card adds nothing (R129).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-128";

/// The five Item kinds' tags, in the printed order.
pub(crate) const KINDS: [&str; 5] = [
    "Defense-Item",
    "Power-Item",
    "Crystal-Item",
    "Utility-Item",
    "Consumable-Item",
];

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            KINDS
                .iter()
                .map(|kind| {
                    add_random_from_catalog(json_as(json!({
                        "query": { "tags": [kind], "rarity": "Common" },
                        "count": 1,
                        "radiant": radiant,
                        "costOverride": 0,
                    })))
                })
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, KINDS};
    use crate::testing::*;
    use jackioh_engine::SetName;

    fn one_of_each_kind(radiant: bool) {
        for n in 0..6 {
            let _held = preview_sets(&[SetName::Vainglorious]);
            let mut s = scenario(json!({
                "seed": format!("ultimate-bravery-{radiant}-{n}"),
                "p1": { "hand": [card_spec(ID, radiant)], "library": filler(4), "mana": 10 },
                "p2": { "hand": [FILLER], "library": filler(4) },
            }));
            s.play(ID, json!({}));
            let hand = s.hand(P1);
            assert_eq!(hand.len(), KINDS.len());
            for (card, kind) in hand.iter().zip(KINDS) {
                let def = card_def(&card.def_id);
                let tag: Tag = serde_json::from_value(json!(kind)).expect("a tag");
                assert!(def.tags.contains(&tag) && def.tags.contains(&Tag::Item), "{} is a {kind}", def.id);
                assert_eq!(def.rarity, Rarity::Common, "{}", def.id);
                assert!(!def.token, "{}", def.id);
                assert_eq!(card.radiant, radiant, "{}", def.id);
                assert_eq!(effective_cost(s.state(), card, Default::default()), 0, "{}", def.id);
            }
        }
    }

    mod base {
        use super::*;

        #[test]
        fn adds_a_free_common_item_of_each_kind_in_the_printed_order() {
            one_of_each_kind(false);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn adds_a_free_radiant_common_item_of_each_kind_in_the_printed_order() {
            one_of_each_kind(true);
        }
    }
}
