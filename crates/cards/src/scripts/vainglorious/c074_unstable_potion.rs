//! SPEC §8.16 VG #74 Unstable Potion (R5865700, R1848000, R3540000, R5238008, R386).
//! The hit, then one of six riders drawn as it resolves (R5865700) at the chosen enemy: a Unit the hit
//! destroyed takes nothing, and a hero is never Frozen, Nerfed or Allured.

use jackioh_engine::damage::already_killed;
use jackioh_engine::effects::{
    AfflictArgs, AllureUnitArgs, ForEachCardArgs, TuneArgs, allure_unit, burn, degrade, for_each_card,
    instance_of, toxic,
};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-074";

/// R5865700: the riders, drawn one in six.
pub const RIDERS: i32 = 6;
const FREEZE: i32 = 0;
const BURN: i32 = 1;
const TOXIC: i32 = 2;
const LIFESTEAL: i32 = 3;
const NERF: i32 = 4;

const RIDER_NAMES: [&str; RIDERS as usize] = ["Freeze", "Burn", "Toxic", "Lifesteal", "Nerf", "Allure"];

fn chosen() -> TargetSpec {
    TargetSpec::Chosen { index: None }
}

fn rider(ctx: &mut EffectContext<'_>, roll: i32, radiant: bool) -> Option<Effect> {
    let to = json!({ "of": "chosen" });
    match roll {
        FREEZE if radiant => Some(freeze(json_as(json!({ "target": to, "forever": true })))),
        FREEZE => Some(freeze(json_as(json!({ "target": to })))),
        BURN => Some(burn(AfflictArgs {
            to: chosen(),
            amount: param(&*ctx, "burn"),
        })),
        TOXIC => Some(toxic(AfflictArgs {
            to: chosen(),
            amount: param(&*ctx, "toxic"),
        })),
        LIFESTEAL => Some(damage(json_as(json!({
            "to": to,
            "amount": param(&*ctx, "extra"),
            "lifesteal": true,
        })))),
        NERF => Some(degrade(TuneArgs {
            target: Some(chosen()),
            ..TuneArgs::default()
        })),
        // Allure: a Unit only.
        _ => instance_of(ctx, &chosen()).map(|unit| {
            allure_unit(AllureUnitArgs {
                instance_id: Some(unit.id),
                random_enemy: None,
            })
        }),
    }
}

/// R5865700: the rider lands on a hero, or on a Unit the hit left standing, read once the hit has resolved.
fn unless_destroyed(rider: Effect) -> Effect {
    for_each_card(ForEachCardArgs {
        cards: Arc::new(|at: &mut EffectContext<'_>| {
            if matches!(at.targets.first(), Some(Selection::Hero { .. })) {
                return vec![String::new()];
            }
            match instance_of(at, &chosen()) {
                Some(unit) if !already_killed(at.state, &unit) => vec![unit.id],
                _ => Vec::new(),
            }
        }),
        each: Arc::new(move |_id: &str| rider.clone()),
    })
}

fn potion(radiant: bool) -> Script {
    Script {
        targets: vec![TargetDecl::target(
            1,
            1,
            json!({ "side": "enemy", "of": ["unit", "hero"] }),
        )],
        cry: Some(hook(move |ctx| {
            let hit = damage(json_as(
                json!({ "to": { "of": "chosen" }, "amount": param(&*ctx, "damage") }),
            ));
            let roll = ctx.rng.int(RIDERS);
            let riders = RIDER_NAMES.map(|name| (name.to_string(), name.to_string(), 1.0));
            let told = ChanceRoll::new(RIDER_NAMES[roll as usize], 0, riders.to_vec());
            let mut effects = vec![report_chance(told), hit];
            if let Some(rider) = rider(ctx, roll, radiant) {
                effects.push(unless_destroyed(rider));
            }
            effects
        })),
        ..Script::default()
    }
}

