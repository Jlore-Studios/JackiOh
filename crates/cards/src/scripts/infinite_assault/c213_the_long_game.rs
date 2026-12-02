//! IA #213 The Long Game (SPEC §8.13 row 213, R4577000).
//! Dormant (R1839000, `StaticFlags.slumber`, awake at its controller's second turn, R1839001);
//! `when_this_awakens` (R1839002) `destroy_all`s the enemy Units, Radiant also `draw`s one.

use jackioh_engine::effects::{destroy_all, draw};
use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-213";

const DORMANT_TURNS: i32 = 2;

const RADIANT_DRAWS: i32 = 1;

fn long_game(radiant_face: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            slumber: Some(SlumberText {
                turns: Some(DORMANT_TURNS),
                wakes_by: None,
            }),
            ..StaticFlags::default()
        }),
        triggers: vec![when_this_awakens("awakens", move |_ctx, _event| {
            let mut effects = vec![destroy_all(json_as(json!({
                "side": "enemy",
                "rows": ["units"],
            })))];
            if radiant_face {
                effects.push(draw(json_as(json!({ "count": RADIANT_DRAWS }))));
            }
            effects
        })],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: long_game(false),
        radiant: long_game(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::scenario;

    const VANILLA: &str = "stand-in (1) 4/4 R12/12";
    const FILLER: &str = "core-005"; // Stockpile: a play always open, so no turn ends by itself.

    fn awakened(radiant: bool, seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, FILLER],
                "library": crate::filler(4),
                "mana": 10,
            },
            "p2": {
                "field": [VANILLA],
                "hand": [FILLER],
                "library": crate::filler(4),
            },
        }));
        s.play(ID, json!({ "zone": 1 }));
        for _ in 0..4 {
            s.end_turn();
        }
        assert_eq!(s.state().active, P1);
        s
    }

    mod base {
        use super::*;

        #[test]
        fn destroys_every_enemy_unit_at_the_2nd_own_start() {
            let s = awakened(false, "long-game-base");
            assert!(s.unit(P2, 1).is_none());
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn destroys_every_enemy_unit_and_draws_one_more_card() {
            let s = awakened(true, "long-game-radiant");
            assert!(s.unit(P2, 1).is_none());
            // Two turn draws plus the awakening's own: one more than the base's three.
            assert_eq!(s.hand(P1).len(), 4);
        }
    }
}
