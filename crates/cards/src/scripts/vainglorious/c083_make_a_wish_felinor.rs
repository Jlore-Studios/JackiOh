//! SPEC §8.16 VG #83 Make-a-Wish Felinor (R5865100, R29, R387, R1446, R5865605).
//! Start of its controller's turn (§6.2): C+ #27's ranking (`rank_perfect_hand`, R29's dry run over R1446's
//! perfect pool less this card, R387) for the state as it resolves, and `add_to_hand` of the first, added and
//! not discovered (R5865605); the Radiant face ranks Radiant faces and adds a Radiant card. Fragile is
//! catalog data.

use jackioh_engine::prelude::*;
use jackioh_engine::subsystems::{RankPerfectHandOptions, rank_perfect_hand};

pub const ID: &str = "vainglorious-083";

fn wish(radiant: bool) -> Script {
    Script {
        start_of_turn: Some(hook(move |ctx| {
            let ranked = rank_perfect_hand(
                ctx.state,
                ctx.controller,
                RankPerfectHandOptions {
                    radiant: Some(radiant),
                    self_def_id: Some(ID.to_string()),
                },
            );
            ranked
                .first()
                .map(|best| vec![add_to_hand(json_as(json!({ "defId": best.def.id, "radiant": radiant })))])
                .unwrap_or_default()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: wish(false),
        radiant: wish(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::subsystems::{RankPerfectHandOptions, rank_perfect_hand};

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "seed": "make-a-wish",
            "p1": { "field": [{ "def": ID, "radiant": radiant, "lane": 1 }], "hand": [FILLER], "library": filler(6) },
            "p2": { "hand": [FILLER], "library": filler(6) },
        }))
    }

    fn check(radiant: bool) {
        let mut s = board(radiant);
        s.end_turn();
        let before: Vec<String> = s.hand(P1).iter().map(|card| card.id.clone()).collect();
        s.end_turn();
        let mut arrived: Vec<CardInstance> =
            s.hand(P1).into_iter().filter(|card| !before.contains(&card.id)).collect();
        // The turn's draw is a Stockpile; the other arrival is the wish.
        let drawn = arrived.iter().position(|card| card.def_id == FILLER).expect("the turn's draw");
        arrived.remove(drawn);
        assert_eq!(arrived.len(), 1, "one perfect card");
        let wished = &arrived[0];
        assert_ne!(wished.def_id, ID, "R387: never itself");
        assert_eq!(wished.radiant, radiant);
        let ranked = rank_perfect_hand(
            s.state(),
            P1,
            RankPerfectHandOptions { radiant: Some(radiant), self_def_id: Some(ID.to_string()) },
        );
        assert!(ranked.iter().any(|scored| scored.def.id == wished.def_id), "R1446: from the perfect pool");
    }

    #[test]
    fn r5865605_base_start_of_turn_adds_the_perfect_card() {
        check(false);
    }

    #[test]
    fn r5865605_radiant_start_of_turn_adds_the_perfect_radiant_card() {
        check(true);
    }

    /// R5865605: its Start of turn, run on the state as it stands, adds the first card of the ranking that
    /// state gives, and only that card.
    fn adds_the_top_of_the_ranking(radiant: bool) {
        let mut s = board(radiant);
        let ranked = rank_perfect_hand(
            s.state(),
            P1,
            RankPerfectHandOptions { radiant: Some(radiant), self_def_id: Some(ID.to_string()) },
        );
        let top = ranked.first().expect("a perfect card").def.id.clone();
        let scripts = super::script();
        let face = if radiant { scripts.radiant } else { scripts.base };
        let wish = face.start_of_turn.expect("its Start of turn");
        let before: Vec<String> = s.hand(P1).iter().map(|card| card.id.clone()).collect();
        let resolve = Effect::new("probe", move |ctx| {
            for effect in wish(ctx) {
                (effect.apply)(ctx);
            }
        });
        run_as(&mut s, resolve, P1);
        let arrived: Vec<CardInstance> = s.hand(P1).into_iter().filter(|card| !before.contains(&card.id)).collect();
        assert_eq!(arrived.len(), 1, "one card added");
        assert_eq!(arrived[0].def_id, top, "the top of the ranking");
        assert_eq!(arrived[0].radiant, radiant);
    }

    #[test]
    fn r5865605_base_the_card_added_is_the_top_of_the_ranking() {
        adds_the_top_of_the_ranking(false);
    }

    #[test]
    fn r5865605_radiant_the_card_added_is_the_top_of_the_radiant_ranking() {
        adds_the_top_of_the_ranking(true);
    }

    #[test]
    fn r5865605_nothing_on_the_opponents_turn() {
        let mut s = board(false);
        let before = s.hand(P1).len();
        s.end_turn();
        assert_eq!(s.hand(P1).len(), before);
    }
}
