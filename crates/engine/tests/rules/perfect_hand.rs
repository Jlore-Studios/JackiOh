//! B5 E34, the perfect-hand scorer (SPEC §8.7 C+ #27, §10.7, R29, R364, R387, R416, R1446), via a fixture of
//! Classic+ #27's shape: "replace your hand with the perfect hand, then replenish your mana".
//!
//! The pool is pinned to this file's cards and the vanilla Core units, so each ranking states a fixed state
//! and pool, not the scorer's weights. It spans every shipping set (R1446): seven Core, Classic and Classic+
//! cards, a radiant-only body per `SHIPPED_SETS` entry, and an unshipped set's giant, kept out. Core #97's
//! scorer is reused. Defs are `ph-`, from 4901.

use std::cmp::Ordering;

use jackioh_engine::config::HAND_CAP_MAX;
use jackioh_engine::effects::mana::refresh_mana;
use jackioh_engine::subsystems::perfect_hand::{
    deal_perfect_hand, rank_perfect_hand, replace_hand_with_perfect,
};
use jackioh_engine::subsystems::scorer::{Scored, compare_scored};
use jackioh_engine::testkit::*;
use jackioh_engine::wire::PlayerId::{P1, P2};

use crate::rules::fixtures::catalog::vanilla_catalog;
use crate::rules::fixtures::harness::{act_ok, in_hand, json_of, new_game, spread};

fn face(text: &str, extra: Value) -> Value {
    spread(json!({ "keywords": [], "text": text }), extra)
}

/// `index` runs from 4900.
fn def(name: &str, type_: &str, set: &str, index: u32, extra: Value) -> CardDef {
    json_as(spread(
        json!({
            "id": format!("ph-{name}"),
            "index": index.to_string(),
            "name": format!("PH {name}"),
            "set": set,
            "type": type_,
            "tags": [],
            "rarity": "Common",
            "token": false,
            "cost": 1,
            "base": face(name, json!({})),
            "radiant": face(name, json!({})),
        }),
        extra,
    ))
}

/// `extra.keywords` goes on both faces, the rest on the def.
fn unit(
    name: &str,
    set: &str,
    index: u32,
    attack: i32,
    health: i32,
    keywords: Value,
    rest: Value,
) -> CardDef {
    def(
        name,
        "Unit",
        set,
        index,
        spread(
            json!({
                "base": face(name, json!({ "attack": attack, "health": health, "keywords": keywords })),
                "radiant": face(name, json!({ "attack": attack * 2, "health": health * 2, "keywords": keywords })),
            }),
            rest,
        ),
    )
}

/// C+ #27's shape: Classic+, so in its own pool but for R387.
fn zealot() -> CardDef {
    def("zealot", "Spell", "Classic+", 4901, json!({ "cost": 4 }))
}

/// A 4/4 Charge for 1, the one lethal enabler; Core, in the pool (R1446).
fn charger() -> CardDef {
    unit(
        "charger",
        "Core",
        4902,
        4,
        4,
        json!([{ "kind": "Charge" }]),
        json!({}),
    )
}

/// The pool's best stats per mana: 9/9 for 2.
fn big_body() -> CardDef {
    unit("big-body", "Classic", 4903, 9, 9, json!([]), json!({ "cost": 2 }))
}

/// Always tied; "ph-tie-a" sorts first by id but is indexed after "ph-tie-b".
fn tie_a() -> CardDef {
    unit(
        "tie-a",
        "Classic+",
        4904,
        3,
        3,
        json!([]),
        json!({ "index": "4999" }),
    )
}

fn tie_b() -> CardDef {
    unit("tie-b", "Classic", 4905, 3, 3, json!([]), json!({ "index": "1" }))
}

/// A 0/1 with a 30/30 Radiant face: last on base, first on Radiant.
fn sleeper() -> CardDef {
    def(
        "sleeper",
        "Unit",
        "Classic",
        4906,
        json!({
            "base": face("sleeper", json!({ "attack": 0, "health": 1 })),
            "radiant": face("sleeper radiant", json!({ "attack": 30, "health": 30 })),
        }),
    )
}

