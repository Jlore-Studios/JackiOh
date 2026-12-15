//! SPEC §8.16 VG #91.2 Muster the Flock (R5865453, R64, R129).
//! Coronation's assistant for #44 Catherine, whose Mighty asks a Tribute: {sheep} Core Sheep Tokens (Radiant:
//! Radiant ones), each a `summon` into the leftmost open unit zone (R64), worth their Tributes; with no zone
//! open the rest are not summoned (R129).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-091-2";

/// Core's Sheep Token.
const SHEEP: &str = "core-t-sheep";

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            (0..param(&*ctx, "sheep"))
                .map(|_| summon(json_as(json!({ "defId": SHEEP, "radiant": radiant }))))
                .collect()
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

    const SHEEP: &str = "core-t-sheep";
    const BODY: &str = "stand-in (1) 1/1";

    fn muster(radiant: bool, field: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": super::ID, "radiant": radiant }, FILLER], "field": field, "library": filler(4) },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        s.play(super::ID, json!({}));
        s
    }

    fn sheep(s: &Scenario) -> Vec<CardInstance> {
        (1..=5).filter_map(|lane| s.unit(P1, lane)).filter(|card| card.def_id == SHEEP).collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r5865453_summons_two_sheep_into_the_leftmost_open_zones() {
            let s = muster(false, json!([BODY]));
            let flock = sheep(&s);
            assert_eq!(flock.len(), 2);
            assert!(flock.iter().all(|card| !card.radiant));
            assert_eq!((s.unit_at(P1, 2).def_id, s.unit_at(P1, 3).def_id), (SHEEP.to_string(), SHEEP.to_string()));
        }

        #[test]
        fn r5865453_r129_with_one_zone_open_it_summons_one() {
            let s = muster(false, json!([BODY, BODY, BODY, BODY]));
            assert_eq!(sheep(&s).len(), 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5865453_summons_two_radiant_sheep() {
            let s = muster(true, json!([]));
            let flock = sheep(&s);
            assert_eq!(flock.len(), 2);
            assert!(flock.iter().all(|card| card.radiant));
        }
    }
}
