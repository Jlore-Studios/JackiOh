//! SPEC §8.20 JJ #21 Simple Refining.
//! `series/refining.rs`; what the hand cast as it was drawn is in the graveyard already (§19.1).

use jackioh_engine::prelude::*;

use crate::scripts::series::refining::{COPPER, SILVER, refine};

pub const ID: &str = "jlorejlards-021";

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| refine(&*ctx, COPPER, SILVER, param(&*ctx, "count")))),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::{COPPER, ID, SILVER};
    use jackioh_engine::testkit::*;

    use crate::scenario;

    /// The Coppers and Silvers in the graveyard once this is played over five Coppers there.
    fn after(radiant: bool) -> (usize, usize) {
        let mut s = scenario(json!({ "p1": {
            "hand": [{ "def": ID, "radiant": radiant }],
            "graveyard": [COPPER, COPPER, COPPER, COPPER, COPPER],
            "library": [COPPER],
        } }));
        s.jlards().play(ID, json!({}));
        let graveyard = &s.state().players[PlayerId::P1].graveyard;
        let count = |id: &str| graveyard.iter().filter(|card| card.def_id == id).count();
        (count(COPPER), count(SILVER))
    }

    #[test]
    fn base_refines_two() {
        assert_eq!(after(false), (3, 2));
    }

    #[test]
    fn radiant_refines_four() {
        assert_eq!(after(true), (1, 4));
    }

    #[test]
    fn a_radiant_copper_becomes_a_radiant_silver_and_none_does_nothing() {
        let mut s = scenario(json!({ "p1": {
            "hand": [ID, ID],
            "graveyard": [{ "def": COPPER, "radiant": true }],
            "mana": 4,
        } }));
        s.jlards().play(ID, json!({}));
        s.play(ID, json!({}));
        let graveyard = &s.state().players[PlayerId::P1].graveyard;
        let silver = graveyard.iter().find(|card| card.def_id == SILVER);
        assert!(silver.is_some_and(|card| card.radiant));
        assert!(!graveyard.iter().any(|card| card.def_id == COPPER));
    }
}
