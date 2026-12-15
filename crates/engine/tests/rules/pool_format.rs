//! R6369000: a format game's random pools prefer its sets, fall back to every set, and top up a draw of
//! several. Fixtures: `pf-` cost-9 Units of five sets, pooled by id; cost-0 Core Spells as verbs.

use std::panic::{AssertUnwindSafe, catch_unwind};

use jackioh_engine::catalog::{pool_format, pool_held, query, roll_weighted, with_pool_hold};
use jackioh_engine::config::{MarketLot, MarketPool, RollOdds};
use jackioh_engine::effects::{add_random_from_catalog, discover_from_catalog, transform_random};
use jackioh_engine::marketplace::roll_offers;
use jackioh_engine::resources::roll_resource;
use jackioh_engine::rng::Rng;
use jackioh_engine::subsystems::glitch::reset_match;
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::catalog::{spell_def, unit_def, vanilla_deck};
use crate::rules::fixtures::harness::{act, both, run_as_p1, setup_catalog, sink_for};

const SEEDS: usize = 40;

const CORE_A: &str = "pf-core-a";
const CORE_B: &str = "pf-core-b";
const CORE_C: &str = "pf-core-c";
const CORE_D: &str = "pf-core-d";
const CLASSIC_A: &str = "pf-classic-a";
const CLASSIC_PLUS_A: &str = "pf-classicplus-a";
const MED_A: &str = "pf-med-a";
const MED_B: &str = "pf-med-b";
const STINKY_A: &str = "pf-stinky-a";
const STINKY_B: &str = "pf-stinky-b";
const CORE_LEGEND: &str = "pf-core-legend";
const MED_LEGEND: &str = "pf-med-legend";
const RES_CORE: &str = "pf-res-core";
const RES_MED: &str = "pf-res-med";

const UNITS: [(&str, &str, &str); 12] = [
    (CORE_A, "Core", "Common"),
    (CORE_B, "Core", "Common"),
    (CORE_C, "Core", "Common"),
    (CORE_D, "Core", "Common"),
    (CLASSIC_A, "Classic", "Common"),
    (CLASSIC_PLUS_A, "Classic+", "Common"),
    (MED_A, "Meditative", "Common"),
    (MED_B, "Meditative", "Common"),
    (STINKY_A, "Stinkyscape", "Common"),
    (STINKY_B, "Stinkyscape", "Common"),
    (CORE_LEGEND, "Core", "Legendary"),
    (MED_LEGEND, "Meditative", "Legendary"),
];

/// Four Core cards and four from other sets.
const SPAN: [&str; 8] = [CORE_A, CORE_B, CORE_C, CORE_D, MED_A, MED_B, STINKY_A, STINKY_B];
/// Two Core cards and four from other sets.
const TWO_FITS: [&str; 6] = [CORE_A, CORE_B, MED_A, MED_B, STINKY_A, STINKY_B];
/// No Core card: a random Prime in the Core format.
const NO_CORE: [&str; 4] = [MED_A, MED_B, STINKY_A, STINKY_B];
/// One Classic and one Classic+ card, and two outside the Classic format.
const CLASSIC_SPAN: [&str; 4] = [CLASSIC_A, CLASSIC_PLUS_A, MED_A, STINKY_A];

fn pool(ids: &[&str]) -> Value {
    json!({ "defId": ids })
}

fn verbs() -> Vec<(&'static str, Script)> {
    vec![
        (
            "pf-discover",
            Script {
                cry: Some(hook(|_| {
                    vec![discover_from_catalog(json_as(
                        json!({ "step": "picked", "query": pool(&SPAN) }),
                    ))]
                })),
                resume: [("picked", hook(|_| vec![]))].into_iter().collect(),
                ..Script::default()
            },
        ),
        (
            "pf-add",
            Script {
                cry: Some(hook(|_| {
                    vec![add_random_from_catalog(json_as(
                        json!({ "query": pool(&SPAN), "count": 3 }),
                    ))]
                })),
                ..Script::default()
            },
        ),
    ]
}

