//! IA #35 Fata Morgana (SPEC §8.13 row 35) (R4577000).
//! A Figment's firing is an ordinary trigger run after the combat (§10.3): this answers its `trapFired`,
//! one of mine (`controller`), the Figment's (`def_id`) and not a later firing (`again`, R2657001), with
//! a Mirage (R4586007).

use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-035";

/// IA #35.1 Mirage (§7).
const MIRAGE: &str = "infiniteassault-035-1";
/// IA #25.1 Figment.
const FIGMENT: &str = "infiniteassault-025-1";

fn figment_reveal(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    let GameEvent::TrapFired {
        controller,
        def_id,
        again,
        ..
    } = event
    else {
        return false;
    };
    *controller == ctx.controller && *def_id == FIGMENT && *again != Some(true)
}

fn morgana(radiant: bool) -> Script {
    Script {
        triggers: vec![TriggerDef::new("fata-morgana", &[GameEventType::TrapFired], move |ctx, event| {
            if !figment_reveal(ctx, event) {
                return vec![];
            }
            vec![summon(json_as(json!({ "defId": MIRAGE, "radiant": radiant })))]
        })
        .with_when(figment_reveal)],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: morgana(false),
        radiant: morgana(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::P1;
    use jackioh_engine::testkit::*;

    use super::{FIGMENT, ID, MIRAGE};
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

    fn mirages(s: &Scenario) -> Vec<CardInstance> {
        s.state().players[P1]
            .units
            .iter()
            .flatten()
            .flatten()
            .filter(|card| card.def_id == MIRAGE)
            .cloned()
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r4586007_a_figments_reveal_summons_a_mirage() {
            let mut s = standing(false, "morgana-base");
            s.attack(ATTACKER, "hero");
            let summoned = mirages(&s);
            assert_eq!(summoned.len(), 1);
            assert!(!summoned[0].radiant, "a plain Mirage");
            s.expect_in_zone(FIGMENT, "graveyard");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4586007_a_figments_reveal_summons_a_radiant_mirage() {
            let mut s = standing(true, "morgana-radiant");
            s.attack(ATTACKER, "hero");
            let summoned = mirages(&s);
            assert_eq!(summoned.len(), 1);
            assert!(summoned[0].radiant, "a Radiant Mirage");
        }
    }
}
