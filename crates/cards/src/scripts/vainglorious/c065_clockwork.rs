//! SPEC §8.16 VG #65 Clockwork (R5865902). A Field Spell, Item and Crystal-Item; Spell Damage +1 (Radiant +2)
//! is a catalog keyword. At the end of its controller's turn, `TIMES` (3) Improved by Spell Damage (R5865308,
//! its own included) times: a random card of their hand that costs more than 0 (not X) costs (1) less (C+
//! #49's `discountRandomInHand`, each time drawn anew). The faces differ only in their Spell Damage.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-065";

/// The printed count, before Spell Damage improves it.
const TIMES: i32 = 3;
const DISCOUNT: i32 = 1;

fn face() -> Script {
    Script {
        end_of_turn: Some(hook(|ctx| {
            let times = improved_by_spell_damage(ctx.state, ctx.controller, TIMES);
            (0..times)
                .map(|_| discount_random_in_hand(json_as(json!({ "amount": DISCOUNT }))))
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = face();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const DEAR: &str = "stand-in (9) Spell";

    fn lit(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [DEAR],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "library": filler(6),
            },
            "p2": { "hand": [DEAR], "library": filler(6) },
        }))
    }

    fn own_cost(s: &Scenario) -> i32 {
        let card = s.hand(P1).into_iter().find(|card| card.def_id == DEAR).expect("in hand");
        cost_now(s.state(), &card)
    }

    mod base {
        use super::*;

        #[test]
        fn r5865902_its_count_is_improved_by_its_own_spell_damage() {
            let mut s = lit(false);
            s.end_turn();
            assert_eq!(own_cost(&s), 9 - (TIMES + 1) * DISCOUNT);
        }

        #[test]
        fn r5865902_the_rivals_hand_is_untouched() {
            let mut s = lit(false);
            s.end_turn();
            let card = s.hand(P2).into_iter().find(|card| card.def_id == DEAR).expect("in hand");
            assert_eq!(cost_now(s.state(), &card), 9);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5865902_its_spell_damage_2_adds_two_more() {
            let mut s = lit(true);
            s.end_turn();
            assert_eq!(own_cost(&s), 9 - (TIMES + 2) * DISCOUNT);
        }
    }
}
