//! SPEC §8.16 VG #79 Arch Astrologist (R5865100, R380, R4, R80, R172).
//! M #49's Catalyst shape. The Cry: one `add_random_from_catalog` of an Other-Origins token of the pool's
//! sets (R380, S #21 Moonberry's pool), a full hand burning it (R4). The Death `shuffle_into`s one VG #79.1
//! into the deck of the player who controlled it as it died (R172), turned away at the deck cap (R80). The
//! Radiant faces pass Radiant.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-079";

const PRIME: &str = "vainglorious-079-1";

fn astrologist(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            vec![add_random_from_catalog(json_as(json!({
                "query": { "tags": ["Other-Origins"], "token": true },
                "radiant": radiant,
            })))]
        })),
        death: Some(hook(move |_ctx| {
            vec![shuffle_into(json_as(json!({ "defId": PRIME, "count": 1, "player": "self", "radiant": radiant })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts { base: astrologist(false), radiant: astrologist(true) }
}

#[cfg(test)]
mod tests {
    use super::{ID, PRIME};
    use crate::testing::*;

    fn adds_an_other_origins_card(radiant: bool) {
        let _preview = preview_sets(&[SetName::Vainglorious]);
        for seed in 0..8 {
            let mut s = scenario(json!({
                "seed": format!("astrologist-{seed}"),
                "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "mana": 10 },
                "p2": { "hand": [FILLER] },
            }));
            s.play(ID, json!({}));
            let added: Vec<CardInstance> = s.hand(P1).into_iter().filter(|card| card.def_id != FILLER).collect();
            assert_eq!(added.len(), 1, "seed {seed}");
            assert!(card_def(&added[0].def_id).tags.contains(&Tag::OtherOrigins), "{}", added[0].def_id);
            assert_eq!(added[0].radiant, radiant);
        }
    }

    fn its_death_shuffles_a_prime(radiant: bool) {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, HIT_JOB, FILLER], "library": [FILLER], "mana": 10 },
            "p2": { "hand": [FILLER] },
        }));
        s.play(ID, json!({}));
        let astrologist = s.card(ID).id.clone();
        s.play(HIT_JOB, pick::targets(pick::id(&astrologist)));
        s.expect_in_zone(astrologist.as_str(), "graveyard");
        let primes: Vec<CardInstance> = s.pile(P1, "library").into_iter().filter(|card| card.def_id == PRIME).collect();
        assert_eq!(primes.len(), 1, "radiant {radiant}: one Prime in the deck");
        assert_eq!(primes[0].radiant, radiant);
    }

    mod base {
        use super::*;

        #[test]
        fn its_cry_adds_a_random_other_origins_card() {
            adds_an_other_origins_card(false);
        }

        #[test]
        fn its_death_shuffles_an_arch_astrologist_prime_into_your_deck() {
            its_death_shuffles_a_prime(false);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn its_cry_adds_a_random_radiant_other_origins_card() {
            adds_an_other_origins_card(true);
        }

        #[test]
        fn its_death_shuffles_a_radiant_prime_into_your_deck() {
            its_death_shuffles_a_prime(true);
        }
    }
}
