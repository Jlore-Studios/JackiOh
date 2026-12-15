//! SPEC §8.13 IA #68 Short Circuit (R4577000).
//! S T-AI-4's window (§4.2 step 4) on `attackDeclared`: any declared enemy attack, whatever its target,
//! forced ones excepted (R1881002); its controller's own leave it set. The Attack is read as it reveals,
//! before the destroy (R4587003); the hero takes it, halved and rounded down on the Radiant face, even if
//! the destroy fails (Indestructible), and the destroy stops the fight (R220).

use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-068";

const BASE_DIVISOR: i32 = 1;

const RADIANT_DIVISOR: i32 = 2;

fn short_circuit_attacker(ctx: &EffectContext<'_>, event: &GameEvent) -> Option<(String, i32)> {
    let GameEvent::AttackDeclared {
        attacker_id, forced, ..
    } = event
    else {
        return None;
    };
    if *forced {
        return None;
    }
    let attacker = find_instance(&*ctx.state, attacker_id)?;
    if attacker.controller == ctx.controller {
        return None;
    }
    let attack = unit_view(ctx.state, attacker).attack;
    Some((attacker_id.clone(), attack))
}

fn short_circuit(divisor: i32) -> Script {
    Script {
        triggers: vec![
            TriggerDef::new(
                "short-circuit",
                &[GameEventType::AttackDeclared],
                move |ctx, event| {
                    let Some((attacker_id, attack)) = short_circuit_attacker(ctx, event) else {
                        return vec![];
                    };
                    let mut effects = vec![destroy(json_as(json!({
                        "target": { "of": "instance", "instanceId": attacker_id },
                    })))];
                    // The hit is its own effect, so it lands even if the destroy fails.
                    let back = attack / divisor;
                    if back > 0 {
                        effects.push(damage(json_as(json!({
                            "to": { "of": "selfHero" },
                            "amount": back,
                        }))));
                    }
                    effects
                },
            )
            .with_when(|ctx, event| short_circuit_attacker(ctx, event).is_some()),
        ],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: short_circuit(BASE_DIVISOR),
        radiant: short_circuit(RADIANT_DIVISOR),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const ATTACKER: &str = "stand-in (1) 5/5";

    fn set(radiant: bool) -> Scenario {
        scenario(json!({
            "active": "p2",
            "p1": {
                "backrow": [{ "def": ID, "radiant": radiant }],
                "hand": [FILLER],
                "library": crate::filler(4),
            },
            "p2": { "field": [ATTACKER], "hand": [FILLER], "library": crate::filler(4) },
        }))
    }

    mod base {
        use super::*;

        #[test]
        fn an_indestructible_attacker_survives_and_your_hero_still_takes_its_attack() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": {
                    "backrow": [ID],
                    "field": ["stand-in (1) 1/30"],
                    "hand": [FILLER],
                    "library": crate::filler(4),
                },
                "p2": { "field": ["stand-in (1) 4/4 Indestructible"], "hand": [FILLER], "library": crate::filler(4) },
            }));
            let attacker = s.unit_at(P2, 1);
            let victim = s.unit_at(P1, 1);
            s.attack(&attacker, victim);
            s.expect_in_zone(&attacker, "field");
            s.expect_in_zone(ID, "graveyard");
            s.expect_health(P1, HERO_HEALTH - 4);
        }

        #[test]
        fn a_forced_attack_leaves_it_set() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [ID], "field": [MOTHS], "hand": [FILLER], "library": crate::filler(4) },
                "p2": { "field": [ATTACKER], "hand": [FILLER], "library": crate::filler(4) },
            }));
            let moths = s.card(MOTHS).id.clone();
            s.end_turn();
            assert!(
                s.last_events()
                    .iter()
                    .any(|event| matches!(event, GameEvent::Damage { target_id, .. } if *target_id == moths)),
                "the forced attack happened"
            );
            s.expect_in_zone(ID, "field");
            s.expect_health(P1, HERO_HEALTH);
        }


        #[test]
        fn r4587003_the_attacker_is_destroyed_and_its_attack_hits_your_hero() {
            let mut s = set(false);
            let attacker = s.unit_at(P2, 1);
            s.attack(&attacker, "hero");
            // The attack never fought: the hero takes the 5 back, not the attack.
            s.expect_in_zone(&attacker, "graveyard");
            s.expect_health(P1, HERO_HEALTH - 5);
            s.expect_health(P2, HERO_HEALTH);
        }

        #[test]
        fn an_attack_on_your_unit_reveals_it_too() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": {
                    "backrow": [ID],
                    "field": ["stand-in (1) 1/1"],
                    "hand": [FILLER],
                    "library": crate::filler(4),
                },
                "p2": { "field": [ATTACKER], "hand": [FILLER], "library": crate::filler(4) },
            }));
            let attacker = s.unit_at(P2, 1);
            let victim = s.unit_at(P1, 1);
            s.attack(&attacker, victim);
            s.expect_in_zone(&attacker, "graveyard");
            s.expect_health(P1, HERO_HEALTH - 5);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4587003_the_attacker_is_destroyed_and_half_its_attack_hits_your_hero() {
            let mut s = set(true);
            let attacker = s.unit_at(P2, 1);
            s.attack(&attacker, "hero");
            s.expect_in_zone(&attacker, "graveyard");
            // Half of 5, rounded down.
            s.expect_health(P1, HERO_HEALTH - 2);
        }
    }
}
