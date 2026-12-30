//! SPEC §8.20 JJ #13 Cursed Pig.
//! Never below 0 (§19.4). No pile sells it: other cards put it in a deck.

use jackioh_engine::prelude::*;

pub const ID: &str = "jlorejlards-013";

pub fn script() -> CardScripts {
    let base = Script {
        static_flags: Some(StaticFlags {
            cast_on_draw: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(hook(|ctx| {
            let amount = -param(&*ctx, "valor");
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

    /// The Valor its player has once a new hand holding this is drawn, from 5.
    fn valor_after(radiant: bool) -> i32 {
        let library = json!([{ "def": ID, "radiant": radiant }, FILLER, FILLER, FILLER, FILLER]);
        let mut s = scenario(json!({ "p1": { "library": library } }));
        s.jlards().set_valor(PlayerId::P1, 5, 0).end_turn();
        s.expect_in_zone(ID, "graveyard");
        jackioh_engine::jlards::valor_of(s.state(), PlayerId::P1)
    }

    #[test]
    fn base_takes_its_valor_as_it_is_drawn() {
        assert_eq!(valor_after(false), 4);
    }

    #[test]
    fn radiant_takes_twice_as_much() {
        assert_eq!(valor_after(true), 3);
    }
}
