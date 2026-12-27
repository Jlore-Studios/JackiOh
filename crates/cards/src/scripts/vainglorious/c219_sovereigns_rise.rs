//! SPEC §8.16 VG #219 Sovereigns Rise (R5865100, R55, R1, R7770005, R7770006, R8974000, R7777003, R767000).
//! `script_before_9686` counts down from the (17) printed before #9686.
//! #187's `cost_after_turns` (R7777003); `summon_fitting` of the list (R7770006, R8974000), no Cry (R1).
//! `history::sovereigns_rise_before_8974` keeps the order before #8974 for replays.

use jackioh_engine::effects::{SummonFittingArgs, summon_fitting};
use jackioh_engine::prelude::*;

use super::c187_halcyon_fold::cost_after_turns;

pub const ID: &str = "vainglorious-219";

pub const TURRET: &str = "vainglorious-132";
pub const ARMORY: &str = "vainglorious-185";
pub const VAIN_CRYSTAL: &str = "vainglorious-191";
pub const BLACKCLAW: &str = "vainglorious-189";
pub const GHOSTWING: &str = "vainglorious-188";

const PRINTED_COST_BEFORE_9686: i32 = 17;

/// The list in its printed order: `turrets` Turrets, `armories` Armories, then one each of the rest.
pub(crate) fn summons(turrets: i32, armories: i32) -> Vec<String> {
    let mut list: Vec<&str> = vec![TURRET; turrets.max(0) as usize];
    list.extend(vec![ARMORY; armories.max(0) as usize]);
    list.extend([VAIN_CRYSTAL, BLACKCLAW, GHOSTWING]);
    list.into_iter().map(str::to_string).collect()
}

fn rise(radiant: bool, printed_cost: i32) -> Script {
    Script {
        cost: Some(cost_hook(move |args| cost_after_turns(&args, printed_cost))),
        cry: Some(hook(move |ctx| {
            vec![summon_fitting(SummonFittingArgs {
                def_ids: summons(param(&*ctx, "turrets"), param(&*ctx, "armories")),
                radiant: Some(radiant),
                ..Default::default()
            })]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    rises(query_cost(&crate::card_def(ID)))
}

/// R767000: printed (17).
pub fn script_before_9686() -> CardScripts {
    rises(PRINTED_COST_BEFORE_9686)
}

fn rises(printed_cost: i32) -> CardScripts {
    CardScripts {
        base: rise(false, printed_cost),
        radiant: rise(true, printed_cost),
    }
}

#[cfg(test)]
mod tests {
    use super::{ARMORY, BLACKCLAW, GHOSTWING, ID, TURRET, VAIN_CRYSTAL};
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

    /// R7777003: 25 less one a turn so far, never below 0.
    #[test]
    fn r7777003_it_costs_1_less_for_each_turn_of_the_game_so_far() {
        let cost = |s: &Scenario| effective_cost(s.state(), s.card(ID), Default::default());
        assert_eq!(cost(&board(false, 1, json!([]))), 24);
        assert_eq!(cost(&board(true, 10, json!([]))), 15);
        assert_eq!(cost(&board(false, 30, json!([]))), 0);
        crate::under_kept(ID, super::script_before_9686(), || {
            assert_eq!(cost(&board(false, 10, json!([]))), 7, "R767000: from (17)");
        });
    }

    /// The turn it costs (10) on, what these boards hold.
    const TURN: i32 = 15;

    /// P1's unit row and backrow after the play, each by lane.
    fn rows(s: &Scenario) -> [Vec<Option<String>>; 2] {
        let lanes = 1..=UNIT_ZONES;
        [
            lanes.clone().map(|lane| s.unit(P1, lane).map(|card| card.def_id)).collect(),
            lanes.map(|lane| s.backrow(P1, lane).map(|card| card.def_id)).collect(),
        ]
    }

    /// R8974000: all eight, the Crystal in the unit row and the Armories behind.
    #[test]
    fn r8974000_an_empty_board_takes_all_eight() {
        for radiant in [false, true] {
            let mut s = board(radiant, TURN, json!([]));
            s.play(ID, json!({}));
            let on = |def_id: &str| Some(def_id.to_string());
            assert_eq!(
                rows(&s),
                [
                    vec![on(VAIN_CRYSTAL), on(GHOSTWING), on(BLACKCLAW), on(TURRET), on(TURRET)],
                    vec![on(ARMORY), on(ARMORY), on(ARMORY), None, None],
                ],
                "radiant {radiant}"
            );
            assert!((1..=UNIT_ZONES).all(|lane| s.unit_at(P1, lane).radiant == radiant));
            assert!((1..=3).all(|lane| s.backrow(P1, lane).is_some_and(|card| card.radiant == radiant)));
        }
    }

    /// R8974000: with no unit zone left only the Flexible cards arrive, in their printed order.
    #[test]
    fn r8974000_a_full_unit_row_leaves_the_backrow_to_the_flexible_cards() {
        let mut s = board(false, TURN, json!([VANILLA, VANILLA, VANILLA, VANILLA, VANILLA]));
        s.play(ID, json!({}));
        let on = |def_id: &str| Some(def_id.to_string());
        assert_eq!(
            rows(&s)[1],
            vec![on(TURRET), on(TURRET), on(ARMORY), on(ARMORY), on(ARMORY)]
        );
    }

    /// R767000: a game before #8974 loses the Vain Crystal, as it did.
    #[test]
    fn r8974000_r767000_the_kept_script_plays_as_before() {
        for radiant in [false, true] {
            crate::under_kept(ID, crate::history::sovereigns_rise_before_8974(), || {
                let mut s = board(radiant, TURN, json!([]));
                s.play(ID, json!({}));
                let on = |def_id: &str| Some(def_id.to_string());
                assert_eq!(
                    rows(&s),
                    [
                        vec![on(TURRET), on(GHOSTWING), on(BLACKCLAW), on(TURRET), on(ARMORY)],
                        vec![on(ARMORY), on(ARMORY), None, None, None],
                    ],
                    "radiant {radiant}"
                );
                assert_eq!(s.unit_at(P1, 1).radiant, radiant);
            });
        }
    }

    /// R7770006: a lane-bound card whose lanes are taken is not summoned.
    #[test]
    fn r7770006_with_lane_3_taken_no_blackclaw_is_summoned() {
        let mut s = board(false, TURN, json!([{ "def": VANILLA, "lane": 3 }]));
        s.play(ID, json!({}));
        assert!((1..=UNIT_ZONES).all(|lane| s.unit_at(P1, lane).def_id != BLACKCLAW));
    }
}
