//! SPEC §8.19 VG+ #22.1 Worldspine Wurm (R9663000, R7781002). Its Death summons `units` Green Wurms on its face; in
//! hand it costs `step` less at each of its holder's turn ends (`cheapens_in_hand`). Trample and Frenzy are data.

use jackioh_engine::prelude::*;

use super::c022_the_otherworlds_champions::cheapens_in_hand;

pub const ID: &str = "vaingloriousplus-022-1";

const GREEN_WURM: &str = "vaingloriousplus-022-2";

fn wurm(radiant: bool) -> Script {
    Script {
        death: Some(hook(move |ctx| {
            (0..param(&*ctx, "units"))
                .map(|_| summon(json_as(json!({ "defId": GREEN_WURM, "radiant": radiant }))))
                .collect()
        })),
        hand_triggers: vec![cheapens_in_hand("worldspine-wurm-cheapens")],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: wurm(false),
        radiant: wurm(true),
    }
}

#[cfg(test)]
mod tests {
    use super::{GREEN_WURM, ID};
    use crate::scripts::vainglorious_plus::c022_the_otherworlds_champions::proof::*;
    use crate::testing::*;

    fn felled(radiant: bool, mates: usize) -> Scenario {
        let mut field = vec![json!({ "def": ID, "radiant": radiant, "lane": 1 })];
        field.extend((0..mates).map(|at| json!({ "def": VANILLA, "lane": at + 2 })));
        let mut s = scenario(json!({
            "p1": { "hand": [HIT_JOB, FILLER], "field": field, "library": filler(4), "mana": 10 },
            "p2": idle(),
        }));
        let wurm = s.unit_at(P1, 1).id;
        s.play(HIT_JOB, json!({ "targets": [{ "pick": "instance", "instanceId": wurm }] }));
        s.expect_in_zone(wurm.as_str(), "gone");
        s
    }

    fn wurms(s: &Scenario) -> Vec<(i32, bool, i32)> {
        units_of(s, P1)
            .iter()
            .filter(|unit| unit.def_id == GREEN_WURM)
            .map(|unit| {
                let lane = lanes_of(unit)[0];
                (lane, unit.radiant, s.stats(unit.id.as_str()).attack)
            })
            .collect()
    }

    #[test]
    fn base_its_death_summons_3_green_wurms() {
        assert_eq!(wurms(&felled(false, 0)), [(1, false, 5), (2, false, 5), (3, false, 5)]);
    }

    #[test]
    fn radiant_its_death_summons_3_radiant_green_wurms() {
        assert_eq!(wurms(&felled(true, 0)), [(1, true, 10), (2, true, 10), (3, true, 10)]);
    }

    #[test]
    fn with_its_zone_the_only_open_one_its_death_summons_1() {
        assert_eq!(wurms(&felled(false, 4)), [(1, false, 5)]);
    }

    #[test]
    fn r7781002_in_hand_it_costs_1_less_at_each_of_its_holders_turn_ends() {
        costs_less_each_of_its_holders_turns(ID, 6);
    }
}
