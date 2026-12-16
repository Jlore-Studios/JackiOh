//! SPEC §8.16 VG #91 Coronation (R5865100, R5865453; §6.3, §10.7, R60, R380).
//! Cry: one card drawn from the Heroic cards of the pool's sets (§10.7, `query`, R380) by the game's rng,
//! added (Radiant: Radiant), then the assistant made for it (#91.1 to #91.4; Radiant: Radiant), as M+ #1 Bob's
//! Plan pairs its plans. A Heroic card no assistant is made for comes alone (R5865453).

use crate::query::query;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-091";

/// Each Heroic card and the assistant that helps it become Mighty (R5865453).
const ASSISTANTS: [(&str, &str); 4] = [
    ("vainglorious-038", "vainglorious-091-1"),
    ("vainglorious-044", "vainglorious-091-2"),
    ("vainglorious-054", "vainglorious-091-3"),
    ("vainglorious-069", "vainglorious-091-4"),
];

pub fn assistant_of(heroic: &str) -> Option<&'static str> {
    ASSISTANTS.iter().find(|(card, _)| *card == heroic).map(|(_, assistant)| *assistant)
}

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let pool = query(&json_as(json!({ "tags": ["Heroic"] })));
            let Some(heroic) = ctx.rng.pick(&pool).map(|def| def.id.clone()) else {
                return vec![];
            };
            let mut effects = vec![add_to_hand(json_as(json!({ "defId": heroic, "radiant": radiant })))];
            if let Some(assistant) = assistant_of(&heroic) {
                effects.push(add_to_hand(json_as(json!({ "defId": assistant, "radiant": radiant }))));
            }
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

    use super::{ID, assistant_of};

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

    fn pairs(radiant: bool) -> Vec<String> {
        (0..16)
            .map(|n| {
                let hand = added(radiant, &format!("coronation-{radiant}-{n}"));
                assert_eq!(hand.len(), 2, "seed {n}: the Heroic card and its assistant");
                let heroic = &hand[0];
                assert!(card_def(&heroic.def_id).tags.contains(&Tag::Heroic), "{}", heroic.def_id);
                assert_eq!(Some(hand[1].def_id.as_str()), assistant_of(&heroic.def_id), "seed {n}");
                assert!(hand.iter().all(|card| card.radiant == radiant), "seed {n}");
                heroic.def_id.clone()
            })
            .collect()
    }

    /// R5865453: every Heroic card of the set has its assistant, and only Coronation makes them.
    #[test]
    fn r5865453_every_heroic_card_has_an_assistant() {
        let _preview = preview_sets(&[SetName::Vainglorious]);
        let heroic: Vec<&str> = crate::CATALOG
            .values()
            .filter(|def| def.tags.contains(&Tag::Heroic))
            .map(|def| def.id.as_str())
            .collect();
        assert_eq!(heroic.len(), 4);
        for card in heroic {
            let assistant = assistant_of(card).unwrap_or_else(|| panic!("{card} has no assistant"));
            let def = card_def(assistant);
            assert!(def.token, "{assistant}");
            assert_eq!(def.type_, CardType::Spell, "{assistant}");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r5865453_adds_a_random_heroic_card_and_its_assistant() {
            let drawn = pairs(false);
            let mut kinds = drawn.clone();
            kinds.sort();
            kinds.dedup();
            assert!(kinds.len() > 1, "the pick varies by seed: {drawn:?}");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5865453_adds_both_radiant() {
            pairs(true);
        }
    }
}