fn register() {
    setup_catalog();
    let mut catalog = registered_catalog().clone();
    for (n, (id, set, rarity)) in UNITS.iter().enumerate() {
        let unit = unit_def(
            6369 + n as i32,
            json!({ "id": id, "set": set, "rarity": rarity, "cost": 9 }),
        );
        catalog.insert(unit.id.clone(), unit);
    }
    for (n, (id, _)) in verbs().iter().enumerate() {
        let verb = spell_def(6390 + n as i32, json!({ "id": id, "cost": 0 }));
        catalog.insert(verb.id.clone(), verb);
    }
    for (n, (id, set)) in [(RES_CORE, "Core"), (RES_MED, "Meditative")].iter().enumerate() {
        let resource = spell_def(
            6395 + n as i32,
            json!({
                "id": id,
                "set": set,
                "tags": ["Token"],
                "rarity": "Token",
                "printedRarity": "Common",
                "token": true,
                "cost": 0,
                "resource": {
                    "rarity": "Common",
                    "base": { "sellMin": 1, "sellMax": 3, "buy": 3 },
                    "radiant": { "sellMin": 10, "sellMax": 20, "buy": 20 },
                },
            }),
        );
        catalog.insert(resource.id.clone(), resource);
    }
    register_catalog(catalog);
    let mut scripts = registered_scripts().clone();
    for (id, script) in verbs() {
        scripts.insert(id.to_string(), both(script));
    }
    register_scripts(scripts);
}

fn options(seed: &str, format: Option<Format>, hold: bool) -> CreateGameOptions {
    CreateGameOptions {
        seed: seed.to_string(),
        decks: (vanilla_deck(DECK_SIZE, 1), vanilla_deck(DECK_SIZE, 21)),
        handicaps: hold.then_some(PerPlayerOpt {
            p1: Some(Handicap {
                pool_hold: Some(true),
                ..HUMAN_HANDICAP
            }),
            p2: None,
        }),
        format,
        ..Default::default()
    }
}

/// p1's main phase, turn 1, in `format` (and held when `hold`).
fn playing(seed: &str, format: Option<Format>, hold: bool) -> GameState {
    register();
    let mut state = begin_game(&create_game(&options(seed, format, hold))).state;
    assert_eq!(pool_format(), None, "begin_game puts the format back");
    for player in [P1, P2] {
        let keep = state.players[player]
            .hand
            .iter()
            .map(|card| card.id.clone())
            .collect();
        state = act(
            &state,
            ActionInput {
                body: ActionBody::Mulligan { keep },
                player_id: player,
            },
        );
    }
    state.players.p1.auto_end_turn = Some(false);
    state
}

fn played(seed: &str, format: Option<Format>, verb: &str) -> GameState {
    let mut state = playing(seed, format, false);
    let card = state::new_instance(&mut state, verb, P1, Zone::Hand { player: P1 });
    state.players.p1.hand.push(card.clone());
    let next = act(
        &state,
        ActionInput {
            body: json_as(json!({ "type": "play", "instanceId": card.id })),
            player_id: P1,
        },
    );
    assert_eq!(pool_format(), None, "reduce puts the format back");
    next
}

fn set_of(id: &str) -> SetName {
    find_def(None, id).expect("a fixture").set
}

fn offered(state: &GameState) -> Vec<String> {
    state
        .pending
        .as_ref()
        .expect("the Discover prompt")
        .options
        .iter()
        .map(|option| option.key.trim_start_matches("mode:").to_string())
        .collect()
}

fn generated_in_hand(state: &GameState) -> Vec<String> {
    state
        .players
        .p1
        .hand
        .iter()
        .map(|card| card.def_id.clone())
        .filter(|id| UNITS.iter().any(|(unit, _, _)| unit == id))
        .collect()
}

/// `effect` run as p1's under `state`'s hold and format, as a step runs it.
fn run_held(state: &mut GameState, effect: Effect) {
    let held = state.clone();
    with_pool_hold(&held, || {
        run_as_p1(state, effect);
    });
}

