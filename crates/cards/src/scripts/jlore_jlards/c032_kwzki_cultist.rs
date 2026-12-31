//! SPEC §8.20 JJ #32 Kwzki Cultist.
//! Counted as the Cry resolves, wherever they are but in exile (`owned_cards_of`), this one included.

use jackioh_engine::prelude::*;

pub const ID: &str = "jlorejlards-032";

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| {
            let own = owned_cards_of(ctx.state, ctx.controller);
            let cultists = own.iter().filter(|card| identity_of(&card.def_id) == ID).count() as i32;
            let amount = param(&*ctx, "valor") * cultists;
            vec![gain_valor(JlardsAmountArgs { amount, player: None })]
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

    /// The Valor its player has once this is played, with one more in the library, one in the graveyard and an enemy's
    /// on the board.
    fn valor_after(radiant: bool) -> i32 {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "library": [ID], "graveyard": [ID] },
            "p2": { "field": [{ "def": ID, "lane": 1 }] },
        }));
        s.jlards();
        let hand = s.hand("p1")[0].id.clone();
        s.play(hand.as_str(), json!({ "zone": 1 }));
        jackioh_engine::jlards::valor_of(s.state(), PlayerId::P1)
    }

    #[test]
    fn base_gives_valor_for_each_of_yours() {
        assert_eq!(valor_after(false), 3);
    }

    #[test]
    fn radiant_gives_twice_as_much() {
        assert_eq!(valor_after(true), 6);
    }
}
