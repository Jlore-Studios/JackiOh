//! C #37 Last Hurrah (SPEC §8.6 row 37; R457, R458, R62, R97, R7370004).
//! "Draw your deck" is R58's: as many §2.4 draws as the library holds as the effect starts (a
//! cast-on-draw card is cast, one past the hand cap burns, R4, R317, a draw limit stops the rest; an
//! empty library takes no fatigue). No discard (R4154201). The base face then gives `flashback` (R386)
//! different random hand cards lacking Flashback, unspent (R7370004), drawn as the clause is reached (R60, R129), the
//! Radiant face every such card with no draw, each for good (`gain_keyword_for_good`, R4154202): kept
//! in their tuning, so a card played or discarded from hand has it in the graveyard (R215), played
//! from there once (R783012, R783013). An Immutable card is passed over, as it keeps the keyword off
//! (R5226000). The other player learns that cards gained it, never which (R177). Tradable (R1838000)
//! is catalog data the engine reads in hand (`trade.rs`). Kept for replays (R767000):
//! `script_kept_5226`, `script_v0_6_9n`, `script_v0_6_6h` (a delayed discard, §10.1
//! `discardHandAtTurnEnd`, of `discard` random cards, R682, R3134000) and `script_v0_5_11o`.

use jackioh_engine::effects::{discard_hand_at_turn_end, draw};
use jackioh_engine::prelude::*;

pub const ID: &str = "classic-037";

/// The old faces' delayed discard count (R3134000).
const DISCARD: &str = "discard";
const FLASHBACK: &str = "flashback";

/// R58.
fn draw_deck(ctx: &EffectContext<'_>) -> Effect {
    draw(json_as(json!({ "count": zone_count(ctx.state, ctx.controller, OffFieldZone::Library) })))
}

/// R4154202: `is_immutable` counts an Indestructible Unit, which would refuse the gift (R5226000);
/// candidates no more than `count` are all taken with no draw (R129).
fn flashback_picks(c: &mut EffectContext<'_>, count: usize, skip_immutable: bool) -> Vec<String> {
    let candidates: Vec<CardInstance> = zone_cards(&*c.state, c.controller, OffFieldZone::Hand)
        .into_iter()
        .filter(|card| {
            card.flashback_spent != Some(true)
                && !unit_has(&*c.state, card, KeywordKind::Flashback)
                && !(skip_immutable && is_immutable(&*c.state, card))
        })
        .collect();
    if candidates.len() <= count {
        return candidates.into_iter().map(|card| card.id).collect();
    }
    c.sink.rng.shuffle(&candidates).into_iter().take(count).map(|card| card.id).collect()
}

/// R4154202.
#[derive(Clone, Copy)]
enum Grant {
    Nothing,
    Random,
    All,
}

/// R4154201, R4154202, R5226000.
fn last_hurrah(grant: Grant, skip_immutable: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let mut effects = vec![draw_deck(ctx)];
            let count = match grant {
                Grant::Nothing => None,
                Grant::Random => Some(param(&*ctx, FLASHBACK).max(0) as usize),
                // No hand is ever larger, so every card is taken with no draw (R129).
                Grant::All => Some(usize::MAX),
            };
            if let Some(count) = count {
                effects.push(for_each_card(ForEachCardArgs {
                    cards: Arc::new(move |c: &mut EffectContext<'_>| flashback_picks(c, count, skip_immutable)),
                    each: Arc::new(|instance_id: &str| {
                        gain_keyword_for_good(json_as(json!({
                            "keyword": { "kind": "Flashback" },
                            "instanceId": instance_id,
                        })))
                    }),
                }));
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: last_hurrah(Grant::Random, true),
        radiant: last_hurrah(Grant::All, true),
    }
}

/// R767000: replays whose picks fell on Immutable cards too (R5226000).
pub fn script_kept_5226() -> CardScripts {
    CardScripts {
        base: last_hurrah(Grant::Random, false),
        radiant: last_hurrah(Grant::All, false),
    }
}

/// R767000: v0.6.9n's replays: no Flashback on the base face, `flashback` random cards on the Radiant.
pub fn script_v0_6_9n() -> CardScripts {
    CardScripts {
        base: last_hurrah(Grant::Nothing, false),
        radiant: last_hurrah(Grant::Random, false),
    }
}

/// The delayed discard at `turn`'s end (R458); `counted` takes `discard` cards (R3134000), else the hand.
fn last_hurrah_discarding(turn: &'static str, counted: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let delayed = if counted {
                json!({ "turn": turn, "count": param(ctx, DISCARD) })
            } else {
                json!({ "turn": turn })
            };
            vec![draw_deck(ctx), discard_hand_at_turn_end(json_as(delayed))]
        })),
        ..Script::default()
    }
}

