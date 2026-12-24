//! SPEC §8.16 VG #48 Midday Drake (R5865100, R386, R1143).
//! Cry: the Drake gains its `gain` per empty space in its controller's hand (Meditative #79's hand size less
//! the cards held, never below 0), §10.4 layer 4.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-048";

fn midday() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            let count = (hand_cap_of(&*ctx.state, ctx.controller) - zone_count(&*ctx.state, ctx.controller, OffFieldZone::Hand)).max(0);
            vec![buff(json_as(json!({ "target": { "of": "self" }, "attack": count * param(&*ctx, "gain") })))]
        })),
        preview: Some(crate::live_counts::hand_spaces("for each empty space in your hand")),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // Same script: the Radiant face's `gain` is 2 (R386) and its stats are the catalog's.
    CardScripts { base: midday(), radiant: midday() }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// The Drake in hand beside `held` fillers, which stay there as its Cry resolves.
    fn drake(radiant: bool, held: usize) -> Scenario {
        let mut hand = vec![json!({ "def": ID, "radiant": radiant })];
        hand.extend(vec![json!(FILLER); held]);
        scenario(json!({
            "p1": { "hand": hand, "mana": 10 },
            "p2": { "hand": [FILLER] },
        }))
    }

    mod base {
        use super::*;

        #[test]
        fn its_cry_gains_1_attack_for_each_empty_space_in_hand() {
            let mut s = drake(false, 3);
            s.play(ID, json!({}));
            s.expect_stats(ID, json!({ "attack": 8, "health": 4 }));
        }

        #[test]
        fn nine_cards_held_leave_one_empty_space() {
            let mut s = drake(false, 9);
            s.play(ID, json!({}));
            s.expect_stats(ID, json!({ "attack": 2, "health": 4 }));
        }

        #[test]
        fn a_larger_hand_size_counts_its_extra_spaces() {
            let mut s = drake(false, 3);
            s.state_mut().players[P1].hand_cap = Some(12);
            s.play(ID, json!({}));
            s.expect_stats(ID, json!({ "attack": 10, "health": 4 }));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn its_cry_gains_2_attack_for_each_empty_space_in_hand() {
            let mut s = drake(true, 3);
            s.play(ID, json!({}));
            s.expect_stats(ID, json!({ "attack": 16, "health": 8 }));
        }
    }
}
