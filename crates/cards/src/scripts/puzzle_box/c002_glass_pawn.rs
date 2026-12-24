//! SPEC §8.17 PB #2 Glass Pawn (R8363000).
//! Keywords only: catalog data (§6.1).

use jackioh_engine::prelude::*;

pub const ID: &str = "puzzlebox-002";

pub fn script() -> CardScripts {
    let base = Script::default();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": crate::filler(2) },
            "p2": { "field": ["stand-in (1) 1/9"], "library": crate::filler(2) },
        }))
    }

    #[test]
    fn base_is_a_free_1_1_with_fragile_that_waits_a_turn() {
        let mut s = board(false);
        s.play(ID, json!({}));
        let pawn = s.unit_at(P1, 1);
        s.expect_stats(&pawn, json!({ "attack": 1, "health": 1 }));
        assert!(has_keyword(&s.stats(&pawn).keywords, KeywordKind::Fragile));
        assert!(s.attacks_of(&pawn).is_empty());
    }

    #[test]
    fn radiant_rushes_and_one_damage_kills_its_2_health() {
        let mut s = board(true);
        s.play(ID, json!({}));
        let pawn = s.unit_at(P1, 1);
        s.expect_stats(&pawn, json!({ "attack": 2, "health": 2 }));
        s.attack(&pawn, s.unit_at(P2, 1));
        s.expect_in_zone(&pawn, "graveyard");
        s.expect_stats(s.unit_at(P2, 1), json!({ "attack": 1, "health": 7 }));
    }
}
