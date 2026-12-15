//! IA #47 Unreal Estate (SPEC §8.13 row 47) (R4577000).
//! Lucky 1 is catalog data. Every firing, the first reveal and every later one (`again`, R2657001), rolls
//! a d100 (`roll_die`, R4586010) at the card's Lucky plus its controller's Luck (R987, R1438) and cancels
//! the attack at or below `chance`. A forced attack springs nothing (R53), nor do its controller's own.
//! The die is reported as it lands (R2652001).
//! R386: the `chance` it cancels an attack at or below is declared.
//! R4707000: its die names the faces that cancel.

use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-047";

const SIDES: i32 = 100;
/// R4707000: where the faces that cancel begin.
const LOWEST_FACE: i32 = 1;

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

fn estate() -> Script {
    Script {
        triggers: vec![TriggerDef::new(
            "unreal-estate",
            &[GameEventType::AttackDeclared],
            move |ctx, event| {
                if answered_attacker(ctx, event).is_none() {
                    return vec![];
                };
                let chance = param(&*ctx, "chance");
                // R987: the card's Lucky besides its controller's Luck rolls extra dice, best kept.
                let lucky = ctx.live_self().map_or(0, |me| lucky_on(&*ctx.state, me))
                    + luck_of(&*ctx.state, ctx.controller);
                let die = roll_die(ctx, SIDES, lucky, |face| face <= chance);
                let hit = die.kept_face() <= chance;
                // R2652001: shown before anything it decided, with the faces that cancel (R4707000).
                let cancels = RollHit {
                    from: LOWEST_FACE,
                    to: chance,
                };
                let mut effects = vec![report_die_hits(SIDES, vec![die], cancels)];
                if hit {
                    effects.push(cancel_attack(CancelAttackArgs {
                        destroy_attacker: None,
                    }));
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
        base: estate(),
        // The same script: the Radiant face's Lucky 1 is catalog data.
        radiant: estate(),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const ATTACKER: &str = "core-008";
    const VANILLA: &str = "core-001";

    fn health_of(s: &Scenario, lane: i32) -> i32 {
        unit_view(s.state(), &s.unit_at(PlayerId::P1, lane)).health
    }

    fn armed(radiant: bool, seed: &str) -> Scenario {
        scenario(json!({
            "seed": seed,
            "active": "p2",
            "p1": {
                "backrow": [{ "def": ID, "radiant": radiant }],
                "field": [VANILLA],
                "hand": [STOCKPILE],
                "library": crate::filler(4),
            },
            "p2": { "field": [ATTACKER], "hand": [STOCKPILE], "library": crate::filler(4) },
        }))
    }

    fn canceled(s: &Scenario) -> bool {
        s.events().iter().any(|event| matches!(
            event,
            GameEvent::AttackCancelled { .. }
        ))
    }

    mod base {
        use super::*;

        #[test]
        fn a_forced_attack_rolls_no_die() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": { "backrow": [ID], "field": [MOTHS], "hand": [STOCKPILE], "library": crate::filler(4) },
                "p2": { "field": [ATTACKER], "hand": [STOCKPILE], "library": crate::filler(4) },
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
            assert!(!events.iter().any(|event| matches!(event, GameEvent::Rolled { .. })));
            assert!(!events.iter().any(|event| matches!(event, GameEvent::AttackCancelled { .. })));
        }


        #[test]
        fn r4586010_a_hit_cancels_the_attack() {
            let seed = seed_where("estate-hit", |probe| canceled(&{
                let mut s = armed(false, probe);
                s.attack(ATTACKER, VANILLA);
                s
            }));
            let mut s = armed(false, &seed);
            s.attack(ATTACKER, VANILLA);
            assert!(canceled(&s));
            s.expect_stats(VANILLA, json!({ "health": 7 }));
            // A Field Trap stays set and fires again (R2657001).
            s.expect_in_zone(ID, "field");
        }

        #[test]
        fn r4707000_its_die_names_the_faces_that_cancel() {
            let seed = seed_where("estate-hit", |probe| canceled(&{
                let mut s = armed(false, probe);
                s.attack(ATTACKER, VANILLA);
                s
            }));
            let mut s = armed(false, &seed);
            s.attack(ATTACKER, VANILLA);
            let hits: Vec<(RollKind, Option<RollHit>)> = collect_events!(s.events(), GameEvent::Rolled { kind, hit, .. } => (*kind, *hit));
            assert_eq!(hits, vec![(RollKind::Die, Some(RollHit { from: 1, to: 50 }))]);
        }

        #[test]
        fn r4586010_a_miss_leaves_the_attack_to_land() {
            let seed = seed_where("estate-miss", |probe| !canceled(&{
                let mut s = armed(false, probe);
                s.attack(ATTACKER, VANILLA);
                s
            }));
            let mut s = armed(false, &seed);
            let before = health_of(&s, 1);
            s.attack(ATTACKER, VANILLA);
            assert!(!canceled(&s));
            assert_eq!(health_of(&s, 1), before - 4, "the attack lands");
        }
    }

    /// How many dice the one attack's roll threw (R987: Lucky adds dice, the better kept).
    fn dice_rolled(radiant: bool) -> usize {
        let mut s = armed(radiant, "estate-dice");
        s.attack(ATTACKER, VANILLA);
        s.events()
            .iter()
            .find_map(|event| match event {
                GameEvent::Rolled { rolls, .. } => rolls.first().map(|roll| roll.faces.len()),
                _ => None,
            })
            .expect("the Trap rolled")
    }

    #[test]
    fn r987_the_base_face_throws_one_die() {
        assert_eq!(dice_rolled(false), 1);
    }

    mod radiant {
        use super::*;

        #[test]
        fn r987_lucky_1_throws_a_second_die() {
            assert_eq!(dice_rolled(true), 2, "Lucky 1: one more die, the better kept");
        }

        #[test]
        fn r4586010_the_radiant_face_rolls_with_lucky_1() {
            let seed = seed_where("estate-lucky", |probe| canceled(&{
                let mut s = armed(true, probe);
                s.attack(ATTACKER, VANILLA);
                s
            }));
            let mut s = armed(true, &seed);
            s.attack(ATTACKER, VANILLA);
            assert!(canceled(&s));
            // A Field Trap stays set and fires again (R2657001).
            s.expect_in_zone(ID, "field");
        }
    }
}