fn quiet_spell() -> CardDef {
    def("quiet-spell", "Spell", "Classic", 4907, json!({ "cost": 0 }))
}

fn quiet_trap() -> CardDef {
    def("quiet-trap", "Trap", "Classic+", 4908, json!({}))
}

/// Never in the pool, though better than all above: an unshipped set's card (R1420), a Classic+ token.
fn unshipped_giant() -> CardDef {
    unit(
        "unshipped-giant",
        SetName::Boss.as_str(),
        4909,
        20,
        20,
        json!([]),
        json!({}),
    )
}

fn plus_token() -> CardDef {
    unit(
        "plus-token",
        "Classic+",
        4910,
        20,
        20,
        json!([]),
        json!({ "token": true, "tags": ["Token"], "rarity": "Token" }),
    )
}

/// R1446: per shipping set a 0/1 with a 25/25 Radiant face, so a perfect Radiant hand one longer than
/// `SHIPPED_SETS` (the sleeper first) holds every set and no base card.
fn one_of_each_shipped_set() -> Vec<CardDef> {
    SHIPPED_SETS
        .iter()
        .enumerate()
        .map(|(n, set)| {
            let name = format!("shipped-{n}");
            def(
                &name,
                "Unit",
                set.as_str(),
                4911 + n as u32,
                json!({
                    "base": face(&name, json!({ "attack": 0, "health": 1 })),
                    "radiant": face(&name, json!({ "attack": 25, "health": 25 })),
                }),
            )
        })
        .collect()
}

fn pool() -> Vec<CardDef> {
    vec![
        charger(),
        big_body(),
        tie_a(),
        tie_b(),
        sleeper(),
        quiet_spell(),
        quiet_trap(),
    ]
}

fn defs() -> Vec<CardDef> {
    let mut all = vec![zealot()];
    all.extend(pool());
    all.extend(one_of_each_shipped_set());
    all.push(unshipped_giant());
    all.push(plus_token());
    all
}

/// All the mana a refresh could return: the effect adds it to current mana, so half of `i32::MAX`, past any
/// pool, short of overflow.
const ALL_MANA: i32 = i32::MAX / 2;

fn zealot_scripts() -> CardScripts {
    CardScripts {
        base: Script {
            cry: Some(hook(|_ctx| {
                vec![
                    replace_hand_with_perfect(json_as(json!({}))),
                    refresh_mana(json_as(json!({ "amount": ALL_MANA }))),
                ]
            })),
            ..Script::default()
        },
        radiant: Script {
            cry: Some(hook(|_ctx| {
                vec![
                    replace_hand_with_perfect(json_as(json!({ "radiant": true }))),
                    refresh_mana(json_as(json!({ "amount": ALL_MANA }))),
                ]
            })),
            ..Script::default()
        },
    }
}

/// p1's main phase, empty hands, 4 of 4 mana, the catalog the vanilla units and this file's cards.
fn playing(seed: &str) -> GameState {
    let mut state = begin_game(&new_game(seed, None)).state;
    for player in [P1, P2] {
        let keep: Vec<String> = state.players[player]
            .hand
            .iter()
            .map(|card| card.id.clone())
            .collect();
        state = act_ok(
            &state,
            json!({ "type": "mulligan", "keep": keep, "playerId": player }),
        )
        .state;
    }
    let mut catalog = vanilla_catalog(2 * DECK_SIZE, 1);
    for entry in defs() {
        catalog.insert(entry.id.clone(), entry);
    }
    register_catalog(catalog);
    let mut scripts = registered_scripts();
    scripts.insert(zealot().id, zealot_scripts());
    register_scripts(scripts);
    for player in [P1, P2] {
        state.players[player].hand.clear();
    }
    state.players.p1.mana = ManaState {
        current: 4,
        max: 4,
        ..state.players.p1.mana
    };
    state
}

struct Holding {
    state: GameState,
    zealot_id: String,
    held: Vec<CardInstance>,
}

