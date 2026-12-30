//! C+ #2 Groom Shroom (SPEC §8.7 row 2, R405, R3563000, R129, R33, R97, R5113000, R767000).
//! Fires in C+ #1's window. Fills every empty, unreserved unit zone of yours, a Locked one included
//! (R1136000), with a random non-token Felinor Unit of any set (R64, R380, R60), summoned with no Cry (R1)
//! and granted Taunt. The attack still hits your hero (R405).

use jackioh_engine::prelude::*;

pub const ID: &str = "classicplus-002";

/// R405: Felinor-tagged Units; the pool names no set, so every set (R380).
fn felinor_units() -> Value {
    json!({ "type": "Unit", "tags": ["Felinor"] })
}

/// R121: a forced attack opens no window.
fn attacks_your_hero(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    let GameEvent::AttackDeclared { attacker_id, target_id, forced, .. } = event else {
        return false;
    };
    if *forced {
        return false;
    }
    let target = attack_target_of(ctx.state, target_id);
    find_instance(ctx.state, attacker_id).map(|attacker| attacker.controller) == Some(opponent_of(ctx.controller))
        && matches!(target, Some(AttackTarget::Hero { player }) if player == ctx.controller)
}

fn cards_of(f: impl Fn(&mut EffectContext<'_>) -> Vec<String> + Send + Sync + 'static) -> ForEachCardCards {
    Arc::new(f)
}

fn each_of(f: impl Fn(&str) -> Effect + Send + Sync + 'static) -> ForEachCardEach {
    Arc::new(f)
}

fn groom_shroom(radiant: bool) -> Script {
    Script {
        triggers: vec![
            TriggerDef::new("groom-shroom", &[GameEventType::AttackDeclared], move |ctx, _event| {
                let lanes: Vec<i32> =
                    fill_board_zones(ctx.state, ctx.controller).iter().map(|zone| zone.lane).collect();
                let mut effects: Vec<Effect> = lanes
                    .iter()
                    .map(|&lane| {
                        summon_random(json_as(json!({ "query": felinor_units(), "lane": lane, "radiant": radiant })))
                    })
                    .collect();
                // Taunt to the Units now standing in the zones the fill took.
                effects.push(for_each_card(ForEachCardArgs {
                    cards: cards_of(move |now| {
                        let player = now.controller;
                        lanes
                            .iter()
                            .filter_map(|&lane| {
                                card_at(now.state, ZoneSlot { player, row: Row::Units, lane }).map(|card| card.id.clone())
                            })
                            .collect()
                    }),
                    each: each_of(|instance_id| {
                        grant_keyword(json_as(json!({
                            "target": { "of": "instance", "instanceId": instance_id },
                            "keyword": { "kind": "Taunt" },
                        })))
                    }),
                }));
                effects
            })
            .with_when(attacks_your_hero),
        ],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: groom_shroom(false),
        radiant: groom_shroom(true),
    }
}

// §4.2 step 3, R129, R33. `lock_zone` and `reserve_zone` set up what no Core card can do to a unit zone.
#[cfg(test)]
mod tests {
    use crate::testing::*;

    const GROOM: &str = "classicplus-002";
    const TIMMY: &str = "stand-in (1) 3/3 Rush, First Strike R6/6 Charge, First Strike";
    const VANILLA: &str = "core-008";
    const FILLER: &str = "core-010";
    /// M #25: its Radiant face is Immutable (R23).
    const BLUE_EYES: &str = "meditative-025";
    /// Every non-token Felinor-tagged Unit of every set (R405, R380); §8.8 #102's card is not in the
    /// catalog yet.
    const FELINOR_UNITS: &[&str] = &[
        "core-012",
        "core-043",
        "core-086",
        "classic-047",
        "classicplus-030",
        "classicplus-046",
        "meditative-025",
        "meditative-030",
        "meditative-067",
        "meditative-087",
        "meditative-093",
        "meditative-094",
        "meditative-102",
        "stinkyscape-087",
        "traininggrounds-017",
        "traininggrounds-022",
        "traininggrounds-023",
        "traininggrounds-033",
        "traininggrounds-044",
        "traininggrounds-051",
        "stinkyscapeplus-004",
        // FvH's (R5222000).
        "felinorsvshumans-044",
        "felinorsvshumans-062",
        "felinorsvshumans-065",
        "felinorsvshumans-069",
        "felinorsvshumans-070",
        "felinorsvshumans-071",
        "felinorsvshumans-081",
        "felinorsvshumans-083",
        "felinorsvshumans-084",
        "felinorsvshumans-088",
        GIGA_FELINOR,
        "felinorsvshumans-094",
        "felinorsvshumans-096",
        "felinorsvshumans-097",
        "felinorsvshumans-098",
        "felinorsvshumans-105",
        "vainglorious-033",
        "vainglorious-052",
        "vainglorious-083",
        "vaingloriousplus-009",
        "vaingloriousplus-018",
    ];
    /// FvH #89 stands in two zones (R3546001).
    const GIGA_FELINOR: &str = "felinorsvshumans-089";

    fn setup(p1: Value, radiant_face: bool, seed: Option<&str>) -> Scenario {
        crate::register_all();
        let mut options = json!({
            "active": "p2",
            "p1": merged(
                json!({
                    "hand": [FILLER],
                    "library": [STOCKPILE],
                    "backrow": [{ "def": GROOM, "radiant": radiant_face, "faceUp": false, "lane": 1 }],
                }),
                p1,
            ),
            "p2": { "hand": [FILLER], "library": [STOCKPILE], "field": [TIMMY] },
        });
        if let Some(seed) = seed {
            options["seed"] = json!(seed);
        }
        scenario(options)
    }

    fn summoned_ids(s: &Scenario) -> Vec<String> {
        collect_events!(s.events(), GameEvent::Summoned { instance_id, .. } => instance_id.clone())
    }

    fn kinds(keywords: &[Keyword]) -> Vec<KeywordKind> {
        keywords.iter().map(|k| k.kind()).collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r64_r405_fills_every_empty_unit_zone_of_yours_with_a_non_token_felinor_unit_each_granted_taunt_no_cry() {
            crate::register_all();
            let mut s = setup(json!({ "field": [{ "def": VANILLA, "lane": 2 }] }), false, None);
            let groom = s.card(GROOM).clone();

            let attacker = s.unit(P2, 1).unwrap();
            s.attack(&attacker, "hero");

            s.expect_events(json!(["attackDeclared", "trapFired", "summoned", "keywordGranted"]));
            let ids = summoned_ids(&s);
            assert_eq!(ids.len(), 4);
            assert_eq!(
                [1, 3, 4, 5].iter().map(|&lane| s.unit(P1, lane).map(|unit| unit.id)).collect::<Vec<_>>(),
                ids.iter().cloned().map(Some).collect::<Vec<_>>()
            );
            for id in &ids {
                let card = s.card(id).clone();
                let card_def = def_of(Some(s.state()), &card.def_id).clone();
                assert!(FELINOR_UNITS.contains(&card.def_id.as_str()));
                assert_eq!(card_def.type_, CardType::Unit);
                assert!(!card_def.token);
                assert_eq!(card.controller, P1);
                assert!(!card.radiant);
                assert!(kinds(&card.granted_keywords).contains(&KeywordKind::Taunt));
                assert!(kinds(&s.stats(&card).keywords).contains(&KeywordKind::Taunt));
            }
            // R1: summoned, not played, so no Cry.
            assert_eq!(s.count("cardPlayed"), 0);
            assert_eq!(s.unit(P1, 2).map(|unit| unit.def_id), Some(VANILLA.to_string()));
            s.expect_in_zone(&groom, "graveyard");
        }

        #[test]
        fn r405_the_declared_attack_still_hits_your_hero_the_new_taunts_arrived_after_s4_2_step_3() {
            crate::register_all();
            let mut s = setup(json!({}), false, None);

            let attacker = s.unit(P2, 1).unwrap();
            s.attack(&attacker, "hero");

            s.expect_health(P1, 27);
            assert_eq!(s.count("redirected"), 0);
        }

        #[test]
        fn r3563000_r380_draws_from_every_set_with_distinct_picks_and_never_a_felinor_spell_or_token() {
            crate::register_all();
            let mut seen: IndexSet<String> = IndexSet::new();
            // R3563000: one run's five fills are five different Felinors, so it takes this many seeds to draw every
            // Felinor with a Cry.
            for seed in 1..=40 {
                let mut s = setup(json!({}), false, Some(&format!("groom-{seed}")));
                let attacker = s.unit(P2, 1).unwrap();
                s.attack(&attacker, "hero");
                let defs: Vec<String> = summoned_ids(&s).iter().map(|id| s.card(id).def_id.clone()).collect();
                // A GIGA Felinor takes two zones, or none when drawn for a zone with no room beside it (R3546001).
                assert!((4..=5).contains(&defs.len()), "seed {seed}: {defs:?}");
                if defs.iter().any(|id| id == GIGA_FELINOR) {
                    assert_eq!(defs.len(), 4, "seed {seed}: {defs:?}");
                }
                // R1: no Cry ran (Big Felinor's would destroy, Felinor Fuser's open a Discover, Flagbearer's give armor).
                assert_eq!(s.count("destroyed"), 0);
                assert_no_prompt(&s);
                assert_eq!(s.state().players.p1.hero.armor, 0);
                assert_eq!(
                    defs.iter().cloned().collect::<IndexSet<_>>().len(),
                    defs.len(),
                    "seed {seed}: a Felinor comes once per run while the pool lasts: {defs:?}"
                );
                for id in defs {
                    seen.insert(id);
                }
            }
            assert!(seen.iter().all(|id| FELINOR_UNITS.contains(&id.as_str())));
            assert!(seen.iter().any(|id| !id.starts_with("core-")));
            // The no-Cry checks bit: the Felinors with those Cries were summoned.
            assert!(["core-043", "classicplus-030", "classicplus-046"].iter().all(|id| seen.contains(*id)));
            assert!(!seen.contains("core-062")); // a Felinor Spell
            assert!(!seen.contains("core-t-felinor"));
        }

        #[test]
        fn r1136000_r64_fills_a_locked_zone_and_skips_a_zone_reserved_for_a_reborn_return() {
            crate::register_all();
            let mut s = setup(json!({}), false, None);
            lock_zone(s.state_mut(), ZoneSlot { player: P1, row: Row::Units, lane: 2 });
            reserve_zone(s.state_mut(), ZoneSlot { player: P1, row: Row::Units, lane: 4 });

            let attacker = s.unit(P2, 1).unwrap();
            s.attack(&attacker, "hero");

            assert_eq!(summoned_ids(&s).len(), 4);
            assert!(s.unit(P1, 2).is_some());
            assert!(s.unit(P1, 4).is_none());
        }

        #[test]
        fn r129_a_full_board_summons_nothing_and_draws_no_random_number_the_trap_is_still_consumed() {
            crate::register_all();
            // No Taunt among them, so the attack on the hero is legal.
            let mut s = setup(json!({ "field": [VANILLA, VANILLA, VANILLA, VANILLA, VANILLA] }), false, None);
            let before = s.state().rng_cursor;

            let attacker = s.unit(P2, 1).unwrap();
            s.attack(&attacker, "hero");

            s.expect_events(json!(["trapFired"]));
            assert_eq!(summoned_ids(&s).len(), 0);
            assert_eq!(s.state().rng_cursor, before);
            s.expect_in_zone(GROOM, "graveyard");
            s.expect_health(P1, 27);
        }

        #[test]
        fn never_fires_on_an_attack_on_a_unit() {
            crate::register_all();
            let mut s = setup(json!({ "field": [VANILLA] }), false, None);

            let attacker = s.unit(P2, 1).unwrap();
            let target = s.unit(P1, 1).unwrap();
            s.attack(&attacker, &target);

            assert_eq!(s.count("trapFired"), 0);
            assert!(matches!(s.card(GROOM).zone, Zone::Field { row: Row::Backrow, lane: 1, .. }));
        }

        #[test]
        fn r33_r97_the_opponent_reads_only_a_face_down_card_until_it_fires() {
            crate::register_all();
            let mut s = setup(json!({}), false, None);
            assert!(serde_json::to_string(&s.view(P1).you.backrow).unwrap().contains(GROOM));
            assert!(!serde_json::to_string(&s.view(P2)).unwrap().contains(GROOM));

            let attacker = s.unit(P2, 1).unwrap();
            s.attack(&attacker, "hero");

            assert!(s.view(P2).opponent.graveyard.iter().any(|card| card.def_id == GROOM));
        }
    }

    mod radiant {
        use super::*;

        /// The Radiant trap fired on the first seed of `prefix` whose five Felinors `accept` takes.
        fn fired_where(prefix: &str, accept: impl Fn(&Scenario, &[String]) -> bool) -> Scenario {
            let fire = |seed: &str| {
                let mut s = setup(json!({}), true, Some(seed));
                let attacker = s.unit(P2, 1).unwrap();
                s.attack(&attacker, "hero");
                s
            };
            let seed = seed_where(prefix, |seed| {
                let s = fire(seed);
                accept(&s, &summoned_ids(&s))
            });
            fire(&seed)
        }

        #[test]
        fn the_felinors_are_summoned_on_their_radiant_faces_each_granted_taunt() {
            crate::register_all();
            // R5113000: an Immutable Felinor takes no Taunt, a Dormant one shows none (R1839000), and a GIGA
            // Felinor fills two zones with one summon (R3546001), so this searches for five with none of
            // those rather than pin a seed's roll (R380).
            let mut s = fired_where("groom-radiant", |s, ids| {
                ids.iter().all(|id| {
                    let card = s.card(id);
                    !is_immutable(s.state(), card)
                        && !is_slumbering(card)
                        && card.def_id != GIGA_FELINOR
                })
            });

            let ids = summoned_ids(&s);
            assert_eq!(ids.len(), 5);
            for id in &ids {
                let card = s.card(id);
                assert!(card.radiant, "{} is Radiant", card.def_id);
                assert!(
                    kinds(&s.stats(id).keywords).contains(&KeywordKind::Taunt),
                    "{} in {:?} has Taunt",
                    card.def_id,
                    card.zone
                );
            }
            s.expect_health(P1, 27);
        }

        #[test]
        fn r5113000_an_immutable_felinor_takes_no_taunt_and_the_others_do() {
            crate::register_all();
            // M #25's Radiant face is Immutable (R5113000).
            let s = fired_where("groom-immutable", |s, ids| {
                ids.iter().any(|id| s.card(id).def_id == BLUE_EYES)
                    && !ids.iter().any(|id| is_slumbering(s.card(id)))
            });
            let ids = summoned_ids(&s);
            assert_eq!(ids.len(), 5);
            for id in &ids {
                let card = s.card(id);
                let immutable = is_immutable(s.state(), card);
                assert_eq!(immutable, card.def_id == BLUE_EYES, "{}", card.def_id);
                assert!(card.radiant);
                assert_eq!(kinds(&card.granted_keywords).contains(&KeywordKind::Taunt), !immutable, "{}", card.def_id);
                assert_eq!(kinds(&s.stats(id).keywords).contains(&KeywordKind::Taunt), !immutable, "{}", card.def_id);
            }
            // The kept-off grant reports nothing (R5113000).
            assert_eq!(s.count("keywordGranted"), 4);
        }
    }
}
