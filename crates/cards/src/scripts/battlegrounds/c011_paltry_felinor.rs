//! SPEC §8.18 BG #11 Paltry Felinor (R9249052, R9249053, R9249020, R129).
//! FvH #97 awake: no turn passes in a combat, so a Dormant Unit would never wake. Any Unit printed at `cost`,
//! the whole catalog's, on its base face.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-011";

pub fn script() -> CardScripts {
    let base = Script {
        death: Some(hook(|ctx| {
            let cost = param(&*ctx, "cost");
            vec![summon_random(json_as(json!({ "query": { "type": "Unit", "cost": cost } })))]
        })),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn left(radiant: bool, cost: i32) {
        let mut s = scenario(json!({
            "p1": { "field": [card_spec(ID, radiant)], "hand": [HIT_JOB], "mana": 10, "library": crate::filler(4) },
            "p2": { "library": crate::filler(4) },
        }));
        let me = s.unit_at(P1, 1);
        s.play(HIT_JOB, pick::targets(pick::instance(&me)));
        s.expect_in_zone(&me, "graveyard");
        let unit = s.unit_at(P1, 1);
        assert_eq!(query_cost(&crate::card_def(&unit.def_id)), cost);
        assert!(unit.slumber.is_none() && !unit.radiant);
    }

    #[test]
    fn base_death_summons_a_2_cost_unit_awake() {
        left(false, 2);
    }

    #[test]
    fn radiant_death_summons_a_4_cost_unit_awake() {
        left(true, 4);
    }
}
