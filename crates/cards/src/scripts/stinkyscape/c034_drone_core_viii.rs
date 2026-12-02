//! S #34 Drone Core VIII (SPEC §8.10 row 34; §6.2, R1563000, R2248000, R2657002).
//! "Float reduces cost" (R1563000) is the engine's `float_reduces_cost`, a hand trigger (R464), a deck
//! trigger too through v0.5.9f (R2657002): each Float lowers its cost by that much, a `costMod` kept until
//! a graveyard or exile (R766), so at (6), past `MAX_MANA`, it is played only so or with mana gained. The
//! fill is §7's `fill_board`: one Interceptor into each empty unit zone (R64), then, as it flies, each
//! empty backrow zone (R2248000); each draws its own combat keyword as it arrives (R781004).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-034";

/// The Drone Interceptor token.
const INTERCEPTOR: &str = "stinkyscape-t-drone-interceptor";

/// One face; `deck` adds the Float deck trigger it had through v0.5.9f (R2657002).
fn face(radiant: bool, deck: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            vec![fill_board(json_as(json!({ "defId": INTERCEPTOR, "radiant": radiant })))]
        })),
        hand_triggers: vec![float_reduces_cost("drone-core-viii-float-hand")],
        deck_triggers: if deck {
            vec![float_reduces_cost("drone-core-viii-float-deck")]
        } else {
            vec![]
        },
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, false),
        radiant: face(true, false),
    }
}

/// R767000: through v0.5.9f a Float lowered its cost in the deck too (before R2657002); `KEPT_SCRIPTS`
/// folds those replays under it.
pub fn script_v0_5_9f() -> CardScripts {
    CardScripts {
        base: face(false, true),
        radiant: face(true, true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    use crate::stinkyscape_family as fam;

    const CORE: &str = "stinkyscape-034";
    const INTERCEPTOR: &str = "stinkyscape-t-drone-interceptor";
    const VANILLA: &str = "stand-in (1) 4/4 R12/12";
    const FILLER: &str = "core-005";

    use crate::{filler, scenario};

    fn cast(radiant: bool, field: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": CORE, "radiant": radiant }, FILLER], "field": field, "library": filler(4), "mana": 10 },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        s.play(CORE, json!({}));
        s
    }

    #[test]
    fn r1563000_r2657002_a_float_of_2_makes_it_cost_two_less_in_hand_never_in_the_deck() {
        fam::drone_float_two_less(CORE, 6);
    }

    #[test]
    fn r1563000_the_opponents_float_lowers_nothing() {
        fam::drone_float_opponent(CORE, 6);
    }

    #[test]
    fn r64_r2248000_fills_every_empty_unit_zone_then_every_empty_backrow_zone() {
        let s = cast(false, json!([{ "def": VANILLA, "lane": 2 }]));
        let drone = Some((INTERCEPTOR.to_string(), false));
        let vanilla = Some((VANILLA.to_string(), false));
        assert_eq!(
            fam::drone_unit_row(&s),
            vec![
                drone.clone(),
                vanilla,
                drone.clone(),
                drone.clone(),
                drone.clone()
            ]
        );
        assert_eq!(fam::drone_backrow_row(&s), vec![drone; 5]);
    }

    #[test]
    fn r2248000_a_full_unit_row_fills_the_backrow() {
        let s = cast(false, json!(vec![VANILLA; 5]));
        assert_eq!(
            fam::drone_unit_row(&s),
            vec![Some((VANILLA.to_string(), false)); 5]
        );
        assert_eq!(
            fam::drone_backrow_row(&s),
            vec![Some((INTERCEPTOR.to_string(), false)); 5]
        );
    }

    #[test]
    fn radiant_fills_it_with_radiant_ones() {
        let s = cast(true, json!([]));
        assert_eq!(
            fam::drone_unit_row(&s),
            vec![Some((INTERCEPTOR.to_string(), true)); 5]
        );
        assert_eq!(
            fam::drone_backrow_row(&s),
            vec![Some((INTERCEPTOR.to_string(), true)); 5]
        );
    }
}
