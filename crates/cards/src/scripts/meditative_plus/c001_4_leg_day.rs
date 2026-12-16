//! Meditative+ #1.4 Leg Day (SPEC §8.9 row 1.4, §7, R1178002, R1563003, R4453000, R386).
//! Every Unit you control gains the stats (#43's `buff_all_units`, in lane order, one `buffed` each);
//! no Unit, nothing. Both faces run this script: the Radiant ten is the declared `buff`.
//! R4453000: the buff of every Unit it controls passes a Unit Immune to Spells by.
//! R386: its buff reads through `param`.

use jackioh_engine::prelude::*;

pub const ID: &str = "meditativeplus-001-4";

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| {
            let amount = param(&*ctx, "buff");
            vec![buff_all_units(json_as(json!({ "attack": amount, "health": amount })))]
        })),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const TIMMY: &str = "stand-in (1) 3/3 Rush, First Strike R6/6 Charge, First Strike";

    fn leg_day(radiant: bool) -> Scenario {
        scenario(json!({
            "seed": "leg-day",
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "field": [VANILLA, TIMMY] },
            "p2": { "hand": [FILLER], "field": [VANILLA] },
        }))
    }

    mod base {
        use super::*;

        #[test]
        fn costs_3_refused_with_2_mana() {
            let mut s = leg_day(false);
            crate::expect_costs(&mut s, ID, 3, json!({}));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn costs_3_refused_with_2_mana() {
            let mut s = leg_day(true);
            crate::expect_costs(&mut s, ID, 3, json!({}));
        }
    }

    #[test]
    fn r1563003_gives_your_units_5_5_and_the_opponents_nothing() {
        let mut s = leg_day(false);
        s.play(ID, json!({}));
        s.expect_stats(s.unit(P1, 1).expect("Vanilla"), json!({ "attack": 9, "maxHealth": 9 }));
        s.expect_stats(s.unit(P1, 2).expect("Timmy"), json!({ "attack": 8, "maxHealth": 8 }));
        s.expect_stats(s.unit(P2, 1).expect("theirs"), json!({ "attack": 4, "maxHealth": 4 }));
    }

    #[test]
    fn r1563003_radiant_gives_10_10() {
        let mut s = leg_day(true);
        s.play(ID, json!({}));
        s.expect_stats(s.unit(P1, 1).expect("Vanilla"), json!({ "attack": 14, "maxHealth": 14 }));
    }

    #[test]
    fn r4453000_a_unit_immune_to_spells_is_passed_by_and_the_rest_are_buffed() {
        let immune = "stand-in (1) 1/1 Immune to Spells";
        let mut s = scenario(json!({
            "seed": "leg-day-immune",
            "p1": { "hand": [card_spec(ID, false), FILLER], "field": [immune, VANILLA] },
            "p2": { "hand": [FILLER], "field": [VANILLA] },
        }));
        s.play(ID, json!({}));
        s.expect_stats(s.unit(P1, 1).expect("the immune Unit"), json!({ "attack": 1, "maxHealth": 1 }));
        s.expect_stats(s.unit(P1, 2).expect("Vanilla"), json!({ "attack": 9, "maxHealth": 9 }));
    }

    #[test]
    fn r386_buff_reads_through_param() {
        let mut s = leg_day(false);
        step_param(s.card_mut(ID), "buff", 1);
        s.play(ID, json!({}));
        s.expect_stats(s.unit(P1, 2).expect("Timmy"), json!({ "attack": 9, "maxHealth": 9 }));
    }
}
