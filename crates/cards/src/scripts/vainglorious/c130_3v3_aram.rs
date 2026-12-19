//! SPEC §8.16 VG #130 3v3 ARAM (R5865100, R7758000, R7783002, R5236020, R1438, R64, R129).
//! #129 5v5 ARAM's summon (`summon_team`) of `units` (R386) luck-rolled Vainglorious Units, with no Float:
//! the base face's printed Unlucky 2 (R5236020) keeps the cheapest of three picks, the Radiant face rolls
//! once (R7783002).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-130";

fn face() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            let count = param(&*ctx, "units");
            super::c129_5v5_aram::summon_team(ctx, count)
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(),
        radiant: face(),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const PRICE: i32 = 4;
    const UNITS: usize = 3;

    fn summoned(radiant: bool) -> Vec<CardInstance> {
        let mut s = scenario(json!({
            "seed": "vg-130",
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": filler(4), "mana": PRICE },
            "p2": idle(),
        }));
        s.play(ID, json!({}));
        active_units_of(s.state(), P1).into_iter().cloned().collect()
    }

    fn assert_vainglorious_units(units: &[CardInstance]) {
        assert_eq!(units.len(), UNITS);
        for unit in units {
            let def = card_def(&unit.def_id);
            assert_eq!(def.set, SetName::Vainglorious, "{}", def.id);
            assert_eq!(def.type_, CardType::Unit, "{}", def.id);
            assert!(!def.token, "{}", def.id);
        }
    }

    #[test]
    fn r7783002_no_float_trigger() {
        let scripts = super::script();
        assert!(scripts.base.hand_triggers.is_empty() && scripts.radiant.hand_triggers.is_empty());
    }

    /// The summed printed cost of what the ARAM summoned over `seeds`, at its face's luck.
    fn total_cost(radiant: bool, seeds: u32) -> i32 {
        (0..seeds)
            .map(|n| {
                let mut s = scenario(json!({
                    "seed": format!("{ID}-luck-{n}"),
                    "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": filler(4), "mana": PRICE },
                    "p2": idle(),
                }));
                s.play(ID, json!({}));
                active_units_of(s.state(), P1)
                    .iter()
                    .map(|unit| super::super::c129_5v5_aram::printed_cost_of(&card_def(&unit.def_id)))
                    .sum::<i32>()
            })
            .sum()
    }

    mod base {
        use super::*;

        #[test]
        fn r7783002_summons_three_random_vainglorious_units() {
            assert_vainglorious_units(&summoned(false));
        }

        #[test]
        fn r7783002_its_unlucky_2_keeps_cheaper_units_than_the_radiant_face() {
            let base = total_cost(false, 12);
            let radiant = total_cost(true, 12);
            assert!(base < radiant, "Unlucky 2 keeps the cheaper of its rolls: {base} vs {radiant}");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7783002_summons_three_random_vainglorious_units() {
            assert_vainglorious_units(&summoned(true));
        }
    }
}
