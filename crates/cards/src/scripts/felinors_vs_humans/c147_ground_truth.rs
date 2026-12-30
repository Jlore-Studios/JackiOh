//! SPEC §8.14 FvH #147 Plagiarized: Ground Truth (R2195003, R4577000, R4592000, R4592003, R5235001, R767000).
//! A copy of IA #191 as of the set's founding (FV4), not a re-export; no change.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-147";

fn surcharge_aura() -> CostAuraHook {
    read_hook(|args| {
        vec![CostAura {
            rule: CostRule {
                amount: Some(param(&args, "surcharge")),
                ..CostRule::default()
            },
            whose: CostAuraWhose::Opponents,
            ban: None,
        }]
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        static_flags: Some(StaticFlags {
            reveals_opponents_hand: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    };
    let radiant = Script {
        static_flags: Some(StaticFlags {
            reveals_opponents_hand: Some(true),
            ..StaticFlags::default()
        }),
        cost_aura: Some(surcharge_aura()),
        ..Script::default()
    };
    CardScripts { base, radiant }
}

// FvH #147 — SPEC §8.14 row 147; IA #191's tests (SPEC §8.13 row 191), on this card.
#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const ENEMY_CARD: &str = "core-005";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "field": [{ "def": ID, "radiant": radiant, "lane": 1 }],
                "mana": 10,
            },
            "p2": {
                "hand": [ENEMY_CARD],
                "mana": 10,
            },
        }))
    }

    mod base {
        use super::*;

        #[test]
        fn r4592003_hand_is_revealed_to_opponent() {
            let mut s = board(false);
            s.expect_stats(s.unit_at(P1, 1), json!({ "attack": 3, "health": 4 }));
            assert!(jackioh_engine::revealed_hand::hand_revealed_to(s.state(), P2, P1));
            let enemy_card = s.hand(P2)[0].clone();
            assert_eq!(
                cost_now(s.state(), &enemy_card),
                2,
                "no surcharge on the base face"
            );
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn is_6_8_and_surges_opponent_cards() {
            let mut s = board(true);
            s.expect_stats(s.unit_at(P1, 1), json!({ "attack": 6, "health": 8 }));
            assert!(jackioh_engine::revealed_hand::hand_revealed_to(s.state(), P2, P1));
            let enemy_card = s.hand(P2)[0].clone();
            assert_eq!(cost_now(s.state(), &enemy_card), 3); // 2 + 1 surcharge
        }
    }
}
