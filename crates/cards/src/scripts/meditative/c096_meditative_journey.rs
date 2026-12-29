//! M #96 Meditative Journey (SPEC §8.8 row 96; §6.3, §10.8; R11, R80, R113, R221, R311, R386, R1246,
//! R1247, R9994002, R767000).
//! A `pick` prompt of up to `cards` cards of your hand, the chooser's alone (`choose_pick`, §10.8;
//! `cards` tunes, so a resolution prompt, R386). Its step exiles each picked card in hand order (R221;
//! a unit-token card ceases to exist, R11), then shuffles one Journey Complete (M #96.1) into your deck,
//! Radiant on the Radiant face (R1247), its `memory.journey` the picked ids in order (R1246). It
//! then draws `draw` after the step (R113), or at once with an empty hand; `script_before_9994` draws on the
//! Radiant face alone (R9994002, R767000).

use jackioh_engine::effects::choose_pick;
use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-096";

/// M #96.1, which reads the same key (R1246).
const JOURNEY_COMPLETE: &str = "meditative-096-1";
const JOURNEY_KEY: &str = "journey";
const STEP: &str = "journey";

fn journey(radiant: bool, draws: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let mut effects = vec![choose_pick(json_as(json!({
                "step": STEP,
                "from": [{ "zone": "hand" }],
                "max": param(&*ctx, "cards"),
                "prompt": "Choose cards in your hand to go on a journey",
            })))];
            if draws {
                effects.push(draw(json_as(json!({ "count": param(&*ctx, "draw") }))));
            }
            effects
        })),
        resume: IndexMap::from([(
            STEP,
            hook(move |ctx| {
                let picked: Vec<String> = ctx
                    .targets
                    .iter()
                    .filter_map(|selection| match selection {
                        Selection::Instance { instance_id } => Some(instance_id.clone()),
                        _ => None,
                    })
                    .collect();
                if picked.is_empty() {
                    return Vec::new();
                }
                let mut effects: Vec<Effect> = picked
                    .iter()
                    .map(|id| {
                        exile(json_as(
                            json!({ "target": { "of": "instance", "instanceId": id } }),
                        ))
                    })
                    .collect();
                effects.push(shuffle_into(json_as(json!({
                    "defId": JOURNEY_COMPLETE,
                    "count": 1,
                    "radiant": radiant,
                    "memory": { JOURNEY_KEY: picked },
                }))));
                effects
            }),
        )]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: journey(false, true),
        radiant: journey(true, true),
    }
}

