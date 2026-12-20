//! SPEC §8.16 VG #78.3 Greater Healing Potion (R5865100, R19, R656, R386, R8341007, R767000).
//! A declared target, any Unit or hero (R19), aimed to help (R656): `heal` it, then `draw` (R386's `heal`
//! and `draw`).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-078-3";

fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl {
        aim: Some(TargetAim::Help),
        ..TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit", "hero"] }))
    }]
}

fn greater_healing() -> Script {
    Script {
        targets: targets(),
        cry: Some(hook(|ctx| {
            vec![
                heal(json_as(json!({ "target": { "of": "chosen" }, "amount": param(&*ctx, "heal") }))),
                draw(json_as(json!({ "count": param(&*ctx, "draw") }))),
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // Same script: the Radiant face's `heal` is 24 and `draw` 2 (R386).
    CardScripts { base: greater_healing(), radiant: greater_healing() }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn heals_the_hero(radiant: bool, healed: i32, drawn: usize) {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "health": 2, "library": filler(4) },
            "p2": { "hand": [FILLER] },
        }));
        s.play(ID, pick::targets(pick::hero(P1)));
        s.expect_health(P1, 2 + healed);
        assert_eq!(s.hand(P1).len(), 1 + drawn);
    }

    mod base {
        use super::*;

        #[test]
        fn heals_a_target_12_and_draws_a_card() {
            heals_the_hero(false, 12, 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn heals_a_target_24_and_draws_2_cards() {
            heals_the_hero(true, 24, 2);
        }
    }
}
