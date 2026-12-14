//! SPEC §8.16 VG #2 Evil Engine (R5865651, R5865010).
//! Cast on Discard (`StaticFlags.cast_on_discard`, R5865010); its text runs on a play from the hand too, as a
//! cast on draw card's does. "Draw {draw}" is that many draws (§2.4). Radiant: each is a `draw_priced` whose
//! card takes a `costMod` of −{discount} once in the hand (R65); a card cast on draw or burned takes nothing.

use jackioh_engine::effects::{draw, draw_priced};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-002";

fn face(radiant: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            cast_on_discard: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(hook(move |ctx| {
            let count = param(&*ctx, "draw");
            if !radiant {
                return vec![draw(json_as(json!({ "count": count })))];
            }
            let discount = param(&*ctx, "discount");
            (0..count).map(|_| draw_priced(json_as(json!({ "costMod": -discount })))).collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    /// Core #6 Mana Well, a (3) Spell.
    const DEAR: &str = MANA_WELL;
    /// (0) Spell: discard your hand (Classic #28 Second Wind's verb, R31).
    const DUMP: &str = "vainglorious-001";

    fn engine(radiant: bool, how: &str) -> Scenario {
        let card = json!({ "def": super::ID, "radiant": radiant });
        let hand = if how == "discard" { json!([DUMP, card]) } else { json!([card]) };
        scenario(json!({
            "p1": { "hand": hand, "library": [DEAR, DEAR, DEAR, DEAR, DEAR, DEAR] },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }))
    }

    /// Each hand card's discount: its price now less its printed cost.
    fn discounts(s: &Scenario) -> Vec<i32> {
        s.hand(P1).iter().map(|card| cost_now(s.state(), card) - printed_cost(s.state(), card)).collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r5865651_played_from_the_hand_it_draws_four() {
            let mut s = engine(false, "play");
            s.play(super::super::ID, json!({}));
            assert_eq!(discounts(&s), vec![0; 4]);
        }

        #[test]
        fn r5865651_r5865010_discarded_it_is_cast_from_the_graveyard_and_draws_four() {
            let mut s = engine(false, "discard");
            s.play(DUMP, json!({}));
            assert_eq!(s.hand(P1).len(), 4);
            s.expect_in_zone(super::super::ID, "graveyard");
            assert_eq!(s.pile(P1, "library").len(), 2);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5865651_each_card_it_draws_costs_two_less() {
            let mut s = engine(true, "play");
            s.play(super::super::ID, json!({}));
            assert_eq!(discounts(&s), vec![-2; 4]);
        }

        #[test]
        fn r5865651_discarded_its_draws_cost_two_less_too() {
            let mut s = engine(true, "discard");
            s.play(DUMP, json!({}));
            assert_eq!(discounts(&s), vec![-2; 4]);
        }
    }
}
