//! SPEC §8.20 JJ #22 Advanced Refining.
//! `series/refining.rs`, all three read before the first changes, so no card climbs twice.

use jackioh_engine::prelude::*;

use crate::scripts::series::refining::{COPPER, DIAMONDS, GOLD, SILVER, refine};

pub const ID: &str = "jlorejlards-022";

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| {
            let count = param(&*ctx, "count");
            [(COPPER, SILVER), (SILVER, GOLD), (GOLD, DIAMONDS)]
                .into_iter()
                .flat_map(|(from, to)| refine(&*ctx, from, to, count))
                .collect()
        })),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::{COPPER, DIAMONDS, GOLD, ID, SILVER};
    use jackioh_engine::testkit::*;

    use crate::scenario;

    /// Copper, Silver, Gold and Diamonds in the graveyard once this is played over `graveyard`.
    fn after(radiant: bool, graveyard: &[&str]) -> [usize; 4] {
        let mut s = scenario(json!({ "p1": {
            "hand": [{ "def": ID, "radiant": radiant }],
            "graveyard": graveyard,
            "mana": 5,
        } }));
        s.jlards().play(ID, json!({}));
        let graveyard = &s.state().players[PlayerId::P1].graveyard;
        [COPPER, SILVER, GOLD, DIAMONDS]
            .map(|id| graveyard.iter().filter(|card| card.def_id == id).count())
    }

    #[test]
    fn base_moves_one_of_each_up_a_step() {
        assert_eq!(after(false, &[COPPER, COPPER, SILVER, SILVER, GOLD, GOLD]), [1, 2, 2, 1]);
    }

    #[test]
    fn radiant_moves_two_of_each() {
        assert_eq!(after(true, &[COPPER, COPPER, SILVER, SILVER, GOLD, GOLD]), [0, 2, 2, 2]);
    }

    #[test]
    fn no_card_climbs_twice() {
        assert_eq!(after(true, &[COPPER]), [0, 1, 0, 0]);
    }
}
