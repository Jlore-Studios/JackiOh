//! SPEC §8.20 JJ #16 Careful Investment.
//! `next_turn_mana`, which comes on top of what the next hand gives (§19.2).

use jackioh_engine::effects::{draw, next_turn_mana};
use jackioh_engine::prelude::*;

pub const ID: &str = "jlorejlards-016";

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| {
            let (count, mana) = (param(&*ctx, "draw"), param(&*ctx, "mana"));
            vec![
                draw(DrawArgs { count, player: None }),
                next_turn_mana(NextTurnManaArgs { amount: mana, player: None }),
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
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const SPELL: &str = "stand-in (9) Spell";
    const COPPER: &str = "jlorejlards-001"; // Copper

    /// Plays this and reads its player's hand and mana, then their mana on their next turn, whose hand has two Coppers.
    fn after(radiant: bool) -> (usize, i32, i32) {
        let mut s = scenario(json!({ "p1": {
            "hand": [{ "def": ID, "radiant": radiant }],
            "library": [SPELL, COPPER, COPPER, SPELL, SPELL, SPELL, SPELL],
            "mana": 2,
        } }));
        s.jlards().play(ID, json!({}));
        let side = &s.state().players[PlayerId::P1];
        let now = (side.hand.len(), side.mana.current);
        s.end_turn();
        s.end_turn();
        (now.0, now.1, s.state().players[PlayerId::P1].mana.current)
    }

    #[test]
    fn base_draws_and_pays_two_next_turn() {
        assert_eq!(after(false), (1, 1, 4));
    }

    #[test]
    fn radiant_pays_five_next_turn() {
        assert_eq!(after(true), (1, 1, 7));
    }
}
