//! SPEC §8.16 VG #91 Coronation (R5865100, R5865453, R7758000; §6.3, §10.7, R60, R380).
//! Cry: one card drawn from the Heroic cards of the pool's sets (§10.7, `query`, R380) by the game's rng,
//! added (Radiant: Radiant). Its Disciple (#7753's complete list) is slice VG-T's: until then the Heroic card
//! comes alone, v5's assistants #91.1 to #91.4 retired (R5865453).

use crate::query::query;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-091";

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let pool = query(&json_as(json!({ "tags": ["Heroic"] })));
            let Some(heroic) = ctx.rng.pick(&pool).map(|def| def.id.clone()) else {
                return vec![];
            };
            vec![add_to_hand(json_as(json!({ "defId": heroic, "radiant": radiant })))]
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

    fn added(radiant: bool, seed: &str) -> Vec<CardInstance> {
        let _preview = preview_sets(&[SetName::Vainglorious]);
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "mana": 10, "library": filler(4) },
            "p2": { "hand": filler(1), "library": filler(4) },
        }));
        s.play(ID, json!({}));
        s.hand(P1)
    }

    fn heroes(radiant: bool) -> Vec<String> {
        (0..16)
            .map(|n| {
                let hand = added(radiant, &format!("coronation-{radiant}-{n}"));
                assert_eq!(hand.len(), 1, "seed {n}: the Heroic card alone");
                let heroic = &hand[0];
                let def = card_def(&heroic.def_id);
                assert!(def.tags.contains(&Tag::Heroic), "{}", heroic.def_id);
                assert!(!def.token, "{}", heroic.def_id);
                assert_eq!(heroic.radiant, radiant, "seed {n}");
                heroic.def_id.clone()
            })
            .collect()
    }

    mod base {
        use super::*;

        /// R5865453 (amended by R7758000): a random Heroic card, and no assistant.
        #[test]
        fn r5865453_adds_a_random_heroic_card_alone() {
            let drawn = heroes(false);
            let mut kinds = drawn.clone();
            kinds.sort();
            kinds.dedup();
            assert!(kinds.len() > 1, "the pick varies by seed: {drawn:?}");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5865453_adds_it_radiant() {
            heroes(true);
        }
    }
}
