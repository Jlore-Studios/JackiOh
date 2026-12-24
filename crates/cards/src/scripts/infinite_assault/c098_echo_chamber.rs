//! SPEC §8.13 IA #98 Echo Chamber (R4577000).
//! S T-axnit's shape on enemy Units alone, no Lifesteal: one hit of `damage` (R386) per resolution
//! (`StaticFlags.echo`, §6.2; the repeat asks its target afresh). Echo counts are the keyword's
//! own, not params (R482's `KEYWORD` row).

use jackioh_engine::effects::damage;
use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-098";

const ECHO: i32 = 1;
const RADIANT_ECHO: i32 = 3;
/// The Radiant Echo through #8853.
const RADIANT_ECHO_BEFORE_8853: i32 = 2;

fn face(echo: i32) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            echo: Some(echo),
            ..StaticFlags::default()
        }),
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "enemy", "of": ["unit"] }))],
        cry: Some(hook(|ctx| {
            vec![damage(json_as(json!({
                "to": { "of": "chosen" },
                "amount": param(&*ctx, "damage"),
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(ECHO),
        radiant: face(RADIANT_ECHO),
    }
}

/// R767000: the Radiant Echo before the Radiant pass (#8853).
pub fn script_before_8853() -> CardScripts {
    CardScripts {
        base: face(ECHO),
        radiant: face(RADIANT_ECHO_BEFORE_8853),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, script_before_8853};
    use crate::testing::*;

    const BODY: &str = "stand-in (2) 5/6";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant)] },
            "p2": { "field": [BODY] },
        }))
    }

    mod base {
        use super::*;

        #[test]
        fn echo_1_hits_twice() {
            let mut s = board(false);
            let body = s.unit_at(P2, 1);
            s.play(ID, pick::targets(pick::instance(&body)));
            s.expect_stats(&body, json!({ "health": 4 }));
            assert!(s.state().pending.is_some(), "the Echo repeat asks its target");
            s.answer(pick::instance(&body));
            s.expect_stats(body.id.as_str(), json!({ "health": 2 }));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r8853000_echo_3_hits_four_times() {
            hits(4);
        }

        #[test]
        fn r767000_the_script_before_8853_hits_three_times() {
            crate::under_kept(ID, script_before_8853(), || hits(3));
        }

        /// The Radiant cast at a Unit of 20 Health: 2 damage from it and from each Echo.
        fn hits(casts: i32) {
            let mut s = scenario(json!({
                "p1": { "hand": [card_spec(ID, true)] },
                "p2": { "field": ["stand-in (2) 1/20"] },
            }));
            let body = s.unit_at(P2, 1);
            s.play(ID, pick::targets(pick::instance(&body)));
            for _ in 1..casts {
                s.answer(pick::instance(&body));
            }
            assert!(s.state().pending.is_none(), "no Echo is left");
            s.expect_stats(body.id.as_str(), json!({ "health": 20 - 2 * casts }));
        }
    }
}
