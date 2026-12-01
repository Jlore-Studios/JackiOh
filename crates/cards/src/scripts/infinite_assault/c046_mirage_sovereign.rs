//! IA #46 Mirage Sovereign (SPEC §8.13 row 46) (R4577000).
//! Cloaked is catalog data. A Figment's firing is an ordinary trigger run after the combat (§10.3): this
//! answers its `trapFired` (one of mine, the Figment's, no refire: `again`, R2657001), which names the
//! attack it answered (`attackerId`, R4586007). Only an attacker still on the field is copied (R57); the
//! Radiant face then destroys it. A reveal naming no attacker summons nothing.

use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-046";

/// IA #25.1 Figment.
const FIGMENT: &str = "infiniteassault-025-1";

fn figment_reveal(ctx: &mut EffectContext<'_>, event: &GameEvent) -> Option<String> {
    let GameEvent::TrapFired {
        controller,
        def_id,
        again,
        attacker_id,
        ..
    } = event
    else {
        return None;
    };
    if *controller != ctx.controller || *def_id != FIGMENT || *again == Some(true) {
        return None;
    }
    attacker_id.clone()
}

fn sovereign(destroy_attacker: bool) -> Script {
    Script {
        triggers: vec![TriggerDef::new(
            "mirage-sovereign",
            &[GameEventType::TrapFired],
            move |ctx, event| {
                let Some(attacker) = figment_reveal(ctx, event) else {
                    return vec![];
                };
                let standing = find_instance(&*ctx.state, &attacker)
                    .is_some_and(|card| card.zone.z() == ZoneName::Field);
                if !standing {
                    return vec![];
                }
                let mut effects = vec![summon_copy(json_as(json!({
                    "of": { "of": "instance", "instanceId": attacker },
                    "player": "self",
                })))];
                if destroy_attacker {
                    effects.push(destroy(json_as(json!({
                        "target": { "of": "instance", "instanceId": attacker },
                    }))));
                }
                effects
            },
        )
        .with_when(|ctx, event| figment_reveal(ctx, event).is_some())],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: sovereign(false),
        radiant: sovereign(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::{FIGMENT, ID};
    use crate::scenario;

    const STOCKPILE: &str = "core-005"; // Stockpile
    const ATTACKER: &str = "core-008"; // Mr. Vanilla

    fn standing(radiant: bool, seed: &str) -> Scenario {
        scenario(json!({
            "seed": seed,
            "active": "p2",
            "p1": {
                "field": [{ "def": ID, "radiant": radiant }],
                "backrow": [FIGMENT],
                "hand": [STOCKPILE],
                "library": crate::filler(4),
            },
            "p2": { "field": [ATTACKER], "hand": [STOCKPILE], "library": crate::filler(4) },
        }))
    }

    fn copies(s: &Scenario) -> Vec<CardInstance> {
        s.state().players[P1]
            .units
            .iter()
            .flatten()
            .flatten()
            .filter(|card| card.def_id == ATTACKER)
            .cloned()
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r4586007_a_figments_reveal_summons_a_copy_of_the_attacker() {
            let mut s = standing(false, "sovereign-base");
            s.attack(ATTACKER, "hero");
            let landed = copies(&s);
            assert_eq!(landed.len(), 1, "one copy of the attacker");
            s.expect_in_zone(FIGMENT, "graveyard");
            assert_eq!(s.state().players[P2].units.iter().flatten().flatten().count(), 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4586007_the_copy_lands_and_the_attacker_is_destroyed() {
            let mut s = standing(true, "sovereign-radiant");
            let victim = s.unit_at(P2, 1).id.clone();
            s.attack(ATTACKER, "hero");
            assert_eq!(copies(&s).len(), 1);
            s.expect_in_zone(&victim, "graveyard");
        }
    }
}
