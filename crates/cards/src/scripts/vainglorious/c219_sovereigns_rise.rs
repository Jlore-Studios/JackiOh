//! SPEC §8.16 VG #219 Sovereigns Rise (R5865100, R55, R1, R7770005, R7770006, R7777003).
//! Its cost is the printed 16 less 1 for each turn of the game so far (#187's `cost_after_turns`, R7777003).
//! It summons `turrets` #132 Turrets, `armories` #185 Armories, a #191 Vain Crystal, a #189 Blackclaw and a
//! #188 Ghostwing where each fits best (engine F's `summon_fitting`, R7770006): the lane-bound first, Blackclaw in lane 3 and
//! Ghostwing in lane 2 or 4 (R7770005), then the rest left to right; one with no zone it may take is not
//! summoned, and none runs its Cry (R1). Radiant on the Radiant face.

use jackioh_engine::effects::{SummonFittingArgs, summon_fitting};
use jackioh_engine::prelude::*;

use super::c187_halcyon_fold::cost_after_turns;

pub const ID: &str = "vainglorious-219";

pub const TURRET: &str = "vainglorious-132";
pub const ARMORY: &str = "vainglorious-185";
pub const VAIN_CRYSTAL: &str = "vainglorious-191";
pub const BLACKCLAW: &str = "vainglorious-189";
pub const GHOSTWING: &str = "vainglorious-188";

/// The list in its printed order: `turrets` Turrets, `armories` Armories, then one each of the rest.
fn summons(turrets: i32, armories: i32) -> Vec<String> {
    let mut list: Vec<&str> = vec![TURRET; turrets.max(0) as usize];
    list.extend(vec![ARMORY; armories.max(0) as usize]);
    list.extend([VAIN_CRYSTAL, BLACKCLAW, GHOSTWING]);
    list.into_iter().map(str::to_string).collect()
}

fn rise(radiant: bool, printed_cost: i32) -> Script {
    Script {
        cost: Some(cost_hook(move |args| cost_after_turns(args.state, printed_cost))),
        cry: Some(hook(move |ctx| {
            vec![summon_fitting(SummonFittingArgs {
                def_ids: summons(param(&*ctx, "turrets"), param(&*ctx, "armories")),
                player: None,
                radiant: Some(radiant),
            })]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let printed_cost = query_cost(&crate::card_def(ID));
    CardScripts {
        base: rise(false, printed_cost),
        radiant: rise(true, printed_cost),
    }
}

#[cfg(test)]
mod tests {
    use super::{BLACKCLAW, GHOSTWING, ID, TURRET};
    use crate::testing::*;
    use jackioh_engine::mana::effective_cost;

    fn board(radiant: bool, turn: i32, mine: Value) -> Scenario {
        let mut s = crate::scenario(json!({
            "seed": "sovereigns-rise",
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "field": mine, "library": crate::filler(4), "mana": 10 },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }));
        s.state_mut().turn = turn;
        s
    }

    /// R7777003: 16 less one a turn so far, never below 0.
    #[test]
    fn r7777003_it_costs_1_less_for_each_turn_of_the_game_so_far() {
        let cost = |s: &Scenario| effective_cost(s.state(), s.card(ID), Default::default());
        assert_eq!(cost(&board(false, 1, json!([]))), 15);
        assert_eq!(cost(&board(true, 10, json!([]))), 6);
        assert_eq!(cost(&board(false, 30, json!([]))), 0);
    }

    fn the_lane_bound_go_first_then_the_rest_left_to_right(radiant: bool) {
        let mut s = board(radiant, 8, json!([]));
        s.play(ID, json!({}));
        let row: Vec<String> = (1..=UNIT_ZONES).map(|lane| s.unit_at(P1, lane).def_id).collect();
        assert_eq!(row[2], BLACKCLAW, "Blackclaw takes lane 3");
        assert_eq!(row[1], GHOSTWING, "Ghostwing takes lane 2");
        assert_eq!(row[0], TURRET);
        assert_eq!(row[3], TURRET);
        assert_eq!(row[4], super::ARMORY, "the board fills up with the first Armory");
        assert!((1..=UNIT_ZONES).all(|lane| s.unit_at(P1, lane).radiant == radiant));
    }

    #[test]
    fn base_summons_where_each_fits_best() {
        the_lane_bound_go_first_then_the_rest_left_to_right(false);
    }

    #[test]
    fn radiant_summons_them_radiant() {
        the_lane_bound_go_first_then_the_rest_left_to_right(true);
    }

    /// R7770006: a lane-bound card whose lanes are taken is not summoned.
    #[test]
    fn r7770006_with_lane_3_taken_no_blackclaw_is_summoned() {
        let mut s = board(false, 8, json!([{ "def": VANILLA, "lane": 3 }]));
        s.play(ID, json!({}));
        assert!((1..=UNIT_ZONES).all(|lane| s.unit_at(P1, lane).def_id != BLACKCLAW));
    }
}
