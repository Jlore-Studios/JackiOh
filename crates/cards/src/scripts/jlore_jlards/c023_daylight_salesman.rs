//! SPEC §8.20 JJ #23 Daylight Salesman.
//! A declared hand card (R81), exiled out of the deck for good; with none in hand it is a plain Unit.

use jackioh_engine::prelude::*;

use crate::scripts::series::salesman::sells;

pub const ID: &str = "jlorejlards-023";

pub fn script() -> CardScripts {
    let base = sells(|ctx| {
        gain_mana(GainManaArgs {
            amount: param(ctx, "mana"),
            player: None,
        })
    });
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const ACOLYTE: &str = "jlorejlards-008"; // Novice Acolyte

    /// The mana left of 4 once this has sold an Acolyte.
    fn mana_after(radiant: bool) -> i32 {
        let mut s = scenario(json!({ "p1": {
            "hand": [{ "def": ID, "radiant": radiant }, ACOLYTE],
            "mana": 4,
        } }));
        s.jlards();
        let sold = pick::targets(pick::instance(s.card(ACOLYTE)));
        s.play(ID, sold);
        s.expect_in_zone(ACOLYTE, "exile");
        s.expect_in_zone(ID, "field");
        s.state().players[PlayerId::P1].mana.current
    }

    #[test]
    fn base_sells_a_card_for_three_mana() {
        assert_eq!(mana_after(false), 3);
    }

    #[test]
    fn radiant_sells_it_for_six() {
        assert_eq!(mana_after(true), 6);
    }

    #[test]
    fn with_nothing_to_sell_it_gives_nothing() {
        let mut s = scenario(json!({ "p1": { "hand": [ID], "mana": 4 } }));
        s.jlards().play(ID, json!({}));
        s.expect_in_zone(ID, "field");
        s.expect_mana(PlayerId::P1, 0);
    }
}
