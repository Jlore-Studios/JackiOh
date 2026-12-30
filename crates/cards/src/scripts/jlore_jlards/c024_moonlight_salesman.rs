//! SPEC §8.20 JJ #24 Moonlight Salesman.
//! JJ #23's sale, for cards.

use jackioh_engine::effects::draw;
use jackioh_engine::prelude::*;

use crate::scripts::series::salesman::sells;

pub const ID: &str = "jlorejlards-024";

pub fn script() -> CardScripts {
    let base = sells(|ctx| {
        draw(DrawArgs {
            count: param(ctx, "draw"),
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
    const SPELL: &str = "stand-in (9) Spell";

    /// The cards in hand once this is played from a hand of `others` and itself, selling the first of them.
    fn hand_after(radiant: bool, others: &[&str]) -> usize {
        let mut hand = vec![json!({ "def": ID, "radiant": radiant })];
        hand.extend(others.iter().map(|id| json!(id)));
        let library = [SPELL; 6];
        let mut s = scenario(json!({ "p1": { "hand": hand, "library": library, "mana": 4 } }));
        s.jlards();
        let sold = match others.first() {
            Some(id) => pick::targets(pick::instance(s.card(*id))),
            None => json!({}),
        };
        s.play(ID, sold);
        if let Some(id) = others.first() {
            s.expect_in_zone(*id, "exile");
        }
        s.state().players[PlayerId::P1].hand.len()
    }

    #[test]
    fn base_sells_a_card_for_two() {
        assert_eq!(hand_after(false, &[ACOLYTE]), 2);
    }

    #[test]
    fn radiant_sells_it_for_four() {
        assert_eq!(hand_after(true, &[ACOLYTE]), 4);
    }

    #[test]
    fn with_nothing_to_sell_it_draws_nothing() {
        assert_eq!(hand_after(false, &[]), 0);
    }
}