/// p1 holds the zealot and `others`; returns the zealot's id too.
fn holding(seed: &str, others: &[String], radiant: bool, mana: Option<i32>) -> Holding {
    let mut state = playing(seed);
    let card = in_hand(&mut state, &zealot().id, P1, 1)
        .into_iter()
        .next()
        .expect("the zealot");
    find_instance_mut(&mut state, &card.id)
        .expect("the zealot in hand")
        .radiant = radiant;
    let held: Vec<CardInstance> = others
        .iter()
        .flat_map(|def_id| in_hand(&mut state, def_id, P1, 1))
        .collect();
    if let Some(mana) = mana {
        state.players.p1.mana.current = mana;
    }
    Holding {
        state,
        zealot_id: card.id,
        held,
    }
}

fn cast(state: &GameState, instance_id: &str) -> ReduceResult {
    act_ok(
        state,
        json!({ "type": "play", "instanceId": instance_id, "playerId": "p1" }),
    )
}

fn p1_hand_def_ids(state: &GameState) -> Vec<String> {
    state
        .players
        .p1
        .hand
        .iter()
        .map(|card| card.def_id.clone())
        .collect()
}

fn rank_ids(state: &GameState, radiant: bool) -> Vec<String> {
    rank_perfect_hand(
        state,
        P1,
        json_as(json!({ "selfDefId": zealot().id, "radiant": radiant })),
    )
    .iter()
    .map(|scored| scored.def.id.clone())
    .collect()
}

fn revive(state: &GameState) -> GameState {
    serde_json::from_value(json_of(state)).expect("a state revives from its JSON")
}

fn sorted(mut ids: Vec<String>) -> Vec<String> {
    ids.sort();
    ids
}

fn index_of(list: &[String], id: &str) -> i64 {
    list.iter()
        .position(|entry| entry == id)
        .map_or(-1, |at| at as i64)
}

fn contains_all(list: &[String], expected: &[String]) -> bool {
    expected.iter().all(|entry| list.contains(entry))
}

fn def_ids_of(events: &[GameEvent], kind: GameEventType) -> Vec<String> {
    events
        .iter()
        .filter(|event| event.event_type() == kind)
        .map(|event| json_of(event)["defId"].as_str().unwrap_or("").to_string())
        .collect()
}

mod e34_the_perfect_hand_ranking_r29_r387_r416 {
    use super::*;

    #[test]
    fn r416_r1446_ranks_every_non_token_card_of_every_set_that_ships_but_the_asking_card() {
        let Holding { state, .. } = holding("ph-pool", &[], false, None);
        let expected: Vec<String> = registered_catalog()
            .values()
            .filter(|entry| {
                !entry.token
                    && !entry.tags.contains(&Tag::Token)
                    && SHIPPED_SETS.contains(&entry.set)
                    && entry.id != zealot().id
            })
            .map(|entry| entry.id.clone())
            .collect();
        let ranked = rank_ids(&state, false);
        assert_eq!(sorted(ranked.clone()), sorted(expected));
        let ranked_sets: Vec<SetName> =
            rank_perfect_hand(&state, P1, json_as(json!({ "selfDefId": zealot().id })))
                .iter()
                .map(|scored| scored.def.set)
                .collect();
        for set in SHIPPED_SETS {
            assert!(ranked_sets.contains(&set), "{set} is in the pool");
        }
        assert!(!ranked.contains(&unshipped_giant().id));
        assert!(!ranked.contains(&plus_token().id));
        // Asked by nobody, the zealot is a Classic+ card like any.
        assert!(
            rank_perfect_hand(&state, P1, json_as(json!({})))
                .iter()
                .any(|scored| scored.def.id == zealot().id)
        );
    }

