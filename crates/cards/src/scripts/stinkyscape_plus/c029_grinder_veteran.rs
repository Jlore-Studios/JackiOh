//! SPEC §8.12 S+ #29 Grinder Veteran (R1420, R3535000; R384, R3548002, §6.2).
//! Activate once a turn: its controller picks a Felinor from their hand (R3553001) via a
//! `chooseFromHand` prompt the `resume` step answers (C #81's shape), discards it, then `add_to_hand`s
//! the declared `summons` Warhero Tokens as fresh cards (C+ #60's shape), which starts the worth
//! (R3548002). Without a Felinor the ability is not offered.

use std::sync::Arc;

use jackioh_engine::effects::{add_to_hand, choose_from_hand, discard};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-029";

const WARHERO: &str = "stinkyscapeplus-t-warhero-token";
const DISCARD: &str = "discard";
/// "Activate once a turn".
const USES: i32 = 1;

/// R3553001: a Felinor is a Felinor-tagged card.
fn felinor(ctx: &EffectContext<'_>, card: &CardInstance) -> bool {
    tags_of(ctx.state, card).contains(&Tag::Felinor)
}

/// The Activate's words; `{summons|…}` reads the declared count (#7368).
fn label(radiant: bool) -> &'static str {
    if radiant {
        "Discard a Felinor: add {summons|Radiant Warhero Token|Radiant Warhero Tokens} to your hand"
    } else {
        "Discard a Felinor: add {summons|Warhero Token|Warhero Tokens} to your hand"
    }
}

/// Before #7368 both read a literal 2, whatever `summons` held.
fn literal_label(radiant: bool) -> &'static str {
    if radiant {
        "Discard a Felinor: add 2 Radiant Warhero Tokens to your hand"
    } else {
        "Discard a Felinor: add 2 Warhero Tokens to your hand"
    }
}

