//! SPEC §8.14 FvH #71 Felinor Reanimator (R5235000, R62, R60, R923, R64, R1, R129, R5257002, §3).
//! At its controller's end of turn (R62): one uniform pick by the match rng (R60), drawn as the effect
//! resolves, of the Unit cards in its graveyard whose tags hold Felinor (`tags_of`, R923; a Felinor Trap is
//! no pick), summoned by instance into the leftmost open unit zone (R64), no Cry (R1); a full row summons
//! nothing and the card stays (R129). Only when the graveyard holds no Felinor Unit does it `summon_random` a
//! non-token Felinor Unit instead, a full row being no reason to (R5257002; the base face since Stinkyscape++
//! Balance Changes V, R7867005). Radiant: both are made Radiant. Kept for replays (R767000):
//! `script_before_balance_v`, whose base face had no fallback.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-071";

/// Unit cards in `player`'s graveyard whose tags hold Felinor, oldest first (§3).
fn felinor_units_in_graveyard(state: &GameState, player: PlayerId) -> Vec<String> {
    zone_cards(state, player, OffFieldZone::Graveyard)
        .iter()
        .filter(|card| {
            def_of(Some(state), &card.def_id).type_ == CardType::Unit
                && tags_of(state, card).contains(&Tag::Felinor)
        })
        .map(|card| card.id.clone())
        .collect()
}