    #[test]
    fn r387_a_fused_asking_card_leaves_out_every_one_of_its_ingredients() {
        let Holding { state, .. } = holding("ph-fused", &[], false, None);
        let ranked: Vec<String> = rank_perfect_hand(
            &state,
            P1,
            json_as(json!({ "selfDefId": format!("t-1:{}+{}", big_body().id, zealot().id) })),
        )
        .iter()
        .map(|scored| scored.def.id.clone())
        .collect();
        assert!(!ranked.contains(&zealot().id));
        assert!(!ranked.contains(&big_body().id));
        assert!(ranked.contains(&charger().id));
    }

    #[test]
    fn r416_ties_go_by_card_id_never_by_index_core_97s_order_would_put_tie_b_first() {
        let Holding { state, .. } = holding("ph-ties", &[], false, None);
        let ranked = rank_perfect_hand(&state, P1, json_as(json!({ "selfDefId": zealot().id })));
        let a = ranked.iter().find(|scored| scored.def.id == tie_a().id);
        let b = ranked.iter().find(|scored| scored.def.id == tie_b().id);
        let (Some(a), Some(b)) = (a, b) else {
            panic!("both tied cards rank");
        };
        assert_eq!(a.score, b.score);
        let order: Vec<String> = ranked.iter().map(|scored| scored.def.id.clone()).collect();
        assert_eq!(index_of(&order, &tie_a().id), index_of(&order, &tie_b().id) - 1);
        assert_eq!(compare_scored(b, a), Ordering::Less);
    }

    #[test]
    fn r29_the_card_that_enables_lethal_ranks_first_when_lethal_exists_and_only_then() {
        let Holding { mut state, .. } = holding("ph-lethal", &[], false, None);
        state.players.p2.hero.health = 4;
        let lethal = rank_perfect_hand(&state, P1, json_as(json!({ "selfDefId": zealot().id })));
        assert_eq!(
            lethal.first().map(|scored| scored.def.id.clone()),
            Some(charger().id)
        );
        assert_eq!(
            lethal.first().map(|scored| json_of(scored.priority)),
            Some(json!("lethal"))
        );
        state.players.p2.hero.health = 30;
        let value = rank_perfect_hand(&state, P1, json_as(json!({ "selfDefId": zealot().id })));
        assert_eq!(
            value.first().map(|scored| scored.def.id.clone()),
            Some(big_body().id)
        );
        assert!(
            value
                .iter()
                .all(|scored| json_of(scored.priority) != json!("lethal"))
        );
    }

    #[test]
    fn r416_the_radiant_face_scores_each_candidate_on_its_radiant_face() {
        let Holding { state, .. } = holding("ph-radiant-rank", &[], false, None);
        assert!(index_of(&rank_ids(&state, false), &sleeper().id) > 2);
        assert_eq!(rank_ids(&state, true).first(), Some(&sleeper().id));
    }

    #[test]
    fn s10_7_the_same_state_ranks_the_same_a_json_copy_included_and_ranking_draws_nothing() {
        let Holding { state, .. } = holding("ph-determinism", &[], false, None);
        let cursor = state.rng_cursor;
        let first = rank_ids(&state, false);
        assert_eq!(rank_ids(&revive(&state), false), first);
        assert_eq!(state.rng_cursor, cursor);
    }
}

mod e34_replace_hand_with_perfect_then_a_refresh_c_27s_shape {
    use super::*;

    #[test]
    fn r416_the_hand_keeps_its_size_each_card_goes_to_the_graveyard_not_a_discard_and_the_top_n_arrive_in_rank_order()
     {
        let Holding {
            state,
            zealot_id,
            held,
        } = holding(
            "ph-replace",
            &[unshipped_giant().id, unshipped_giant().id, quiet_spell().id],
            false,
            None,
        );
        // Ranked as the cast resolves, its mana spent.
        let mut spent = state.clone();
        spent.players.p1.mana.current = 0;
        let expected: Vec<String> = rank_ids(&spent, false).into_iter().take(3).collect();
        let after = cast(&state, &zealot_id);
        assert_eq!(p1_hand_def_ids(&after.state), expected);
        for old in &held {
            assert_eq!(
                find_instance(&after.state, &old.id).map(|card| card.zone.clone()),
                Some(Zone::Graveyard { player: P1 })
            );
        }
        assert!(
            !after
                .events
                .iter()
                .any(|event| event.event_type() == GameEventType::Discarded)
        );
        assert!(contains_all(
            &def_ids_of(&after.events, GameEventType::EnteredGraveyard),
            &[unshipped_giant().id, quiet_spell().id]
        ));
        for fresh in &after.state.players.p1.hand {
            assert_eq!(fresh.owner, P1);
            assert!(!fresh.radiant);
            assert!(fresh.cost_override.is_none());
            assert_eq!(fresh.cost_mod, 0);
        }
    }

