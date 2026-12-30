//! SPEC §8.20 JJ #4 Diamonds.
//! Mana that counts as the turn's maximum (`gain_currency`, §19.2).

use jackioh_engine::prelude::*;

pub const ID: &str = "jlorejlards-004";

pub fn script() -> CardScripts {
    let base = Script {
        static_flags: Some(StaticFlags {
            cast_on_draw: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(hook(|ctx| {
            let amount = param(&*ctx, "mana");
            vec![gain_currency(JlardsAmountArgs { amount, player: None })]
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

    /// The mana and max mana a new hand holding this gives its player, for the turn it is for.
    fn given(radiant: bool) -> (i32, i32) {
        let library = json!([{ "def": ID, "radiant": radiant }, FILLER, FILLER, FILLER, FILLER]);
        let mut s = scenario(json!({ "p1": { "library": library } }));
        s.jlards().end_turn();
        s.expect_in_zone(ID, "graveyard");
        let mana = &s.state().players[PlayerId::P1].mana;
        (mana.current, mana.max)
    }

    #[test]
    fn base_gives_mana_that_counts_as_the_maximum() {
        assert_eq!(given(false), (5, 5));
    }

    #[test]
    fn radiant_gives_twice_as_much() {
        assert_eq!(given(true), (10, 10));
    }
}
