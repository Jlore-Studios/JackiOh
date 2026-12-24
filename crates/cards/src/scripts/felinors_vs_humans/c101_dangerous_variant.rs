//! SPEC §8.14 FvH #101 Dangerous Variant (R5235000, R62, R60, R65, R659, R1, R23, R129, R9131013,
//! R767000).
//! At the start of its controller's turn, on the field (R62): a Discover (§6.3, R9131013) and a `transform` of
//! itself into the Unit picked, `script_before_9131`'s `transform_random` into a random one; a non-token Unit of the shipped sets printed at (4) (R60, R65), Radiant face for the
//! Radiant Variant. The new body is a new arrival, summoning sick (R659), no Cry (R1). Immutable refuses it
//! (R23), and an empty pool changes nothing (R129). The (4) is the pool's price, no tuned number.

use jackioh_engine::effects::{chosen_options, discover_from_catalog, transform, transform_random};
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-101";

/// The printed cost of the Unit it becomes: the pool's filter.
const NEW_COST: i32 = 4;

/// The resume step the Discover's answer re-enters (§10.6).
const CHOSEN: &str = "chosen";

fn variant(radiant: bool) -> Script {
    let prompt = if radiant {
        "Discover a Radiant (4) Cost Unit to Transform this into"
    } else {
        "Discover a (4) Cost Unit to Transform this into"
    };
    Script {
        start_of_turn: Some(hook(move |_ctx| {
            vec![discover_from_catalog(json_as(json!({
                "step": CHOSEN,
                "query": { "type": "Unit", "cost": NEW_COST },
                "prompt": prompt,
            })))]
        })),
        resume: IndexMap::from([(
            CHOSEN,
            hook(move |ctx| {
                chosen_options(ctx)
                    .into_iter()
                    .next()
                    .map(|def_id| {
                        transform(json_as(json!({
                            "target": { "of": "self" },
                            "defId": def_id,
                            "radiant": radiant,
                        })))
                    })
                    .into_iter()
                    .collect()
            }),
        )]),
        ..Script::default()
    }
}

fn random_variant(radiant: bool) -> Script {
    Script {
        start_of_turn: Some(hook(move |_ctx| {
            vec![transform_random(json_as(json!({
                "target": { "of": "self" },
                "query": { "type": "Unit", "cost": NEW_COST },
                "radiant": radiant,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: variant(false),
        radiant: variant(true),
    }
}

/// R767000: before #9131, a random Unit.
pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: random_variant(false),
        radiant: random_variant(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    fn board(radiant: bool, seed: &str) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": {
                "field": [{ "def": ID, "lane": 1, "radiant": radiant }],
                "hand": [FILLER],
                "library": filler(4),
            },
            "p2": idle(),
        }))
    }

    /// Its controller's next start of turn: the Units offered, and the one of them picked.
    fn discover(s: &mut Scenario, at: usize) -> (Vec<String>, String) {
        s.end_turn();
        assert_eq!(s.unit_at(P1, 1).def_id, ID, "the opponent's start of turn leaves it be");
        s.end_turn();
        let offered = s.prompt_modes();
        assert_eq!(offered.len(), 3, "{offered:?}");
        assert_eq!(s.unit_at(P1, 1).def_id, ID, "itself until the pick");
        let picked = offered[at].clone();
        s.answer(pick::mode(&picked));
        (offered, picked)
    }

    /// Over a few seeds, the Variant offers three different (4) Units and becomes the one picked.
    fn becomes_the_4_cost_unit_picked(radiant: bool) {
        for seed in 0..6 {
            let seed = format!("dangerous-variant-{radiant}-{seed}");
            let mut s = board(radiant, &seed);
            let (offered, picked) = discover(&mut s, 1);
            assert_eq!(offered.iter().collect::<IndexSet<_>>().len(), 3, "{seed}: {offered:?}");
            for id in &offered {
                assert_eq!(query_cost(def_of(Some(s.state()), id)), NEW_COST, "{id}");
            }
            assert_eq!(s.unit_at(P1, 1).def_id, picked, "{seed}");
            let ours = s.unit_at(P1, 1);
            assert_ne!(ours.def_id, ID, "{seed}: it transformed at the start of its controller's turn");
            let def = def_of(Some(s.state()), &ours.def_id);
            assert_eq!(def.type_, CardType::Unit, "{}", def.id);
            assert_eq!(query_cost(def), NEW_COST, "{}", def.id);
            assert!(!def.is_token(), "{}", def.id);
            assert_eq!(ours.radiant, radiant, "{}", def.id);
        }
    }

    /// R659: the body it becomes at the start of its controller's turn is a new arrival, summoning sick that
    /// turn, though the Variant had stood a whole turn.
    fn the_new_body_is_summoning_sick(radiant: bool) {
        let mut s = board(radiant, &format!("dangerous-variant-sick-{radiant}"));
        s.end_turn();
        let variant = s.unit_at(P1, 1);
        s.end_turn();
        let picked = s.prompt_modes()[0].clone();
        s.answer(pick::mode(&picked));
        let ours = s.unit_at(P1, 1);
        assert_ne!(ours.id, variant.id, "a new instance");
        assert_eq!(ours.summoned_turn, Some(s.state().turn), "it entered this turn");
        assert!(is_sick(s.state(), &ours), "{} is summoning sick", ours.def_id);
    }

    mod base {
        use super::*;

        #[test]
        fn declares_no_tuned_numbers() {
            assert!(crate::card_def(ID).params.is_none());
        }

        #[test]
        fn r9131013_at_the_start_of_your_turn_it_transforms_into_the_4_cost_unit_discovered() {
            becomes_the_4_cost_unit_picked(false);
        }

        #[test]
        fn r767000_the_kept_script_takes_a_random_4_cost_unit_and_asks_nothing() {
            crate::under_kept(ID, script_before_9131(), || {
                for radiant in [false, true] {
                    let mut s = board(radiant, "dangerous-variant-kept");
                    s.end_turn().end_turn();
                    assert!(s.state().pending.is_none(), "no choice");
                    let ours = s.unit_at(P1, 1);
                    assert_ne!(ours.def_id, ID);
                    assert_eq!(query_cost(def_of(Some(s.state()), &ours.def_id)), NEW_COST, "{}", ours.def_id);
                    assert_eq!(ours.radiant, radiant);
                }
            });
        }

        #[test]
        fn r659_the_unit_it_becomes_is_summoning_sick_that_turn() {
            the_new_body_is_summoning_sick(false);
        }

        #[test]
        fn it_has_no_divine_shield() {
            let s = board(false, "dangerous-variant-shield");
            assert!(!has_keyword(&s.stats(s.unit_at(P1, 1)).keywords, KeywordKind::DivineShield));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r9131013_at_the_start_of_your_turn_it_transforms_into_the_radiant_4_cost_unit_discovered() {
            becomes_the_4_cost_unit_picked(true);
        }

        #[test]
        fn r659_the_radiant_unit_it_becomes_is_summoning_sick_that_turn() {
            the_new_body_is_summoning_sick(true);
        }

        #[test]
        fn it_has_divine_shield_on_the_field() {
            let s = board(true, "dangerous-variant-radiant-shield");
            assert!(has_keyword(&s.stats(s.unit_at(P1, 1)).keywords, KeywordKind::DivineShield));
        }
    }
}