    #[test]
    fn r416_with_no_other_card_in_hand_nothing_arrives_and_the_refresh_still_gives_back_the_4() {
        let Holding { state, zealot_id, .. } = holding("ph-alone", &[], false, None);
        let after = cast(&state, &zealot_id).state;
        assert!(after.players.p1.hand.is_empty());
        assert_eq!(after.players.p1.mana.current, 4);
    }

    #[test]
    fn r11_a_unit_token_card_in_the_replaced_hand_ceases_to_exist_instead_of_reaching_the_graveyard() {
        let Holding {
            state,
            zealot_id,
            held,
        } = holding("ph-token", &[plus_token().id, quiet_spell().id], false, None);
        let after = cast(&state, &zealot_id).state;
        let token = held.first();
        let spell = held.get(1);
        assert!(find_instance(&after, token.map(|card| card.id.as_str()).unwrap_or("")).is_none());
        assert!(spell.is_some_and(|spell| after.players.p1.graveyard.iter().any(|card| card.id == spell.id)));
        assert_eq!(after.players.p1.hand.len(), 2);
    }

    #[test]
    fn r29_with_lethal_on_the_board_the_lethal_enabling_card_arrives_first() {
        let Holding {
            mut state, zealot_id, ..
        } = holding(
            "ph-lethal-hand",
            &[quiet_spell().id, quiet_spell().id],
            false,
            Some(8),
        );
        state.players.p2.hero.health = 4;
        assert_eq!(
            p1_hand_def_ids(&cast(&state, &zealot_id).state).first(),
            Some(&charger().id)
        );
    }

    #[test]
    fn r416_the_radiant_face_the_perfect_radiant_hand_arrives_radiant() {
        let Holding { state, zealot_id, .. } =
            holding("ph-radiant", &[quiet_spell().id, quiet_trap().id], true, None);
        let after = cast(&state, &zealot_id).state;
        assert_eq!(p1_hand_def_ids(&after).first(), Some(&sleeper().id));
        assert!(after.players.p1.hand.iter().all(|card| card.radiant));
    }

    #[test]
    fn r364_the_refresh_gives_back_up_to_max_mana_and_never_past_it() {
        let spent = holding("ph-refresh", &[quiet_spell().id], false, None);
        assert_eq!(
            cast(&spent.state, &spent.zealot_id).state.players.p1.mana.current,
            4
        );
        let above = holding("ph-refresh-above", &[quiet_spell().id], false, Some(9));
        assert_eq!(
            cast(&above.state, &above.zealot_id).state.players.p1.mana.current,
            5
        );
    }

    #[test]
    fn s9_3_the_play_draws_nothing_from_the_match_rng_and_a_json_copy_replays_to_the_same_hash_and_events() {
        let Holding { state, zealot_id, .. } = holding(
            "ph-replay",
            &[quiet_spell().id, unshipped_giant().id],
            false,
            None,
        );
        let thawed = revive(&state);
        let action: Action = json_as(json!({
            "type": "play",
            "instanceId": zealot_id,
            "playerId": "p1",
            "nonce": "ph-replay",
        }));
        let live = reduce(&state, &action);
        let again = reduce(&thawed, &action);
        assert_eq!(live.state.rng_cursor, state.rng_cursor);
        assert_eq!(hash_state(&again.state), hash_state(&live.state));
        assert_eq!(again.events, live.events);
    }

