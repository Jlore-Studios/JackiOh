//! SPEC §8.16 VG #97 Apex Predator Dario (R5865100, R7758000, R9652001, R9652005; §6.3).
//! Disciple of #69 Yates (`disciple_cry`). Cry: the declared `mice` of #97.1 MOUSE to hand (Radiant: Radiant).
//! Deathstalker Dario until issue #9652, whose two hunts (R7782006) `before_9652` keeps for
//! replays (R767000).

use jackioh_engine::prelude::*;

use crate::disciples::{add_new, disciple_cry};

pub const ID: &str = "vainglorious-097";

const YATES: &str = "vainglorious-069";
const MOUSE: &str = "vainglorious-097-1";

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(disciple_cry(YATES, radiant, |ctx, radiant| {
            (0..param(&*ctx, "mice")).map(|_| add_new(MOUSE, radiant)).collect()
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

    use super::{ID, MOUSE, YATES};

    const MICE: usize = 3;

    fn adds_yates_and_three_free_mice(radiant: bool) {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "mana": 10, "library": filler(6) },
            "p2": { "library": filler(6) },
        }));
        s.play(ID, json!({}));
        let hand = s.hand(P1);
        let mut expected = vec![YATES.to_string()];
        expected.extend(std::iter::repeat_n(MOUSE.to_string(), MICE));
        assert_eq!(def_ids(&hand), expected);
        assert!(hand.iter().all(|card| card.radiant == radiant));
        for mouse in &hand[1..] {
            assert_eq!(jackioh_engine::mana::effective_cost(s.state(), mouse, Default::default()), 0);
        }
        assert!((1..=5).all(|lane| s.unit(P2, lane).is_none()), "none for the opponent");
    }

    mod base {
        use super::*;

        #[test]
        fn r9652005_adds_yates_and_three_mice_that_cost_0() {
            adds_yates_and_three_free_mice(false);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r9652005_adds_a_radiant_yates_and_three_radiant_mice() {
            adds_yates_and_three_free_mice(true);
        }
    }
}
