//! S #168 Drone Hanger (SPEC §8.10 row 168; R384, R64, R1, R2248000, R781004, R767000, R62).
//! Activate (R384) once a turn in its controller's main phase: summon the Interceptor into their leftmost
//! open unit zone (R64), no Cry (R1), a full unit row the leftmost open backrow zone (R2248000); no open
//! zone summons nothing, the use still spent. The Interceptor draws its keyword on arrival (R781004).
//! Through v0.5.11r the start-of-turn summon (R62) is kept as `script_v0_5_11o` (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-168";

const INTERCEPTOR: &str = "stinkyscape-t-drone-interceptor";
/// §8.10: Activate is once a turn (R384).
const USES: i32 = 1;

fn summons(radiant: bool) -> Effect {
    summon(json_as(json!({ "defId": INTERCEPTOR, "radiant": radiant })))
}

fn face(radiant: bool) -> Script {
    let launch = ActivationDecl {
        id: "interceptor".to_string(),
        label: if radiant {
            "Summon a Radiant Drone Interceptor".to_string()
        } else {
            "Summon a Drone Interceptor".to_string()
        },
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |_ctx| vec![summons(radiant)]),
    };
    Script {
        activations: vec![launch],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

/// Through v0.5.11r: the same summon at start of turn, no Activate.
fn start_of_turn_face(radiant: bool) -> Script {
    Script {
        start_of_turn: Some(hook(move |_ctx| vec![summons(radiant)])),
        ..Script::default()
    }
}

/// R767000: through v0.5.11r it summoned at start of turn; `KEPT_SCRIPTS` folds those replays.
pub fn script_v0_5_11o() -> CardScripts {
    CardScripts {
        base: start_of_turn_face(false),
        radiant: start_of_turn_face(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    use super::{ID, script_v0_5_11o};
    use crate::{filler, scenario};

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const HANGER: &str = "stinkyscape-168";
    const INTERCEPTOR: &str = "stinkyscape-t-drone-interceptor";
    const VANILLA: &str = "stand-in (1) 4/4 R12/12";
    const FILLER: &str = "core-005";
    const TRAP: &str = "stand-in (1) Trap";

    fn fielded(radiant: bool, field: Value) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [FILLER],
                "backrow": [{ "def": HANGER, "radiant": radiant, "faceUp": true }],
                "field": field,
                "library": filler(6),
            },
            "p2": { "hand": [FILLER], "library": filler(6) },
        }))
    }

    fn units(s: &Scenario, player: PlayerId) -> Vec<(String, bool)> {
        (1..=5)
            .filter_map(|lane| s.unit(player, lane).map(|unit| (unit.def_id, unit.radiant)))
            .collect()
    }

    #[test]
    fn r384_its_activate_summons_an_interceptor_once_a_turn() {
        let mut s = fielded(false, json!([]));
        s.activate(HANGER, json!({}));
        assert_eq!(units(&s, P1), vec![(INTERCEPTOR.to_string(), false)]);
        s.expect_refused(|s| s.activate(HANGER, json!({})));
        assert_eq!(units(&s, P1).len(), 1);
        s.end_turn();
        s.end_turn();
        s.activate(HANGER, json!({}));
        assert_eq!(units(&s, P1).len(), 2, "one each turn of its controller's");
    }

    #[test]
    fn r384_only_its_controller_activates_it() {
        let mut s = fielded(false, json!([]));
        s.end_turn();
        s.expect_refused(|s| s.activate(HANGER, json!({})));
        assert!(units(&s, P1).is_empty() && units(&s, P2).is_empty());
    }

    #[test]
    fn r62_since_issue_3041_neither_start_of_turn_summons_anything() {
        let mut s = fielded(false, json!([]));
        s.end_turn();
        s.end_turn();
        assert!(units(&s, P1).is_empty() && units(&s, P2).is_empty());
    }

    #[test]
    fn r2248000_a_full_unit_row_puts_the_interceptor_in_the_backrow() {
        let mut s = fielded(false, json!(vec![VANILLA; 5]));
        s.activate(HANGER, json!({}));
        assert_eq!(units(&s, P1), vec![(VANILLA.to_string(), false); 5]);
        let drone = s.backrow(P1, 2).expect("the Interceptor beside the Hanger");
        assert_eq!(drone.def_id, INTERCEPTOR);
    }

    #[test]
    fn r384_with_both_rows_full_nothing_is_summoned_and_the_use_is_spent() {
        let mut backrow = vec![json!({ "def": HANGER, "faceUp": true })];
        backrow.extend(vec![json!(TRAP); 4]);
        let mut s = scenario(json!({
            "p1": { "hand": [FILLER], "backrow": backrow, "field": vec![VANILLA; 5], "library": filler(6) },
            "p2": { "hand": [FILLER], "library": filler(6) },
        }));
        s.activate(HANGER, json!({}));
        let drones = s.last_events().iter().any(|event| {
            matches!(event, GameEvent::Summoned { def_id, .. } if def_id == INTERCEPTOR)
        });
        assert!(!drones, "no zone open, no Interceptor");
        s.expect_refused(|s| s.activate(HANGER, json!({})));
    }

    #[test]
    fn radiant_a_radiant_one() {
        let mut s = fielded(true, json!([]));
        s.activate(HANGER, json!({}));
        assert_eq!(units(&s, P1), vec![(INTERCEPTOR.to_string(), true)]);
    }

    /// R767000: through v0.5.11r the start of turn summoned it, with no Activate.
    #[test]
    fn r62_r767000_the_kept_script_summons_at_its_controllers_start_of_turn_only() {
        for radiant in [false, true] {
            crate::under_kept(ID, script_v0_5_11o(), || {
                let mut s = fielded(radiant, json!([]));
                s.expect_refused(|s| s.activate(HANGER, json!({})));
                s.end_turn();
                assert!(units(&s, P1).is_empty(), "the opponent's start of turn summons none");
                assert!(units(&s, P2).is_empty());
                s.end_turn();
                assert_eq!(units(&s, P1), vec![(INTERCEPTOR.to_string(), radiant)]);
                s.end_turn();
                s.end_turn();
                assert_eq!(units(&s, P1).len(), 2, "one each start of its controller's turn");
            });
        }
    }
}