    #[test]
    fn r97_the_opponent_sees_the_replaced_cards_reach_the_graveyard_and_never_the_new_cards() {
        let Holding { state, zealot_id, .. } = holding(
            "ph-hidden",
            &[quiet_spell().id, unshipped_giant().id],
            false,
            None,
        );
        let after = cast(&state, &zealot_id).state;
        let theirs = view_for(&after, P2);
        let added: Vec<Value> = theirs
            .events
            .iter()
            .filter(|event| event.event_type() == GameEventType::AddedToHand)
            .map(json_of)
            .collect();
        assert!(added.len() >= 2);
        for event in &added {
            let text = serde_json::to_string(event).expect("an event serializes");
            for name in ["ph-charger", "ph-big-body", "ph-tie", "ph-sleeper", "ph-quiet"] {
                assert!(!text.contains(name));
            }
        }
        assert!(contains_all(
            &def_ids_of(&theirs.events, GameEventType::EnteredGraveyard),
            &[quiet_spell().id, unshipped_giant().id]
        ));
    }
}

mod r1446_the_perfect_pool_is_every_set_that_ships {
    use super::*;

    #[test]
    fn r1446_a_set_that_has_not_shipped_joins_the_pool_under_preview_and_only_then() {
        let Holding { state, .. } = holding("ph-preview", &[], false, None);
        assert!(!rank_ids(&state, false).contains(&unshipped_giant().id));
        {
            let _preview = preview_sets(&[SetName::Boss]);
            // A 20/20 for 1 is the pool's best, so first once in.
            assert_eq!(rank_ids(&state, false).first(), Some(&unshipped_giant().id));
        }
        assert!(!rank_ids(&state, false).contains(&unshipped_giant().id));
    }

    #[test]
    fn r1446_a_core_card_that_enables_lethal_ranks_first_and_arrives_first() {
        let Holding {
            mut state, zealot_id, ..
        } = holding(
            "ph-core-lethal",
            &[quiet_spell().id, quiet_spell().id],
            false,
            Some(8),
        );
        state.players.p2.hero.health = 4;
        let ranked = rank_perfect_hand(&state, P1, json_as(json!({ "selfDefId": zealot().id })));
        let top = ranked.first().expect("a ranking");
        assert_eq!(top.def.id, charger().id);
        assert_eq!(top.def.set, SetName::Core);
        assert_eq!(json_of(top.priority), json!("lethal"));
        assert_eq!(
            p1_hand_def_ids(&cast(&state, &zealot_id).state).first(),
            Some(&charger().id)
        );
    }

    #[test]
    fn r1446_the_radiant_face_hands_over_radiant_faces_from_every_set() {
        // The sleeper first, then a body of every shipping set. Eleven sets ship since Vainglorious (R8144000), so
        // the hand is two past `HAND_CAP`: a set hand size (R1143) holds it all.
        let held = vec![quiet_spell().id; SHIPPED_SETS.len() + 1];
        let Holding {
            mut state, zealot_id, ..
        } = holding("ph-radiant-sets", &held, true, None);
        state.players.p1.hand_cap = Some(HAND_CAP_MAX);
        let expected: Vec<String> = rank_ids(&state, true).into_iter().take(held.len()).collect();
        let after = cast(&state, &zealot_id).state;
        assert_eq!(p1_hand_def_ids(&after), expected);
        assert!(after.players.p1.hand.iter().all(|card| card.radiant));
        let sets: Vec<SetName> = after
            .players
            .p1
            .hand
            .iter()
            .map(|card| registered_catalog()[&card.def_id].set)
            .collect();
        for set in SHIPPED_SETS {
            assert!(sets.contains(&set), "the perfect Radiant hand holds a {set} card");
        }
        // On the base face those bodies are 0/1s, none in the top hand.
        let base: Vec<String> = rank_ids(&state, false).into_iter().take(held.len()).collect();
        let shipped: Vec<String> = one_of_each_shipped_set()
            .into_iter()
            .map(|entry| entry.id)
            .collect();
        assert!(base.iter().all(|id| !shipped.contains(id)));
    }
}

