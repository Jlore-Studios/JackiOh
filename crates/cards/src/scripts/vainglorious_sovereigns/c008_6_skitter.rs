//! SPEC §8.16 VS #8.6 Skitter (R6063100, R64).
//! `rats` `summon`s of a Rat (VS #8.1), one at a time where a Unit goes (R64), the rest fizzling on a full
//! board. The Radiant face's Rats are Radiant.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-008-6";

const RAT: &str = "vainglorioussovereigns-008-1";

fn skitter(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            (0..param(&*ctx, "rats"))
                .map(|_| summon(json_as(json!({ "defId": RAT, "radiant": radiant }))))
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: skitter(false),
        radiant: skitter(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::P1;
    use jackioh_engine::testkit::*;

    use super::{ID, RAT};
    use crate::scenario;

    const STOCKPILE: &str = "core-005"; // Stockpile
    const BODY: &str = "stand-in (1) 2/2";

    fn cast(radiant: bool, field: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, STOCKPILE],
                "field": field,
                "library": crate::filler(4),
            },
            "p2": { "hand": [STOCKPILE], "library": crate::filler(4) },
        }));
        s.play(ID, json!({}));
        s
    }

    fn rats(s: &Scenario) -> Vec<CardInstance> {
        (1..=5)
            .filter_map(|lane| s.unit(P1, lane))
            .filter(|unit| unit.def_id == RAT)
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r64_it_summons_3_rats() {
            let s = cast(false, json!([]));
            let landed = rats(&s);
            assert_eq!(landed.len(), 3);
            assert!(landed.iter().all(|rat| !rat.radiant));
        }

        #[test]
        fn r64_with_two_zones_open_two_land_and_the_rest_fizzle() {
            let s = cast(false, json!([BODY, BODY, BODY]));
            assert_eq!(rats(&s).len(), 2);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r64_it_summons_3_radiant_rats() {
            let s = cast(true, json!([]));
            let landed = rats(&s);
            assert_eq!(landed.len(), 3);
            assert!(landed.iter().all(|rat| rat.radiant));
        }
    }
}