fn veteran(radiant: bool, literal: bool) -> Script {
    let label = if literal { literal_label(radiant) } else { label(radiant) };
    Script {
        activations: vec![ActivationDecl {
            id: "grind".to_string(),
            label: label.to_string(),
            uses: ActivationUses::Count(USES),
            cost: None,
            targets: vec![],
            modes: vec![],
            can_activate: Some(condition_hook(|c| {
                zone_cards(c.state, c.controller, OffFieldZone::Hand)
                    .iter()
                    .any(|card| tags_of(c.state, card).contains(&Tag::Felinor))
            })),
            has: None,
            run: hook(move |ctx| {
                let prompt = if literal {
                    label.to_string()
                } else {
                    let face = if radiant { FaceKind::Radiant } else { FaceKind::Base };
                    let summons = IndexMap::from([("summons".to_string(), param(&*ctx, "summons"))]);
                    fill_text(label, def_of(Some(&*ctx.state), ID), face, Some(&summons))
                };
                vec![choose_from_hand(ChooseFromHandArgs {
                    step: DISCARD.to_string(),
                    count: Some(1),
                    prompt: Some(prompt),
                    where_: Some(Arc::new(felinor) as HandFilter),
                    ..Default::default()
                })]
            }),
        }],
        resume: IndexMap::from([(
            DISCARD,
            hook(move |ctx| {
                let mut effects =
                    vec![discard(json_as(json!({ "target": { "of": "chosen", "index": 0 } })))];
                effects.extend((0..param(&*ctx, "summons")).map(|_| {
                    add_to_hand(json_as(json!({ "defId": WARHERO, "radiant": radiant })))
                }));
                effects
            }),
        )]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: veteran(false, false),
        radiant: veteran(true, false),
    }
}

/// R767000: before #7368 the label and prompt read a literal 2 (the prompt is hashed state).
pub fn script_before_7368() -> CardScripts {
    CardScripts {
        base: veteran(false, true),
        radiant: veteran(true, true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::subsystems::ai_policy::choose_action;
    use crate::testing::*;

    const FELINOR_A: &str = "core-086"; // "Miss" Mrow: a Felinor
    const FELINOR_B: &str = "meditative-030"; // Fickle E-Kitten: a Felinor

    fn veteran_board(radiant: bool, seed: &str, hand: Value) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": { "field": [card_spec(ID, radiant)], "hand": hand, "library": [FILLER] },
            "p2": { "hand": [FILLER], "library": [FILLER] },
        }))
    }

    fn two_felinors_and_filler() -> Value {
        json!([FELINOR_A, FELINOR_B, FILLER])
    }

    fn offered(s: &Scenario) -> Vec<String> {
        let pending = s.state().pending.clone().expect("a hand prompt is open");
        assert_eq!((pending.kind, pending.player_id), (PromptKind::Hand, P1));
        pending
            .options
            .iter()
            .filter_map(|option| match &option.selection {
                Selection::Instance { instance_id } => Some(instance_id.clone()),
                _ => None,
            })
            .collect()
    }

    fn offered_def_ids(s: &Scenario) -> Vec<String> {
        offered(s)
            .iter()
            .map(|id| s.card(id.as_str()).def_id.clone())
            .collect()
    }

    fn activates(s: &Scenario) -> usize {
        let id = s.card(ID).id.clone();
        legal_actions(s.state(), P1)
            .into_iter()
            .filter(|body| {
                matches!(body, ActionBody::Activate { instance_id, .. } if *instance_id == id)
            })
            .count()
    }

    fn activate(s: &mut Scenario) -> &mut Scenario {
        s.activate(ID, json!({ "ability": "grind" }))
    }

    /// The Warhero Tokens in p1's hand, a Warhero Token Tag one of them (R8190005).
    fn warhero_tokens(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1)
            .into_iter()
            .filter(|card| card.def_id == WARHERO || card.def_id == WARHERO_TAG_DEF_ID)
            .collect()
    }

    /// The veteran stands for p1 holding `p1_hand`; p2 holds both Felinors.
    fn enemy_felinors_board(radiant: bool, seed: &str, p1_hand: Value) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": { "field": [card_spec(ID, radiant)], "hand": p1_hand, "library": [FILLER] },
            "p2": { "hand": [FELINOR_A, FELINOR_B, FILLER], "library": [FILLER] },
        }))
    }

    #[test]
    fn r3553001_felinors_in_the_enemy_hand_offer_no_activate() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = enemy_felinors_board(radiant, "s29-enemy-none", json!([FILLER]));
            assert_eq!(activates(&s), 0, "radiant {radiant}: p2's Felinors are not p1's");
            s.expect_refused(activate);
            assert!(s.state().pending.is_none(), "radiant {radiant}");
            assert!(warhero_tokens(&s).is_empty(), "radiant {radiant}");
        }
    }

    #[test]
    fn r3553001_the_prompt_offers_no_felinor_of_the_enemy_hand() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = enemy_felinors_board(radiant, "s29-enemy-offers", json!([FELINOR_A, FILLER]));
            let own = s
                .hand(P1)
                .iter()
                .find(|card| card.def_id == FELINOR_A)
                .expect("p1's Felinor")
                .id
                .clone();
            let enemy: Vec<String> = s
                .hand(P2)
                .into_iter()
                .filter(|card| card.def_id == FELINOR_A || card.def_id == FELINOR_B)
                .map(|card| card.id)
                .collect();
            assert_eq!(enemy.len(), 2);
            activate(&mut s);
            assert_eq!(offered(&s), vec![own], "radiant {radiant}: p1's Felinor alone");
            for id in &enemy {
                s.expect_refused(|s| s.answer(json!(id)));
            }
            for id in &enemy {
                s.expect_in_zone(id, "hand");
            }
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r3553001_the_discard_is_the_chosen_felinor() {
            let mut s = veteran_board(false, "s29-chosen", two_felinors_and_filler());
            let second = s
                .hand(P1)
                .iter()
                .find(|card| card.def_id == FELINOR_B)
                .expect("the second Felinor")
                .id
                .clone();
            assert_eq!(activates(&s), 1);
            activate(&mut s);
            assert_eq!(offered_def_ids(&s), vec![FELINOR_A.to_string(), FELINOR_B.to_string()]);

            s.answer(json!(second));

            assert_no_prompt(&s);
            assert!(
                s.pile(P1, "graveyard").iter().any(|card| card.id == second),
                "the chosen Felinor reached the graveyard"
            );
            assert!(s.hand(P1).iter().any(|card| card.def_id == FELINOR_A), "the other stays");
            assert!(s.hand(P1).iter().any(|card| card.def_id == FILLER), "never an option");
            let tokens = warhero_tokens(&s);
            assert_eq!(tokens.len(), 2);
            assert!(tokens.iter().all(|card| !card.radiant));
        }

        #[test]
        fn the_prompt_offers_only_felinors() {
            let mut s = veteran_board(false, "s29-offers", two_felinors_and_filler());
            activate(&mut s);
            assert_eq!(offered(&s).len(), 2);
            for def_id in offered_def_ids(&s) {
                assert!(
                    crate::card_def(&def_id).tags.contains(&Tag::Felinor),
                    "{def_id} is no Felinor"
                );
            }
        }

        #[test]
        fn no_felinor_no_activate() {
            let mut s = veteran_board(false, "s29-none", json!([FILLER]));
            assert_eq!(activates(&s), 0);
            s.expect_refused(activate);
            assert_no_prompt(&s);
        }

        #[test]
        fn base_adds_two_warhero_tokens_and_starts_the_worth() {
            let mut s = veteran_board(false, "s29-worth", two_felinors_and_filler());
            assert_eq!(s.state().warhero_worth, None);
            activate(&mut s);
            s.answer(json!(offered(&s)[0]));
            assert_eq!(warhero_tokens(&s).len(), 2);
            assert_eq!(s.state().warhero_worth, Some(0), "minting starts the worth (R3548002)");
            s.expect_events(json!(["activated", "discarded", "addedToHand", "addedToHand"]));
        }

        #[test]
        fn the_label_reads_the_printed_count_as_before() {
            crate::register_all();
            for (radiant, face) in [(false, FaceKind::Base), (true, FaceKind::Radiant)] {
                let filled = fill_text(label(radiant), &crate::card_def(ID), face, None);
                assert_eq!(filled, literal_label(radiant));
            }
        }

        #[test]
        fn a_buffed_count_reaches_the_prompt_and_the_tokens() {
            let mut s = veteran_board(false, "s29-buffed", two_felinors_and_filler());
            jackioh_engine::params::step_param(s.card_mut(ID), "summons", 1);
            activate(&mut s);
            let pending = s.state().pending.clone().expect("a hand prompt is open");
            assert_eq!(pending.prompt, "Discard a Felinor: add 3 Warhero Tokens to your hand");
            s.answer(json!(offered(&s)[0]));
            assert_eq!(warhero_tokens(&s).len(), 3);
        }

        #[test]
        fn the_random_policy_answers_with_a_felinor() {
            let mut s = veteran_board(false, "s29-policy", two_felinors_and_filler());
            activate(&mut s);
            let state = s.state().clone();
            let mut rng = Rng::new("s29-policy", 0);
            let body = choose_action(&state, P1, &mut rng).expect("the policy answers");
            assert!(matches!(body, ActionBody::Answer { .. }), "{body:?}");
            let next = reduce(&state, &Action::new(body, P1, "s29-policy-answer".to_string()));
            assert!(next.error.is_none(), "{:?}", next.error);
            assert!(next.state.pending.is_none());
            let discarded: Vec<&CardInstance> = next.state.players.p1
                .graveyard
                .iter()
                .filter(|card| {
                    card.def_id == FELINOR_A || card.def_id == FELINOR_B
                })
                .collect();
            assert_eq!(discarded.len(), 1, "one Felinor discarded");
            assert_eq!(
                next.state.players.p1
                    .hand
                    .iter()
                    .filter(|card| card.def_id == WARHERO)
                    .count(),
                2
            );
        }

        #[test]
        fn a_timeout_answers_with_a_felinor() {
            let mut s = veteran_board(false, "s29-timeout", two_felinors_and_filler());
            activate(&mut s);
            s.act(ActionBody::Timeout, P1, "the controller's clock runs out");
            assert_no_prompt(&s);
            assert_eq!(
                s.pile(P1, "graveyard")
                    .iter()
                    .filter(|card| card.def_id == FELINOR_A || card.def_id == FELINOR_B)
                    .count(),
                1
            );
            assert_eq!(warhero_tokens(&s).len(), 2);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn radiant_adds_two_radiant_tokens() {
            let mut s = veteran_board(true, "s29-radiant", two_felinors_and_filler());
            activate(&mut s);
            s.answer(json!(offered(&s)[0]));
            let tokens = warhero_tokens(&s);
            assert_eq!(tokens.len(), 2);
            assert!(tokens.iter().all(|card| card.radiant), "Radiant Warhero Tokens");
            assert_eq!(s.state().warhero_worth, Some(0));
        }
    }
}
