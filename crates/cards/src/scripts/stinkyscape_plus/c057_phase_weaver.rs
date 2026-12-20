//! SPEC §8.12 S+ #57 Phase Weaver (R62, R384, R1420, R5382007, R767000).
//! The base face adds a Radiant S+ #46 Phase Fabric at its controller's end of turn (R62,
//! `add_to_hand`); the Radiant face has no end-of-turn text, its Activate once a turn (R384) adds a
//! Radiant one at (0) (`costOverride`). `script_before_5382` (R767000) kept: both faces added one at
//! end of turn, plain, the Radiant at (0). Since Stinkyscape++ Balance Changes VI (issue #8341) the base
//! face's end of turn is an Activate once a turn too, adding the Radiant one at its own cost, and both faces
//! are Tradable (catalog keywords); `script_before_balance_vi` keeps the end-of-turn base face (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-057";

const PHASE_FABRIC: &str = "stinkyscapeplus-046";
const FREE: i32 = 0;

fn add_fabric(radiant: bool, free: bool) -> Vec<Effect> {
    let mut args = json!({ "defId": PHASE_FABRIC });
    if radiant {
        args["radiant"] = json!(true);
    }
    if free {
        args["costOverride"] = json!(FREE);
    }
    vec![add_to_hand(json_as(args))]
}

fn at_end_of_turn() -> Script {
    Script {
        end_of_turn: Some(hook(|_ctx| add_fabric(true, false))),
        ..Script::default()
    }
}

fn on_activate(free: bool) -> Script {
    let label = if free {
        "Add a Radiant Phase Fabric to your hand. It costs (0)"
    } else {
        "Add a Radiant Phase Fabric to your hand"
    };
    Script {
        activations: vec![ActivationDecl {
            id: "weave".to_string(),
            label: label.to_string(),
            uses: ActivationUses::Count(1),
            cost: None,
            targets: Vec::new(),
            modes: Vec::new(),
            can_activate: None,
            has: None,
            run: hook(move |_ctx| add_fabric(true, free)),
        }],
        ..Script::default()
    }
}

/// Through v0.7.0: a plain Phase Fabric at end of turn, the Radiant's at (0).
fn phase_weaver_before_5382(radiant: bool) -> Script {
    Script {
        end_of_turn: Some(hook(move |_ctx| add_fabric(false, radiant))),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: on_activate(false),
        radiant: on_activate(true),
    }
}

/// R767000: before Stinkyscape++ Balance Changes VI, the base face added it at end of turn.
pub fn script_before_balance_vi() -> CardScripts {
    CardScripts {
        base: at_end_of_turn(),
        radiant: on_activate(true),
    }
}

/// R767000: the scripts through v0.7.0.
pub fn script_before_5382() -> CardScripts {
    CardScripts {
        base: phase_weaver_before_5382(false),
        radiant: phase_weaver_before_5382(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    fn weaver(radiant: bool, seed: &str) -> Scenario {
        let mut s = weapon_board(
            seed,
            json!({
                "mana": 10,
                "hand": [card_spec(ID, radiant), "core-005"],
                "library": filler(6),
            }),
            json!({
                "hand": ["core-005"],
                "library": filler(6),
            }),
        );
        s.play(ID, json!({ "zone": 1 }));
        s
    }

    fn fabrics(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1).into_iter().filter(|card| card.def_id == PHASE_FABRIC).collect()
    }

    #[test]
    fn it_activates_once_a_turn_for_a_radiant_phase_fabric_at_its_printed_price_and_adds_none_at_end_of_turn() {
        let mut s = weaver(false, "s57-base");
        assert!(fabrics(&s).is_empty());
        s.activate(ID, json!({}));
        let added = fabrics(&s);
        assert_eq!(added.len(), 1, "one Phase Fabric");
        assert!(added[0].radiant, "a Radiant Phase Fabric");
        assert_eq!(added[0].cost_override, None, "at its printed price");
        s.expect_refused(|s| s.activate(ID, json!({})));
        s.end_turn();
        assert_eq!(fabrics(&s).len(), 1, "no end-of-turn text on the base face");
    }

    #[test]
    fn both_faces_are_tradable() {
        crate::register_all();
        let def = crate::card_def(ID);
        for face in [&def.base, &def.radiant] {
            assert!(face.keywords.iter().any(|keyword| keyword.kind() == KeywordKind::Tradable));
        }
    }

    #[test]
    fn r5382007_before_balance_vi_it_added_a_radiant_phase_fabric_at_its_controllers_end_of_turn() {
        crate::under_kept(ID, script_before_balance_vi(), || {
            let mut s = weaver(false, "s57-base");
            assert!(fabrics(&s).is_empty());
            s.end_turn();
            let added = fabrics(&s);
            assert_eq!(added.len(), 1, "one Phase Fabric");
            assert!(added[0].radiant, "a Radiant Phase Fabric");
            assert_eq!(added[0].cost_override, None, "at its printed price");
        });
    }

    #[test]
    fn phase_weaver_before_balance_vi_added_none_on_the_opponents_end_of_turn() {
        crate::under_kept(ID, script_before_balance_vi(), || {
            let mut s = weaver(false, "s57-turns");
            // Past its controller's end of turn, which adds one; the opponent's end adds none.
            next_turn_of(&mut s, P2);
            assert_eq!(fabrics(&s).len(), 1);
            s.end_turn();
            assert_eq!(fabrics(&s).len(), 1, "the opponent's end of turn adds nothing");
        });
    }

    /// R5382007: the Radiant face adds none at end of turn; its Activate adds a Radiant one at (0), once a turn.
    #[test]
    fn r5382007_radiant_activates_once_a_turn_for_a_free_radiant_phase_fabric() {
        let mut s = weaver(true, "s57-radiant");
        s.activate(ID, json!({}));
        let added = fabrics(&s);
        assert_eq!(added.len(), 1, "one Phase Fabric");
        assert!(added[0].radiant, "a Radiant Phase Fabric");
        assert_eq!(added[0].cost_override, Some(0), "at (0)");
        assert_eq!(effective_cost(s.state(), &added[0], Default::default()), 0);
        s.expect_refused(|s| s.activate(ID, json!({})));
        s.end_turn();
        assert_eq!(fabrics(&s).len(), 1, "no end-of-turn text on the Radiant face");
    }

    /// R767000: the script kept for v0.7.0 and before adds a plain Phase Fabric at end of turn, the Radiant's at (0).
    #[test]
    fn r767000_the_kept_script_adds_a_plain_phase_fabric_at_the_end_of_turn() {
        crate::under_kept(ID, script_before_5382(), || {
            for radiant in [false, true] {
                let mut s = weaver(radiant, "s57-kept");
                s.end_turn();
                let added = fabrics(&s);
                assert_eq!(added.len(), 1, "radiant {radiant}");
                assert!(!added[0].radiant, "radiant {radiant}");
                assert_eq!(added[0].cost_override, radiant.then_some(0), "radiant {radiant}");
            }
        });
    }
}
