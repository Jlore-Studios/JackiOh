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
    use super::ID;
    use crate::testing::*;

    const BODY: &str = "stand-in (2) 5/5";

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
            s.expect_stats(&body, json!({ "health": 3 }));
            assert!(s.state().pending.is_some(), "the Echo repeat asks its target");
            s.answer(pick::instance(&body));
            s.expect_stats(body.id.as_str(), json!({ "health": 1 }));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn echo_2_hits_three_times() {
            let mut s = board(true);
            let body = s.unit_at(P2, 1);
            s.play(ID, pick::targets(pick::instance(&body)));
            s.answer(pick::instance(&body));
            s.answer(pick::instance(&body));
            s.expect_in_zone(body.id.as_str(), "graveyard");
        }
    }
}
