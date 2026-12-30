//! SPEC §8.20 JJ #15 Big Spenda.
//! JJ #14 Market's three gifts on a Cry; a Unit does not come round until it dies.

use jackioh_engine::effects::draw;
use jackioh_engine::prelude::*;

pub const ID: &str = "jlorejlards-015";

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

    /// The mana, Buys and cards in hand once this is played with 5 mana.
    fn after(radiant: bool) -> (i32, i32, usize) {
        let mut s = scenario(json!({ "p1": {
            "hand": [{ "def": ID, "radiant": radiant }],
            "library": [SPELL, SPELL, SPELL, SPELL, SPELL],
            "mana": 5,
        } }));
        s.jlards().play(ID, json!({}));
        let side = &s.state().players[PlayerId::P1];
        (side.mana.current, buys_of(s.state(), PlayerId::P1), side.hand.len())
    }

    #[test]
    fn base_draws_two_and_gives_two_buys_and_two_mana() {
        assert_eq!(after(false), (2, 3, 2));
    }

    #[test]
    fn radiant_doubles_all_three() {
        assert_eq!(after(true), (4, 5, 4));
    }
}
