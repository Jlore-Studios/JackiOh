//! The mined Asteroids' one script: S #170 to #172, Medium, Large and Huge (SPEC §8.10; R8784000).
//! Can't attack is printed; Can't Defend (R2657000) keeps it out of Defense Position. Activate (once a turn,
//! R384): its controller's hero takes `selfDamage` (base face only), then a Sacrifice of it, so its Death
//! runs `gain_resources` into the hand; any other death pays too, an exile or Bounce nothing.
//! No mod tests: proven by c170_medium_asteroid.rs, c171_large_asteroid.rs and c172_huge_asteroid.rs.

use jackioh_engine::effects::{damage, gain_resources, sacrifice};
use jackioh_engine::prelude::*;

const MINE: &str = "mine";

fn mine(radiant: bool) -> ActivationDecl {
    ActivationDecl {
        id: MINE.to_string(),
        label: if radiant {
            "Tribute this"
        } else {
            "Take damage, then Tribute this"
        }
        .to_string(),
        uses: ActivationUses::Count(1),
        cost: None,
        targets: vec![],
        modes: vec![],
        can_activate: None,
        has: None,
        run: hook(move |ctx| {
            let tribute = sacrifice(json_as(json!({ "target": { "of": "self" } })));
            if radiant {
                vec![tribute]
            } else {
                vec![
                    damage(json_as(
                        json!({ "to": { "of": "selfHero" }, "amount": param(&*ctx, "selfDamage") }),
                    )),
                    tribute,
                ]
            }
        }),
    }
}

fn face(radiant: bool) -> Script {
    Script {
        activations: vec![mine(radiant)],
        death: Some(hook(move |ctx| {
            vec![gain_resources(json_as(
                json!({ "count": param(&*ctx, "resources"), "radiant": radiant }),
            ))]
        })),
        preview: Some(crate::scripts::stinkyscape::c169_tiny_asteroid::pool_preview()),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

/// R767000: through v0.5.9f "Can't be in Defense Position" was the flag `never_defense`, before R2657000.
pub fn script_v0_5_9f() -> CardScripts {
    crate::never_defense_kept(script(), true, true)
}
