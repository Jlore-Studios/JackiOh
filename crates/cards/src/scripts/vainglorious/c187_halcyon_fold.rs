//! SPEC §8.16 VG #187 Halcyon Fold (R5865100, R55, R64, R7770006, R7777003).
//! Its cost is the printed 12 less 1 for each turn of the game so far (`state.turn`, R7777003), floored at 0
//! and read every time (R55). It summons #132 Turret, #148 Gold Miner, #172 Crystal Miner and #149 The
//! Kraken where each fits (engine F's `summon_fitting`, R7770006: none is lane-bound, so each goes into R64's
//! leftmost free unit zone in that order), Radiant on the Radiant face; one with no zone free is not summoned.

use jackioh_engine::effects::{SummonFittingArgs, summon_fitting};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-187";

pub const TURRET: &str = "vainglorious-132";
pub const GOLD_MINER: &str = "vainglorious-148";
pub const CRYSTAL_MINER: &str = "vainglorious-172";
pub const THE_KRAKEN: &str = "vainglorious-149";

const SUMMONS: [&str; 4] = [TURRET, GOLD_MINER, CRYSTAL_MINER, THE_KRAKEN];

/// R7777003: the cost each turn of the game so far takes off.
pub const DISCOUNT_PER_TURN: i32 = 1;

/// R7777003: the printed cost less `DISCOUNT_PER_TURN` a turn of the game so far, floored at 0.
pub fn cost_after_turns(state: &GameState, printed_cost: i32) -> i32 {
    (printed_cost - DISCOUNT_PER_TURN * state.turn).max(0)
}

fn fold(radiant: bool, printed_cost: i32) -> Script {
    Script {
        cost: Some(cost_hook(move |args| cost_after_turns(args.state, printed_cost))),
        cry: Some(hook(move |_ctx| {
            vec![summon_fitting(SummonFittingArgs {
                def_ids: SUMMONS.iter().map(|def_id| (*def_id).to_string()).collect(),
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
        base: fold(false, printed_cost),
        radiant: fold(true, printed_cost),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, SUMMONS};
    use crate::testing::*;
    use jackioh_engine::mana::effective_cost;

    fn board(radiant: bool, turn: i32, mine: Value) -> Scenario {
        let mut s = crate::scenario(json!({
            "seed": "halcyon-fold",
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "field": mine, "library": crate::filler(4), "mana": 10 },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }));
        s.state_mut().turn = turn;
        s
    }

    fn cost(s: &Scenario) -> i32 {
        effective_cost(s.state(), s.card(ID), Default::default())
    }

    /// R7777003: 12 less one a turn so far, never below 0.
    #[test]
    fn r7777003_it_costs_1_less_for_each_turn_of_the_game_so_far() {
        assert_eq!(cost(&board(false, 1, json!([]))), 11);
        assert_eq!(cost(&board(false, 5, json!([]))), 7);
        assert_eq!(cost(&board(true, 5, json!([]))), 7);
        assert_eq!(cost(&board(false, 20, json!([]))), 0);
    }

    fn summons_its_four_units_left_to_right(radiant: bool) {
        let mut s = board(radiant, 4, json!([]));
        s.play(ID, json!({}));
        for (lane, def_id) in (1..).zip(SUMMONS) {
            let unit = s.unit_at(P1, lane);
            assert_eq!(unit.def_id, def_id);
            assert_eq!(unit.radiant, radiant);
        }
    }

    #[test]
    fn base_summons_a_turret_a_gold_miner_a_crystal_miner_and_the_kraken() {
        summons_its_four_units_left_to_right(false);
    }

    #[test]
    fn radiant_summons_them_radiant() {
        summons_its_four_units_left_to_right(true);
    }

    /// R7770006: with one zone free only the Turret lands.
    #[test]
    fn r7770006_with_one_zone_free_only_the_first_is_summoned() {
        let mut s = board(false, 4, json!([VANILLA, VANILLA, VANILLA, VANILLA]));
        s.play(ID, json!({}));
        assert_eq!(s.unit_at(P1, 5).def_id, SUMMONS[0]);
    }
}