fn core(id: &str) -> bool {
    set_of(id) == SetName::Core
}

mod r6369000_a_format_games_pools_prefer_its_sets {
    use super::*;

    #[test]
    fn r6369000_a_discover_in_a_core_game_offers_only_core_cards_and_without_a_format_reaches_other_sets() {
        let mut unformatted_left = 0;
        for n in 0..SEEDS {
            let seed = format!("r6369000-discover-{n}");
            let formatted = offered(&played(&seed, Some(Format::Core), "pf-discover"));
            assert_eq!(
                formatted.len(),
                DISCOVER_OPTIONS as usize,
                "{seed}: {formatted:?}"
            );
            assert!(formatted.iter().all(|id| core(id)), "{seed}: {formatted:?}");
            let plain = offered(&played(&seed, None, "pf-discover"));
            if plain.iter().any(|id| !core(id)) {
                unformatted_left += 1;
            }
        }
        assert!(
            unformatted_left > 0,
            "a game with no format offers other sets' cards"
        );
    }

    #[test]
    fn r6369000_an_add_random_in_a_core_game_gives_only_core_cards_and_without_a_format_reaches_other_sets() {
        let mut unformatted_left = 0;
        for n in 0..SEEDS {
            let seed = format!("r6369000-add-{n}");
            let formatted = generated_in_hand(&played(&seed, Some(Format::Core), "pf-add"));
            assert_eq!(formatted.len(), 3, "{seed}: {formatted:?}");
            assert!(formatted.iter().all(|id| core(id)), "{seed}: {formatted:?}");
            let plain = generated_in_hand(&played(&seed, None, "pf-add"));
            if plain.iter().any(|id| !core(id)) {
                unformatted_left += 1;
            }
        }
        assert!(
            unformatted_left > 0,
            "a game with no format adds other sets' cards"
        );
    }

    #[test]
    fn r6369000_a_transform_in_a_core_game_gives_only_core_cards_and_without_a_format_reaches_other_sets() {
        let mut unformatted_left = 0;
        for n in 0..SEEDS {
            for format in [Some(Format::Core), None] {
                let mut state = playing(&format!("r6369000-transform-{n}"), format, false);
                let old = state.players.p1.hand[0].clone();
                run_held(
                    &mut state,
                    transform_random(json_as(json!({ "instanceId": old.id, "query": pool(&SPAN) }))),
                );
                let now = generated_in_hand(&state);
                assert_eq!(now.len(), 1, "{format:?} {n}: {now:?}");
                match format {
                    Some(_) => assert!(core(&now[0]), "{n}: {now:?}"),
                    None if !core(&now[0]) => unformatted_left += 1,
                    None => {}
                }
            }
        }
        assert!(
            unformatted_left > 0,
            "a game with no format transforms into other sets' cards"
        );
    }

    #[test]
    fn r6369000_a_pool_with_no_core_fit_still_generates_from_other_sets_in_a_core_game() {
        let mut seen: IndexSet<String> = IndexSet::new();
        for n in 0..SEEDS {
            let mut state = playing(&format!("r6369000-no-fit-{n}"), Some(Format::Core), false);
            run_held(
                &mut state,
                add_random_from_catalog(json_as(json!({ "query": pool(&NO_CORE), "count": 1 }))),
            );
            let added = generated_in_hand(&state);
            assert_eq!(added.len(), 1, "{n}: the fallback still generates");
            seen.extend(added);
        }
        assert_eq!(seen.len(), NO_CORE.len(), "{seen:?}");
        let state = playing("r6369000-empty", Some(Format::Core), false);
        let empty = with_pool_hold(&state, || query(&json_as(json!({ "tags": ["Pancake"] }))));
        assert!(empty.is_empty());
    }

