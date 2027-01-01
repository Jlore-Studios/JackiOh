//! SPEC §8.19 VG+ #15 Jel Japo (R1846000, R5558000, R387, R60, R80; its earlier stats R767000).
//! Tribute 1 is the play validator's, read off `staticFlags.tribute`; Flashback is a catalog keyword. Cry:
//! `cards` random BUSTED cards (R1846000: the Busted complexity level, R5558000) of the sets that ship, Radiant on
//! the Radiant face, shuffled into its controller's deck. "Smuggle" is flavor, no keyword.

use jackioh_engine::prelude::*;

pub const ID: &str = "vaingloriousplus-015";

const TRIBUTE: i32 = 1;

fn jel_japo(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            vec![shuffle_random_from_catalog(json_as(json!({
                "query": { "complexity": "Busted" },
                "count": param(&*ctx, "cards"),
                "radiant": radiant,
            })))]
        })),
        static_flags: Some(StaticFlags {
            tribute: Some(TRIBUTE),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: jel_japo(false),
        radiant: jel_japo(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const CARDS: usize = 2;

    fn board(radiant: bool, field: Value) -> Scenario {
        weapon_board(
            "vgp-015",
            json!({ "hand": [card_spec(ID, radiant), FILLER], "mana": 10, "field": field }),
            json!({}),
        )
    }

    #[test]
    fn its_cry_shuffles_two_busted_cards_of_its_face_into_your_deck() {
        for radiant in [false, true] {
            let mut s = board(radiant, json!([{ "def": VANILLA, "lane": 1 }]));
            let fodder = s.unit_at(P1, 1).id;
            s.play(ID, json!({ "zone": 1, "tributes": [fodder] }));
            let added: Vec<CardInstance> =
                s.pile(P1, "library").into_iter().filter(|card| card.def_id != FILLER).collect();
            assert_eq!(added.len(), CARDS);
            assert!(added.iter().all(|card| card.radiant == radiant));
            for card in &added {
                let def = find_def(Some(s.state()), &card.def_id).expect("a card");
                assert_eq!(complexity_of(&def.id), Some(Complexity::Busted), "{}", def.id);
                assert!(!def.token);
            }
        }
    }

    #[test]
    fn with_no_unit_to_tribute_it_is_not_played() {
        for radiant in [false, true] {
            let s = board(radiant, json!([]));
            assert!(!s.can_play(ID));
        }
    }
}
