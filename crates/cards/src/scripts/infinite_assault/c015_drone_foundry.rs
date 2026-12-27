//! SPEC §8.13 IA #15 Drone Foundry (R4577000, R7239000, R9455000).
//! The summons of IA #4.1, then C+ #20's `forEachCard`, its list read once they have landed: its
//! controller's Drones on the field, IA #4.1 alone (R4577004), all of them at `drones` or more, else none.
//! R68: its start-of-turn trigger is its controller's.

use jackioh_engine::effects::buff;
use jackioh_engine::prelude::*;

use crate::live_counts::{anywhere, of_goal, units_named};

pub const ID: &str = "infiniteassault-015";

/// IA #4.1 Drone.
const DRONE: &str = "infiniteassault-004-1";

const SUMMONS: i32 = 1;
const RADIANT_SUMMONS: i32 = 2;

fn drones_of(ctx: &EffectContext<'_>) -> Vec<String> {
    active_units_of(ctx.state, ctx.controller)
        .into_iter()
        .filter(|unit| identity_of(&unit.def_id) == DRONE)
        .map(|unit| unit.id.clone())
        .collect()
}

fn foundry(printed: i32) -> Script {
    Script {
        start_of_turn: Some(hook(move |ctx| {
            let (threshold, amount) = (param(&*ctx, "drones"), param(&*ctx, "buff"));
            let mut effects: Vec<Effect> = (0..param_or(&*ctx, "summons", printed))
                .map(|_| summon(json_as(json!({ "defId": DRONE, "player": "self" }))))
                .collect();
            effects.push(for_each_card(ForEachCardArgs {
                cards: Arc::new(move |each: &mut EffectContext<'_>| {
                    let drones = drones_of(each);
                    if i32::try_from(drones.len()).unwrap_or(i32::MAX) < threshold {
                        return vec![];
                    }
                    drones
                }),
                each: Arc::new(move |instance_id: &str| {
                    buff(json_as(json!({
                        "target": { "of": "instance", "instanceId": instance_id },
                        "attack": amount,
                        "health": amount,
                    })))
                }),
            }));
            effects
        })),
        preview: Some(anywhere(|ctx| [of_goal("or more Drones", units_named(ctx, DRONE), param(ctx, "drones"))])),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: foundry(SUMMONS),
        radiant: foundry(RADIANT_SUMMONS),
    }
}

#[cfg(test)]
mod tests {
    use super::{DRONE, ID};
    use crate::testing::*;

    const ESCORT: &str = "infiniteassault-010-1";

    fn turn_starts(radiant: bool, field: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "field": field,
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true, "lane": 1 }],
                "library": crate::filler(2),
            },
            "p2": { "library": crate::filler(2) },
        }));
        s.start_turn();
        s
    }

    fn drone_stats(s: &Scenario) -> Vec<(i32, i32)> {
        active_units_of(s.state(), P1)
            .into_iter()
            .filter(|unit| unit.def_id == DRONE)
            .map(|unit| (s.stats(unit).attack, s.stats(unit).health))
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn the_fourth_drone_lands_and_every_drone_gets_1_1() {
            let s = turn_starts(false, json!([DRONE, DRONE, DRONE]));
            assert_eq!(drone_stats(&s), [(2, 2); 4]);
        }

        #[test]
        fn three_drones_after_the_summon_get_nothing() {
            let s = turn_starts(false, json!([DRONE, DRONE]));
            assert_eq!(drone_stats(&s), [(1, 1); 3]);
        }

        #[test]
        fn r4577004_a_drone_escort_is_no_drone() {
            let s = turn_starts(false, json!([ESCORT, ESCORT, ESCORT]));
            assert_eq!(drone_stats(&s), [(1, 1)]);
            let escorts: Vec<(i32, i32)> = active_units_of(s.state(), P1)
                .into_iter()
                .filter(|unit| unit.def_id == ESCORT)
                .map(|unit| (s.stats(unit).attack, s.stats(unit).health))
                .collect();
            assert_eq!(escorts, [(3, 3); 3]);
        }

        #[test]
        fn r68_none_at_the_opponents_start_of_turn() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": { "field": [DRONE, DRONE, DRONE], "backrow": [{ "def": ID, "faceUp": true, "lane": 1 }] },
                "p2": { "library": crate::filler(2) },
            }));
            s.start_turn();
            assert_eq!(drone_stats(&s), [(1, 1); 3]);
            assert!(active_units_of(s.state(), P2).is_empty());
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn two_drones_land_and_the_fourth_sets_off_the_buff() {
            let s = turn_starts(true, json!([DRONE, DRONE]));
            assert_eq!(drone_stats(&s), [(2, 2); 4]);
        }

        #[test]
        fn one_drone_and_two_summoned_get_nothing() {
            let s = turn_starts(true, json!([DRONE]));
            assert_eq!(drone_stats(&s), [(1, 1); 3]);
        }
    }

    #[test]
    fn r7239000_a_buffed_radiant_foundry_summons_three_drones() {
        let mut s = scenario(json!({
            "p1": {
                "backrow": [{ "def": ID, "radiant": true, "faceUp": true, "lane": 1 }],
                "library": crate::filler(2),
            },
            "p2": { "library": crate::filler(2) },
        }));
        step_param(s.card_mut(ID), "summons", 1);
        s.start_turn();
        assert_eq!(drone_stats(&s).len(), 3);
    }

    #[test]
    fn r9455000_the_printed_count_takes_a_fused_drone() {
        for fused in [false, true] {
            let mut s = scenario(json!({
                "p1": { "field": [DRONE], "backrow": [{ "def": ID, "faceUp": true, "lane": 1 }], "library": crate::filler(2) },
                "p2": { "library": crate::filler(2) },
            }));
            if fused {
                s.fuse_in(DRONE, MENACE);
            }
            let foundry = s.card(ID).id.clone();
            let shown = preview_seen(&s, P1, &foundry);
            assert_eq!(shown, [("or more Drones".to_string(), 1, Some("1/4".to_string()))], "fused: {fused}");
        }
    }
}