    #[test]
    fn r6369000_in_the_classic_format_a_pool_with_fits_never_leaves_its_sets() {
        let mut seen: IndexSet<String> = IndexSet::new();
        for n in 0..SEEDS {
            let mut state = playing(&format!("r6369000-classic-{n}"), Some(Format::Classic), false);
            run_held(
                &mut state,
                add_random_from_catalog(json_as(json!({ "query": pool(&CLASSIC_SPAN), "count": 1 }))),
            );
            seen.extend(generated_in_hand(&state));
            let ids: Vec<String> = with_pool_hold(&state, || {
                query(&json_as(pool(&CLASSIC_SPAN)))
                    .into_iter()
                    .map(|def| def.id.clone())
                    .collect()
            });
            assert_eq!(ids, vec![CLASSIC_A.to_string(), CLASSIC_PLUS_A.to_string()]);
        }
        assert_eq!(
            seen,
            [CLASSIC_A, CLASSIC_PLUS_A]
                .into_iter()
                .map(String::from)
                .collect::<IndexSet<_>>()
        );
    }
}

mod r6369000_a_draw_of_several_tops_up_from_the_whole_pool {
    use super::*;

    #[test]
    fn r6369000_a_discover_with_fewer_fits_than_options_offers_every_fit_then_tops_up_with_no_repeat() {
        let mut thirds: IndexSet<String> = IndexSet::new();
        for n in 0..SEEDS {
            let mut state = playing(&format!("r6369000-top-up-{n}"), Some(Format::Core), false);
            run_held(
                &mut state,
                discover_from_catalog(json_as(json!({ "step": "picked", "query": pool(&TWO_FITS) }))),
            );
            let offer = offered(&state);
            assert_eq!(offer.len(), DISCOVER_OPTIONS as usize, "{n}: {offer:?}");
            let distinct: IndexSet<&String> = offer.iter().collect();
            assert_eq!(distinct.len(), offer.len(), "{n}: no repeat in {offer:?}");
            for fit in [CORE_A, CORE_B] {
                assert!(
                    offer.contains(&fit.to_string()),
                    "{n}: every fit offered, {offer:?}"
                );
            }
            let others: Vec<&String> = offer.iter().filter(|id| !core(id)).collect();
            assert_eq!(others.len(), 1, "{n}: one from the whole pool, {offer:?}");
            thirds.insert(others[0].clone());
        }
        assert!(
            thirds.len() > 1,
            "the top-up is drawn from every other set's card: {thirds:?}"
        );
    }

    #[test]
    fn r6369000_a_unique_draw_run_tops_up_from_every_set_once_the_formats_fits_are_drawn() {
        for n in 0..SEEDS {
            let mut state = playing(&format!("r6369000-run-{n}"), Some(Format::Core), false);
            state.players.p1.hand.clear();
            run_held(
                &mut state,
                add_random_from_catalog(json_as(json!({ "query": pool(&TWO_FITS), "count": 5 }))),
            );
            let added = generated_in_hand(&state);
            assert_eq!(added.len(), 5, "{n}: {added:?}");
            let mut first: Vec<String> = added[..2].to_vec();
            first.sort();
            assert_eq!(
                first,
                vec![CORE_A.to_string(), CORE_B.to_string()],
                "{n}: {added:?}"
            );
            let rest: IndexSet<&String> = added[2..].iter().collect();
            assert_eq!(rest.len(), 3, "{n}: {added:?}");
            assert!(rest.iter().all(|id| !core(id)), "{n}: {added:?}");
        }
    }
}

mod r6369000_tables_lots_resources_and_win_rates_prefer_the_format {
    use super::*;

    const TABLE: &[RollOdds] = &[
        RollOdds {
            def_id: CORE_A,
            percent: 50,
        },
        RollOdds {
            def_id: MED_A,
            percent: 30,
        },
        RollOdds {
            def_id: CORE_B,
            percent: 20,
        },
    ];
    const NO_CORE_TABLE: &[RollOdds] = &[
        RollOdds {
            def_id: MED_A,
            percent: 50,
        },
        RollOdds {
            def_id: STINKY_A,
            percent: 50,
        },
    ];

