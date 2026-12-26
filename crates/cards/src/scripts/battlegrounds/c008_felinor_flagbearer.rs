//! SPEC §8.18 BG #8 Felinor Flagbearer (R9249052, R9249053, R9249054, R1, R64).
//! C+ #46 without Rush; its base aura, which leaves itself out, serves both faces. The Death summons the
//! Prime (C+ #46.1), whose Cry a summon does not run (R1).

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-008";

const PRIME: &str = "classicplus-046-1";

pub fn script() -> CardScripts {
    let original = crate::scripts::classic_plus::c046_felinor_flagbearer::script().base;
    let summons = |script: Script, radiant: bool| Script {
        death: Some(hook(move |_ctx| {
            vec![summon(json_as(json!({ "defId": PRIME, "radiant": radiant })))]
        })),
        ..script
    };
    CardScripts {
        base: summons(original.clone(), false),
        radiant: summons(original, true),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, PRIME};
    use crate::testing::*;

    const FELINOR: &str = "core-t-felinor";

    /// Its own Attack, a Felinor Token's, and the Units standing once it has died.
    fn fallen(radiant: bool) -> (i32, i32, Vec<(String, bool)>) {
        let mut s = scenario(json!({
            "p1": {
                "field": [card_spec(ID, radiant), FELINOR],
                "hand": [HIT_JOB], "mana": 10, "library": crate::filler(4),
            },
            "p2": { "library": crate::filler(4) },
        }));
        let (me, token) = (s.unit_at(P1, 1), s.unit_at(P1, 2));
        let attacks = (s.stats(&me).attack, s.stats(&token).attack);
        s.play(HIT_JOB, pick::targets(pick::instance(&me)));
        s.expect_in_zone(&me, "graveyard");
        let left = units_of(&s, P1).into_iter().map(|unit| (unit.def_id, unit.radiant)).collect();
        (attacks.0, attacks.1, left)
    }

    #[test]
    fn base_lifts_the_others_by_1_and_leaves_one_prime() {
        let left = vec![(PRIME.to_string(), false), (FELINOR.to_string(), false)];
        assert_eq!(fallen(false), (3, 2, left));
    }

    #[test]
    fn radiant_lifts_the_others_by_2_and_leaves_a_radiant_prime() {
        let left = vec![(PRIME.to_string(), true), (FELINOR.to_string(), false)];
        assert_eq!(fallen(true), (6, 3, left));
    }
}
