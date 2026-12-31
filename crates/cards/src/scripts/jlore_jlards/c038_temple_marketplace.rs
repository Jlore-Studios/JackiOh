//! SPEC §8.20 JJ #38 Temple Marketplace.
//! The Buy is this turn's, beside the one every turn has (§19.3).

use jackioh_engine::prelude::*;

pub const ID: &str = "jlorejlards-038";

pub fn script() -> CardScripts {
    let base = Script {
        start_of_turn: Some(hook(|ctx| {
            let gained = |key| JlardsAmountArgs { amount: param(&*ctx, key), player: None };
            vec![gain_buys(gained("buys")), invoke(gained("prophet"))]
        })),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// Its controller's Buys and Prophet as their next turn starts.
    fn after_a_round(radiant: bool) -> (i32, i32) {
        let mut s = scenario(json!({ "p1": { "backrow": [{ "def": ID, "radiant": radiant }] } }));
        s.jlards().end_turn().end_turn();
        let state = s.state();
        (
            jackioh_engine::jlards::buys_of(state, PlayerId::P1),
            jackioh_engine::jlards::prophet_of(state, PlayerId::P1),
        )
    }

    #[test]
    fn base_gives_a_buy_and_invokes_as_the_turn_starts() {
        assert_eq!(after_a_round(false), (2, 1));
    }

    #[test]
    fn radiant_gives_twice_as_much() {
        assert_eq!(after_a_round(true), (3, 2));
    }
}
