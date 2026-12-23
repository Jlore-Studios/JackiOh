//! SPEC §8.14 FvH #133 Plagiarized: Redundant Copy (R2195003, R4577000, R4423000, R4577002, R1, R4589001,
//! R5235001, R8817000).
//! A copy of IA #111 as of the set's founding (FV4), not a re-export; no change. C #14 Shadowstep's trigger
//! shape: the trap answers its controller's Unit deaths (`is_unit_death`, R4423000), summoning a fresh copy of
//! the card that died on its face (R4577002), no Cry (R1). Radiant then buffs every copy the firing summoned
//! (`summoned_so_far`, R4589001's one pick). A backrow Trap fires once; the Field Trap IA #117 on every death.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-133";

fn redundant_copy(face_radiant: bool) -> Script {
    Script {
        triggers: vec![TriggerDef::new(
            "redundant-copy",
            &[GameEventType::Destroyed],
            move |ctx, event| {
                let view: &EffectContext = ctx;
                let Some(copy) = DeadCopy::of_event(event) else {
                    return vec![];
                };
                let mut effects = vec![summon(copy.summon_args())];
                if face_radiant {
                    let gain = param(view, "buff");
                    effects.push(for_each_card(ForEachCardArgs {
                        cards: Arc::new(|ctx: &mut EffectContext<'_>| summoned_so_far(ctx)),
                        each: Arc::new(move |instance_id: &str| {
                            buff(json_as(json!({
                                "target": { "of": "instance", "instanceId": instance_id },
                                "attack": gain,
                                "health": gain,
                            })))
                        }),
                    }));
                }
                effects
            },
        )
        .with_when(|ctx, event| {
            matches!(event, GameEvent::Destroyed { controller, .. } if *controller == ctx.controller)
                && is_unit_death(ctx.state, event)
        })],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: redundant_copy(false),
        radiant: redundant_copy(true),
    }
}

// FvH #133 — SPEC §8.14 row 133; IA #111's tests (SPEC §8.13 row 111), on this card.
#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const FODDER: &str = "stand-in (1) 2/2";
    const FILLER: &str = "stand-in (0) Spell";

    fn copied(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [HIT_JOB],
                "field": [FODDER],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": false, "lane": 1 }],
                "library": crate::filler(3),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(3) },
        }));
        let fodder = s.unit_at(P1, 1);
        s.play(HIT_JOB, pick::targets(pick::instance(&fodder)));
        s
    }

    fn copies(s: &Scenario) -> Vec<CardInstance> {
        active_units_of(s.state(), P1)
            .into_iter()
            .filter(|unit| unit.def_id == FODDER)
            .cloned()
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn reveals_and_summons_a_copy_of_the_unit_that_died() {
            let mut s = copied(false);
            let copies = copies(&s);
            assert_eq!(copies.len(), 1);
            for copy in nonempty(copies, "the copy") {
                s.expect_stats(&copy, json!({ "attack": 2, "health": 2 }));
            }
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn reveals_and_summons_a_copy_with_2_2() {
            let mut s = copied(true);
            let copies = copies(&s);
            assert_eq!(copies.len(), 1);
            for copy in nonempty(copies, "the copy") {
                s.expect_stats(&copy, json!({ "attack": 4, "health": 4 }));
            }
        }
    }

    /// `unit` of p1's dies to Hit Job behind its base Redundant Copy; the state after, and the dead one's id.
    fn copied_of(unit: Value) -> (Scenario, String) {
        copied_of_armored(unit, None)
    }

    fn copied_of_armored(unit: Value, armor: Option<i32>) -> (Scenario, String) {
        let mut s = scenario(json!({
            "p1": {
                "hand": [HIT_JOB],
                "field": [unit],
                "backrow": [{ "def": ID, "faceUp": false, "lane": 1 }],
                "library": crate::filler(3),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(3) },
        }));
        let dead = s.unit_at(P1, 1).id;
        s.card_mut(&dead).armor_override = armor;
        s.play(HIT_JOB, pick::targets(pick::id(&dead)));
        (s, dead)
    }

    #[test]
    fn r8817000_a_dead_x_x_token_s_copy_keeps_its_x_x() {
        let (s, dead) = copied_of(x_x(BREAD, 6));
        expect_x_x_copy(&s, P1, BREAD, &dead, 6);
    }

    #[test]
    fn r8817000_a_radiant_bread_token_s_copy_keeps_its_armor_x() {
        let mut bread = x_x(BREAD, 6);
        bread["radiant"] = json!(true);
        let (s, dead) = copied_of_armored(bread, Some(6));
        let copy = expect_x_x_copy(&s, P1, BREAD, &dead, 6);
        assert!(s.stats(&copy).keywords.contains(&Keyword::Armor { n: 6 }));
    }

    #[test]
    fn r8817000_a_radiant_ghoul_token_s_copy_is_doubled_once() {
        let mut ghoul = x_x(GHOUL, 3);
        ghoul["radiant"] = json!(true);
        let (s, dead) = copied_of(ghoul);
        expect_x_x_copy(&s, P1, GHOUL, &dead, 6);
    }

    #[test]
    fn r8817000_a_buffed_unit_s_copy_is_its_printed_size() {
        let (s, dead) = copied_of(json!({ "def": FODDER, "buffs": { "attack": 5, "health": 5 } }));
        expect_x_x_copy(&s, P1, FODDER, &dead, 2);
    }
}
