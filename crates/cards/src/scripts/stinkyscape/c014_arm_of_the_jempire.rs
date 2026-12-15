//! S #14 Arm of the Jempire (SPEC §8.10 row 14, R5700001).
//! `ally_attacked` (R1849008): once §4.2 step 4's trap window closes on an attack still standing on its
//! controller's Unit, the hook reads the defender (`ally_attacked_of`) and, if it has Taunt through the
//! layers (§10.4), gives it a +{buff} Attack buff (kept, R78) before combat, so the strike back reads it
//! (R94). Two attacks stack two buffs. An attack on the hero or a forced attack wakes nothing (R121); a
//! trap that re-aims the attack onto the attacker's own side leaves this side's hooks asleep, and one that
//! re-aims it onto another of this side's Units hands the hook that Unit (R1849008).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-014";

pub fn script() -> CardScripts {
    let base = Script {
        ally_attacked: Some(hook(|ctx| {
            let Some(facts) = ally_attacked_of(ctx) else {
                return Vec::new();
            };
            let taunted = find_instance(ctx.state, &facts.defender_id)
                .is_some_and(|defender| unit_has(ctx.state, defender, KeywordKind::Taunt));
            if !taunted {
                return Vec::new();
            }
            vec![buff(json_as(json!({
                "target": { "of": "instance", "instanceId": facts.defender_id },
                "attack": param(&*ctx, "buff"),
            })))]
        })),
        ..Script::default()
    };
    // Same script: the Radiant +5 (R5700001) is its declared `buff`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const VANILLA: &str = "core-008";
    const SHREDDER: &str = "stand-in (3) 6/8 R12/16"; // lives through a strike back of 9, not 11
    const TRAITOROUS_BLOOD: &str = "meditative-064";

    fn board(radiant: bool, p1_field: Value, p2_field: Value) -> Scenario {
        let mut field = vec![json!({ "def": ID, "radiant": radiant })];
        field.extend(p1_field.as_array().cloned().unwrap_or_default());
        crate::scenario(json!({
            "active": "p2",
            "p1": { "hand": [FILLER], "field": field, "library": crate::filler(4) },
            "p2": { "hand": [FILLER], "field": p2_field, "library": crate::filler(4) },
        }))
    }

    fn attack_of(s: &Scenario, card: &CardInstance) -> i32 {
        s.stats(card).attack
    }

    mod base {
        use super::*;

        #[test]
        fn buffs_your_taunt_unit_attacked_before_the_combat() {
            let mut s = board(false, json!([MENACE]), json!([SHREDDER]));
            let menace = s.unit_at(P1, 2);
            let shredder = s.unit_at(P2, 1);
            s.attack(&shredder, &menace);
            assert_eq!(attack_of(&s, &menace), 11);
            s.expect_in_zone(&shredder, "graveyard");
            s.expect_stats(&menace, json!({ "health": 3 }));
        }

        #[test]
        fn a_unit_without_taunt_gets_nothing() {
            let mut s = board(false, json!([VANILLA]), json!([VANILLA, VANILLA]));
            let mine = s.unit_at(P1, 2);
            let arm = s.unit_at(P1, 1);
            s.attack(s.unit_at(P2, 1), &mine);
            s.attack(s.unit_at(P2, 2), &arm);
            assert_eq!(attack_of(&s, &arm), 3, "the Arm has no Taunt of its own");
            assert!(!s.events().iter().any(|event| matches!(event, GameEvent::Buffed { .. })));
        }

        #[test]
        fn an_attack_on_your_hero_gives_nothing() {
            // A Flying Taunt Unit in Attack Position binds only Flying and Ranged attackers (§6.1 Flying).
            let mut s = board(false, json!([MENACE]), json!([VANILLA]));
            let menace = s.unit_at(P1, 2);
            crate::give_flying(&mut s, &menace.id);
            s.attack(s.unit_at(P2, 1), "hero");
            s.expect_health(P1, HERO_HEALTH - 4);
            assert_eq!(attack_of(&s, &menace), 9);
        }

        #[test]
        fn r1849008_with_taunt_it_buffs_itself_when_attacked() {
            let mut s = board(false, json!([]), json!([VANILLA]));
            let arm = s.unit_at(P1, 1);
            s.card_mut(&arm.id).granted_keywords.push(Keyword::Taunt);
            s.attack(s.unit_at(P2, 1), &arm);
            assert_eq!(attack_of(&s, &arm), 3 + 2);
        }

        #[test]
        fn a_forced_attack_gives_nothing() {
            let mut s = board(false, json!([MOTHS]), json!([VANILLA]));
            let moths = s.unit_at(P1, 2);
            s.card_mut(&moths.id).granted_keywords.push(Keyword::Taunt);
            // The Vanilla is made to attack the Moths at p1's start of turn, which no one declared (R121).
            s.end_turn();
            assert!(s.last_events().iter().any(|event| matches!(
                event,
                GameEvent::AttackDeclared { target_id, forced: true, .. } if *target_id == moths.id
            )));
            assert_eq!(attack_of(&s, &moths), 1);
        }

        #[test]
        fn a_trap_that_redirects_the_attack_gives_nothing() {
            let mut s = crate::scenario(json!({
                "active": "p2",
                "p1": {
                    "hand": [FILLER],
                    "field": [ID, MENACE],
                    "backrow": [{ "def": TRAITOROUS_BLOOD, "faceUp": false }],
                    "library": crate::filler(4),
                },
                "p2": { "hand": [FILLER], "field": [VANILLA, VANILLA], "library": crate::filler(4) },
            }));
            let menace = s.unit_at(P1, 2);
            let attacker = s.unit_at(P2, 1);
            s.attack(&attacker, &menace);
            assert!(s.last_events().iter().any(|event| matches!(event, GameEvent::Redirected { .. })));
            assert_eq!(attack_of(&s, &menace), 9);
            s.expect_stats(&menace, json!({ "health": 9 }));
        }

        #[test]
        fn two_attacks_stack() {
            let mut s = board(false, json!([MENACE]), json!([VANILLA, VANILLA]));
            let menace = s.unit_at(P1, 2);
            s.attack(s.unit_at(P2, 1), &menace);
            s.attack(s.unit_at(P2, 2), &menace);
            assert_eq!(attack_of(&s, &menace), 13);
        }

        #[test]
        fn buff_reads_through_param() {
            let mut s = board(false, json!([MENACE]), json!([VANILLA]));
            let arm = s.unit_at(P1, 1);
            step_param(s.card_mut(&arm.id), "buff", 1);
            let menace = s.unit_at(P1, 2);
            s.attack(s.unit_at(P2, 1), &menace);
            assert_eq!(attack_of(&s, &menace), 12);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5700001_buffs_by_5_and_is_6_16() {
            let mut s = board(true, json!([MENACE]), json!([VANILLA]));
            s.expect_stats(s.unit_at(P1, 1), json!({ "attack": 6, "health": 16 }));
            let menace = s.unit_at(P1, 2);
            s.attack(s.unit_at(P2, 1), &menace);
            assert_eq!(attack_of(&s, &menace), 14);
        }

        #[test]
        fn r1849008_with_taunt_it_buffs_itself_by_5_when_attacked() {
            let mut s = board(true, json!([]), json!([VANILLA]));
            let arm = s.unit_at(P1, 1);
            s.card_mut(&arm.id).granted_keywords.push(Keyword::Taunt);
            s.attack(s.unit_at(P2, 1), &arm);
            assert_eq!(attack_of(&s, &arm), 6 + 5);
        }
    }
}