    #[test]
    fn r6369000_a_weighted_table_leaves_out_entries_outside_the_format_and_rolls_the_whole_table_when_none_is_left()
     {
        let formatted = playing("r6369000-table", Some(Format::Core), false);
        let plain = playing("r6369000-table", None, false);
        let mut rolled: IndexMap<String, usize> = IndexMap::new();
        let mut fallback: IndexSet<String> = IndexSet::new();
        let mut plain_left = false;
        for n in 0..200 {
            let mut rng = Rng::new(&format!("r6369000-roll-{n}"), 0);
            let id = with_pool_hold(&formatted, || roll_weighted(&mut rng, TABLE, 0));
            assert_ne!(id, MED_A, "roll {n}");
            *rolled.entry(id).or_default() += 1;
            fallback.insert(with_pool_hold(&formatted, || {
                roll_weighted(&mut rng, NO_CORE_TABLE, 0)
            }));
            plain_left |= with_pool_hold(&plain, || roll_weighted(&mut rng, TABLE, 0)) == MED_A;
        }
        let a = rolled.get(CORE_A).copied().unwrap_or(0);
        let b = rolled.get(CORE_B).copied().unwrap_or(0);
        assert!(a > b && b > 0, "{rolled:?}");
        assert_eq!(fallback.len(), 2, "the whole table rolls: {fallback:?}");
        assert!(plain_left, "a game with no format rolls every entry");
    }

    #[test]
    fn r6369000_a_held_game_with_a_format_falls_back_to_the_held_pool() {
        const HELD_TABLE: &[RollOdds] = &[
            RollOdds {
                def_id: CORE_LEGEND,
                percent: 50,
            },
            RollOdds {
                def_id: MED_A,
                percent: 50,
            },
        ];
        let held = playing("r6369000-held", Some(Format::Core), true);
        assert!(state::holds_pools(&held));
        let ids: Vec<String> = with_pool_hold(&held, || {
            query(&json_as(pool(&[CORE_LEGEND, MED_A, MED_LEGEND])))
                .into_iter()
                .map(|def| def.id.clone())
                .collect()
        });
        // Both Legendaries held, no Core card is left.
        assert_eq!(ids, vec![MED_A.to_string()]);
        for n in 0..SEEDS {
            let mut rng = Rng::new(&format!("r6369000-held-roll-{n}"), 0);
            assert_eq!(
                with_pool_hold(&held, || roll_weighted(&mut rng, HELD_TABLE, 0)),
                MED_A
            );
            let mut state = playing(&format!("r6369000-held-add-{n}"), Some(Format::Core), true);
            run_held(
                &mut state,
                add_random_from_catalog(json_as(
                    json!({ "query": pool(&[CORE_LEGEND, MED_A, MED_LEGEND]), "count": 2 }),
                )),
            );
            assert_eq!(
                generated_in_hand(&state),
                vec![MED_A.to_string(), MED_A.to_string()],
                "{n}"
            );
        }
    }

    #[test]
    fn r6369000_marketplace_offers_prefer_the_format_and_top_up_from_the_whole_table() {
        const LOTS: &[MarketLot] = &[
            MarketLot {
                pool: MarketPool::Ids(&[MED_A, CORE_A, MED_B]),
                count: 1,
            },
            MarketLot {
                pool: MarketPool::Ids(&[STINKY_A, STINKY_B]),
                count: 9,
            },
        ];
        let formatted = playing("r6369000-market", Some(Format::Core), false);
        let plain = playing("r6369000-market", None, false);
        let mut plain_first_elsewhere = false;
        for n in 0..SEEDS {
            let mut rng = Rng::new(&format!("r6369000-offers-{n}"), 0);
            let offers = with_pool_hold(&formatted, || roll_offers(&formatted, &mut rng, LOTS, P1));
            let ids: Vec<&str> = offers.iter().map(|offer| offer.def_id.as_str()).collect();
            assert_eq!(ids.len(), MARKETPLACE_OFFERS_PER_TURN as usize, "{n}: {ids:?}");
            assert_eq!(ids[0], CORE_A, "{n}: {ids:?}");
            assert!(ids[1..].iter().all(|id| !core(id)), "{n}: {ids:?}");
            let plain_offers = with_pool_hold(&plain, || roll_offers(&plain, &mut rng, LOTS, P1));
            plain_first_elsewhere |= plain_offers[0].def_id != CORE_A;
        }
        assert!(plain_first_elsewhere, "a game with no format rolls by count");
    }

