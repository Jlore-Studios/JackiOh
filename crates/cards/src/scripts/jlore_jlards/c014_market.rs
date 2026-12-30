//! SPEC §8.20 JJ #14 Market.
//! One draw on both faces, so copies of it never draw a deck round and round.

use jackioh_engine::effects::draw;
use jackioh_engine::prelude::*;

pub const ID: &str = "jlorejlards-014";

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| {
            let count = param(&*ctx, "draw");
            let (buys, mana) = (param(&*ctx, "buys"), param(&*ctx, "mana"));
            vec![
                draw(DrawArgs { count, player: None }),
                gain_buys(JlardsAmountArgs { amount: buys, player: None }),
                gain_mana(GainManaArgs { amount: mana, player: None }),
            ]
        })),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::jlards::buys_of;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const SPELL: &str = "stand-in (9) Spell";

    /// The mana, Buys and cards in hand once this is played with 3 mana.
    fn after(radiant: bool) -> (i32, i32, usize) {
        let mut s = scenario(json!({ "p1": {
            "hand": [{ "def": ID, "radiant": radiant }],
            "library": [SPELL, SPELL, SPELL],
            "mana": 3,
        } }));
        s.jlards().play(ID, json!({}));
        let side = &s.state().players[PlayerId::P1];
        (side.mana.current, buys_of(s.state(), PlayerId::P1), side.hand.len())
    }

    #[test]
    fn base_draws_and_gives_a_buy_and_a_mana() {
        assert_eq!(after(false), (1, 2, 1));
    }

    #[test]
    fn radiant_gives_two_buys_and_three_mana_and_still_draws_one() {
        assert_eq!(after(true), (3, 3, 1));
    }

    #[test]
    fn a_currency_card_it_draws_casts_itself() {
        let mut s = scenario(json!({ "p1": {
            "hand": [ID, SPELL],
            "library": ["jlorejlards-003", SPELL], // Gold
            "mana": 3,
        } }));
        s.jlards().play(ID, json!({}));
        s.expect_mana(PlayerId::P1, 4);
        s.expect_in_zone("jlorejlards-003", "graveyard"); // Gold
    }
}
