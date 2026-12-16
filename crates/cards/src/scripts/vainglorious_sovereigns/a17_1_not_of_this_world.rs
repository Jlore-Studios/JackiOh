//! SPEC §8.16 VS #A17.1 Not of this World, an Artifact (R6063411, R6063203, R63, §6.3 Destroy).
//! A trigger on every `damage` of 1 or more (a 0 hit reports none, R63) to a Unit on the field: the Unit is
//! destroyed (`destroy`), whoever dealt it, combat or not; on the Radiant face, only a Unit its seat's opponent
//! controls (R6063411). An Indestructible Unit stays, as for any destroy.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-a17-1";

/// The Unit a `damage` hit, if it is one on the field.
fn unit_hit<'a>(ctx: &'a EffectContext<'_>, event: &GameEvent) -> Option<&'a CardInstance> {
    let GameEvent::Damage {
        target_id, amount, ..
    } = event
    else {
        return None;
    };
    if *amount <= 0 {
        return None;
    }
    find_instance(&*ctx.state, target_id)
        .filter(|card| card.zone.z() == ZoneName::Field && card_type_of(&*ctx.state, card) == CardType::Unit)
}

fn not_of_this_world(enemies_only: bool) -> Script {
    Script {
        triggers: vec![
            TriggerDef::new("unworldly", &[GameEventType::Damage], |ctx, event| {
                let Some(unit) = unit_hit(ctx, event) else {
                    return vec![];
                };
                vec![destroy(json_as(json!({
                    "target": { "of": "instance", "instanceId": unit.id },
                })))]
            })
            .with_when(move |ctx, event| {
                unit_hit(ctx, event).is_some_and(|unit| !enemies_only || unit.controller != ctx.controller)
            }),
        ],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: not_of_this_world(false),
        radiant: not_of_this_world(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::scenario;

    const TOUGH: &str = "stand-in (1) 1/9";

    /// p1 (holding the artifact) attacks p2's 1/9 with its own 1/9: where each ends up.
    fn clash(radiant: bool) -> (String, String) {
        let mut s = scenario(json!({
            "seed": "not-of-this-world",
            "p1": {
                "library": crate::filler(4),
                "field": [TOUGH],
                "artifacts": [{ "def": ID, "radiant": radiant }],
            },
            "p2": { "library": crate::filler(4), "field": [TOUGH] },
        }));
        let (mine, theirs) = (s.unit_at(P1, 1).id, s.unit_at(P2, 1).id);
        s.attack(mine.as_str(), theirs.as_str());
        let zone = |s: &Scenario, id: &str| s.card(id).zone.z().as_str().to_string();
        (zone(&s, &mine), zone(&s, &theirs))
    }

    mod base {
        use super::*;

        #[test]
        fn r6063411_every_unit_that_takes_damage_is_destroyed() {
            assert_eq!(clash(false), ("graveyard".to_string(), "graveyard".to_string()));
        }

        #[test]
        fn r6063411_a_hero_hit_destroys_nothing() {
            let mut s = scenario(json!({
                "seed": "not-of-this-world-hero",
                "p1": { "library": crate::filler(4), "field": [TOUGH], "artifacts": [{ "def": ID }] },
                "p2": { "library": crate::filler(4), "health": 30 },
            }));
            let mine = s.unit_at(P1, 1).id;
            s.attack(mine.as_str(), "hero");
            s.expect_in_zone(mine.as_str(), "field");
            assert_eq!(s.state().players.p2.hero.health, 29);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r6063411_only_an_enemy_unit_that_takes_damage_is_destroyed() {
            assert_eq!(clash(true), ("field".to_string(), "graveyard".to_string()));
        }
    }
}
