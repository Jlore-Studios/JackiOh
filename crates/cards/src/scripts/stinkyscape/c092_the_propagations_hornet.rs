//! S #92 The Propagation's Hornet (SPEC §8.10 row 92; R1849001, R57, R64, R1, R2285001, R7619000).
//! S #91's script: `after_attack` copies it, then grants it Flying (`script_before_7619` keeps the Evolve,
//! R767000, R3536000); a copy made from the card has Rush too (a catalog keyword), so it may attack a Unit
//! that turn and copy again.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-092";

pub fn script() -> CardScripts {
    let base = Script {
        after_attack: Some(hook(|_ctx| {
            vec![
                summon_copy(json_as(json!({ "of": { "of": "self" } }))),
                grant_keyword(json_as(
                    json!({ "target": { "of": "self" }, "keyword": { "kind": "Flying" } }),
                )),
            ]
        })),
        ..Script::default()
    };
    CardScripts {
        radiant: base.clone(),
        base,
    }
}

/// R767000: replays before issue #7619, whose script ran an Evolve text.
pub fn script_before_7619() -> CardScripts {
    before_7619::script()
}

mod before_7619 {
    use jackioh_engine::prelude::*;

    pub fn script() -> CardScripts {
        let base = Script {
            after_attack: Some(hook(|_ctx| {
                vec![
                    summon_copy(json_as(json!({ "of": { "of": "self" } }))),
                    evolve(json_as(json!({ "target": { "of": "self" } }))),
                ]
            })),
            evolve: Some(hook(|_ctx| {
                vec![grant_keyword(json_as(
                    json!({ "target": { "of": "self" }, "keyword": { "kind": "Flying" } }),
                ))]
            })),
            ..Script::default()
        };
        CardScripts {
            radiant: base.clone(),
            base,
        }
    }
}

// S #92 The Propagation's Hornet — SPEC §8.10 row 92, BUILD M12 row S 92.
#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    fn board(radiant: bool, p1_field: Value, p2_field: Value) -> Scenario {
        let mut field = vec![json!(card_spec(ID, radiant))];
        field.extend(p1_field.as_array().cloned().unwrap_or_default());
        crate::scenario(json!({
            "p1": { "hand": [FILLER], "field": field, "library": crate::filler(4) },
            "p2": { "hand": [FILLER], "field": p2_field, "library": crate::filler(4) },
        }))
    }

    fn flies(s: &Scenario, card: &CardInstance) -> bool {
        has_keyword(&s.stats(card).keywords, KeywordKind::Flying)
    }

    fn copies(s: &Scenario) -> Vec<CardInstance> {
        collect_events!(s.events(), GameEvent::Summoned { instance_id, def_id, .. } if def_id == ID => s.card(instance_id).clone())
    }

    mod base {
        use super::*;

        #[test]
        fn after_attacking_a_copy_without_flying_then_it_flies() {
            let mut s = board(false, json!([]), json!([]));
            let hornet = s.unit_at(P1, 1);
            assert!(!flies(&s, &hornet));
            s.attack(&hornet, "hero");
            s.expect_health(P2, HERO_HEALTH - 1);
            let copies = copies(&s);
            assert_eq!(copies.len(), 1);
            assert_eq!(s.unit_at(P1, 2).id, copies[0].id, "R64: the leftmost open zone");
            assert!(!flies(&s, &copies[0]), "made before it gained Flying");
            assert!(flies(&s, &hornet));
            s.expect_stats(&copies[0], json!({ "attack": 1, "health": 3 }));
        }

        #[test]
        fn has_rush() {
            let mut s = crate::scenario(json!({
                "p1": { "hand": [ID, FILLER], "library": crate::filler(4) },
                "p2": { "hand": [FILLER], "field": [MOTHS], "library": crate::filler(4) },
            }));
            s.play(ID, json!({ "zone": 1 }));
            let hornet = s.unit_at(P1, 1);
            assert!(has_keyword(&s.stats(&hornet).keywords, KeywordKind::Rush));
            // Rush: a Unit, not the hero, the turn it arrives (§6.1).
            s.expect_refused(|s| s.attack(&hornet, "hero"));
            s.attack(&hornet, s.unit_at(P2, 1));
            let copies: Vec<CardInstance> = copies(&s).into_iter().filter(|copy| copy.id != hornet.id).collect();
            assert_eq!(copies.len(), 1);
            assert!(has_keyword(&s.stats(&copies[0]).keywords, KeywordKind::Rush));
        }

        #[test]
        fn a_forced_attack_copies_too() {
            let mut s = board(false, json!([]), json!([MOTHS]));
            let hornet = s.unit_at(P1, 1);
            // p2's start of turn: the Moths makes the Hornet attack it (R1849001: forced attacks count).
            s.end_turn();
            assert!(s.events().iter().any(|event| matches!(
                event,
                GameEvent::AttackDeclared { attacker_id, forced: true, .. } if *attacker_id == hornet.id
            )));
            assert_eq!(copies(&s).len(), 1);
            assert!(flies(&s, &hornet));
        }

        #[test]
        fn r2285001_one_that_died_attacking_leaves_no_copy() {
            let mut s = board(false, json!([]), json!([MENACE]));
            let hornet = s.unit_at(P1, 1);
            s.attack(&hornet, s.unit_at(P2, 1));
            s.expect_in_zone(&hornet, "graveyard");
            assert!(copies(&s).is_empty());
        }

        #[test]
        fn a_full_board_summons_none() {
            let mut s = board(false, json!([VANILLA, VANILLA, VANILLA, VANILLA]), json!([]));
            let hornet = s.unit_at(P1, 1);
            s.attack(&hornet, "hero");
            assert!(copies(&s).is_empty());
            assert!(flies(&s, &hornet), "it gains Flying all the same");
        }

        #[test]
        fn a_second_attack_copies_again_and_it_keeps_flying() {
            let mut s = board(false, json!([]), json!([]));
            let hornet = s.unit_at(P1, 1);
            s.attack(&hornet, "hero");
            assert!(flies(&s, &hornet));
            s.end_turn();
            s.end_turn();
            s.attack(&hornet, "hero");
            assert_eq!(copies(&s).len(), 2, "a later attack copies it again");
            assert!(flies(&s, &hornet));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn copies_at_double_size() {
            let mut s = board(true, json!([]), json!([]));
            let hornet = s.unit_at(P1, 1);
            s.expect_stats(&hornet, json!({ "attack": 2, "health": 6 }));
            s.attack(&hornet, "hero");
            s.expect_health(P2, HERO_HEALTH - 2);
            let copies = copies(&s);
            assert_eq!(copies.len(), 1);
            assert!(copies[0].radiant);
            s.expect_stats(&copies[0], json!({ "attack": 2, "health": 6 }));
            assert!(!flies(&s, &copies[0]));
            assert!(flies(&s, &hornet));
        }
    }
}
