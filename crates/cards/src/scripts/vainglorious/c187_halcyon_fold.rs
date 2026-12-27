//! SPEC §8.16 VG #187 Halcyon Fold (R5865100, R55, R64, R7770006, R8974000, R7777003, R767000).
//! `script_before_9686` counts down from the (13) printed before #9686.
//! Its cost reads `state.turn` (R7777003, R55); `summon_fitting` of its four (R7770006, R8974000,
//! R64). `history::halcyon_fold_before_8974` keeps the order before #8974 for replays.

use jackioh_engine::effects::{SummonFittingArgs, summon_fitting};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-187";

pub const TURRET: &str = "vainglorious-132";
pub const GOLD_MINER: &str = "vainglorious-148";
pub const CRYSTAL_MINER: &str = "vainglorious-172";
pub const THE_KRAKEN: &str = "vainglorious-149";

pub(crate) const SUMMONS: [&str; 4] = [TURRET, GOLD_MINER, CRYSTAL_MINER, THE_KRAKEN];

const PRINTED_COST_BEFORE_9686: i32 = 13;

/// R7777003: the cost each turn of the game so far takes off.
pub const DISCOUNT_PER_TURN: i32 = 1;

/// R7777003: the printed cost less `DISCOUNT_PER_TURN` a turn of the game so far, floored at 0.
pub fn cost_after_turns(args: &CostArgs<'_>, printed_cost: i32) -> i32 {
    (printed_cost - param_or(args, "discount", DISCOUNT_PER_TURN) * args.state.turn).max(0)
}

fn fold(radiant: bool, printed_cost: i32) -> Script {
    Script {
        cost: Some(cost_hook(move |args| cost_after_turns(&args, printed_cost))),
        cry: Some(hook(move |_ctx| {
            vec![summon_fitting(SummonFittingArgs {
                def_ids: SUMMONS.iter().map(|def_id| (*def_id).to_string()).collect(),
                radiant: Some(radiant),
                ..Default::default()
            })]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    folds(query_cost(&crate::card_def(ID)))
}

/// R767000: printed (13).
pub fn script_before_9686() -> CardScripts {
    folds(PRINTED_COST_BEFORE_9686)
}

fn folds(printed_cost: i32) -> CardScripts {
    CardScripts {
        base: fold(false, printed_cost),
        radiant: fold(true, printed_cost),
    }
}

#[cfg(test)]
mod tests {
    use super::{CRYSTAL_MINER, GOLD_MINER, ID, SUMMONS, THE_KRAKEN, TURRET};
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

    /// R7777003: 20 less one a turn so far, never below 0.
    #[test]
    fn r7777003_it_costs_1_less_for_each_turn_of_the_game_so_far() {
        assert_eq!(cost(&board(false, 1, json!([]))), 19);
        assert_eq!(cost(&board(false, 5, json!([]))), 15);
        assert_eq!(cost(&board(true, 5, json!([]))), 15);
        assert_eq!(cost(&board(false, 20, json!([]))), 0);
    }

    #[test]
    fn r767000_before_9686_it_counted_down_from_13() {
        crate::under_kept(ID, super::script_before_9686(), || {
            assert_eq!(cost(&board(false, 5, json!([]))), 8);
        });
    }

    /// The turn it costs (10) on, what these boards hold.
    const TURN: i32 = 10;

    /// R8974000: the Flexible Turret last.
    fn summons_its_four_units_the_turret_last(radiant: bool) {
        let mut s = board(radiant, TURN, json!([]));
        s.play(ID, json!({}));
        for (lane, def_id) in (1..).zip([GOLD_MINER, CRYSTAL_MINER, THE_KRAKEN, TURRET]) {
            let unit = s.unit_at(P1, lane);
            assert_eq!(unit.def_id, def_id);
            assert_eq!(unit.radiant, radiant);
        }
    }

    #[test]
    fn base_summons_a_turret_a_gold_miner_a_crystal_miner_and_the_kraken() {
        summons_its_four_units_the_turret_last(false);
    }

    #[test]
    fn radiant_summons_them_radiant() {
        summons_its_four_units_the_turret_last(true);
    }

    fn backrow(s: &Scenario) -> Vec<String> {
        (1..=UNIT_ZONES)
            .filter_map(|lane| s.backrow(P1, lane).map(|card| card.def_id))
            .collect()
    }

    /// R7770006, R8974000: the other two have no zone.
    #[test]
    fn r7770006_with_one_unit_zone_free_the_gold_miner_takes_it_and_the_turret_stands_behind() {
        let mut s = board(false, TURN, json!([VANILLA, VANILLA, VANILLA, VANILLA]));
        s.play(ID, json!({}));
        assert_eq!(s.unit_at(P1, 5).def_id, GOLD_MINER);
        assert_eq!(backrow(&s), [TURRET]);
    }

    #[test]
    fn r8974000_two_units_out_all_four_arrive_with_the_turret_in_the_backrow() {
        for radiant in [false, true] {
            let mut s = board(radiant, TURN, json!([VANILLA, VANILLA]));
            s.play(ID, json!({}));
            for (lane, def_id) in (3..).zip([GOLD_MINER, CRYSTAL_MINER, THE_KRAKEN]) {
                assert_eq!(s.unit_at(P1, lane).def_id, def_id);
            }
            assert_eq!(backrow(&s), [TURRET]);
            assert!(s.backrow(P1, 1).is_some_and(|card| card.radiant == radiant));
        }
    }

    /// R767000: a game before #8974 summons them in printed order, and loses The Kraken.
    #[test]
    fn r8974000_r767000_the_kept_script_plays_as_before() {
        for radiant in [false, true] {
            crate::under_kept(ID, crate::history::halcyon_fold_before_8974(), || {
                let mut s = board(radiant, TURN, json!([VANILLA, VANILLA]));
                s.play(ID, json!({}));
                for (lane, def_id) in (3..).zip(&SUMMONS[..3]) {
                    let unit = s.unit_at(P1, lane);
                    assert_eq!((unit.def_id.as_str(), unit.radiant), (*def_id, radiant));
                }
                assert!(backrow(&s).is_empty());
            });
        }
    }
}
