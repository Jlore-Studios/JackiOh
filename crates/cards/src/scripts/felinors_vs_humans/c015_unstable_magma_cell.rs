//! SPEC §8.14 FvH #15 Unstable Magma-Cell (R5235000).
//! Keywords only: catalog data (§6.1). Brittle (R385) ticks on the field only (R638).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-015";

pub fn script() -> CardScripts {
    let base = Script::default();
    CardScripts {
        radiant: base.clone(),
        base,
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::P1;
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::{filler, next_turn_of, scenario};

    const FILLER: &str = "core-005"; // Stockpile: always playable, so no turn ends by itself.

    /// p1 plays it into lane 1: its instance id.
    fn played(radiant: bool) -> (Scenario, String) {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "library": filler(8), "mana": 10 },
            "p2": { "hand": [FILLER], "library": filler(8) },
        }));
        s.play(ID, json!({ "zone": 1 }));
        let id = s.unit_at(P1, 1).id;
        (s, id)
    }

    /// Stands through `survives` of its controller's turn starts, destroyed at the next.
    fn crumbles_after(radiant: bool, survives: usize) {
        let (mut s, id) = played(radiant);
        for start in 1..=survives {
            next_turn_of(&mut s, P1);
            assert_eq!(s.unit(P1, 1).map(|unit| unit.id), Some(id.clone()), "standing at own start {start}");
        }
        next_turn_of(&mut s, P1);
        s.expect_in_zone(id.as_str(), "graveyard");
    }

    #[test]
    fn declares_no_tuned_numbers() {
        crate::register_all();
        assert!(crate::card_def(ID).params.is_none());
    }

    mod base {
        use super::*;

        #[test]
        fn r385_r638_brittle_2_destroys_it_at_its_second_own_turn_start() {
            crumbles_after(false, 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r385_r638_brittle_3_destroys_it_at_its_third_own_turn_start() {
            crumbles_after(true, 2);
        }
    }
}
