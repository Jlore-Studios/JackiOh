//! SPEC §8.13 IA #21 Endless Production Line (R4577000, R7239000).
//! M #16's end-of-turn `summonRandom` over the set-named pool of Units printed at (2) or less (R65,
//! R1846001; this card and the tokens left out, R387, §5.1), one draw per summon; a full board takes
//! fewer (§3.2). The (2) is a price the pool's filter names (R1748003).

use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-021";

const SET: &str = "Infinite Assault";

const MAX_COST: i32 = 2;

const SUMMONS: i32 = 1;
const RADIANT_SUMMONS: i32 = 2;

fn production_line(printed: i32) -> Script {
    Script {
        end_of_turn: Some(hook(move |ctx| {
            (0..param_or(&*ctx, "summons", printed))
                .map(|_| {
                    summon_random(json_as(json!({
                        "query": { "set": SET, "type": "Unit", "costRange": { "max": param_or(&*ctx, "costLimit", MAX_COST) } },
                        "player": "self",
                    })))
                })
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: production_line(SUMMONS),
        radiant: production_line(RADIANT_SUMMONS),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::catalog::def_of;
    use crate::testing::*;

    fn summoned_at_its_end(radiant: bool, seed: &str) -> (Scenario, Vec<CardInstance>) {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true, "lane": 1 }],
                "library": crate::filler(2),
            },
            "p2": { "library": crate::filler(2) },
        }));
        s.end_turn();
        // A Dormant summon (IA #199, #200) fills its zone though it acts for no one (R1839000).
        let units = jackioh_engine::zones::units_on_field_of(s.state(), P1).into_iter().cloned().collect();
        (s, units)
    }

    fn expect_cheap_infinite_assault_units(radiant: bool, count: usize) {
        for seed in 0..8 {
            let (s, units) = summoned_at_its_end(radiant, &format!("production-line-{seed}"));
            assert_eq!(units.len(), count, "seed {seed}");
            for unit in nonempty(units, "the summoned Units") {
                let def = def_of(Some(s.state()), &unit.def_id);
                assert_eq!(def.set, SetName::InfiniteAssault, "{}", def.id);
                assert_eq!(def.type_, CardType::Unit, "{}", def.id);
                assert!(query_cost(def) <= 2, "{}", def.id);
                assert!(!def.is_token(), "{}", def.id);
            }
        }
    }

    mod base {
        use super::*;

        #[test]
        fn end_of_turn_summons_a_random_infinite_assault_unit_of_2_or_less() {
            expect_cheap_infinite_assault_units(false, 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn end_of_turn_summons_two() {
            expect_cheap_infinite_assault_units(true, 2);
        }
    }

    #[test]
    fn r7239000_a_buffed_radiant_line_summons_three() {
        let mut s = scenario(json!({
            "seed": "production-line",
            "p1": {
                "backrow": [{ "def": ID, "radiant": true, "faceUp": true, "lane": 1 }],
                "library": crate::filler(2),
            },
            "p2": { "library": crate::filler(2) },
        }));
        step_param(s.card_mut(ID), "summons", 1);
        s.end_turn();
        assert_eq!(jackioh_engine::zones::units_on_field_of(s.state(), P1).len(), 3);
    }
}
