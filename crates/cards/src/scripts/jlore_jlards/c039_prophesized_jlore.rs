//! SPEC §8.20 JJ #39 Prophesized Jlore.
//! Sold for Prophet (§19.4), so it comes to the hand: cast from there for its cost, and on every later draw.

use jackioh_engine::prelude::*;

pub const ID: &str = "jlorejlards-039";

pub fn script() -> CardScripts {
    let base = Script {
        static_flags: Some(StaticFlags { cast_on_draw: Some(true), ..StaticFlags::default() }),
        cry: Some(hook(|ctx| {
            let amount = param(&*ctx, "valor");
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

    /// The Valor its player has once a new hand holding this is drawn.
    fn valor_after(radiant: bool) -> i32 {
        let library = json!([{ "def": ID, "radiant": radiant }, FILLER, FILLER, FILLER, FILLER]);
        let mut s = scenario(json!({ "p1": { "library": library } }));
        s.jlards().end_turn();
        s.expect_in_zone(ID, "graveyard");
        jackioh_engine::jlards::valor_of(s.state(), PlayerId::P1)
    }

    #[test]
    fn base_gives_its_valor_as_it_is_drawn() {
        assert_eq!(valor_after(false), 25);
    }

    #[test]
    fn radiant_gives_twice_as_much() {
        assert_eq!(valor_after(true), 50);
    }

    #[test]
    fn from_the_hand_it_is_cast_for_its_cost() {
        let mut s = scenario(json!({ "p1": { "hand": [ID], "mana": 5 } }));
        s.jlards().play(ID, json!({}));
        assert_eq!(jackioh_engine::jlards::valor_of(s.state(), PlayerId::P1), 25);
        s.expect_mana("p1", 0);
    }
}
