//! SPEC §8.16 VG #217 KY's Archive (R5865100, R7768003, R3538002).
//! A Discover of 3 cards changed often (`query::frequently_changed`, R7768003), then of up to 3 of that card's past
//! versions whose plays differ (`query::past_versions_of`, R3538002), the one chosen added as that version, made
//! Radiant on the Radiant face.

use jackioh_engine::prelude::*;

use crate::query::{frequently_changed, past_versions_of};

pub const ID: &str = "vainglorious-217";

/// The resume steps the two Discovers come back to (§10.6).
const CARD: &str = "card";
const VERSION: &str = "version";
/// "Discover one of 3".
const OFFERS: i32 = 3;

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(|_ctx| {
            vec![discover_from_catalog(json_as(json!({
                "step": CARD,
                "count": OFFERS,
                "query": frequently_changed(),
            })))]
        })),
        resume: IndexMap::from([
            (
                CARD,
                hook(|ctx| match discovered_card(ctx) {
                    Some(card) => vec![discover_from_catalog(json_as(json!({
                        "step": VERSION,
                        "count": OFFERS,
                        "query": past_versions_of(&card),
                    })))],
                    None => vec![],
                }),
            ),
            (
                VERSION,
                hook(move |ctx| match discovered_card(ctx) {
                    Some(version) => vec![add_to_hand(json_as(json!({ "defId": version, "radiant": radiant })))],
                    None => vec![],
                }),
            ),
        ]),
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
    use super::*;
    use crate::testing::*;
    use jackioh_engine::SetName;

    fn archive(radiant_face: bool) -> Scenario {
        scenario(json!({
            "seed": "kys-archive",
            "p1": { "hand": [{ "def": ID, "radiant": radiant_face }, FILLER], "library": filler(4), "mana": 10 },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }))
    }

    #[test]
    fn r7768003_a_card_changed_often_then_one_of_its_past_versions_added_on_the_face() {
        let _held = preview_sets(&[SetName::Vainglorious]);
        for radiant_face in [false, true] {
            let mut s = archive(radiant_face);
            s.play(ID, json!({}));
            let cards = s.prompt_modes();
            assert_eq!(cards.len(), 3);
            let pool: Vec<String> =
                crate::query::query_whole(&frequently_changed()).iter().map(|def| def.id.clone()).collect();
            for card in &cards {
                assert!(pool.contains(card), "{card}: changed often");
            }
            let chosen = cards[0].clone();
            s.answer(pick::mode(&chosen));
            let versions = s.prompt_modes();
            for version in nonempty(versions.clone(), "the card's past versions") {
                assert_eq!(past_card_of(&version), chosen, "{version}");
            }
            let version = versions[0].clone();
            s.answer(pick::mode(&version));
            let added = s.hand(P1).into_iter().find(|card| card.def_id == version).expect("the version in hand");
            assert_eq!(added.radiant, radiant_face);
        }
    }
}