/// R767000: v0.5.12 through v0.6.6h's replays.
pub fn script_v0_6_6h() -> CardScripts {
    CardScripts { base: last_hurrah_discarding("this", true), radiant: last_hurrah_discarding("next", true) }
}

/// R767000: v0.5.11s's and earlier replays (two `KEPT_SCRIPTS` rows), discarding the whole hand.
pub fn script_v0_5_11o() -> CardScripts {
    CardScripts { base: last_hurrah_discarding("this", false), radiant: last_hurrah_discarding("next", false) }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{script_kept_5226, script_v0_5_11o, script_v0_6_6h, script_v0_6_9n};
    use crate::testing::*;

    const HURRAH: &str = "classic-037";
    const PALANTIR: &str = "classic-004";
    const RECYCLER: &str = "classic-064";
    const VANILLA: &str = "core-008";
    const TIMMY: &str = "core-011";
    const POINTMASTER: &str = "core-020";
    const ROCK: &str = "core-066"; // The Rock: an Indestructible Unit, so Immutable in hand (R4353000)

    const DECK: [&str; 5] = [VANILLA, TIMMY, MENACE, POINTMASTER, FELINORS];
    /// The base face's declared `flashback`.
    const FLASHBACK: usize = 2;

    fn setup(p1: Value, p2: Value, radiant_face: bool) -> Scenario {
        scenario(json!({
            "p1": merged(json!({ "hand": [{ "def": HURRAH, "radiant": radiant_face }, "core-010"], "library": DECK }), p1),
            "p2": merged(json!({ "hand": [FILLER, FILLER], "library": [FILLER, FILLER, FILLER, FILLER] }), p2),
        }))
    }

    /// Last Hurrah and three cards; once it is played and the deck's five drawn, a hand of 8.
    fn eight_cards(radiant_face: bool) -> Scenario {
        setup(
            json!({ "hand": [{ "def": HURRAH, "radiant": radiant_face }, "core-010", FILLER, FILLER] }),
            json!({}),
            radiant_face,
        )
    }

    /// p1's discards, in order.
    fn discarded(s: &Scenario) -> Vec<String> {
        s.last_events()
            .iter()
            .map(js)
            .filter(|event| event["type"] == "discarded" && event["owner"] == "p1")
            .filter_map(|event| event["instanceId"].as_str().map(str::to_string))
            .collect()
    }

    fn hand_ids(s: &Scenario) -> Vec<String> {
        s.hand(PlayerId::P1).iter().map(|card| card.id.clone()).collect()
    }

    fn grave_ids(s: &Scenario) -> Vec<String> {
        s.pile(PlayerId::P1, "graveyard").iter().map(|card| card.id.clone()).collect()
    }

    fn contains_all(have: &[String], want: &[String]) -> bool {
        want.iter().all(|item| have.contains(item))
    }

    fn index_of(types: &[String], type_: &str) -> i64 {
        types.iter().position(|t| t == type_).map_or(-1, |at| at as i64)
    }

    fn last_index_of(types: &[String], type_: &str) -> i64 {
        types.iter().rposition(|t| t == type_).map_or(-1, |at| at as i64)
    }

    /// R767000: `run` under v0.6.6h's scripts and `discard` 4.
    fn discarding<T>(run: impl FnOnce() -> T) -> T {
        crate::under_kept_as(
            HURRAH,
            script_v0_6_6h(),
            |def| {
                def.params = Some(vec![json_as(json!({
                    "key": "discard", "base": 4, "radiant": 4, "better": "down", "step": 1, "min": 1,
                }))]);
            },
            run,
        )
    }

    /// Read through the layers.
    fn with_flashback(s: &Scenario) -> Vec<String> {
        s.hand(PlayerId::P1)
            .iter()
            .filter(|card| unit_has(s.state(), card, KeywordKind::Flashback))
            .map(|card| card.id.clone())
            .collect()
    }

    mod c_37_last_hurrah {
        use super::*;

        #[test]
        fn r4154201_declares_flashback_2_tuned_on_the_base_face_and_no_discard() {
            crate::register_all();
            let def = js(&crate::card_def(HURRAH));
            assert_eq!(
                def["params"],
                json!([{ "key": "flashback", "base": 2, "radiant": 2, "better": "up", "step": 1, "min": 1, "tunedOn": "base" }]),
            );
            assert_eq!(
                def["base"]["text"],
                json!("Tradable\nDraw your deck. Give {flashback|random card|random cards} in your hand Flashback."),
            );
            assert_eq!(def["radiant"]["text"], json!("Tradable\nDraw your deck. Give all cards in your hand Flashback."));
            for face in ["base", "radiant"] {
                assert!(!def[face]["text"].as_str().unwrap_or_default().contains("discard"));
            }
        }

        /// R1838000; a Trade is no play of it, so nothing more is drawn (R1838002).
        #[test]
        fn r1838000_both_faces_trade_into_the_deck_for_a_draw_at_no_mana() {
            for radiant in [false, true] {
                let mut s = setup(json!({}), json!({}), radiant);
                let hurrah = s.card(HURRAH).clone();
                assert!(is_tradable(s.state(), &hurrah), "radiant {radiant}: the face prints Tradable");
                let (hand, deck, mana) = (
                    s.hand(PlayerId::P1).len(),
                    s.pile(PlayerId::P1, "library").len(),
                    s.state().players.p1.mana.current,
                );
                s.trade(&hurrah.id);
                s.expect_events(json!(["traded", "shuffledIn", "drawn"]));
                assert_eq!(s.hand(PlayerId::P1).len(), hand, "one card went in and one came out");
                assert_eq!(s.pile(PlayerId::P1, "library").len(), deck, "no Cry drew the deck");
                assert_eq!(s.state().players.p1.mana.current, mana, "at no mana");
            }
        }

        mod base {
            use super::*;

            #[test]
            fn r58_draws_your_whole_deck_as_many_draws_as_it_holds_when_the_effect_starts() {
                let mut s = setup(json!({}), json!({}), false);

                s.play(HURRAH, json!({}));

                assert_eq!(s.pile(PlayerId::P1, "library").len(), 0);
                let hand = def_ids(&s.hand(PlayerId::P1));
                let mut want = vec!["core-010"];
                want.extend(DECK);
                assert_eq!(hand, want);
                assert_eq!(s.last_count("drawn"), DECK.len());
                assert_eq!(s.last_count("fatigue"), 0);
            }

            #[test]
            fn r4_r317_the_cards_past_the_hand_cap_of_10_burn_into_the_graveyard_both_players_reading_which() {
                let eight = [FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER];
                let mut hand = vec![HURRAH, "core-010"];
                hand.extend(eight);
                let mut s = setup(json!({ "hand": hand }), json!({}), false);
                assert_eq!(s.hand(PlayerId::P1).len(), 10);

                s.play(HURRAH, json!({}));

                assert_eq!(s.hand(PlayerId::P1).len(), HAND_CAP as usize);
                assert_eq!(s.pile(PlayerId::P1, "library").len(), 0);
                assert_eq!(s.last_count("burned"), DECK.len() - 1);
                let grave = def_ids(&s.pile(PlayerId::P1, "graveyard"));
                let burnt_ones: Vec<String> = [MENACE, POINTMASTER, FELINORS].iter().map(|id| id.to_string()).collect();
                assert!(contains_all(&grave, &burnt_ones));
                // R317: both players read which cards burned; the one kept in hand stays unread by p2.
                let burned = |player: PlayerId| -> Vec<String> {
                    s.view(player)
                        .events
                        .iter()
                        .map(js)
                        .filter(|event| event["type"] == "burned")
                        .map(|event| event["defId"].as_str().unwrap_or_default().to_string())
                        .collect()
                };
                assert_eq!(burned(PlayerId::P2), burned(PlayerId::P1));
                assert!(contains_all(&burned(PlayerId::P2), &burnt_ones));
                assert!(!serde_json::to_string(&s.view(PlayerId::P2)).expect("a view serializes").contains(VANILLA));
            }

            #[test]
            fn s2_4_a_draw_limit_stops_the_rest_those_draws_do_not_happen_at_all() {
                let mut s = setup(
                    json!({ "hand": [{ "def": HURRAH, "costMod": 2 }, "core-010"] }),
                    json!({ "backrow": [{ "def": PALANTIR, "faceUp": true }] }),
                    false,
                );

                s.play(HURRAH, json!({}));

                assert_eq!(s.last_count("drawn"), 1);
                assert_eq!(s.pile(PlayerId::P1, "library").len(), DECK.len() - 1);
                assert_eq!(s.last_count("fatigue"), 0);
                assert!(s.last_count("drawLimited") > 0);
            }

            #[test]
            fn an_empty_deck_draws_nothing_and_takes_no_fatigue() {
                let mut s = setup(json!({ "library": [] }), json!({}), false);

                s.play(HURRAH, json!({}));

                assert_eq!(s.last_count("drawn"), 0);
                assert_eq!(s.last_count("fatigue"), 0);
                s.expect_health(PlayerId::P1, 30);
            }

            #[test]
            fn r97_the_drawn_cards_are_never_named_in_the_opponents_view() {
                let mut s = setup(json!({}), json!({}), false);

                s.play(HURRAH, json!({}));

                let seen = serde_json::to_string(&s.view(PlayerId::P2)).expect("a view serializes");
                for def_id in [TIMMY, MENACE, POINTMASTER, FELINORS] {
                    assert!(!seen.contains(def_id));
                }
            }

            #[test]
            fn r4154201_nothing_is_discarded_at_the_end_of_this_turn_or_the_next() {
                let mut s = eight_cards(false);
                s.play(HURRAH, json!({}));
                let held = s.hand(PlayerId::P1).len();
                assert_eq!(held, 8);
                assert_eq!(with_flashback(&s).len(), FLASHBACK, "the base face gives 2 Flashback (issue #9280)");

                s.end_turn();
                s.end_turn();
                assert_eq!(s.state().active, PlayerId::P1);
                s.end_turn();

                assert!(discarded(&s).is_empty());
                assert_eq!(s.count("discarded"), 0);
            }

            #[test]
            fn r4154202_two_random_cards_of_the_hand_gain_flashback_and_the_rest_do_not() {
                let mut s = setup(json!({}), json!({}), false);
                s.play(HURRAH, json!({}));
                let hand = hand_ids(&s);
                assert_eq!(hand.len(), DECK.len() + 1);
                let given = with_flashback(&s);
                assert_eq!(given.len(), FLASHBACK);
                assert!(contains_all(&hand, &given));
                // R177: p2 reads that cards gained it, never which.
                let granted = |player: PlayerId| -> Vec<String> {
                    s.view(player)
                        .events
                        .iter()
                        .map(js)
                        .filter(|event| event["type"] == "keywordGranted")
                        .map(|event| event["instanceId"].as_str().unwrap_or_default().to_string())
                        .collect()
                };
                let mut mine = granted(PlayerId::P1);
                mine.sort();
                let mut want = given.clone();
                want.sort();
                assert_eq!(mine, want);
                assert_eq!(granted(PlayerId::P2), vec!["hidden".to_string(); FLASHBACK]);
            }

            #[test]
            fn r4154202_a_hand_of_two_or_fewer_all_gain_it_and_keep_it_into_the_graveyard() {
                let mut s = setup(
                    json!({ "hand": [HURRAH, FILLER, VANILLA], "library": [], "mana": 10 }),
                    json!({}),
                    false,
                );
                s.play(HURRAH, json!({}));
                let hand = hand_ids(&s);
                assert_eq!(hand.len(), 2);
                let mut given = with_flashback(&s);
                given.sort();
                let mut want = hand.clone();
                want.sort();
                assert_eq!(given, want, "both cards, with no draw to pick them");

                // R215 keeps tuning: played from the hand, the Spell reaches the graveyard with it.
                let stockpile = s.hand(PlayerId::P1).into_iter().find(|card| card.def_id == FILLER).expect("the Stockpile").id;
                s.play(&stockpile, json!({}));
                s.expect_in_zone(&stockpile, "graveyard");
                assert!(s.can_play(&stockpile), "its Flashback offers it from the graveyard (R783012)");
            }

            #[test]
            fn r4154202_a_card_that_has_flashback_is_passed_over() {
                let mut s = setup(
                    json!({ "hand": [HURRAH, FILLER, VANILLA], "library": [] }),
                    json!({}),
                    false,
                );
                let vanilla = s.hand(PlayerId::P1).into_iter().find(|card| card.def_id == VANILLA).expect("the Vanilla").id;
                s.card_mut(&vanilla).granted_keywords.push(Keyword::Flashback);
                s.play(HURRAH, json!({}));
                assert_eq!(s.count("keywordGranted"), 1, "only the Stockpile gains it");
            }

            #[test]
            fn r7370004_a_card_whose_flashback_is_spent_is_passed_over() {
                let mut s = setup(
                    json!({ "hand": [HURRAH, FILLER, VANILLA], "library": [] }),
                    json!({}),
                    false,
                );
                let vanilla = s.hand(PlayerId::P1).into_iter().find(|card| card.def_id == VANILLA).expect("the Vanilla").id;
                s.card_mut(&vanilla).flashback_spent = Some(true);
                s.play(HURRAH, json!({}));
                assert_eq!(s.count("keywordGranted"), 1, "only the Stockpile gains it");
            }

            #[test]
            fn r386_flashback_reads_through_param() {
                let mut s = setup(json!({}), json!({}), false);
                assert_eq!(crate::degrade_number(&mut s, HURRAH, "flashback"), 1);
                s.play(HURRAH, json!({}));
                assert_eq!(with_flashback(&s).len(), 1);
            }

            /// R5226000: the other two are no more than `flashback`, so all gain it with no draw (R129).
            #[test]
            fn r5226000_an_immutable_hand_card_is_passed_over_and_the_other_two_gain_it_with_no_draw() {
                let mut s = setup(
                    json!({ "hand": [HURRAH, FILLER, VANILLA, ROCK], "library": [] }),
                    json!({}),
                    false,
                );
                let rock = s.card(ROCK).clone();
                assert!(is_immutable(s.state(), &rock), "an Indestructible Unit is Immutable in the hand");
                let cursor = s.state().rng_cursor;
                s.play(HURRAH, json!({}));
                assert_eq!(s.state().rng_cursor, cursor, "no random number is drawn");
                let given = with_flashback(&s);
                assert_eq!(given.len(), FLASHBACK);
                assert!(!given.contains(&rock.id), "{given:?}");
                assert_eq!(s.count("keywordGranted"), FLASHBACK);

                let other = s.card(&given[0]).clone();
                for card in [&rock, &other] {
                    let mut moved = s.card(&card.id).clone();
                    let _ = move_to_zone(s.state_mut(), &mut moved, OffFieldZone::Graveyard, Default::default());
                    s.expect_in_zone(&card.id, "graveyard");
                }
                assert!(!playable_from_graveyard(s.state(), s.card(&rock.id)), "the Rock has no Flashback");
                assert!(playable_from_graveyard(s.state(), s.card(&other.id)), "its Flashback offers it (R783012)");
            }

            /// R5226000.
            #[test]
            fn r5226000_with_a_larger_hand_no_seed_puts_a_pick_on_the_immutable_card() {
                for n in 0..24 {
                    let mut s = scenario(json!({
                        "seed": format!("hurrah-immutable-{n}"),
                        "p1": {
                            "hand": [HURRAH, FILLER, VANILLA, TIMMY, MENACE, POINTMASTER, FELINORS, ROCK],
                            "library": [],
                        },
                        "p2": { "hand": [FILLER, FILLER], "library": [FILLER, FILLER, FILLER, FILLER] },
                    }));
                    let rock = s.card(ROCK).id.clone();
                    s.play(HURRAH, json!({}));
                    let given = with_flashback(&s);
                    assert_eq!(given.len(), FLASHBACK, "seed {n}");
                    assert!(!given.contains(&rock), "seed {n}: {given:?}");
                }
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn r58_draws_your_whole_deck() {
                let mut s = setup(json!({}), json!({}), true);

                s.play(HURRAH, json!({}));

                assert_eq!(s.pile(PlayerId::P1, "library").len(), 0);
                assert_eq!(s.hand(PlayerId::P1).len(), DECK.len() + 1);
            }

            #[test]
            fn nothing_is_discarded_at_this_turns_end() {
                let mut s = setup(json!({}), json!({}), true);
                s.play(HURRAH, json!({}));
                let held = s.hand(PlayerId::P1).len();

                s.end_turn();

                assert_eq!(s.hand(PlayerId::P1).len(), held);
                assert!(discarded(&s).is_empty());
            }

            /// R177: the other player reads that they did, never which.
            #[test]
            fn r4154202_every_card_of_the_hand_gains_flashback() {
                let mut s = setup(json!({}), json!({}), true);
                s.play(HURRAH, json!({}));
                let mut hand = hand_ids(&s);
                assert_eq!(hand.len(), DECK.len() + 1);
                let mut given = with_flashback(&s);
                given.sort();
                hand.sort();
                assert_eq!(given, hand);
                let hidden = s
                    .view(PlayerId::P2)
                    .events
                    .iter()
                    .map(js)
                    .filter(|event| event["type"] == "keywordGranted")
                    .count();
                assert_eq!(hidden, DECK.len() + 1);
            }

            #[test]
            fn r4154202_a_card_that_has_flashback_is_passed_over() {
                let mut s = setup(
                    json!({ "hand": [card_spec(HURRAH, true), FILLER, VANILLA], "library": [] }),
                    json!({}),
                    true,
                );
                let vanilla = s.hand(PlayerId::P1).into_iter().find(|card| card.def_id == VANILLA).expect("the Vanilla").id;
                s.card_mut(&vanilla).granted_keywords.push(Keyword::Flashback);
                s.play(HURRAH, json!({}));
                assert_eq!(s.count("keywordGranted"), 1, "only the Stockpile gains it");
                assert_eq!(with_flashback(&s).len(), 2);
            }

            /// R5226000: The Rock, and Radiant Midrange Menace, which prints Immutable.
            #[test]
            fn r5226000_every_hand_card_but_the_immutable_ones_gains_flashback() {
                let mut s = setup(
                    json!({
                        "hand": [card_spec(HURRAH, true), FILLER, VANILLA, ROCK, card_spec(MENACE, true)],
                        "library": [],
                    }),
                    json!({}),
                    true,
                );
                let immutable = [s.card(ROCK).id.clone(), s.card(MENACE).id.clone()];
                s.play(HURRAH, json!({}));
                let mut want: Vec<String> = hand_ids(&s).into_iter().filter(|id| !immutable.contains(id)).collect();
                want.sort();
                assert_eq!(want.len(), 2, "the Stockpile and the Vanilla");
                let mut given = with_flashback(&s);
                given.sort();
                assert_eq!(given, want);
                assert_eq!(s.count("keywordGranted"), 2);
            }
        }

        /// R767000: picks on Immutable cards too.
        mod before_5226 {
            use super::*;

            /// A game whose picks pass the Rock by folds as played; one on it is kept off by the engine
            /// (R5226000), so that game no longer folds to its hash.
            #[test]
            fn r767000_the_kept_picks_draw_among_the_immutable_cards_too_and_the_engine_keeps_the_keyword_off() {
                crate::under_kept(HURRAH, script_kept_5226(), || {
                    let mut fell_on_the_rock = false;
                    for n in 0..24 {
                        let mut s = scenario(json!({
                            "seed": format!("hurrah-kept-5226-{n}"),
                            "p1": { "hand": [HURRAH, FILLER, VANILLA, TIMMY, MENACE, ROCK], "library": [] },
                            "p2": { "hand": [FILLER, FILLER], "library": [FILLER, FILLER, FILLER, FILLER] },
                        }));
                        let rock = s.card(ROCK).clone();
                        let cursor = s.state().rng_cursor;
                        s.play(HURRAH, json!({}));
                        assert_ne!(s.state().rng_cursor, cursor, "seed {n}: five candidates, so a draw");
                        assert!(!unit_has(s.state(), s.card(&rock.id), KeywordKind::Flashback), "seed {n}");
                        let given = with_flashback(&s).len();
                        assert_eq!(s.count("keywordGranted"), given, "seed {n}");
                        fell_on_the_rock |= given == FLASHBACK - 1;
                    }
                    assert!(fell_on_the_rock, "some seed's picks fell on the Rock");
                });
            }
        }

        /// R767000: v0.6.9n's scripts.
        mod through_v0_6_9n {
            use super::*;

            #[test]
            fn r767000_the_kept_base_face_gives_none_and_the_kept_radiant_face_4_random() {
                let old = |def: &mut CardDef| {
                    def.params = Some(vec![json_as(json!({
                        "key": "flashback", "base": 4, "radiant": 4, "better": "up", "step": 1, "min": 1,
                    }))]);
                };
                for (radiant, given) in [(false, 0), (true, 4)] {
                    crate::under_kept_as(HURRAH, script_v0_6_9n(), old, || {
                        let mut s = setup(json!({}), json!({}), radiant);
                        s.play(HURRAH, json!({}));
                        assert_eq!(s.hand(PlayerId::P1).len(), DECK.len() + 1);
                        assert_eq!(with_flashback(&s).len(), given, "radiant {radiant}");
                    });
                }
            }
        }

        /// R767000: v0.6.6h's scripts, discarding `discard` cards.
        mod through_v0_6_6h {
            use super::*;

            mod base {
                use super::*;

                #[test]
                fn r3134000_r62_at_the_end_of_this_turn_4_of_8_cards_are_discarded_with_no_prompt_before_the_next_turn_starts() {
                    discarding(|| {
                        let mut s = eight_cards(false);
                        s.play(HURRAH, json!({}));
                        let held = hand_ids(&s);
                        assert_eq!(held.len(), 8);

                        s.end_turn();

                        assert_eq!(s.hand(PlayerId::P1).len(), 4);
                        let gone = discarded(&s);
                        assert_eq!(gone.len(), 4);
                        assert!(contains_all(&held, &gone));
                        assert!(contains_all(&grave_ids(&s), &gone));
                        // R62: `turnEnded`, then the trap window, then the delayed effects, before the next turn.
                        let types: Vec<String> = s
                            .last_events()
                            .iter()
                            .map(|event| js(event)["type"].as_str().unwrap_or_default().to_string())
                            .collect();
                        let first_discard = index_of(&types, "discarded");
                        let ended = index_of(&types, "turnEnded");
                        let started = last_index_of(&types, "turnStarted");
                        assert!(ended >= 0);
                        assert!(first_discard > ended);
                        assert!(first_discard < started);
                        assert_eq!(s.last_count("promptOpened"), 0);
                    });
                }

                #[test]
                fn s6_3_each_card_goes_as_a_discard_with_its_own_discarded_event() {
                    discarding(|| {
                        let mut s = eight_cards(false);
                        s.play(HURRAH, json!({}));

                        s.end_turn();

                        assert_eq!(discarded(&s).len(), 4);
                        assert_eq!(s.last_count("discarded"), 4);
                    });
                }

                #[test]
                fn r458_c_64_malzahars_recycler_sees_each_card_and_draws_that_many() {
                    discarding(|| {
                        let mut s = setup(
                            json!({ "hand": [HURRAH, "core-010", FILLER, FILLER], "backrow": [RECYCLER] }),
                            json!({}),
                            false,
                        );
                        s.play(HURRAH, json!({}));
                        // Recycler (base) draws as many as discarded, from the empty deck: a fatigue hit each.
                        s.end_turn();

                        assert_eq!(discarded(&s).len(), 4);
                        assert_eq!(s.last_count("fatigue"), 4);
                    });
                }

                #[test]
                fn r682_which_4_go_is_random_each_card_of_the_hand_is_discarded_under_some_seed() {
                    discarding(|| {
                        let mut kept_sets: BTreeSet<Vec<String>> = BTreeSet::new();
                        let mut ever_gone: BTreeSet<String> = BTreeSet::new();
                        for n in 0..8 {
                            let mut s = scenario(json!({
                                "seed": format!("hurrah-random-{n}"),
                                "p1": { "hand": [HURRAH, "core-010", FILLER, FILLER], "library": DECK },
                                "p2": { "hand": [FILLER, FILLER], "library": [FILLER, FILLER, FILLER, FILLER] },
                            }));
                            s.play(HURRAH, json!({}));
                            s.end_turn();
                            kept_sets.insert(hand_ids(&s));
                            ever_gone.extend(discarded(&s));
                        }
                        assert!(kept_sets.len() > 1, "the same 4 cards stayed under every seed");
                        assert!(ever_gone.len() > 4, "the same 4 cards went under every seed");
                    });
                }

                #[test]
                fn r3134000_a_hand_of_exactly_4_loses_all_4() {
                    discarding(|| {
                        let mut s = setup(json!({ "library": [VANILLA, TIMMY, MENACE] }), json!({}), false);
                        s.play(HURRAH, json!({}));
                        assert_eq!(s.hand(PlayerId::P1).len(), 4);

                        s.end_turn();

                        assert_eq!(s.hand(PlayerId::P1).len(), 0);
                        assert_eq!(discarded(&s).len(), 4);
                    });
                }

                #[test]
                fn r682_a_hand_of_fewer_than_4_discards_all_there_are() {
                    discarding(|| {
                        let mut s = setup(json!({ "library": [VANILLA, TIMMY, MENACE] }), json!({}), false);
                        s.play(HURRAH, json!({}));
                        s.play(TIMMY, json!({ "zone": 1 }));
                        let held = hand_ids(&s);
                        assert_eq!(held.len(), 3);

                        s.end_turn();

                        assert_eq!(s.hand(PlayerId::P1).len(), 0);
                        let gone = discarded(&s);
                        assert_eq!(gone.len(), 3);
                        assert!(contains_all(&gone, &held));
                    });
                }

                #[test]
                fn it_discards_only_its_controllers_hand() {
                    discarding(|| {
                        let mut s = setup(json!({}), json!({}), false);
                        s.play(HURRAH, json!({}));

                        s.end_turn();

                        assert!(s.hand(PlayerId::P2).len() >= 2);
                        assert!(!s
                            .last_events()
                            .iter()
                            .map(js)
                            .any(|event| event["type"] == "discarded" && event["owner"] == "p2"));
                    });
                }

                #[test]
                fn the_discard_takes_the_hand_as_it_is_then_cards_played_in_between_are_not_counted() {
                    discarding(|| {
                        let mut s = eight_cards(false);
                        s.play(HURRAH, json!({}));
                        s.play(TIMMY, json!({ "zone": 1 }));
                        assert_eq!(s.hand(PlayerId::P1).len(), 7);

                        s.end_turn();

                        s.expect_in_zone(TIMMY, "field");
                        // 4 of the 7 cards still held, not 4 of 8: three stay.
                        assert_eq!(s.hand(PlayerId::P1).len(), 3);
                        assert_eq!(discarded(&s).len(), 4);
                    });
                }

                #[test]
                fn r386_discard_reads_through_param_an_upgrade_discards_3_and_a_degrade_5() {
                    discarding(|| {
                        let mut s = eight_cards(false);
                        assert_eq!(crate::upgrade_number(&mut s, HURRAH, "discard"), 3);
                        s.play(HURRAH, json!({}));
                        s.end_turn();
                        assert_eq!(discarded(&s).len(), 3);
                        assert_eq!(s.hand(PlayerId::P1).len(), 5);

                        let mut s = eight_cards(false);
                        assert_eq!(crate::degrade_number(&mut s, HURRAH, "discard"), 5);
                        s.play(HURRAH, json!({}));
                        s.end_turn();
                        assert_eq!(discarded(&s).len(), 5);
                        assert_eq!(s.hand(PlayerId::P1).len(), 3);
                    });
                }

                #[test]
                fn r386_discard_cannot_go_below_1() {
                    discarding(|| {
                        let mut s = eight_cards(false);
                        for step in (1..=3).rev() {
                            assert_eq!(crate::upgrade_number(&mut s, HURRAH, "discard"), step);
                        }
                        assert!(!crate::can_upgrade_number(&s, HURRAH, "discard"));
                        s.play(HURRAH, json!({}));
                        s.end_turn();
                        assert_eq!(discarded(&s).len(), 1);
                        assert_eq!(s.hand(PlayerId::P1).len(), 7);
                    });
                }
            }

            mod radiant {
                use super::*;

                #[test]
                fn r3134000_r62_at_the_end_of_your_next_turn_it_discards_4_of_the_hand_you_hold_then() {
                    discarding(|| {
                        let mut s = eight_cards(true);
                        s.play(HURRAH, json!({}));
                        s.play(TIMMY, json!({ "zone": 1 }));
                        s.end_turn();
                        s.end_turn();
                        assert_eq!(s.state().active, PlayerId::P1);
                        let held = hand_ids(&s);
                        assert_eq!(held.len(), 7);

                        s.end_turn();

                        assert_eq!(s.hand(PlayerId::P1).len(), 3);
                        let gone = discarded(&s);
                        assert_eq!(gone.len(), 4);
                        assert!(contains_all(&held, &gone));
                        assert!(contains_all(&grave_ids(&s), &gone));
                        s.expect_in_zone(TIMMY, "field");
                    });
                }

                #[test]
                fn r682_a_hand_of_fewer_than_4_then_loses_all_there_are() {
                    discarding(|| {
                        let mut s = setup(json!({ "library": [VANILLA, TIMMY, MENACE] }), json!({}), true);
                        s.play(HURRAH, json!({}));
                        s.play(TIMMY, json!({ "zone": 1 }));
                        s.end_turn();
                        s.end_turn();
                        let held = hand_ids(&s);
                        assert_eq!(held.len(), 3);

                        s.end_turn();

                        assert_eq!(s.hand(PlayerId::P1).len(), 0);
                        let gone = discarded(&s);
                        assert_eq!(gone.len(), 3);
                        assert!(contains_all(&gone, &held));
                    });
                }
            }
        }

        mod through_v0_5_11o {
            use super::*;

            #[test]
            fn r767000_r458_the_kept_script_discards_the_whole_hand_on_both_faces() {
                for radiant_face in [false, true] {
                    crate::under_kept(HURRAH, script_v0_5_11o(), || {
                        let mut s = eight_cards(radiant_face);
                        s.play(HURRAH, json!({}));
                        s.end_turn();
                        if radiant_face {
                            assert_eq!(s.hand(PlayerId::P1).len(), 8);
                            s.end_turn();
                            s.end_turn();
                        }
                        assert_eq!(s.hand(PlayerId::P1).len(), 0);
                        assert_eq!(discarded(&s).len(), 8);
                    });
                }
            }
        }
    }
}
