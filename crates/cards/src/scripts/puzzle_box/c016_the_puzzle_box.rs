//! SPEC §8.17 PB #16 The Puzzle Box (R8363000, R8364004, R850).
//! `winGame` claims the win for whoever controlled it as it died; the closing state check pays it, after any
//! hero at 0 has lost.

use jackioh_engine::prelude::*;

pub const ID: &str = "puzzlebox-016";

pub fn script() -> CardScripts {
    let base = Script {
        death: Some(hook(|_ctx| vec![win_game(json_as(json!({})))])),
        ..Script::default()
    };
    // The same script: the Radiant face adds Taunt, catalog data.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// P1's Unit attacks P2's box.
    fn broken(radiant: bool, attacker: &str) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "field": [attacker], "hand": [FILLER], "library": crate::filler(2) },
            "p2": { "field": [card_spec(ID, radiant)], "library": crate::filler(2) },
        }));
        let own = s.unit_at(P1, 1);
        s.attack(&own, s.unit_at(P2, 1));
        s
    }

    fn winner(s: &Scenario) -> Option<Winner> {
        s.state().result.map(|result| result.winner)
    }

    #[test]
    fn base_its_controller_wins_when_it_dies() {
        let s = broken(false, "stand-in (1) 6/6");
        assert_eq!(winner(&s), Some(Winner::P2));
    }

    #[test]
    fn a_hit_it_survives_wins_nothing() {
        let s = broken(false, "stand-in (1) 5/5");
        assert!(s.state().result.is_none());
        assert!(s.attacks_of(s.unit_at(P2, 1)).is_empty());
    }

    #[test]
    fn radiant_guards_the_row_and_wins_when_it_dies() {
        let s = broken(true, "stand-in (1) 6/6");
        assert_eq!(winner(&s), Some(Winner::P2));
    }

    /// IA #61 Meltdown Charge, its mana spent, deals 2 to both heroes and all Units.
    fn blast(p1: i32, p2: i32) -> Scenario {
        const BLAST: &str = "infiniteassault-061";
        let mut s = scenario(json!({
            "p1": {
                "hand": [BLAST, FILLER],
                "field": [{ "def": ID, "damage": 5 }],
                "health": p1,
                "mana": 3,
                "library": crate::filler(2),
            },
            "p2": { "health": p2, "library": crate::filler(2) },
        }));
        s.play(BLAST, json!({}));
        s
    }

    #[test]
    fn r8364004_a_hero_at_0_in_the_same_check_has_lost_first() {
        assert_eq!(winner(&blast(30, 30)), Some(Winner::P1), "the box alone wins");
        assert_eq!(winner(&blast(30, 1)), Some(Winner::P1), "with the enemy hero");
        assert_eq!(winner(&blast(1, 30)), Some(Winner::P2), "with its own hero");
    }
}
