//! SPEC §8.12 S+ #137 The Perfect Pair (§2.4, §6.3; R60, R1420, R3535000, R3565004, R767000, R8851001).
//! One of the five `PAIRS`, picked from the match rng (R60, R3565004), then the Automa-δ and the Automa-Ω
//! card of the pair, in the text's order, each its own `addToHand`: both keep their printed Tribute. A full
//! hand burns what does not fit (§2.4). No word of the text reaches the state, so no script is kept for its
//! rewording.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-137";

/// The pairs, Automa-δ and Automa-Ω (S+ #113/#114, #118/#119, #122/#123, #124/#125, #126/#127).
const PAIRS: [(&str, &str); 5] = [
    ("stinkyscapeplus-113", "stinkyscapeplus-114"),
    ("stinkyscapeplus-118", "stinkyscapeplus-119"),
    ("stinkyscapeplus-122", "stinkyscapeplus-123"),
    ("stinkyscapeplus-124", "stinkyscapeplus-125"),
    ("stinkyscapeplus-126", "stinkyscapeplus-127"),
];

fn pair(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let Some(&(delta, omega)) = ctx.rng.pick(&PAIRS) else {
                return vec![];
            };
            [delta, omega]
                .into_iter()
                .map(|card| add_to_hand(json_as(json!({ "defId": card, "radiant": radiant }))))
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: pair(false),
        radiant: pair(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    fn pairing(radiant: bool, seed: &str, others: usize) -> Scenario {
        let mut hand = vec![json!(card_spec(ID, radiant))];
        hand.extend((0..others).map(|_| json!(FILLER)));
        scenario(json!({
            "seed": seed,
            "p1": { "hand": hand, "library": filler(4), "mana": 10 },
            "p2": idle(),
        }))
    }

    fn added(s: &Scenario) -> Vec<CardInstance> {
        collect_events!(s.last_events(), GameEvent::AddedToHand { player: P1, instance_id, .. } => s.card(instance_id).clone())
    }

    #[test]
    fn r3565004_every_pair_is_an_automa_delta_and_its_automa_omega() {
        crate::register_all();
        for (delta, omega) in PAIRS {
            assert!(crate::query::AUTOMA_DELTA.contains(&delta), "{delta}");
            assert!(crate::query::AUTOMA_OMEGA.contains(&omega), "{omega}");
        }
    }

    /// R8851001: with no tag to name them, the text names each pair, since issue #8851.
    #[test]
    fn r8851001_both_faces_name_the_five_pairs() {
        crate::register_all();
        let def = crate::card_def(ID);
        for text in [&def.base.text, &def.radiant.text] {
            for (delta, omega) in PAIRS {
                let pair = format!("{} and {}", crate::card_def(delta).name, crate::card_def(omega).name);
                assert!(text.contains(&pair), "{pair}: {text}");
            }
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r3565004_adds_one_pair_delta_first() {
            let mut seen: IndexSet<(String, String)> = IndexSet::new();
            for i in 0..40 {
                let mut s = pairing(false, &format!("s137-{i}"), 0);
                s.play(ID, json!({}));
                assert!(s.state().pending.is_none(), "no prompt opens");
                let cards = added(&s);
                assert_eq!(cards.len(), 2, "two cards");
                let (delta, omega) = (&cards[0], &cards[1]);
                assert!(
                    PAIRS.contains(&(delta.def_id.as_str(), omega.def_id.as_str())),
                    "{} and {} are no pair",
                    delta.def_id,
                    omega.def_id
                );
                for card in &cards {
                    assert_eq!(card.zone.z(), ZoneName::Hand);
                    assert!(!card.radiant);
                    assert_eq!(card.cost_mod, 0, "the printed price");
                    assert!(card.cost_override.is_none());
                }
                seen.insert((delta.def_id.clone(), omega.def_id.clone()));
            }
            assert!(seen.len() >= 3, "the pairs vary: {seen:?}");
        }

        #[test]
        fn r3565004_both_keep_their_printed_tribute() {
            use jackioh_engine::play_choices::tribute_cost_of;
            let mut s = pairing(false, "s137-tribute", 0);
            s.play(ID, json!({}));
            let cards = added(&s);
            // The Automa-δ card prints Tribute 1, the Automa-Ω card Tribute 2 (R5382004).
            assert_eq!(tribute_cost_of(s.state(), &cards[0]), 1, "the Automa-δ card");
            assert_eq!(tribute_cost_of(s.state(), &cards[1]), 2, "the Automa-Ω card");
        }

        #[test]
        fn s2_4_a_full_hand_burns_what_does_not_fit() {
            let mut s = pairing(false, "s137-full", HAND_CAP as usize - 1);
            s.play(ID, json!({}));
            // The cast leaves 9 cards in the hand: the Automa-δ card fits and the Automa-Ω card burns.
            assert_eq!(added(&s).len(), 1);
            let burned = s
                .last_events()
                .iter()
                .filter(|event| matches!(event, GameEvent::Burned { def_id, .. } if PAIRS.iter().any(|pair| pair.1 == def_id)))
                .count();
            assert_eq!(burned, 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3565004_both_cards_are_radiant() {
            for i in 0..10 {
                let mut s = pairing(true, &format!("s137-r{i}"), 0);
                s.play(ID, json!({}));
                let cards = added(&s);
                assert_eq!(cards.len(), 2, "two cards");
                assert!(PAIRS.contains(&(cards[0].def_id.as_str(), cards[1].def_id.as_str())));
                assert!(cards.iter().all(|card| card.radiant));
            }
        }
    }
}
