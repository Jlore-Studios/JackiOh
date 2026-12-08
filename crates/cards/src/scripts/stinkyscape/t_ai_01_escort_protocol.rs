//! S T-AI-1 Escort Protocol (SPEC §7, §8.10 row T-AI-1; R1, R64, R482, R2248000, R781004).
//! Cry (R1): summon the Drone Interceptor into its controller's leftmost open unit zone (R64), no Cry, a
//! full unit row the leftmost open backrow zone (R2248000); no open zone, nothing. The Interceptor draws its
//! combat keyword on arrival (R781004). Declares no numbers (R482).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-t-ai-01";

const INTERCEPTOR: &str = "stinkyscape-t-drone-interceptor";

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            vec![summon(json_as(json!({ "defId": INTERCEPTOR, "radiant": radiant })))]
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
    use jackioh_engine::testkit::*;

    use crate::{filler, scenario};

    const P1: PlayerId = PlayerId::P1;

    const ESCORT: &str = "stinkyscape-t-ai-01";
    const INTERCEPTOR: &str = "stinkyscape-t-drone-interceptor";
    const VANILLA: &str = "stand-in (1) 4/4 R12/12";
    const FILLER: &str = "core-005";
    const TRAP: &str = "stand-in (1) Trap";

    fn played(radiant: bool, field: Value, lane: i32) -> Scenario {
        let mut s = scenario(json!({
            "seed": "escort-protocol",
            "p1": { "hand": [{ "def": ESCORT, "radiant": radiant }, FILLER], "field": field, "library": filler(4) },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        s.play(ESCORT, json!({ "zone": lane }));
        s
    }

    #[test]
    fn r64_its_cry_summons_an_interceptor_into_the_leftmost_open_zone() {
        let mut s = played(false, json!([{ "def": VANILLA, "lane": 1 }]), 3);
        let escort = s.unit(P1, 3).expect("the Escort in lane 3");
        assert_eq!(escort.def_id, ESCORT);
        assert!(keywords_of(s.state(), s.card(escort.id.as_str())).contains(&Keyword::Flying));
        let drone = s.unit(P1, 2).expect("the Interceptor in lane 2");
        assert_eq!(drone.def_id, INTERCEPTOR);
        assert!(!drone.radiant);
        s.expect_stats(ESCORT, json!({ "attack": 1, "health": 3 }));
    }

    #[test]
    fn r64_r2248000_with_no_open_unit_zone_after_it_lands_the_interceptor_flies_into_the_backrow() {
        let s = played(false, json!(vec![VANILLA; 4]), 5);
        let drone = s.backrow(P1, 1).expect("the Interceptor in backrow lane 1");
        assert_eq!(drone.def_id, INTERCEPTOR);
    }

    #[test]
    fn r64_r2248000_with_both_rows_full_nothing_is_summoned() {
        let mut s = scenario(json!({
            "seed": "escort-protocol-full",
            "p1": {
                "hand": [ESCORT, FILLER],
                "field": vec![VANILLA; 4],
                "backrow": vec![TRAP; 5],
                "library": filler(4),
            },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        s.play(ESCORT, json!({ "zone": 5 }));
        s.expect_in_zone(ESCORT, "field");
        let drones = s.last_events().iter().any(|event| {
            matches!(event, GameEvent::Summoned { def_id, .. } if def_id == INTERCEPTOR)
        });
        assert!(!drones, "no zone open, no Interceptor");
    }

    #[test]
    fn radiant_2_6_and_a_radiant_interceptor() {
        let mut s = played(true, json!([]), 1);
        s.expect_stats(ESCORT, json!({ "attack": 2, "health": 6 }));
        let drone = s.unit(P1, 2).expect("the Interceptor in lane 2");
        assert_eq!(drone.def_id, INTERCEPTOR);
        assert!(drone.radiant);
    }
}
