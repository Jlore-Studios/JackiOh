//! SPEC §8.12 S+ #57 Phase Weaver (R62, R384, R1420, R5382007):
//! (2) Field Spell ((0) from issue #3996 through issue #5382, (1) before), Mindustrial, Epic, a card of the
//! Stinkyscape+ set.
//!   Base:    "End of turn: Add a Radiant Phase Fabric to your hand."
//!   Radiant: "Activate: Add a Radiant Phase Fabric to your hand. It costs (0)."
//!
//! Since issue #5382 (R5382007): at the end of its controller's turn (R62) the base face adds a Radiant S+ #46
//! Phase Fabric to its controller's hand (`add_to_hand`); the Radiant face has no end-of-turn text, and its
//! Activate, once a turn (R384), adds a Radiant one at (0) (`costOverride`). Through v0.7.0 both faces added
//! one at the end of turn, a plain Phase Fabric, the Radiant face's at (0) (`script_before_5382`, R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-057";

/// S+ #46 Phase Fabric, the card it adds.
const PHASE_FABRIC: &str = "stinkyscapeplus-046";
/// "It costs (0)".
const FREE: i32 = 0;

/// "Add a [Radiant] Phase Fabric to your hand[. It costs (0)]".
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

/// R5382007: the base face, a Radiant Phase Fabric at its controller's end of turn.
fn at_end_of_turn() -> Script {
    Script {
        end_of_turn: Some(hook(|_ctx| add_fabric(true, false))),
        ..Script::default()
    }
}

/// R5382007: the Radiant face, an Activate once a turn for a Radiant Phase Fabric at (0).
fn on_activate() -> Script {
    Script {
        activations: vec![ActivationDecl {
            id: "weave".to_string(),
            label: "Add a Radiant Phase Fabric to your hand. It costs (0)".to_string(),
            uses: ActivationUses::Count(1),
            cost: None,
            targets: Vec::new(),
            modes: Vec::new(),
            can_activate: None,
            has: None,
            run: hook(|_ctx| add_fabric(true, true)),
        }],
        ..Script::default()
    }
}

/// Through v0.7.0: a plain Phase Fabric at the end of turn, the Radiant face's at (0).
fn phase_weaver_before_5382(radiant: bool) -> Script {
    Script {
        end_of_turn: Some(hook(move |_ctx| add_fabric(false, radiant))),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: at_end_of_turn(),
        radiant: on_activate(),
    }
}

/// R767000: the scripts through v0.7.0 (issue #5382). `KEPT_SCRIPTS` folds those replays under it.
pub fn script_before_5382() -> CardScripts {
    CardScripts {
        base: phase_weaver_before_5382(false),
        radiant: phase_weaver_before_5382(true),
    }
}

// S+ #57 Phase Weaver — SPEC §8.12 row S+ 57 (R62).
#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::testkit::*;

    use crate::{filler, next_turn_of, weapon_board};

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    /// p1 holds the Weaver; `"mana": 10` plays it from hand.
    fn weaver(radiant: bool, seed: &str) -> Scenario {
        let mut s = weapon_board(
            seed,
            json!({
                "mana": 10,
                "hand": [{ "def": ID, "radiant": radiant }, "core-005"],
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
    fn r5382007_it_adds_a_radiant_phase_fabric_at_its_controllers_end_of_turn() {
        let mut s = weaver(false, "s57-base");
        assert!(fabrics(&s).is_empty());
        s.end_turn();
        let added = fabrics(&s);
        assert_eq!(added.len(), 1, "one Phase Fabric");
        assert!(added[0].radiant, "a Radiant Phase Fabric");
        assert_eq!(added[0].cost_override, None, "at its printed price");
    }

    #[test]
    fn phase_weaver_adds_none_on_the_opponents_end_of_turn() {
        let mut s = weaver(false, "s57-turns");
        // Past its controller's end of turn, which adds one; the opponent's end adds none.
        next_turn_of(&mut s, P2);
        assert_eq!(fabrics(&s).len(), 1);
        s.end_turn();
        assert_eq!(fabrics(&s).len(), 1, "the opponent's end of turn adds nothing");
    }

    /// R5382007: the Radiant face adds none at the end of turn; its Activate adds a Radiant one at (0), once
    /// a turn.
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

    /// R767000: the script kept for v0.7.0 and before adds a plain Phase Fabric at the end of turn, the
    /// Radiant face's at (0).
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
