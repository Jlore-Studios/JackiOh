//! SPEC §8.16 VG #45 Twilight Drake (R5865100, R386).
//! The Cry counts its controller's hand as it resolves (`zone_count`; the Drake is on the field by then,
//! VG2) and buffs the Drake that many times its `gain` (layer 4, §10.4); an empty hand gains nothing.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-045";

fn twilight() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            let count = zone_count(&*ctx.state, ctx.controller, OffFieldZone::Hand);
            vec![buff(json_as(json!({ "target": { "of": "self" }, "health": count * param(&*ctx, "gain") })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // Same script: the Radiant face's `gain` is 2 (R386) and its stats are the catalog's.
    CardScripts { base: twilight(), radiant: twilight() }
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
        fn its_cry_gains_1_health_for_each_card_left_in_hand() {
            let mut s = drake(false, 3);
            s.play(ID, json!({}));
            s.expect_stats(ID, json!({ "health": 4, "attack": 4 }));
        }

        #[test]
        fn an_empty_hand_gains_nothing() {
            let mut s = drake(false, 0);
            s.play(ID, json!({}));
            s.expect_stats(ID, json!({ "health": 1, "attack": 4 }));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn its_cry_gains_2_health_for_each_card_left_in_hand() {
            let mut s = drake(true, 3);
            s.play(ID, json!({}));
            s.expect_stats(ID, json!({ "health": 8, "attack": 8 }));
        }
    }
}
