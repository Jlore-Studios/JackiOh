//! SPEC §8.18 BG #3 Human Harbinger (R9249052, R9249053, R9249054, R1, R64).
//! FvH #78 with its aura kept; the Death summons the Prime (FvH #78.1) where the deck cannot be drawn from.
//! A summon runs no Cry (R1), so the Prime does not fill the board.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-003";

const PRIME: &str = "felinorsvshumans-078-1";

pub fn script() -> CardScripts {
    let original = crate::scripts::felinors_vs_humans::c078_human_harbinger::script();
    let summons = |script: Script, radiant: bool| Script {
        death: Some(hook(move |_ctx| {
            vec![summon(json_as(json!({ "defId": PRIME, "radiant": radiant })))]
        })),
        ..script
    };
    CardScripts {
        base: summons(original.base, false),
        radiant: summons(original.radiant, true),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, PRIME};
    use crate::testing::*;

    const HUMAN: &str = "traininggrounds-001"; // Spikey Steven

    /// How far it lifts another Human, and the Units standing once it has died.
    fn fallen(radiant: bool) -> (i32, Vec<(String, bool)>) {
        let mut s = scenario(json!({
            "p1": {
                "field": [card_spec(ID, radiant), HUMAN],
                "hand": [HIT_JOB], "mana": 10, "library": crate::filler(4),
            },
            "p2": { "library": crate::filler(4) },
        }));
        let (me, human) = (s.unit_at(P1, 1), s.unit_at(P1, 2));
        let printed = crate::card_def(HUMAN).base.attack.expect("a Unit");
        let lift = s.stats(&human).attack - printed;
        s.play(HIT_JOB, pick::targets(pick::instance(&me)));
        s.expect_in_zone(&me, "graveyard");
        let left = units_of(&s, P1).into_iter().map(|unit| (unit.def_id, unit.radiant)).collect();
        (lift, left)
    }

    #[test]
    fn base_lifts_other_humans_by_2_and_leaves_one_prime() {
        let (lift, left) = fallen(false);
        assert_eq!(lift, 2);
        assert_eq!(left, [(PRIME.to_string(), false), (HUMAN.to_string(), false)]);
    }

    #[test]
    fn radiant_lifts_by_4_and_leaves_a_radiant_prime() {
        let (lift, left) = fallen(true);
        assert_eq!(lift, 4);
        assert_eq!(left, [(PRIME.to_string(), true), (HUMAN.to_string(), false)]);
    }
}
