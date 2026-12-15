//! SPEC §8.16 VG #91 Coronation (R5865100, R5865453; §6.3, §10.7, R60).
//! Quickdraw is catalog data. Its Cry adds a random Heroic card from the §10.7 pool (`add_random_from_catalog`
//! with the Heroic tag); Radiant adds it Radiant. The assistant that helps it become Mighty is owed by the
//! designer (#7316): until its design lands, Coronation adds the Heroic card alone (R5865453).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-091";

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            vec![add_random_from_catalog(json_as(json!({
                "query": { "tags": ["Heroic"] },
                "radiant": radiant,
            })))]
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

    use super::ID;

    fn added(radiant: bool, seed: &str) -> CardInstance {
        let _preview = preview_sets(&[SetName::Vainglorious]);
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "mana": 10, "library": filler(4) },
            "p2": { "hand": filler(1), "library": filler(4) },
        }));
        s.play(ID, json!({}));
        let hand = s.hand(P1);
        assert_eq!(hand.len(), 1, "R5865453: the Heroic card alone, no assistant yet");
        hand[0].clone()
    }

    /// R5865453: a random Heroic card, Radiant on the Radiant face.
    #[test]
    fn r5865453_adds_a_random_heroic_card_alone() {
        for (radiant, seed) in [(false, "coronation-a"), (false, "coronation-b"), (true, "coronation-c")] {
            let card = added(radiant, seed);
            assert!(card_def(&card.def_id).tags.contains(&Tag::Heroic), "{}", card.def_id);
            assert_eq!(card.radiant, radiant);
        }
    }
}
