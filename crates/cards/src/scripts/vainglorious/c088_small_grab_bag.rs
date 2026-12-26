//! SPEC §8.16 VG #88 Small Grab Bag (R5865661, R380, R382, R767000).
//! `add_random_from_catalog` of {items} cards carrying the Item tag, of any type, non-token (R382), from the
//! pool's sets (R380), each its own draw from the pool; then `reforgers` VG #87.1 Reforgers;
//! Radiant: each made Radiant.

use jackioh_engine::effects::add_random_from_catalog;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-088";

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let mut effects = vec![add_random_from_catalog(json_as(json!({
                "query": { "tags": ["Item"] },
                "count": param(&*ctx, "items"),
                "radiant": radiant,
            })))];
            // None before #9280 declared `reforgers`.
            effects.extend(super::c087_big_grab_bag::reforgers(ctx, radiant, 0));
            effects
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
    use crate::testing::*;

    const REFORGER: &str = "vainglorious-087-1";

    fn bag(seed: &str, radiant: bool) -> Vec<CardInstance> {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [{ "def": super::ID, "radiant": radiant }], "library": filler(4) },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        s.play(super::ID, json!({}));
        s.hand(P1)
    }

    /// Two Items, then a Reforger.
    fn assert_added(added: &[CardInstance], radiant: bool) {
        assert_eq!(added.len(), 3);
        assert_eq!(added[2].def_id, REFORGER, "the Reforger comes last");
        assert_eq!(added[2].radiant, radiant);
        for card in &added[..2] {
            let def = card_def(&card.def_id);
            assert!(def.tags.contains(&Tag::Item), "{}", def.id);
            assert!(!def.token, "{}", def.id);
            assert_eq!(card.radiant, radiant, "{}", def.id);
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r5865661_adds_two_random_non_token_items_then_a_reforger() {
            for n in 0..8 {
                assert_added(&bag(&format!("grab-bag-{n}"), false), false);
            }
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5865661_adds_two_random_radiant_items_then_a_radiant_reforger() {
            for n in 0..8 {
                assert_added(&bag(&format!("grab-bag-radiant-{n}"), true), true);
            }
        }
    }
}
