//! SPEC §8.20 JJ #26 Goldoron.
//! `gain_card`: no pile loses a copy (§19.3).

use jackioh_engine::prelude::*;

use crate::scripts::series::refining::GOLD;

pub const ID: &str = "jlorejlards-026";

fn gives(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            vec![gain_card(GainCardArgs {
                def_id: GOLD.to_string(),
                radiant: Some(radiant),
                ..GainCardArgs::default()
            })]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: gives(false),
        radiant: gives(true),
    }
}

#[cfg(test)]
mod tests {
    use super::{GOLD, ID};
    use jackioh_engine::testkit::*;

    use crate::scenario;

    /// The Radiant marks of the Golds in the graveyard once this is played.
    fn golds_after(radiant: bool) -> Vec<bool> {
        let mut s = scenario(json!({ "p1": { "hand": [{ "def": ID, "radiant": radiant }] } }));
        s.jlards().play(ID, json!({}));
        let graveyard = &s.state().players[PlayerId::P1].graveyard;
        graveyard.iter().filter(|card| card.def_id == GOLD).map(|card| card.radiant).collect()
    }

    #[test]
    fn base_puts_a_gold_into_your_graveyard() {
        assert_eq!(golds_after(false), [false]);
    }

    #[test]
    fn radiant_puts_a_radiant_gold_there() {
        assert_eq!(golds_after(true), [true]);
    }
}