    #[test]
    fn r6369000_a_resource_roll_prefers_the_format() {
        let pool = [RES_CORE.to_string(), RES_MED.to_string()];
        let formatted = playing("r6369000-resource", Some(Format::Core), false);
        let elsewhere = playing("r6369000-resource", Some(Format::Stinkyscape), false);
        let plain = playing("r6369000-resource", None, false);
        let mut plain_seen: IndexSet<String> = IndexSet::new();
        let mut fallback_seen: IndexSet<String> = IndexSet::new();
        for n in 0..SEEDS {
            let mut rng = Rng::new(&format!("r6369000-resource-{n}"), 0);
            let rolled = with_pool_hold(&formatted, || roll_resource(&formatted, &mut rng, Some(&pool)));
            assert_eq!(rolled.as_deref(), Some(RES_CORE), "{n}");
            fallback_seen.extend(with_pool_hold(&elsewhere, || {
                roll_resource(&elsewhere, &mut rng, Some(&pool))
            }));
            plain_seen.extend(with_pool_hold(&plain, || {
                roll_resource(&plain, &mut rng, Some(&pool))
            }));
        }
        assert_eq!(plain_seen.len(), 2, "{plain_seen:?}");
        assert_eq!(fallback_seen.len(), 2, "{fallback_seen:?}");
    }

    fn row(id: &str, wins: i32) -> WinRateRow {
        WinRateRow {
            id: id.to_string(),
            wins,
            games: 40,
        }
    }

    #[test]
    fn r6369000_cn_and_na_tech_rank_within_the_format_and_a_kept_snapshot_keeps_its_ends() {
        // Other sets lead and trail; Core sits in the middle.
        let table = WinRateTable {
            patch: "v0.8.1".to_string(),
            source: WinRateSource::Provisional,
            cards: vec![
                row(MED_A, 40),
                row(MED_B, 39),
                row(STINKY_A, 38),
                row(STINKY_B, 37),
                row(CLASSIC_A, 36),
                row(CORE_A, 30),
                row(CORE_B, 25),
                row(CORE_C, 20),
                row(CORE_D, 15),
                row(CLASSIC_PLUS_A, 4),
                row(MED_LEGEND, 3),
                row(CORE_LEGEND, 2),
            ],
        };
        register();
        let mut options = options("r6369000-tech", Some(Format::Core), false);
        options.win_rates = Some(table.clone());
        let formatted = create_game(&options);
        let kept = formatted.win_rates.clone().expect("the kept snapshot");
        let ends = |state: &GameState| {
            with_pool_hold(state, || {
                (win_rate_leader(state, "none"), win_rate_trailer(state, &["none"]))
            })
        };
        assert_eq!(
            ends(&formatted),
            (Some(CORE_A.to_string()), Some(CORE_LEGEND.to_string()))
        );
        for id in [CORE_A, CORE_B, CORE_C, CORE_D, CORE_LEGEND] {
            assert!(kept.cards.iter().any(|row| row.id == id), "{id} kept");
        }
        let again = with_pool_hold(&formatted, || kept_for_game(&kept));
        assert_eq!(again, kept);
        let skipping = |table: &WinRateTable| {
            with_pool_hold(&formatted, || leader_of(table, WinRateRanking::Bound, &[CORE_A]))
        };
        assert_eq!(skipping(&kept), skipping(&table));
        assert_eq!(skipping(&kept), Some(CORE_B.to_string()));
        options.format = Some(Format::Stinkyscape);
        let stinky = create_game(&options);
        assert_eq!(
            ends(&stinky),
            (Some(STINKY_A.to_string()), Some(STINKY_B.to_string()))
        );
        options.format = None;
        let plain = create_game(&options);
        assert_eq!(
            ends(&plain),
            (Some(MED_A.to_string()), Some(CORE_LEGEND.to_string()))
        );
    }
}