/// VG #73 and #76's Activate (R384, R946): a Cast of this at the declared enemy Unit; a potion that cannot
/// aim there is not cast (R5682001).
pub fn launcher(radiant: bool) -> Script {
    let label = if radiant {
        "Cast a Radiant Unstable Potion at an enemy Unit"
    } else {
        "Cast an Unstable Potion at an enemy Unit"
    };
    let activation = ActivationDecl {
        id: "launchPotion".to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(1),
        cost: None,
        targets: vec![TargetDecl::target(
            1,
            1,
            json!({ "side": "enemy", "of": ["unit"] }),
        )],
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |ctx| {
            let Some(aim) = ctx.targets.first().map(option_key) else {
                return Vec::new();
            };
            vec![cast_new(json_as(
                json!({ "def": ID, "radiant": radiant, "aimAt": aim, "aimOnly": true }),
            ))]
        }),
    };
    Script {
        activations: vec![activation],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: potion(false),
        radiant: potion(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::afflictions::{burn_on, hero_burn_of, toxic_on};
    use jackioh_engine::config::FROZEN_FOREVER;
    use jackioh_engine::testkit::seed_where;

    use super::ID;
    use crate::testing::*;

    const TOUGH: &str = "stand-in (1) 5/30";
    const TOUGH_HEALTH: i32 = 30;
    const OWN_HEALTH: i32 = 20;

    /// What the potion's rider did to `unit`, by the rider's number.
    fn rider_of(s: &Scenario, unit: &CardInstance) -> Option<i32> {
        let card = s.card(unit);
        if card.frozen.is_some() {
            return Some(0);
        }
        if burn_on(card) > 0 {
            return Some(1);
        }
        if toxic_on(card) > 0 {
            return Some(2);
        }
        if s.state().players[P1].hero.health > OWN_HEALTH {
            return Some(3);
        }
        if s.count("degraded") > 0 {
            return Some(4);
        }
        if s.state()
            .delayed
            .iter()
            .any(|entry| entry.watch.as_deref() == Some(unit.id.as_str()))
        {
            return Some(5);
        }
        None
    }

    fn potion_at_unit(seed: &str, radiant: bool) -> (Scenario, CardInstance) {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "health": OWN_HEALTH },
            "p2": { "hand": [FILLER], "field": [TOUGH] },
        }));
        let unit = s.unit_at(P2, 1);
        s.play(ID, json!({ "targets": pick::instance(&unit) }));
        (s, unit)
    }

    /// The first seed whose roll lands `rider`.
    fn landing(rider: i32, radiant: bool) -> (Scenario, CardInstance) {
        let seed = seed_where(&format!("vg074-{rider}-{radiant}"), |seed| {
            let (s, unit) = potion_at_unit(seed, radiant);
            rider_of(&s, &unit) == Some(rider)
        });
        potion_at_unit(&seed, radiant)
    }

    fn each_rider_lands(radiant: bool) {
        let (damage, burn, toxic) = if radiant { (6, 6, 4) } else { (3, 3, 2) };
        let (mut s, unit) = landing(0, radiant);
        s.expect_stats(&unit, json!({ "health": TOUGH_HEALTH - damage }));
        let frozen = s.card(&unit).frozen;
        assert_eq!(frozen == Some(FROZEN_FOREVER), radiant, "{frozen:?}");
        let (s, unit) = landing(1, radiant);
        assert_eq!(burn_on(s.card(&unit)), burn);
        let (s, unit) = landing(2, radiant);
        assert_eq!(toxic_on(s.card(&unit)), toxic);
        let (mut s, unit) = landing(3, radiant);
        s.expect_stats(&unit, json!({ "health": TOUGH_HEALTH - damage - 1 }));
        s.expect_health(P1, OWN_HEALTH + 1);
        let (s, unit) = landing(4, radiant);
        assert!(s.card(&unit).frozen.is_none() && s.count("degraded") > 0);
        let (mut s, unit) = landing(5, radiant);
        s.expect_stats(&unit, json!({ "health": TOUGH_HEALTH - damage }));
        assert_eq!(s.card(&unit).controller, P2, "the Allure steals it next turn");
    }

    #[test]
    fn r5865700_each_of_the_six_riders_lands_after_the_hit() {
        each_rider_lands(false);
    }

    #[test]
    fn r5865700_radiant_each_rider_lands_after_the_hit_and_its_freeze_is_forever() {
        each_rider_lands(true);
    }

    #[test]
    fn r5865700_an_allured_unit_is_taken_at_the_casters_next_turn() {
        let (mut s, unit) = landing(5, false);
        s.end_turn();
        s.end_turn();
        assert_eq!(s.card(&unit).controller, P1);
    }

    #[test]
    fn a_hero_takes_the_hit_and_a_burn_rider() {
        let seed = seed_where("vg074-hero", |seed| {
            let mut s = scenario(json!({
                "seed": seed,
                "p1": { "hand": [ID, FILLER] },
                "p2": { "hand": [FILLER] },
            }));
            s.play(ID, json!({ "targets": [{ "pick": "hero", "player": "p2" }] }));
            hero_burn_of(s.state(), P2) > 0
        });
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [ID, FILLER] },
            "p2": { "hand": [FILLER] },
        }));
        s.play(ID, json!({ "targets": [{ "pick": "hero", "player": "p2" }] }));
        s.expect_health(P2, HERO_HEALTH - 3);
        assert_eq!(hero_burn_of(s.state(), P2), 3);
    }

    #[test]
    fn its_own_side_is_refused() {
        let mut s = scenario(json!({
            "p1": { "hand": [ID, FILLER], "field": [TOUGH] },
            "p2": { "hand": [FILLER] },
        }));
        let own = s.unit_at(P1, 1);
        s.expect_refused(|s| s.play(ID, json!({ "targets": pick::instance(&own) })));
    }

    #[test]
    fn r5865700_a_hero_passes_freeze_nerf_and_allure_by() {
        for seed in 0..40 {
            let mut s = scenario(json!({
                "seed": format!("vg074-hero-pass-{seed}"),
                "p1": { "hand": [ID, FILLER], "health": OWN_HEALTH },
                "p2": { "hand": [FILLER] },
            }));
            s.play(ID, json!({ "targets": [{ "pick": "hero", "player": "p2" }] }));
            let lost = HERO_HEALTH - s.state().players[P2].hero.health;
            assert!(lost == 3 || lost == 3 + 1, "seed {seed}: the hit, and Lifesteal's 1 at most: {lost}");
            assert_eq!(s.count("degraded"), 0, "seed {seed}: no Nerf on a hero");
            assert!(s.state().delayed.is_empty(), "seed {seed}: no Allure on a hero");
        }
    }

    #[test]
    fn r5865700_a_unit_the_hit_destroyed_takes_no_rider() {
        for seed in 0..40 {
            let mut s = scenario(json!({
                "seed": format!("vg074-dead-{seed}"),
                "p1": { "hand": [ID, FILLER], "health": OWN_HEALTH },
                "p2": { "hand": [FILLER], "field": ["stand-in (1) 1/1"] },
            }));
            let unit = s.unit_at(P2, 1);
            s.play(ID, json!({ "targets": pick::instance(&unit) }));
            s.expect_in_zone(&unit, "graveyard");
            s.expect_health(P1, OWN_HEALTH);
            assert_eq!(s.count("degraded"), 0, "seed {seed}");
            assert!(
                !s.state().delayed.iter().any(|entry| entry.watch.as_deref() == Some(unit.id.as_str())),
                "seed {seed}: no Allure on a destroyed Unit"
            );
        }
    }

    #[test]
    fn r5865700_spell_damage_raises_the_lifesteal_hit() {
        let amplified = |seed: &str| {
            let mut s = scenario(json!({
                "seed": seed,
                "p1": {
                    "hand": [ID, FILLER],
                    "field": ["stand-in (0) 0/1 Spell Damage 1, Temporary"],
                    "health": OWN_HEALTH,
                },
                "p2": { "hand": [FILLER], "field": [TOUGH] },
            }));
            let unit = s.unit_at(P2, 1);
            s.play(ID, json!({ "targets": pick::instance(&unit) }));
            (s, unit)
        };
        let seed = seed_where("vg074-lifesteal-amp", |seed| {
            let (s, unit) = amplified(seed);
            rider_of(&s, &unit) == Some(3)
        });
        let (mut s, unit) = amplified(&seed);
        s.expect_stats(&unit, json!({ "health": TOUGH_HEALTH - (3 + 1) - (1 + 1) }));
        s.expect_health(P1, OWN_HEALTH + 1 + 1);
    }
}
