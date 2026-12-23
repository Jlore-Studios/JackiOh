//! SPEC §8.14 FvH #163 Plagiarized: Scrape the Graveyard, a frozen copy of IA #174 (R2195003, R4577000, FV4;
//! §8.13, R5235001, R7239000).
//! A copy, not a re-export, so later IA patches do not move it. Rulings R4592000, R4592002.

use jackioh_engine::effects::add_to_hand;
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-163";

const CARDS: i32 = 2;
/// R767000: the Radiant number before the catalog declared it (R7239000); a declared one is read instead.
const RADIANT_CARDS: i32 = 3;

fn scrape(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let count =
                usize::try_from(param_or(&*ctx, "cards", if radiant { RADIANT_CARDS } else { CARDS })).unwrap_or(0);
            let opp = opponent_of(ctx.controller);
            let graveyard: Vec<String> = zone_cards(&*ctx.state, opp, OffFieldZone::Graveyard)
                .iter()
                .map(|c| c.id.clone())
                .collect();
            let to_take = if graveyard.len() <= count {
                graveyard
            } else {
                ctx.rng.shuffle(&graveyard).into_iter().take(count).collect()
            };
            to_take
                .into_iter()
                .map(|id| add_to_hand(json_as(json!({ "copyOf": id }))))
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: scrape(false),
        radiant: scrape(true),
    }
}

// IA #174's tests, on this card.
#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const SPELL1: &str = "core-016";
    const SPELL2: &str = "core-014";
    const SPELL3: &str = "core-088";
    const FOURTH: &str = "stand-in (1) Spell";

    fn board(radiant: bool, opp_graveyard: Value) -> Scenario {
        scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "mana": 10 },
            "p2": { "hand": [FILLER], "graveyard": opp_graveyard },
        }))
    }

    mod base {
        use super::*;

        #[test]
        fn adds_copies_of_two_cards_from_graveyard() {
            let mut s = board(false, json!([SPELL1, SPELL2]));
            s.play(ID, json!({}));
            let hand = s.hand(P1);
            assert!(hand.iter().any(|c| c.def_id == SPELL1));
            assert!(hand.iter().any(|c| c.def_id == SPELL2));
            assert_eq!(s.state().players[P2].graveyard.len(), 2);
        }

        #[test]
        fn takes_only_two_of_three() {
            let mut s = board(false, json!([SPELL1, SPELL2, SPELL3]));
            s.play(ID, json!({}));
            assert_eq!(s.hand(P1).len(), 3, "the filler and two copies");
            assert_eq!(s.state().players[P2].graveyard.len(), 3);
        }

        #[test]
        fn with_empty_graveyard_adds_nothing() {
            let mut s = board(false, json!([]));
            s.play(ID, json!({}));
            assert_eq!(s.hand(P1).len(), 1); // just filler
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn adds_copies_of_four_cards_from_graveyard() {
            let mut s = board(true, json!([SPELL1, SPELL2, SPELL3, FOURTH]));
            s.play(ID, json!({}));
            let hand = s.hand(P1);
            assert!(hand.iter().any(|c| c.def_id == SPELL1));
            assert!(hand.iter().any(|c| c.def_id == SPELL2));
            assert!(hand.iter().any(|c| c.def_id == SPELL3));
            assert!(hand.iter().any(|c| c.def_id == FOURTH));
        }

        #[test]
        fn takes_only_four_of_five() {
            let mut s = board(true, json!([SPELL1, SPELL2, SPELL3, FOURTH, FILLER]));
            s.play(ID, json!({}));
            assert_eq!(s.hand(P1).len(), 5, "the filler and four copies");
        }
    }

    #[test]
    fn r7239000_a_buffed_scrape_copies_three() {
        let mut s = board(false, json!([SPELL1, SPELL2, SPELL3]));
        step_param(s.card_mut(ID), "cards", 1);
        s.play(ID, json!({}));
        assert_eq!(s.hand(P1).len(), 4, "the filler and three copies");
    }
}
