//! SPEC §8.14 FvH #163 Plagiarized: Scrape the Graveyard, a frozen copy of IA #174 (R2195003, R4577000, FV4;
//! §8.13, R5235001, R7239000, R8853000).
//! Rulings R4592000, R4592002.
//! Its tests also cite R767000.

use jackioh_engine::effects::add_to_hand;
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-163";

const CARDS: i32 = 2;
/// R767000, R7239000.
const RADIANT_CARDS: i32 = 3;

/// `made_radiant`: the Radiant face's copies are Radiant, since #9280.
fn scrape(radiant: bool, made_radiant: bool) -> Script {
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
                .map(|id| {
                    let mut args = json!({ "copyOf": id });
                    if made_radiant && radiant {
                        args["radiant"] = json!(true);
                    }
                    add_to_hand(json_as(args))
                })
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: scrape(false, true),
        radiant: scrape(true, true),
    }
}

pub fn script_before_9280() -> CardScripts {
    CardScripts {
        base: scrape(false, false),
        radiant: scrape(true, false),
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

    fn board(radiant: bool, opp_graveyard: Value) -> Scenario {
        scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "mana": 10 },
            "p2": { "hand": [FILLER], "graveyard": opp_graveyard },
        }))
    }

    mod base {
        use super::*;

        #[test]
        fn adds_copies_of_three_cards_from_graveyard() {
            let mut s = board(false, json!([SPELL1, SPELL2, SPELL3]));
            s.play(ID, json!({}));
            let hand = s.hand(P1);
            for spell in [SPELL1, SPELL2, SPELL3] {
                assert!(hand.iter().any(|c| c.def_id == spell && !c.radiant), "{spell}");
            }
            assert_eq!(s.state().players[P2].graveyard.len(), 3);
        }

        #[test]
        fn takes_only_three_of_four() {
            let mut s = board(false, json!([SPELL1, SPELL2, SPELL3, FILLER]));
            s.play(ID, json!({}));
            assert_eq!(s.hand(P1).len(), 4, "the filler and three copies");
            assert_eq!(s.state().players[P2].graveyard.len(), 4);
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
        fn adds_radiant_copies_of_three_cards_from_graveyard() {
            let mut s = board(true, json!([SPELL1, SPELL2, SPELL3]));
            s.play(ID, json!({}));
            let hand = s.hand(P1);
            for spell in [SPELL1, SPELL2, SPELL3] {
                assert!(hand.iter().any(|c| c.def_id == spell && c.radiant), "{spell}");
            }
        }

        #[test]
        fn takes_only_three_of_four() {
            let mut s = board(true, json!([SPELL1, SPELL2, SPELL3, FILLER]));
            s.play(ID, json!({}));
            assert_eq!(s.hand(P1).len(), 4, "the filler and three copies");
        }
    }

    #[test]
    fn r767000_the_script_kept_from_before_9280_adds_no_radiant_copies() {
        crate::under_kept(ID, super::script_before_9280(), || {
            let mut s = board(true, json!([SPELL1, SPELL2, SPELL3]));
            s.play(ID, json!({}));
            assert_eq!(s.hand(P1).len(), 4, "the filler and three copies");
            assert!(s.hand(P1).iter().all(|card| !card.radiant));
        });
    }

    #[test]
    fn r7239000_a_buffed_scrape_copies_four() {
        let mut s = board(false, json!([SPELL1, SPELL2, SPELL3, FILLER, FILLER]));
        step_param(s.card_mut(ID), "cards", 1);
        s.play(ID, json!({}));
        assert_eq!(s.hand(P1).len(), 5, "the filler and four copies");
    }
}
