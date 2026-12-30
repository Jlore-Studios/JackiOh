//! SPEC §8.20 JJ #25 Day Trader.
//! Counts its controller's graveyard as the Cry resolves; a Radiant Silver is one Silver.

use jackioh_engine::prelude::*;

use crate::scripts::series::refining::{SILVER, in_graveyard};

pub const ID: &str = "jlorejlards-025";

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| {
            let silvers = in_graveyard(&*ctx, SILVER).len() as i32;
            let amount = param(&*ctx, "mana") * silvers;
            vec![gain_mana(GainManaArgs { amount, player: None })]
        })),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::{ID, SILVER};
    use jackioh_engine::testkit::*;

    use crate::scenario;

    /// The mana left of 3 once this is played over two Silvers and a Gold.
    fn mana_after(radiant: bool) -> i32 {
        let mut s = scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }],
                "graveyard": [SILVER, { "def": SILVER, "radiant": true }, "jlorejlards-003"], // Gold
                "library": [SILVER],
                "mana": 3,
            },
            "p2": { "graveyard": [SILVER] },
        }));
        s.jlards().play(ID, json!({}));
        s.state().players[PlayerId::P1].mana.current
    }

    #[test]
    fn base_gives_one_for_each_silver_in_your_graveyard() {
        assert_eq!(mana_after(false), 2);
    }

    #[test]
    fn radiant_gives_two_for_each() {
        assert_eq!(mana_after(true), 4);
    }
}