/// `fallback`: whether an empty graveyard summons a random Felinor Unit (the base face's since R7867005).
fn reanimator(radiant: bool, fallback: bool) -> Script {
    Script {
        end_of_turn: Some(hook(move |ctx| {
            if fallback && felinor_units_in_graveyard(&*ctx.state, ctx.controller).is_empty() {
                return vec![summon_random(json_as(json!({
                    "query": { "type": "Unit", "tags": ["Felinor"] },
                    "radiant": radiant,
                })))];
            }
            vec![for_each_card(ForEachCardArgs {
                cards: Arc::new(|ctx: &mut EffectContext<'_>| -> Vec<String> {
                    let pool = felinor_units_in_graveyard(&*ctx.state, ctx.controller);
                    ctx.sink.rng.pick(&pool).cloned().into_iter().collect()
                }),
                each: Arc::new(move |instance_id: &str| {
                    let mut args = json!({ "instance": { "of": "instance", "instanceId": instance_id } });
                    if radiant {
                        args["radiant"] = json!(true);
                    }
                    summon(json_as(args))
                }),
            })]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: reanimator(false, true),
        radiant: reanimator(true, true),
    }
}

/// R767000: before Stinkyscape++ Balance Changes V, the base face summoned nothing from an empty graveyard.
pub fn script_before_balance_v() -> CardScripts {
    CardScripts {
        base: reanimator(false, false),
        radiant: reanimator(true, true),
    }
}

// FvH #71 Felinor Reanimator — SPEC §8.14 row 71.
#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const MROW: &str = "core-086"; // "Miss" Mrow: a Felinor Unit
    const DUPLICATING: &str = "core-012"; // Duplicating Felinors: its Cry would copy it
    const HUMAN: &str = "core-008"; // Mr. Vanilla: no Felinor
    const GROOM_SHROOM: &str = "classicplus-002"; // Groom Shroom: a Felinor Trap
    const VANILLA: &str = "stand-in (1) 4/4";

    fn board(radiant: bool, field: &[&str], graveyard: Value) -> Scenario {
        let mut units = vec![json!(card_spec(ID, radiant))];
        units.extend(field.iter().map(|id| json!(id)));
        scenario(json!({
            "p1": { "hand": [FILLER], "field": units, "graveyard": graveyard, "library": crate::filler(4) },
            "p2": { "hand": [FILLER], "field": [VANILLA], "library": crate::filler(4) },
        }))
    }

    fn summoned(s: &Scenario) -> Vec<CardInstance> {
        s.last_events_of(GameEventType::Summoned)
            .into_iter()
            .filter_map(|event| match event {
                GameEvent::Summoned { player: P1, instance_id, .. } => Some(s.card(instance_id.as_str()).clone()),
                _ => None,
            })
            .collect()
    }

    fn graveyard_ids(s: &Scenario) -> Vec<String> {
        s.pile(P1, "graveyard").into_iter().map(|card| card.id).collect()
    }

    /// R923: a graveyard Unit granted the Felinor tag is the pick, Radiant on the Radiant face.
    fn a_granted_felinor_tag_counts(radiant: bool) {
        let mut s = board(radiant, &[], json!([HUMAN]));
        let human = must(s.pile(P1, "graveyard").into_iter().next(), "the graveyard Human").id;
        s.card_mut(&human).granted_tags = Some(vec![Tag::Felinor]);
        s.end_turn();
        let units = nonempty(summoned(&s), "the Unit it summoned");
        assert_eq!(ids(&units), [human], "radiant {radiant}");
        assert_eq!(units[0].radiant, radiant);
    }

    #[test]
    fn r923_a_unit_granted_the_felinor_tag_counts() {
        a_granted_felinor_tag_counts(false);
        a_granted_felinor_tag_counts(true);
    }

    mod base {
        use super::*;

        #[test]
        fn r62_at_its_end_of_turn_it_summons_one_felinor_unit_from_your_graveyard() {
            let mut s = board(false, &[], json!([HUMAN, MROW, GROOM_SHROOM, DUPLICATING]));
            let before = graveyard_ids(&s);
            s.end_turn();
            let units = nonempty(summoned(&s), "the Felinor it summoned");
            assert_eq!(units.len(), 1);
            for unit in &units {
                assert!(before.contains(&unit.id), "it came from the graveyard");
                assert!([MROW, DUPLICATING].contains(&unit.def_id.as_str()), "{} is a Felinor Unit", unit.def_id);
                assert!(!unit.radiant);
            }
            assert_eq!(active_units_of(s.state(), P1).len(), 2, "its Cry did not run: no copy");
            s.end_turn();
            assert!(summoned(&s).is_empty());
        }

        #[test]
        fn r60_the_pick_is_random() {
            let mut seen: Vec<String> = Vec::new();
            for seed in 0..16 {
                let mut s = scenario(json!({
                    "seed": format!("reanimator-{seed}"),
                    "p1": { "hand": [FILLER], "field": [ID], "graveyard": [MROW, DUPLICATING], "library": crate::filler(4) },
                    "p2": { "hand": [FILLER], "field": [VANILLA], "library": crate::filler(4) },
                }));
                s.end_turn();
                for unit in summoned(&s) {
                    if !seen.contains(&unit.def_id) {
                        seen.push(unit.def_id);
                    }
                }
            }
            assert_eq!(seen.len(), 2, "both Felinors come up: {seen:?}");
        }

        #[test]
        fn r7867005_with_no_felinor_unit_there_it_summons_a_random_felinor_unit() {
            let mut s = board(false, &[], json!([HUMAN, GROOM_SHROOM]));
            s.end_turn();
            let units = nonempty(summoned(&s), "the Felinor it summoned");
            assert_eq!(units.len(), 1);
            for unit in &units {
                let def = def_of(Some(s.state()), &unit.def_id);
                assert_eq!(def.type_, CardType::Unit);
                assert!(def.tags.contains(&Tag::Felinor), "{} is a Felinor", def.id);
                assert!(!def.token, "{} is no token", def.id);
                assert!(!unit.radiant, "the base face's is not Radiant");
            }
            assert_eq!(s.pile(P1, "graveyard").len(), 2, "the graveyard is untouched");
        }

        #[test]
        fn r7867005_a_full_row_is_no_reason_for_the_fallback() {
            let mut s = board(false, &[VANILLA, VANILLA, VANILLA, VANILLA], json!([HUMAN]));
            s.end_turn();
            assert!(summoned(&s).is_empty(), "no zone, and nothing replaces it");
        }

        #[test]
        fn r767000_kept_before_balance_v_no_felinor_unit_in_the_graveyard_summons_nothing() {
            crate::under_kept(ID, super::super::script_before_balance_v(), || {
                let mut s = board(false, &[], json!([HUMAN, GROOM_SHROOM]));
                s.end_turn();
                assert!(summoned(&s).is_empty());
            });
        }

        #[test]
        fn a_full_row_summons_nothing_and_the_felinor_stays() {
            let mut s = board(false, &[VANILLA, VANILLA, VANILLA, VANILLA], json!([MROW]));
            s.end_turn();
            assert!(summoned(&s).is_empty());
            assert!(s.pile(P1, "graveyard").iter().any(|card| card.def_id == MROW));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn it_summons_a_felinor_unit_from_your_graveyard_and_makes_it_radiant() {
            let mut s = board(true, &[], json!([HUMAN, MROW]));
            let before = graveyard_ids(&s);
            s.end_turn();
            let units = nonempty(summoned(&s), "the Felinor it summoned");
            assert_eq!(units.len(), 1);
            for unit in &units {
                assert!(before.contains(&unit.id), "it came from the graveyard");
                assert_eq!(unit.def_id, MROW);
                assert!(unit.radiant, "made Radiant");
            }
        }

        #[test]
        fn r5257002_with_no_felinor_unit_there_it_summons_a_random_radiant_felinor_unit() {
            let mut s = board(true, &[], json!([HUMAN, GROOM_SHROOM]));
            s.end_turn();
            let units = nonempty(summoned(&s), "the Felinor it summoned");
            assert_eq!(units.len(), 1);
            for unit in &units {
                let def = def_of(Some(s.state()), &unit.def_id);
                assert_eq!(def.type_, CardType::Unit);
                assert!(def.tags.contains(&Tag::Felinor), "{} is a Felinor", def.id);
                assert!(!def.token, "{} is no token", def.id);
                assert!(unit.radiant);
            }
            assert_eq!(s.pile(P1, "graveyard").len(), 2, "the graveyard is untouched");
        }

        #[test]
        fn r5257002_a_full_row_is_no_reason_for_the_fallback() {
            let mut s = board(true, &[VANILLA, VANILLA, VANILLA, VANILLA], json!([MROW]));
            s.end_turn();
            assert!(summoned(&s).is_empty(), "the Felinor finds no zone and nothing replaces it");
            assert!(s.pile(P1, "graveyard").iter().any(|card| card.def_id == MROW));
        }
    }
}
