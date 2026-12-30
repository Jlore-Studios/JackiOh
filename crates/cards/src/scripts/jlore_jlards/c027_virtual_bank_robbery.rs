//! SPEC §8.20 JJ #27 Virtual Bank Robbery.
//! `gain_card` twice, no pile losing a copy (§19.3), then the card leaves the deck.

use jackioh_engine::effects::exile;
use jackioh_engine::prelude::*;

pub const ID: &str = "jlorejlards-027";

const ROBUX: &str = "jlorejlards-006"; // Robux
const TIX: &str = "jlorejlards-005"; // Tix

fn robs(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            let loot = |def_id: &str| {
                gain_card(GainCardArgs {
                    def_id: def_id.to_string(),
                    radiant: Some(radiant),
                    ..GainCardArgs::default()
                })
            };
            vec![loot(ROBUX), loot(TIX), exile(ExileArgs { target: TargetSpec::SelfCard })]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: robs(false),
        radiant: robs(true),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, ROBUX, TIX};
    use jackioh_engine::testkit::*;

    use crate::scenario;

    /// What the graveyard holds once this is played, each with its Radiant mark.
    fn loot(radiant: bool) -> Vec<(String, bool)> {
        let mut s = scenario(json!({ "p1": { "hand": [{ "def": ID, "radiant": radiant }] } }));
        s.jlards().play(ID, json!({}));
        s.expect_in_zone(ID, "exile");
        let graveyard = &s.state().players[PlayerId::P1].graveyard;
        graveyard.iter().map(|card| (card.def_id.clone(), card.radiant)).collect()
    }

    #[test]
    fn base_puts_a_robux_and_a_tix_into_your_graveyard_and_is_exiled() {
        assert_eq!(loot(false), [(ROBUX.to_string(), false), (TIX.to_string(), false)]);
    }

    #[test]
    fn radiant_puts_radiant_ones_there() {
        assert_eq!(loot(true), [(ROBUX.to_string(), true), (TIX.to_string(), true)]);
    }
}
