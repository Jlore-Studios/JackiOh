//! Meditative+ #25 KY's Intuition (SPEC §8.9 row 25, R380, R387, R1183004, R1183005).
//! A code Discover (`discover_from_catalog`'s `offer: code`, R1183005) over 3 different non-token cards of
//! shipped sets (R380), never itself (R387), each offered as its code block alone (compiled in by
//! `crates/cards/build.rs`, R1183004), so the chooser reads no id, name or face until the pick (§10.8,
//! CLAUDE.md rule 7). The picked card goes to the hand Radiant (M #88's shape), a full hand burning it
//! (§2.4); the Radiant face adds it at a `costOverride` of setCost (R824000).
//! R1329000: the Discover's code blocks are always the build's, under a fold of an older version's game too.
//! R386: the Radiant face's set cost reads through `param`.

use jackioh_engine::prelude::*;

pub const ID: &str = "meditativeplus-025";

/// The Discover's answer re-enters here (§10.6).
const PICKED: &str = "picked";

fn intuition(radiant: bool) -> Script {
    Script {
        cry: Some(hook(|_ctx| {
            vec![discover_from_catalog(json_as(json!({
                "step": PICKED,
                "offer": "code",
                "prompt": "Discover a card by its code",
            })))]
        })),
        resume: IndexMap::from([(
            PICKED,
            hook(move |ctx| {
                let Some(picked) = discovered_code_card(ctx) else {
                    return vec![];
                };
                let mut added = json!({ "defId": picked, "radiant": true });
                if radiant {
                    added["costOverride"] = json!(param(ctx, "setCost"));
                }
                vec![add_to_hand(json_as(added))]
            }),
        )]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: intuition(false),
        radiant: intuition(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::effects::{CODE_OFFERS_KEY, CODE_OPTION_PREFIX};
    use crate::testing::*;

    fn holding(seed: &str, radiant: bool, fillers: usize) -> Scenario {
        crate::register_all();
        let mut hand = vec![json!({ "def": ID, "radiant": radiant })];
        hand.extend(vec![json!(FILLER); fillers]);
        scenario(json!({
            "seed": seed,
            "p1": { "hand": hand, "library": [FILLER, FILLER, FILLER] },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER, FILLER] },
        }))
    }

    fn casting(seed: &str, radiant: bool, fillers: usize) -> Scenario {
        let mut s = holding(seed, radiant, fillers);
        s.play(ID, json!({}));
        s
    }

    fn offered(s: &Scenario) -> Vec<String> {
        let pending = s.state().pending.as_ref().expect("the Discover is open");
        pending.resume.data[CODE_OFFERS_KEY]
            .as_array()
            .expect("the places' cards")
            .iter()
            .map(|id| id.as_str().expect("an id").to_string())
            .collect()
    }

    fn added(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1).into_iter().filter(|card| card.def_id != FILLER).collect()
    }

    mod base {
        use super::*;

        /// Costs (2) on both faces: refused with 1 mana, played with 2; the Discover opens as before.
        #[test]
        fn issue_3138_it_costs_2_on_both_faces() {
            for radiant in [false, true] {
                let mut s = holding("kys-intuition-cost", radiant, 1);
                crate::expect_costs(&mut s, ID, 2, json!({}));
                s.state_mut().players.p1.mana.current = 2;
                s.play(ID, json!({}));
                s.expect_mana(P1, 0);
                assert_eq!(offered(&s).len(), 3, "radiant {radiant}: the Discover is open");
            }
        }

        #[test]
        fn r1183005_offers_3_distinct_non_token_cards_each_as_its_code_block() {
            let s = casting("intuition", false, 1);
            let pending = s.state().pending.clone().expect("the Discover is open");
            assert_eq!(pending.kind, PromptKind::Discover);
            let behind = offered(&s);
            assert_eq!(behind.len(), 3);
            for (at, id) in behind.iter().enumerate() {
                let def = crate::card_def(id);
                assert!(!def.token, "{id} is no token");
                assert!(set_ships(def.set), "{id} is of a set that ships (R380)");
                assert_ne!(id, ID, "never itself (R387)");
                assert!(!behind[..at].contains(id), "three different cards");
                assert_eq!(
                    Some(pending.options[at].label.as_str()),
                    code_block_of(id),
                    "the place shows its card's code"
                );
            }
        }

        #[test]
        fn r1183005_the_choosers_view_names_no_card_and_the_opponents_holds_only_a_count() {
            let s = casting("intuition-view", false, 1);
            let behind = offered(&s);
            let mine = js(&view_for(s.state(), P1).pending);
            let options = mine["options"].as_array().expect("the options").clone();
            assert_eq!(options.len(), 3);
            for option in &options {
                assert_eq!(option["code"], json!(true), "drawn as code");
                assert!(option.get("defId").is_none(), "no definition");
            }
            let text = mine.to_string();
            for id in &behind {
                let def = crate::card_def(id);
                assert!(!text.contains(id.as_str()), "no id of {id}");
                assert!(!text.contains(&format!("\"{}\"", def.name)), "no name of {id}");
                assert!(
                    def.base.text.is_empty() || !text.contains(&def.base.text),
                    "no face of {id}"
                );
            }
            let theirs = js(&view_for(s.state(), P2).pending);
            // R2739000: a Discover of catalog cards shows the other seat how many, never which.
            assert_eq!(theirs, json!({ "forYou": false, "pendingFor": "p1", "optionCount": 3 }));
        }

        #[test]
        fn r1183005_the_pick_goes_to_the_hand_radiant() {
            let mut s = casting("intuition-pick", false, 1);
            let behind = offered(&s);
            s.answer(json!("code-2"));
            let hand = added(&s);
            assert_eq!(hand.len(), 1);
            assert_eq!(hand[0].def_id, behind[2]);
            assert!(hand[0].radiant, "Radiant");
            assert_eq!(hand[0].cost_override, None, "at its own price");
        }

        #[test]
        fn a_full_hand_burns_it() {
            let mut s = casting("intuition-burn", false, HAND_CAP as usize);
            let behind = offered(&s);
            s.answer(json!("code-0"));
            assert_eq!(s.hand(P1).len(), HAND_CAP as usize);
            assert!(
                s.state()
                    .players
                    .p1
                    .graveyard
                    .iter()
                    .any(|card| card.def_id == behind[0]),
                "the pick burned"
            );
        }

        #[test]
        fn a_timeout_answers_it() {
            let mut s = casting("intuition-timeout", false, 1);
            assert!(s.state().pending.is_some());
            s.act(ActionBody::Timeout, P1, "p1's clock runs out");
            let picked: Vec<CardInstance> = s
                .state()
                .players
                .p1
                .hand
                .iter()
                .chain(s.state().players.p1.graveyard.iter())
                .filter(|card| card.radiant && card.def_id != ID)
                .cloned()
                .collect();
            assert_eq!(picked.len(), 1, "the timeout picked one, Radiant");
        }

        #[test]
        fn the_random_policy_answers_it_with_one_of_the_places() {
            let s = casting("intuition-policy", false, 1);
            let mut rng = Rng::new("intuition-policy", 0);
            let chosen = subsystems::choose_action(s.state(), P1, &mut rng).expect("an answer");
            let ActionBody::Answer { selection, .. } = chosen else {
                panic!("the policy answers the prompt: {chosen:?}");
            };
            assert!(matches!(
                selection.as_slice(),
                [Selection::Mode { option }] if option.starts_with(CODE_OPTION_PREFIX)
            ));
        }

        // R1329000: the code blocks stay the build's under every fold, since no final hash holds them.
        #[test]
        fn r1329000_a_code_discover_s_labels_never_reach_a_final_hash() {
            let rewritten: Vec<(String, String)> = crate::CODE_BLOCKS
                .iter()
                .map(|(id, code)| ((*id).to_string(), format!("{code}\n// rewritten")))
                .collect();
            let tables: [Vec<(&str, &str)>; 2] = [
                crate::CODE_BLOCKS.to_vec(),
                rewritten
                    .iter()
                    .map(|(id, code)| (id.as_str(), code.as_str()))
                    .collect(),
            ];
            let mut runs = Vec::new();
            for table in tables {
                let cast = || {
                    register_code_blocks(table.clone());
                    casting("r1329000-blocks", false, 1)
                };
                let mut answered = cast();
                let open_hash = hash_state(answered.state());
                let offer = offered(&answered);
                answered.answer(json!("code-0"));
                answered.act(ActionBody::Concede, P2, "p2 concedes after the pick");
                let mut unanswered = cast();
                unanswered.act(ActionBody::Concede, P2, "p2 concedes under the open Discover");
                for s in [&answered, &unanswered] {
                    assert!(s.state().result.is_some(), "the game is over");
                }
                runs.push((
                    offer,
                    open_hash,
                    hash_state(answered.state()),
                    hash_state(unanswered.state()),
                ));
                clear_overrides();
            }
            let [(offer_a, open_a, answered_a, unanswered_a), (offer_b, open_b, answered_b, unanswered_b)] =
                <[_; 2]>::try_from(runs).expect("two runs");
            assert_eq!(offer_a, offer_b, "the same cards are offered");
            assert_ne!(open_a, open_b, "the open prompt shows each table's code");
            assert_eq!(answered_a, answered_b, "answered, then ended");
            assert_eq!(unanswered_a, unanswered_b, "ended with the prompt open");
        }

        #[test]
        fn r824000_its_set_cost_is_tuned_on_the_radiant_face_alone() {
            let def = crate::card_def(ID);
            let set_cost = def
                .params
                .as_ref()
                .and_then(|params| params.iter().find(|param| param.key == "setCost"))
                .expect("setCost is declared");
            assert_eq!(set_cost.tuned_on, Some(ParamTunedOn::Radiant));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn the_radiant_face_adds_it_at_0() {
            let mut s = casting("intuition-radiant", true, 1);
            let behind = offered(&s);
            s.answer(json!("code-1"));
            let hand = added(&s);
            assert_eq!(hand.len(), 1);
            assert_eq!(hand[0].def_id, behind[1]);
            assert!(hand[0].radiant);
            assert_eq!(hand[0].cost_override, Some(0));
        }

        #[test]
        fn r386_the_radiant_faces_set_cost_reads_through_param() {
            let mut s = holding("intuition-param", true, 1);
            step_param(s.card_mut(ID), "setCost", 1);
            s.play(ID, json!({}));
            s.answer(json!("code-0"));
            assert_eq!(added(&s)[0].cost_override, Some(1), "it reads through param()");
        }

        #[test]
        fn radiant_a_full_hand_burns_it() {
            let mut s = casting("intuition-radiant-burn", true, HAND_CAP as usize);
            let behind = offered(&s);
            s.answer(json!("code-0"));
            assert_eq!(s.hand(P1).len(), HAND_CAP as usize);
            assert!(
                s.state()
                    .players
                    .p1
                    .graveyard
                    .iter()
                    .any(|card| card.def_id == behind[0]),
                "the Radiant pick burned"
            );
        }
    }
}
