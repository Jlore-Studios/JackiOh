//! SPEC §8.16 VG #172 Crystal Miner (R5865100, R5865208, R1840002).
//! Activate Attack (A9, R5865208), in place of an attack: three `gain_resources` rolls (R1840002), a full hand
//! burning the rest (R4); the Radiant face's are Radiant.

use jackioh_engine::effects::{GainResourcesArgs, gain_resources};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-172";

/// "Add 3 Resources".
const RESOURCES: i32 = 3;

fn miner(radiant: bool) -> Script {
    let label = if radiant {
        "Activate Attack: Add 3 random Radiant Resources to your hand"
    } else {
        "Activate Attack: Add 3 random Resources to your hand"
    };
    Script {
        activations: vec![ActivationDecl {
            id: "mine".to_string(),
            label: label.to_string(),
            uses: ActivationUses::Count(1),
            cost: Some(json_as(json!({ "attack": true }))),
            targets: vec![],
            modes: vec![],
            can_activate: None,
            has: None,
            run: hook(move |_ctx| {
                vec![gain_resources(GainResourcesArgs {
                    count: RESOURCES,
                    radiant: radiant.then_some(true),
                    ..GainResourcesArgs::default()
                })]
            }),
        }],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: miner(false),
        radiant: miner(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "seed": "crystal-miner",
            "p1": { "hand": [FILLER], "field": [card_spec(ID, radiant)], "library": crate::filler(3) },
            "p2": { "hand": [FILLER], "library": crate::filler(3) },
        }))
    }

    fn adds_three_resources(radiant: bool) {
        let mut s = board(radiant);
        s.activate(ID, json!({}));
        let added = resources_in_hand(&s, P1);
        assert_eq!(added.len(), 3, "{:?}", def_ids(&added));
        assert!(added.iter().all(|card| card.radiant == radiant));
        assert!(s.attacks_of(ID).is_empty(), "the Activate spent its attack");
        assert!(s.activations_of(ID).is_empty());
    }

    #[test]
    fn base_activate_attack_adds_3_random_resources() {
        adds_three_resources(false);
    }

    #[test]
    fn radiant_activate_attack_adds_3_random_radiant_resources() {
        adds_three_resources(true);
    }

    #[test]
    fn it_is_not_offered_the_turn_it_is_played() {
        let mut s = scenario(json!({
            "p1": { "hand": [ID, FILLER], "library": crate::filler(3), "mana": 10 },
            "p2": { "hand": [FILLER], "library": crate::filler(3) },
        }));
        s.play(ID, json!({}));
        assert!(s.activations_of(ID).is_empty(), "summoning sick, it could not attack");
    }
}
