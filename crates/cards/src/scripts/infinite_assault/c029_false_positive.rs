//! IA #29 False Positive (SPEC §8.13 row 29) (R4577000).
//! It answers §4.2 step 4's trap window on any declared enemy attack, on a Unit or the hero; a forced one
//! declares nothing (R53), and its controller's own never spring it. The cancel (R44) lands first, then
//! the Freeze, then the Radiant face's Figment (`set_figments`, R4586000). Every condition is in `when`,
//! so any other attack leaves it set (R61).

use jackioh_engine::prelude::*;

use crate::scripts::infinite_assault::c025_1_figment::set_figments;

pub const ID: &str = "infiniteassault-029";

fn answered_attacker(ctx: &mut EffectContext<'_>, event: &GameEvent) -> Option<String> {
    let GameEvent::AttackDeclared {
        attacker_id,
        forced,
        ..
    } = event
    else {
        return None;
    };
    if *forced {
        return None;
    };
    let attacker = find_instance(&*ctx.state, attacker_id)?;
    (attacker.controller != ctx.controller).then(|| attacker_id.clone())
}

fn positive(figment: bool) -> Script {
    Script {
        triggers: vec![TriggerDef::new(
            "false-positive",
            &[GameEventType::AttackDeclared],
            move |ctx, event| {
                let Some(attacker) = answered_attacker(ctx, event) else {
                    return vec![];
                };
                let mut effects = vec![
                    cancel_attack(CancelAttackArgs {
                        destroy_attacker: None,
                    }),
                    freeze(json_as(json!({ "target": { "of": "instance", "instanceId": attacker } }))),
                ];
                if figment {
                    effects.extend(set_figments(1, false));
                }
                effects
            },
        )
        .with_when(|ctx, event| answered_attacker(ctx, event).is_some())],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: positive(false),
        radiant: positive(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const FIGMENT: &str = "infiniteassault-025-1";
    const ATTACKER: &str = "core-008";
    const VANILLA: &str = "core-001";

    fn armed(radiant: bool, seed: &str) -> Scenario {
        scenario(json!({
            "seed": seed,
            "active": "p2",
            "p1": {
                "backrow": [{ "def": ID, "radiant": radiant }],
                "field": [VANILLA],
                "hand": [STOCKPILE],
                "library": crate::filler(6),
            },
            "p2": { "field": [ATTACKER], "hand": [STOCKPILE], "library": crate::filler(6) },
        }))
    }

    fn figments(s: &Scenario) -> Vec<CardInstance> {
        s.state().players[P1]
            .backrow
            .iter()
            .filter_map(|slot| slot.clone())
            .filter(|card| card.def_id == FIGMENT)
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn a_forced_attack_leaves_it_set_and_the_attacker_unfrozen() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [ID], "field": [MOTHS], "hand": [STOCKPILE], "library": crate::filler(6) },
                "p2": { "field": [ATTACKER], "hand": [STOCKPILE], "library": crate::filler(6) },
            }));
            let moths = s.card(MOTHS).id.clone();
            s.end_turn();
            let events = s.last_events();
            assert!(
                events
                    .iter()
                    .any(|event| matches!(event, GameEvent::Damage { target_id, .. } if *target_id == moths)),
                "the forced attack happened"
            );
            assert!(!events.iter().any(|event| matches!(event, GameEvent::AttackCancelled { .. })));
            assert!(s.card(ATTACKER).frozen.is_none());
            s.expect_in_zone(ID, "field");
            assert!(figments(&s).is_empty());
        }


        #[test]
        fn an_attack_on_a_unit_is_canceled_and_the_attacker_frozen() {
            let mut s = armed(false, "positive-base");
            s.attack(ATTACKER, VANILLA);
            assert!(s.events().iter().any(|event| matches!(
                event,
                GameEvent::AttackCancelled { .. }
            )));
            s.expect_stats(VANILLA, json!({ "health": 7 }));
            let attacker = s.card(ATTACKER).id.clone();
            assert!(s.card(&attacker).frozen.is_some(), "the attacker is Frozen");
            s.expect_in_zone(ID, "graveyard");
        }

        #[test]
        fn an_attack_on_the_hero_springs_it_too() {
            let mut s = armed(false, "positive-hero");
            let before = s.state().players[P1].hero.health;
            s.attack(ATTACKER, "hero");
            assert!(s.events().iter().any(|event| matches!(
                event,
                GameEvent::AttackCancelled { .. }
            )));
            assert_eq!(s.state().players[P1].hero.health, before);
            s.expect_in_zone(ID, "graveyard");
        }

        #[test]
        fn your_own_attack_leaves_it_set() {
            let mut s = scenario(json!({
                "seed": "positive-own",
                "p1": {
                    "backrow": [ID],
                    "field": [ATTACKER],
                    "hand": [STOCKPILE],
                    "library": crate::filler(6),
                },
                "p2": { "field": [VANILLA], "hand": [STOCKPILE], "library": crate::filler(6) },
            }));
            s.attack(ATTACKER, VANILLA);
            s.expect_in_zone(ID, "field");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn the_radiant_face_sets_a_figment_beside_the_cancel() {
            let mut s = armed(true, "positive-radiant");
            s.attack(ATTACKER, VANILLA);
            assert!(s.events().iter().any(|event| matches!(
                event,
                GameEvent::AttackCancelled { .. }
            )));
            let attacker = s.card(ATTACKER).id.clone();
            assert!(s.card(&attacker).frozen.is_some());
            assert_eq!(figments(&s).len(), 1, "then a Figment");
        }
    }
}
