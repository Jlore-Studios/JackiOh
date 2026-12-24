//! SPEC §8.14 FvH #131 Plagiarized: Pattern Recognition (R2195003, R4577000, R4592000, R4592004, R5235001).
//! A copy of IA #184 as of the set's founding (FV4), not a re-export; no change.

use jackioh_engine::effects::{
    ChoosePickArgs, ExileArgs, PileSpec, PileZone, add_to_hand, choose_pick, exile,
};
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-131";

/// FV4: `Plagiarized: <IA name>`, which its prompts lead with.
const NAME: &str = "Plagiarized: Pattern Recognition";

const STEP_COPY: &str = "pattern-copy";
const STEP_EXILE: &str = "pattern-exile";
const STEP_RADIANT: &str = "pattern-radiant";

/// How many of the deck's top cards it looks at.
const LOOK: i32 = 3;

fn pattern_recognition(radiant: bool) -> Script {
    if !radiant {
        let mut resume = IndexMap::new();
        resume.insert(
            STEP_COPY,
            hook(|ctx| {
                let look = param_or(&*ctx, "look", LOOK);
                let Some(Selection::Instance { instance_id }) = ctx.targets.first() else {
                    return vec![];
                };
                vec![
                    add_to_hand(json_as(json!({ "copyOf": instance_id }))),
                    choose_pick(ChoosePickArgs {
                        step: STEP_EXILE.to_string(),
                        from: vec![PileSpec {
                            zone: PileZone::Library,
                            player: Some(PlayerSpec::Enemy),
                            top: Some(look),
                        }],
                        except: Some(vec![instance_id.clone()]),
                        min: Some(1),
                        max: 1,
                        prompt: Some(format!("{NAME}: exile another")),
                        ..Default::default()
                    }),
                ]
            }),
        );
        resume.insert(
            STEP_EXILE,
            hook(|ctx| {
                let Some(Selection::Instance { instance_id }) = ctx.targets.first() else {
                    return vec![];
                };
                vec![exile(ExileArgs {
                    target: TargetSpec::Instance {
                        instance_id: instance_id.clone(),
                    },
                })]
            }),
        );
        Script {
            cry: Some(hook(|ctx| {
                let look = param_or(&*ctx, "look", LOOK);
                vec![choose_pick(ChoosePickArgs {
                    step: STEP_COPY.to_string(),
                    from: vec![PileSpec {
                        zone: PileZone::Library,
                        player: Some(PlayerSpec::Enemy),
                        top: Some(look),
                    }],
                    min: Some(1),
                    max: 1,
                    prompt: Some(format!("{NAME}: add a copy to your hand")),
                    ..Default::default()
                })]
            })),
            resume,
            ..Script::default()
        }
    } else {
        let mut resume = IndexMap::new();
        resume.insert(
            STEP_RADIANT,
            hook(|ctx| {
                let opp = opponent_of(ctx.controller);
                let picked_ids: Vec<String> = ctx
                    .targets
                    .iter()
                    .filter_map(|t| match t {
                        Selection::Instance { instance_id } => Some(instance_id.clone()),
                        _ => None,
                    })
                    .collect();

                let mut effects = Vec::new();
                for id in &picked_ids {
                    effects.push(add_to_hand(json_as(json!({ "copyOf": id }))));
                }

                // The first card left of those it looked at, unprompted: with 3, the one it did not copy.
                let top3: Vec<String> = zone_cards(&*ctx.state, opp, OffFieldZone::Library)
                    .iter()
                    .take(param_or(&*ctx, "look", LOOK).max(0) as usize)
                    .map(|c| c.id.clone())
                    .collect();
                if let Some(leftover) = top3.into_iter().find(|id| !picked_ids.contains(id)) {
                    effects.push(exile(ExileArgs {
                        target: TargetSpec::Instance {
                            instance_id: leftover,
                        },
                    }));
                }

                effects
            }),
        );
        Script {
            cry: Some(hook(|ctx| {
                let look = param_or(&*ctx, "look", LOOK);
                vec![choose_pick(ChoosePickArgs {
                    step: STEP_RADIANT.to_string(),
                    from: vec![PileSpec {
                        zone: PileZone::Library,
                        player: Some(PlayerSpec::Enemy),
                        top: Some(look),
                    }],
                    min: Some(2),
                    max: 2,
                    prompt: Some(format!("{NAME}: add copies of two to your hand")),
                    ..Default::default()
                })]
            })),
            resume,
            ..Script::default()
        }
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: pattern_recognition(false),
        radiant: pattern_recognition(true),
    }
}

// FvH #131 — SPEC §8.14 row 131; IA #184's tests (SPEC §8.13 row 184), on this card.
#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const CARD_A: &str = "core-001";
    const CARD_B: &str = "core-008";
    const CARD_C: &str = "core-010";

    fn board(radiant: bool, opp_library: Value) -> Scenario {
        scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "mana": 10 },
            "p2": { "hand": [FILLER], "library": opp_library },
        }))
    }

    fn first_option(s: &Scenario) -> String {
        let pending = must(s.state().pending.clone(), "pending prompt");
        match &pending.options[0].selection {
            Selection::Instance { instance_id } => instance_id.clone(),
            _ => panic!("expected instance selection"),
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r4592004_copies_one_and_exiles_another() {
            let mut s = board(false, json!([CARD_A, CARD_B, CARD_C]));
            s.play(ID, json!({}));
            assert!(s.state().pending.is_some());
            let pick1 = first_option(&s); // pick CARD_A
            s.answer(json!(pick1));

            assert!(s.state().pending.is_some());
            let options: Vec<String> = s.state().pending.as_ref().unwrap().options.iter().map(|o| match &o.selection {
                Selection::Instance { instance_id } => instance_id.clone(),
                _ => panic!(),
            }).collect();
            assert!(!options.contains(&pick1), "the first pick cannot be exiled (R4592004)");
            s.answer(json!(options[0]));

            assert_eq!(s.hand(P1).len(), 2); // filler + copy
            assert_eq!(s.state().players[P2].exile.len(), 1);
            assert_eq!(s.state().players[P2].library.len(), 2);
        }

        #[test]
        fn with_only_one_card_in_deck_copies_and_exile_fizzles() {
            let mut s = board(false, json!([CARD_A]));
            s.play(ID, json!({}));
            assert!(s.state().pending.is_some());
            let pick1 = first_option(&s);
            s.answer(json!(pick1));
            assert_no_prompt(&s);
            assert_eq!(s.hand(P1).len(), 2);
            assert_eq!(s.state().players[P2].exile.len(), 0);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4592004_copies_two_and_exiles_the_third() {
            let mut s = board(true, json!([CARD_A, CARD_B, CARD_C]));
            s.play(ID, json!({}));
            assert!(s.state().pending.is_some());
            let options: Vec<String> = s.state().pending.as_ref().unwrap().options.iter().map(|o| match &o.selection {
                Selection::Instance { instance_id } => instance_id.clone(),
                _ => panic!(),
            }).collect();
            s.answer(json!([options[0].clone(), options[1].clone()]));
            assert_no_prompt(&s);
            assert_eq!(s.hand(P1).len(), 3); // filler + 2 copies
            assert_eq!(s.state().players[P2].exile.len(), 1);
            assert_eq!(s.state().players[P2].library.len(), 2);
        }
    }
}
