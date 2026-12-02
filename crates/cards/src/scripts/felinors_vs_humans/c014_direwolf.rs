//! SPEC §8.14 FvH #14 Direwolf (R5235000).
//! Keywords only: catalog data (§6.1); Frenzy per R3543003 and R2521002, First Strike per R93.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-014";

pub fn script() -> CardScripts {
    let base = Script::default();
    CardScripts {
        radiant: base.clone(),
        base,
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::{filler, scenario};

    /// Each dies to the Direwolf's strike and would kill it if it struck back.
    const BITER: &str = "stand-in (1) 9/2";
    const FILLER: &str = "core-005"; // Stockpile: always playable, so no turn ends by itself.

    /// p1 plays the Direwolf into lane 1, facing two Biters.
    fn played(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "library": filler(4), "mana": 10 },
            "p2": { "hand": [FILLER], "field": [BITER, BITER], "library": filler(4) },
        }));
        s.play(ID, json!({ "zone": 1 }));
        s
    }

    /// The Biter dies before it strikes back; the kill frees a second attack, at a Unit only while it is
    /// still summoning sick.
    fn rushes_strikes_first_and_attacks_again(radiant: bool, health: i32) {
        let mut s = played(radiant);
        let wolf = s.unit_at(P1, 1);
        s.expect_refused(|s| s.attack(&wolf, "hero"));
        s.attack(&wolf, s.unit_at(P2, 1));
        assert!(s.unit(P2, 1).is_none(), "the first Biter died");
        s.expect_stats(&wolf, json!({ "health": health }));
        s.attack(&wolf, s.unit_at(P2, 2));
        assert!(s.unit(P2, 2).is_none(), "the second Biter died");
        s.expect_stats(&wolf, json!({ "health": health }));
        s.expect_refused(|s| s.attack(&wolf, "hero"));
    }

    #[test]
    fn declares_no_tuned_numbers() {
        crate::register_all();
        assert!(crate::card_def(ID).params.is_none());
    }

    mod base {
        use super::*;

        #[test]
        fn r3543003_r93_it_rushes_strikes_first_and_attacks_again_after_a_kill() {
            rushes_strikes_first_and_attacks_again(false, 2);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3543003_r93_it_rushes_strikes_first_and_attacks_again_after_a_kill() {
            rushes_strikes_first_and_attacks_again(true, 4);
        }
    }
}