/// R767000: until issue #9994 the base face drew nothing.
pub fn script_before_9994() -> CardScripts {
    CardScripts {
        base: journey(false, false),
        radiant: journey(true, true),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, JOURNEY_COMPLETE, JOURNEY_KEY, script_before_9994};
    use crate::testing::*;

    const POINTMASTER: &str = "core-020";
    const SEVEN: &str = "core-025";
    const BIG_FELINOR: &str = "core-043";

    /// p1 holding the Journey on the given face, then `hand`, over `library`; 30 mana and a spare card
    /// each, so no turn ends by itself.
    fn holding(seed: &str, radiant: bool, hand: &[&str], library: Value) -> Scenario {
        let mut cards = vec![json!(card_spec(ID, radiant))];
        cards.extend(hand.iter().map(|def| json!(def)));
        crate::scenario(json!({
            "seed": seed,
            "p1": { "hand": cards, "library": library, "mana": 30 },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
        }))
    }

    fn open(s: &Scenario) -> &PendingChoice {
        s.state()
            .pending
            .as_ref()
            .unwrap_or_else(|| panic!("expected an open prompt"))
    }

    fn id_of(s: &Scenario, def: &str) -> String {
        s.hand(P1)
            .into_iter()
            .find(|card| card.def_id == def)
            .unwrap_or_else(|| panic!("no {def} in p1's hand"))
            .id
    }

    /// The Radiant face drew 1 until #9994.
    fn one_draw(def: &mut CardDef) {
        for param in def.params.iter_mut().flatten().filter(|param| param.key == "draw") {
            param.radiant = 1;
        }
    }

    fn completes(s: &Scenario) -> Vec<CardInstance> {
        s.pile(P1, "library")
            .into_iter()
            .filter(|card| card.def_id == JOURNEY_COMPLETE)
            .collect()
    }

    fn shuffled_in(s: &Scenario) -> usize {
        s.events()
            .iter()
            .filter(|event| event.event_type() == GameEventType::ShuffledIn)
            .count()
    }

    mod m96_meditative_journey {
        use super::*;

        #[test]
        fn r9994002_it_then_draws_1_or_3_from_the_radiant_face_with_a_card_picked_or_none() {
            for (radiant, drawn) in [(false, 1), (true, 3)] {
                for picks in [0, 1] {
                    // One Journey Complete among 6 cards: a seed whose draws miss it, since it casts as it is drawn.
                    let play = |seed: &str| {
                        let mut s = holding(seed, radiant, &[POINTMASTER, FILLER], json!([FILLER, FILLER, FILLER, FILLER, FILLER]));
                        let picked: Vec<String> = [id_of(&s, POINTMASTER)].into_iter().take(picks).collect();
                        s.play(ID, json!({}));
                        s.answer(json!(picked));
                        s
                    };
                    let seed = seed_where("journey-draws", |seed| completes(&play(seed)).len() == picks);
                    let s = play(&seed);
                    assert_eq!(s.hand(P1).len(), 2 - picks + drawn, "radiant {radiant}, {picks} picked");
                    assert_eq!(s.pile(P1, "library").len(), 5 + picks - drawn, "radiant {radiant}, {picks} picked");
                }
            }
        }

        mod base {
            use super::*;

            #[test]
            fn r1246_picked_cards_are_exiled_and_one_journey_complete_remembers_them_in_order() {
                crate::under_kept(ID, script_before_9994(), || {
                    let mut s = holding(
                        "journey-order",
                        false,
                        &[POINTMASTER, MENACE, SEVEN, FILLER],
                        json!([FILLER, FILLER, FILLER]),
                    );
                    let pointmaster = id_of(&s, POINTMASTER);
                    let seven = id_of(&s, SEVEN);
                    s.play(ID, json!({}));
                    let pending = open(&s);
                    assert_eq!(pending.player_id, P1);
                    assert_eq!(js(&pending.kind), json!("pick"));
                    // R221: picks are taken in the prompt's (hand) order, whatever order the answer lists:
                    // Pointmaster, then the 7/7.
                    s.answer(json!([seven, pointmaster]));

                    assert_eq!(ids(&s.pile(P1, "exile")), vec![pointmaster.clone(), seven.clone()]);
                    let library = s.pile(P1, "library");
                    assert_eq!(library.len(), 4);
                    let completes = completes(&s);
                    assert_eq!(completes.len(), 1);
                    assert!(!completes[0].radiant);
                    assert_eq!(
                        completes[0].memory.get(JOURNEY_KEY),
                        Some(&json!([pointmaster, seven]))
                    );
                    assert_eq!(
                        def_ids(&s.hand(P1)),
                        vec![MENACE, FILLER]
                    );
                    s.expect_in_zone(ID, "graveyard");

                    // R311: the shuffle-in is open, so p1's list names it, marked Created (R943).
                    assert_eq!(
                        js(&s.view(P1).you.own_library),
                        json!({
                            "cards": [
                                { "defId": JOURNEY_COMPLETE, "radiant": false, "created": true, "count": 1 },
                                { "defId": FILLER, "radiant": false, "count": 3 },
                            ],
                            "unknown": 0,
                        })
                    );
                    let theirs = s.view(P2);
                    assert_eq!(
                        theirs
                            .opponent
                            .exile
                            .iter()
                            .map(|card| card.instance_id.clone())
                            .collect::<Vec<_>>(),
                        vec![pointmaster, seven]
                    );
                    assert_eq!(theirs.opponent.library_count, 4);
                    assert!(theirs.events.iter().any(|event| matches!(
                        event,
                        GameEvent::ShuffledIn { player, .. } if *player == P1
                    )));
                });
            }

            #[test]
            fn r1246_picking_none_shuffles_nothing() {
                crate::under_kept(ID, script_before_9994(), || {
                    let mut s = holding(
                        "journey-none",
                        false,
                        &[POINTMASTER, MENACE, FILLER],
                        json!([FILLER, FILLER]),
                    );
                    let library = ids(&s.pile(P1, "library"));
                    s.play(ID, json!({}));
                    assert_eq!(js(&open(&s).kind), json!("pick"));
                    s.answer(json!([]));

                    assert_no_prompt(&s);
                    assert!(s.pile(P1, "exile").is_empty());
                    assert_eq!(ids(&s.pile(P1, "library")), library);
                    assert_eq!(shuffled_in(&s), 0);
                    assert_eq!(s.hand(P1).len(), 3);
                    s.expect_in_zone(ID, "graveyard");
                });
            }

            #[test]
            fn r1246_offers_at_most_two() {
                let mut s = holding(
                    "journey-max",
                    false,
                    &[POINTMASTER, MENACE, SEVEN, FILLER],
                    json!([FILLER]),
                );
                let three = json!([id_of(&s, POINTMASTER), id_of(&s, MENACE), id_of(&s, SEVEN)]);
                s.play(ID, json!({}));
                let pending = open(&s);
                assert_eq!((pending.min, pending.max), (0, 2));
                assert_eq!(pending.options.len(), 4);

                s.expect_refused(move |s| s.answer(three));
                assert_eq!(js(&open(&s).kind), json!("pick"));
                assert!(s.pile(P1, "exile").is_empty());
                assert!(completes(&s).is_empty());
            }

            #[test]
            fn r11_a_unit_token_picked_ceases_to_exist() {
                crate::under_kept(ID, script_before_9994(), || {
                    let mut s = holding(
                        "journey-token",
                        false,
                        &[RUSH_TOKEN, MENACE, FILLER],
                        json!([FILLER]),
                    );
                    let token = id_of(&s, RUSH_TOKEN);
                    let menace = id_of(&s, MENACE);
                    s.play(ID, json!({}));
                    s.answer(json!([token, menace]));

                    s.expect_in_zone(token.as_str(), "gone");
                    assert_eq!(ids(&s.pile(P1, "exile")), vec![menace.clone()]);
                    let completes = completes(&s);
                    assert_eq!(completes.len(), 1);
                    assert_eq!(
                        completes[0].memory.get(JOURNEY_KEY),
                        Some(&json!([token, menace]))
                    );
                });
            }

            #[test]
            fn r80_a_full_deck_refuses_it_and_the_cards_stay_in_exile() {
                crate::under_kept(ID, script_before_9994(), || {
                    let full: Vec<&str> = (0..LIBRARY_CAP).map(|_| FILLER).collect();
                    let mut s = holding("journey-full", false, &[POINTMASTER, MENACE, FILLER], json!(full));
                    let pointmaster = id_of(&s, POINTMASTER);
                    let menace = id_of(&s, MENACE);
                    s.play(ID, json!({}));
                    s.answer(json!([pointmaster, menace]));

                    assert_eq!(s.pile(P1, "library").len(), LIBRARY_CAP as usize);
                    assert!(completes(&s).is_empty());
                    assert_eq!(shuffled_in(&s), 0);
                    assert!(s.events().iter().any(|event| matches!(
                        event,
                        GameEvent::LibraryOverflow { player, def_id, outcome: LibraryOverflowOutcome::NotCreated, .. }
                            if *player == P1 && def_id == JOURNEY_COMPLETE
                    )));
                    assert_eq!(ids(&s.pile(P1, "exile")), vec![pointmaster, menace]);
                });
            }

            #[test]
            fn cards_reads_through_param() {
                crate::under_kept(ID, script_before_9994(), || {
                    let mut s = holding(
                        "journey-param",
                        false,
                        &[POINTMASTER, MENACE, SEVEN, HIT_JOB, FILLER],
                        json!([FILLER]),
                    );
                    set_param(s.card_mut(ID), "cards", 3);
                    let picks = vec![id_of(&s, POINTMASTER), id_of(&s, MENACE), id_of(&s, SEVEN)];
                    s.play(ID, json!({}));
                    assert_eq!(open(&s).max, 3);
                    s.answer(json!(picks));

                    assert_eq!(ids(&s.pile(P1, "exile")), picks);
                    let completes = completes(&s);
                    assert_eq!(completes.len(), 1);
                    assert_eq!(completes[0].memory.get(JOURNEY_KEY), Some(&json!(picks)));
                });
            }

            #[test]
            fn r1246_the_memory_survives_a_json_round_trip() {
                crate::under_kept(ID, script_before_9994(), || {
                    let mut s = holding(
                        "journey-json",
                        false,
                        &[POINTMASTER, MENACE, FILLER],
                        json!([FILLER]),
                    );
                    let picks = vec![id_of(&s, POINTMASTER), id_of(&s, MENACE)];
                    s.play(ID, json!({}));
                    s.answer(json!(picks));

                    let revived: GameState =
                        serde_json::from_str(&serde_json::to_string(s.state()).expect("the state serializes"))
                            .expect("the state parses back");
                    assert_eq!(&revived, s.state());
                    assert_eq!(hash_state(&revived), hash_state(s.state()));
                    let remembered: Vec<&Value> = revived.players[P1]
                        .library
                        .iter()
                        .filter_map(|card| card.memory.get(JOURNEY_KEY))
                        .collect();
                    assert_eq!(remembered, vec![&json!(picks)]);
                });
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn r1247_up_to_four_then_a_radiant_journey_complete_then_draw_one() {
                crate::under_kept_as(ID, script_before_9994(), one_draw, || {
                    let picked = [POINTMASTER, MENACE, HIT_JOB, SEVEN];
                    let mut hand = picked.to_vec();
                    hand.push(BIG_FELINOR);
                    hand.push(FILLER);
                    let mut s = holding("journey-radiant", true, &hand, json!([]));
                    let picks: Vec<String> = picked.iter().map(|def| id_of(&s, def)).collect();
                    s.play(ID, json!({}));
                    let pending = open(&s);
                    assert_eq!((pending.min, pending.max), (0, 4));
                    assert_eq!(pending.options.len(), 6);
                    s.answer(json!(picks));

                    // The deck held only the Radiant Journey Complete, so the draw after the step (R113)
                    // drew and cast it: every pick came back Radiant, a (1) cheaper.
                    s.expect_events(json!(["exiled", "shuffledIn", "drawn", "addedToHand"]));
                    assert!(s.events().iter().any(|event| matches!(
                        event,
                        GameEvent::Drawn { player, def_id, .. } if *player == P1 && def_id == JOURNEY_COMPLETE
                    )));
                    assert!(s.pile(P1, "library").is_empty());
                    assert!(s.pile(P1, "exile").is_empty());
                    let complete = s
                        .pile(P1, "graveyard")
                        .into_iter()
                        .find(|card| card.def_id == JOURNEY_COMPLETE)
                        .unwrap_or_else(|| panic!("the Journey Complete, cast, in the graveyard"));
                    assert!(complete.radiant);
                    // §2.4: a cast-on-draw card's draw repeats, here onto the empty deck.
                    assert_eq!(s.state().players[P1].fatigue_count, 1);

                    for (def, id) in picked.iter().zip(&picks) {
                        s.expect_in_zone(id.as_str(), "hand");
                        let card = s.card(id.as_str());
                        assert!(card.radiant, "{def}");
                        let printed = match crate::card_def(def).cost {
                            CardCost::Fixed(cost) => cost,
                            other => panic!("{def} costs {other:?}"),
                        };
                        assert_eq!(
                            effective_cost(s.state(), card, Default::default()),
                            printed - 1,
                            "{def}"
                        );
                    }
                    assert_eq!(s.hand(P1).len(), 6);
                });
            }

            #[test]
            fn r1247_draws_even_when_none_is_picked() {
                crate::under_kept(ID, script_before_9994(), || {
                    let mut s = holding(
                        "journey-radiant-none",
                        true,
                        &[POINTMASTER, FILLER],
                        json!([MENACE]),
                    );
                    let menace = s.card(MENACE).id.clone();
                    s.play(ID, json!({}));
                    assert_eq!(js(&open(&s).kind), json!("pick"));
                    // The draw waits behind the pick's step (R113): nothing is drawn while the prompt is open.
                    assert_eq!(s.pile(P1, "library").len(), 1);
                    s.answer(json!([]));

                    assert_eq!(shuffled_in(&s), 0);
                    assert!(s.pile(P1, "exile").is_empty());
                    assert!(s.pile(P1, "library").is_empty());
                    s.expect_in_zone(menace.as_str(), "hand");
                    assert_eq!(s.hand(P1).len(), 3);
                });
            }
        }
    }
}
