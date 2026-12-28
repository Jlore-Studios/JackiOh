//! SPEC §8.13 IA #123 Cost Injection (R4577000).
//! T-AI-7 Alignment Tax's price rule turned outward (R4590004): holds only during the opponent's
//! next turn, reaching every card they play then, cards drawn during it included (R48).
//! R1748003: the hike is a fixed price.

use jackioh_engine::effects::add_cost_rule;
use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-123";

/// IA #123 declares no params, so the hike lives here; `tests/cross/params.rs` lists it (R1748003).
const HIKE: i32 = 1;
const RADIANT_HIKE: i32 = 2;

fn injection(hike: i32) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            vec![add_cost_rule(json_as(json!({
                "player": "enemy",
                "rule": { "amount": param_or(&*ctx, "surcharge", hike) },
                "lasts": "theirNextTurn",
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: injection(HIKE),
        radiant: injection(RADIANT_HIKE),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn cost_of(s: &Scenario, card: &CardInstance) -> i32 {
        jackioh_engine::mana::effective_cost(s.state(), card, Default::default())
    }

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "seed": "cost-injection",
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": crate::filler(3) },
            "p2": { "hand": [VANILLA, FILLER], "library": crate::filler(3) },
        }))
    }

    /// Ends the turn and returns the cost of the one card the opponent draws as theirs begins.
    fn end_turn_and_cost_the_draw(s: &mut Scenario) -> i32 {
        let held: Vec<_> = s.hand(P2).iter().map(|card| card.id.clone()).collect();
        s.end_turn();
        let drawn: Vec<_> = s
            .hand(P2)
            .into_iter()
            .filter(|card| !held.contains(&card.id))
            .collect();
        assert_eq!(drawn.len(), 1, "they draw one card at their turn's start");
        cost_of(s, &drawn[0])
    }

    mod base {
        use super::*;

        #[test]
        fn r4590004_the_opponent_s_hand_costs_1_more_during_their_next_turn() {
            let mut s = board(false);
            s.play(ID, json!({}));
            let drawn = end_turn_and_cost_the_draw(&mut s);
            assert_eq!(drawn, 3, "the hike reaches the card drawn that turn");
            let vanilla = s.card(VANILLA).clone();
            assert_eq!(cost_of(&s, &vanilla), 2, "the hike holds on their turn");
            s.end_turn();
            let vanilla = s.card(VANILLA).clone();
            assert_eq!(cost_of(&s, &vanilla), 1, "gone at its cleanup");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4590004_the_opponent_s_hand_costs_2_more_during_their_next_turn() {
            let mut s = board(true);
            s.play(ID, json!({}));
            let drawn = end_turn_and_cost_the_draw(&mut s);
            assert_eq!(drawn, 4, "the hike reaches the card drawn that turn");
            let vanilla = s.card(VANILLA).clone();
            assert_eq!(cost_of(&s, &vanilla), 3, "the Radiant hike holds on their turn");
            s.end_turn();
            let vanilla = s.card(VANILLA).clone();
            assert_eq!(cost_of(&s, &vanilla), 1, "gone at its cleanup");
        }
    }
}