mod r7407000_the_hand_is_dealt_from_the_cards_its_player_could_play {
    use super::*;

    /// A 50/50 for 9: the best stats per mana, past 4 mana.
    fn dear() -> CardDef {
        unit("dear", "Classic", 4930, 50, 50, json!([]), json!({ "cost": 9 }))
    }

    fn dealing_scripts(playable_first: bool) -> CardScripts {
        let cry = move |radiant: bool| Script {
            cry: Some(hook(move |_ctx| {
                vec![
                    replace_hand_with_perfect(json_as(
                        json!({ "radiant": radiant, "playableFirst": playable_first }),
                    )),
                    refresh_mana(json_as(json!({ "amount": ALL_MANA }))),
                ]
            })),
            ..Script::default()
        };
        CardScripts {
            base: cry(false),
            radiant: cry(true),
        }
    }

    /// Two quiet spells held, `dear` in the catalog.
    fn dealing(seed: &str, playable_first: bool) -> Holding {
        let held = holding(seed, &[quiet_spell().id, quiet_spell().id], false, None);
        let mut catalog = registered_catalog().clone();
        catalog.insert(dear().id, dear());
        register_catalog(catalog);
        let mut scripts = registered_scripts();
        scripts.insert(zealot().id, dealing_scripts(playable_first));
        register_scripts(scripts);
        held
    }

    fn ranked_def_ids(scored: &[Scored]) -> Vec<String> {
        scored.iter().map(|entry| entry.def.id.clone()).collect()
    }

    #[test]
    fn r7407000_a_card_its_player_could_not_play_after_the_refresh_arrives_after_every_card_they_could() {
        let Holding { state, zealot_id, .. } = dealing("r7407000-dead", true);
        let asked = || json_as(json!({ "selfDefId": zealot().id }));
        let ranked = ranked_def_ids(&rank_perfect_hand(&state, P1, asked()));
        assert_ne!(
            ranked.last(),
            Some(&dear().id),
            "the scorer ranks the 9-cost body above a card its player could play"
        );
        let dealt = ranked_def_ids(&deal_perfect_hand(&state, P1, asked(), usize::MAX));
        assert_eq!(sorted(dealt.clone()), sorted(ranked));
        assert_eq!(dealt.first(), Some(&big_body().id));
        assert_eq!(dealt.last(), Some(&dear().id), "every other card is playable");
        for count in 0..=dealt.len() {
            let top = ranked_def_ids(&deal_perfect_hand(&state, P1, asked(), count));
            assert_eq!(top, dealt[..count], "the top {count} are the whole deal's first");
        }
        let after = cast(&state, &zealot_id).state;
        let hand = p1_hand_def_ids(&after);
        assert_eq!(hand, dealt.into_iter().take(2).collect::<Vec<_>>());
        assert!(!hand.contains(&dear().id));
        // Read after the Refresh: the zealot left 0 mana.
        assert_eq!(after.players.p1.mana.current, 4);
    }

    #[test]
    fn r7407000_r767000_without_playable_first_the_hand_is_the_ranking_as_it_stands() {
        let Holding { state, zealot_id, .. } = dealing("r7407000-kept", false);
        let mut spent = state.clone();
        spent.players.p1.mana.current = 0;
        let expected: Vec<String> = rank_ids(&spent, false).into_iter().take(2).collect();
        let hand = p1_hand_def_ids(&cast(&state, &zealot_id).state);
        assert_eq!(hand, expected);
    }

    #[test]
    fn r7407000_off_its_player_s_main_phase_the_deal_is_the_ranking() {
        let Holding { mut state, .. } = dealing("r7407000-off-turn", true);
        state.active = P2;
        let asked = || json_as(json!({ "selfDefId": zealot().id }));
        assert_eq!(
            ranked_def_ids(&deal_perfect_hand(&state, P1, asked(), usize::MAX)),
            ranked_def_ids(&rank_perfect_hand(&state, P1, asked()))
        );
    }
}
