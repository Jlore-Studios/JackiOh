//! S #169 Tiny Asteroid (SPEC §8.10 row 169; §4.1, §4.4, §6.2, §6.3; R1840006, R2657000, R384, R1840000, R2250000, R1840002, R386, R1431).
//! Mining node: Can't attack printed, Can't Defend (R2657000) keeps it out of Defense Position. Activate (once
//! a turn): its controller's hero takes `selfDamage` (base face only), then a Sacrifice of it, so its Death
//! runs `gain_resources` into the hand; any other death pays too, an exile or Bounce nothing.

use jackioh_engine::effects::{damage, gain_resources, sacrifice};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-169";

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

/// R1855002, R2476000: on the field, to both seats, the pool an Anomaly board wrote as its rider
/// (`RESOURCE_POOL_KEY`) which its Death's Resources come from, named after "random Stinkyscape Resource",
/// its value the pool's size. Nothing without a rider. Shared by S #170-#172.
pub fn pool_preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        let Some(pool) = ctx
            .self_
            .memory
            .get(RESOURCE_POOL_KEY)
            .and_then(|value| serde_json::from_value::<Vec<String>>(value.clone()).ok())
        else {
            return vec![];
        };
        let names: Vec<String> = pool.iter().map(|def_id| def_of(Some(ctx.state), def_id).name.clone()).collect();
        let label = if ctx.radiant { "random Radiant Stinkyscape Resource" } else { "random Stinkyscape Resource" };
        vec![PreviewValue {
            label: label.to_string(),
            value: names.len() as i32,
            display: Some(names.join(" or ")),
            ids: None,
        }]
    })
}

fn face(radiant: bool) -> Script {
    Script {
        activations: vec![mine(radiant)],
        death: Some(hook(move |ctx| {
            vec![gain_resources(json_as(
                json!({ "count": param(&*ctx, "resources"), "radiant": radiant }),
            ))]
        })),
        preview: Some(pool_preview()),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

/// R767000: through v0.5.9f "Can't be in Defense Position" was the flag `never_defense`, before R2657000;
/// `KEPT_SCRIPTS` folds those replays under it.
pub fn script_v0_5_9f() -> CardScripts {
    crate::never_defense_kept(script(), true, true)
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::stinkyscape_family as fam;

    const SELF_DAMAGE: i32 = 2;
    const RESOURCES: usize = 1;

    #[test]
    fn r1840006_activate_damages_then_tributes_and_pays() {
        fam::asteroid_activate_pays(ID, SELF_DAMAGE, RESOURCES);
    }

    #[test]
    fn destroyed_in_combat_or_by_twisting_nether_it_pays() {
        fam::asteroid_death_pays(ID, RESOURCES);
    }

    #[test]
    fn never_attacks_or_switches() {
        fam::asteroid_never_attacks(ID);
    }

    #[test]
    fn resources_and_self_damage_read_through_param() {
        fam::asteroid_params(ID);
    }

    #[test]
    fn radiant_no_damage_radiant_resources() {
        fam::asteroid_radiant(ID, RESOURCES);
    }

    /// R2476000, R1855002: no rider previews nothing; an Anomaly board's rider names the pool to both
    /// seats, and its Death's Resources come from it alone.
    #[test]
    fn r2476000_it_names_the_resource_pool_its_rider_holds() {
        fam::asteroid_rider_pool(ID);
    }
}