mod r6369000_the_format_is_a_setup_input {
    use super::*;

    #[test]
    fn r6369000_the_format_is_kept_by_the_state_a_fold_a_summary_and_a_glitch_reset() {
        register();
        let live = begin_game(&create_game(&options(
            "r6369000-kept",
            Some(Format::Classic),
            false,
        )))
        .state;
        assert_eq!(live.format, Some(Format::Classic));
        let input = |format: Option<Format>| ReplayInput {
            seed: "r6369000-kept".into(),
            decks: (vanilla_deck(DECK_SIZE, 1), vanilla_deck(DECK_SIZE, 21)),
            format,
            ..Default::default()
        };
        assert_eq!(
            hash_state(&fold(&input(Some(Format::Classic))).state),
            hash_state(&live)
        );
        assert_ne!(hash_state(&fold(&input(None)).state), hash_state(&live));
        assert_eq!(
            recorded_start(&input(Some(Format::Classic))).format,
            Some(Format::Classic)
        );
        let round: ReplayInput =
            serde_json::from_value(serde_json::to_value(input(Some(Format::Classic))).expect("serializes"))
                .expect("parses");
        assert_eq!(round.format, Some(Format::Classic));
        let mut state = live;
        {
            let mut sink = sink_for(&mut state);
            reset_match(&mut sink);
        }
        assert_eq!(state.resets, Some(1));
        assert_eq!(state.format, Some(Format::Classic));
    }

    #[test]
    fn r6369000_a_game_with_no_format_stores_nothing() {
        register();
        let plain = create_game(&options("r6369000-none", None, false));
        assert_eq!(plain.format, None);
        let text = serde_json::to_string(&plain).expect("serializes");
        assert!(!text.contains("\"format\""), "nothing serialized");
        let input = serde_json::to_string(&ReplayInput::default()).expect("serializes");
        assert!(!input.contains("format"));
        let formatted = create_game(&options("r6369000-none", Some(Format::Core), false));
        assert!(
            serde_json::to_string(&formatted)
                .expect("serializes")
                .contains("\"format\":\"core\"")
        );
    }

    #[test]
    fn r6369000_the_hold_carries_the_format_for_one_call_and_puts_it_back() {
        let in_core = playing("r6369000-nested", Some(Format::Core), false);
        let held = playing("r6369000-nested", Some(Format::Classic), true);
        let plain = playing("r6369000-nested", None, false);
        assert_eq!(pool_format(), None, "outside every call");
        with_pool_hold(&in_core, || {
            assert_eq!(pool_format(), Some(Format::Core));
            assert!(!pool_held());
            with_pool_hold(&held, || {
                assert_eq!(pool_format(), Some(Format::Classic));
                assert!(pool_held(), "the rarity hold travels with the format");
            });
            with_pool_hold(&plain, || {
                assert_eq!(pool_format(), None, "the inner game has none")
            });
            assert_eq!(pool_format(), Some(Format::Core), "the outer format is put back");
            let result = reduce(&plain, &Action::new(ActionBody::EndTurn, P1, "r6369000-nested-1"));
            assert!(result.error.is_none());
            assert_eq!(pool_format(), Some(Format::Core), "and survives an inner reduce");
        });
        let caught = catch_unwind(AssertUnwindSafe(|| {
            with_pool_hold(&in_core, || {
                assert_eq!(pool_format(), Some(Format::Core));
                panic!("a step that panics");
            })
        }));
        assert!(caught.is_err());
        assert_eq!(pool_format(), None, "put back after the panic");
    }
}
