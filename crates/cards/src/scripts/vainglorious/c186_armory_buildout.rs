//! SPEC §8.16 VG #186 Vain Protections (Armory Buildout before #9131; R7776006, R64, R5865100, R4353021, R767000).
//! `armories` summons of VG #185 Armory, each into the leftmost free zone (R64; Flexible, so the backrow once the
//! unit row is full), Radiant on the Radiant face; then an Overload of `overload` (§6.3),
//! which `script_before_9131` has not.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-186";

const ARMORY: &str = "vainglorious-185";

fn face(radiant: bool, overloads: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let overload = overloads.then(|| param(&*ctx, "overload"));
            (0..param(&*ctx, "armories").max(0))
                .map(|_| {
                    summon(SummonArgs {
                        def_id: Some(ARMORY.to_string()),
                        radiant: radiant.then_some(true),
                        ..SummonArgs::default()
                    })
                })
                .chain(overload.map(|n| next_turn_mana(json_as(json!({ "amount": -n })))))
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, true),
        radiant: face(true, true),
    }
}

/// R767000: before #9131.
pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: face(false, false),
        radiant: face(true, false),
    }
}

#[cfg(test)]
mod tests {
    use super::{ARMORY, ID};
    use crate::testing::*;

    const BODY: &str = "stand-in (1) 1/1";

    fn armories(radiant: bool, field: Value) -> Vec<CardInstance> {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "field": field, "library": filler(4), "mana": 10 },
            "p2": idle(),
        }));
        s.play(ID, json!({}));
        units_on_field_of(s.state(), P1).into_iter().filter(|unit| unit.def_id == ARMORY).cloned().collect()
    }

    #[test]
    fn r7776006_base_summons_three_armories() {
        let summoned = armories(false, json!([]));
        assert_eq!(summoned.len(), 3);
        assert!(summoned.iter().all(|card| !card.radiant));
    }

    #[test]
    fn r7776006_radiant_summons_three_radiant_armories() {
        let summoned = armories(true, json!([]));
        assert_eq!(summoned.len(), 3);
        assert!(summoned.iter().all(|card| card.radiant));
    }

    #[test]
    fn r7776006_with_the_unit_row_full_they_stand_in_the_backrow() {
        assert_eq!(armories(false, json!([BODY, BODY, BODY, BODY, BODY])).len(), 3);
    }
}
