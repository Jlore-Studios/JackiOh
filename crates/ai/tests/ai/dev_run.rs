//! SPEC §9.11, §12, R378: AI development run. Two AI pilots on spec resources, dealt as All Random, filed as
//! a development record. Small budget for tests; `cargo jackioh stats` plays full.

use std::sync::OnceLock;

use jackioh_ai::{
    AI_BUDGET, AI_DEV_RUN, AiDeckOptions, DevRunOptions, MatchHooks, SearchBudget, SeatController,
    attach_swing_turns, build_ai_deck, dev_game_config, dev_game_record, dev_record_id,
    forced_dev_game_config, play_match, swing_turns,
};
use jackioh_engine::testkit::{
    CardStatsFilter, DECK_SIZE, DEFAULT_CARD_STATS_FILTER, FoldArgs, GameRecord, PerPlayer, PilotFilter,
    PlayerId, SourceFilter, card_stats, create_rng, json, json_as, registered_catalog, summarize_game,
    validate_deck,
};

use super::support::register_cards;

const QUICK: SearchBudget = SearchBudget {
    nodes: 30,
    lethal_nodes: 10,
    determinizations: 1,
    beam_width: 1,
    root_branching: 6,
    branching: 2,
    max_depth: 2,
    finalists: 1,
};

// A pure crate reads data at compile time only (rule 4).
const GENERATION_JSON: &str = include_str!("../../generation.json");
const HAND_HISTORY: &str = include_str!("../../../../training/history/hand.jsonl");

fn assert_matches_object(record: &GameRecord, fields: serde_json::Value) {
    let written = serde_json::to_value(record).expect("a record serializes");
    for (key, value) in fields.as_object().expect("an object literal") {
        assert_eq!(&written[key], value, "{key}");
    }
}

mod the_ais_development_run_9_11 {
    use super::*;

    /// The options of the `dev-test` series on patch `v0.2.3`, no commit.
    fn dev_test_options() -> DevRunOptions {
        DevRunOptions {
            series: "dev-test".to_string(),
            patch: "v0.2.3".to_string(),
            budget: Some(QUICK),
            force: None,
            even: None,
            commit: None,
        }
    }

    fn play_first(options: &DevRunOptions) -> Option<GameRecord> {
        register_cards();
        dev_game_record(1, options)
    }

    /// `dev-test:1`'s record, played once for the tests that read it.
    fn first_record() -> &'static Option<GameRecord> {
        static RECORD: OnceLock<Option<GameRecord>> = OnceLock::new();
        RECORD.get_or_init(|| play_first(&dev_test_options()))
    }

    /// The same game played again from the same options, which the determinism checks compare.
    fn repeated_record() -> &'static Option<GameRecord> {
        static RECORD: OnceLock<Option<GameRecord>> = OnceLock::new();
        RECORD.get_or_init(|| play_first(&dev_test_options()))
    }

    /// The same game filed for the next patch, `v0.2.3b`, by a build with a commit.
    fn next_patch_record() -> &'static Option<GameRecord> {
        static RECORD: OnceLock<Option<GameRecord>> = OnceLock::new();
        RECORD.get_or_init(|| {
            play_first(&DevRunOptions {
                patch: "v0.2.3b".to_string(),
                commit: Some("0123abc".to_string()),
                ..dev_test_options()
            })
        })
    }

    #[test]
    fn r378_deals_game_n_as_all_random_deals_it_to_two_ai_seats_on_this_specs_resources() {
        register_cards();
        let config = dev_game_config(7, AI_DEV_RUN.series, None);
        assert_eq!(config.seed, format!("{}:7", AI_DEV_RUN.series));
        // R258: the server's deal, `${seed}:p1-deck` and `${seed}:p2-deck`, nothing banned.
        let unbanned: AiDeckOptions = json_as(json!({ "banned": [] }));
        assert_eq!(
            config.decks,
            (
                build_ai_deck(
                    &mut create_rng(&format!("{}:p1-deck", config.seed), 0),
                    DECK_SIZE,
                    &unbanned
                ),
                build_ai_deck(
                    &mut create_rng(&format!("{}:p2-deck", config.seed), 0),
                    DECK_SIZE,
                    &unbanned
                ),
            )
        );
        assert!(config.handicaps.is_none());
        assert_eq!(
            config.controllers,
            PerPlayer::new(
                SeatController::Ai {
                    budget: Some(AI_BUDGET),
                    skill: None,
                },
                SeatController::Ai {
                    budget: Some(AI_BUDGET),
                    skill: None,
                },
            )
        );
        assert_ne!(dev_game_config(7, "other", None).decks, config.decks);
    }

    #[test]
    fn r2777003_no_development_game_gives_either_seat_a_medium_or_hard_handicap() {
        // The card figures count only Easy and ladder games: a development game's seats play on the Easy
        // tier's resources (R180), forced runs included.
        register_cards();
        for n in 1..=4 {
            assert!(dev_game_config(n, AI_DEV_RUN.series, None).handicaps.is_none());
            assert!(
                forced_dev_game_config(n, AI_DEV_RUN.series, None, "core-001")
                    .handicaps
                    .is_none()
            );
        }
    }

    #[test]
    fn r1367000_a_run_files_the_build_that_played_it_with_its_ai_generation() {
        let generation = jackioh_ai::ai_generation();
        assert!(generation.is_some(), "generation.json holds the generation");
        let record = next_patch_record().as_ref().expect("the game finished");
        assert_eq!(
            record.build,
            Some(jackioh_engine::RecordBuild {
                commit: "0123abc".to_string(),
                ai_generation: generation,
            })
        );
        let plain = first_record().as_ref().expect("the game finished");
        assert_eq!(plain.build, None);
    }

    #[test]
    fn r4921000_the_ai_without_its_learned_evaluation_is_generation_14_and_hand_jsonl_holds_its_line() {
        let held: serde_json::Value = serde_json::from_str(GENERATION_JSON).expect("generation.json parses");
        assert_eq!(
            jackioh_ai::ai_generation(),
            Some(14),
            "generation 14 is #4921's; a later generation moves this test with its own ruling"
        );
        let last = HAND_HISTORY
            .lines()
            .rev()
            .find(|line| !line.trim().is_empty())
            .expect("hand.jsonl holds a line");
        let line: serde_json::Value = serde_json::from_str(last).expect("hand.jsonl's last line parses");
        // `shadowBan` is left out: sweep.yml rewrites it in generation.json alone, so the history keeps its
        // 0.
        for key in [
            "generation",
            "lane",
            "parent",
            "tree",
            "vsRandom",
            "vsParent",
            "parentShadowBan",
            "date",
        ] {
            assert_eq!(line[key], held[key], "{key}");
        }
        assert_eq!(held["lane"], "hand");
        assert!(held["vsRandom"].is_null() && held["vsParent"].is_null());
        assert_eq!(line["shadowBan"], 0);
    }

    #[test]
    fn r4552000_a_development_record_carries_one_row_per_turn() {
        let record = first_record().as_ref().expect("the game finished");
        let mut turns: Vec<i32> = Vec::new();
        for (seat, summary) in record.game.seats.iter() {
            let rows = summary.swing_turns.as_ref().expect("each seat carries its rows");
            assert!(!rows.is_empty(), "{seat:?} took a turn");
            assert!(
                rows.windows(2).all(|pair| pair[0].turn < pair[1].turn),
                "{rows:?}"
            );
            turns.extend(rows.iter().map(|row| row.turn));
        }
        turns.sort_unstable();
        assert!(turns.windows(2).all(|pair| pair[0] < pair[1]), "{turns:?}");
        assert!(turns.last().is_some_and(|turn| *turn <= record.game.turns));
        assert_eq!(repeated_record().as_ref(), Some(record));
    }

    #[test]
    fn r378_files_each_finished_game_as_a_development_record_of_the_patch_it_tests() {
        register_cards();
        let options = dev_test_options();
        let records: Vec<Option<GameRecord>> = vec![first_record().clone(), dev_game_record(2, &options)];

        for (at, record) in records.iter().enumerate() {
            let n = at as i32 + 1;
            let record = record
                .as_ref()
                .unwrap_or_else(|| panic!("dev-test:{n} did not finish"));
            let config = dev_game_config(n, &options.series, options.budget);
            assert_matches_object(
                record,
                json!({
                    "id": format!("dev:v0.2.3:dev-test:{n}"),
                    "source": "dev",
                    "mode": "random",
                    "patch": "v0.2.3",
                    "pilots": { "p1": "ai", "p2": "ai" },
                }),
            );
            // The game half is the engine's reading of the game the AI played, with its turn rows (R4552000).
            let played = play_match(&config, &mut MatchHooks::default());
            let args = json_as::<FoldArgs>(json!({
                "seed": config.seed,
                "decks": config.decks,
                "log": played.log,
            }));
            let mut summary = summarize_game(&args);
            if let Some(game) = summary.as_mut() {
                attach_swing_turns(game, swing_turns(&args).expect("a finished game has rows"));
            }
            assert_eq!(Some(record.game.clone()), summary);
            assert_eq!(
                Some(record.game.winner),
                played.result.map(|result| result.winner)
            );
            assert_eq!(record.game.seats.p1.deck, config.decks.0);
        }
        assert_eq!(*repeated_record(), records[0]);
        let next_patch = next_patch_record();
        let next = next_patch.as_ref().expect("the game finished");
        assert_matches_object(
            next,
            json!({ "id": "dev:v0.2.3b:dev-test:1", "patch": "v0.2.3b" }),
        );
        assert_ne!(
            next_patch.as_ref().map(|record| record.id.clone()),
            records[0].as_ref().map(|record| record.id.clone())
        );
        assert_eq!(
            Some(dev_record_id("v0.2.3", "dev-test:1")),
            records[0].as_ref().map(|record| record.id.clone())
        );

        let finished: Vec<GameRecord> = records.into_iter().flatten().collect();
        assert_eq!(card_stats(&finished, &DEFAULT_CARD_STATS_FILTER).games, 0);
        let dev = CardStatsFilter {
            source: SourceFilter::Dev,
            ..DEFAULT_CARD_STATS_FILTER
        };
        assert_eq!(card_stats(&finished, &dev).games, 2);
        let dev_humans = CardStatsFilter {
            source: SourceFilter::Dev,
            pilot: PilotFilter::Human,
            ..DEFAULT_CARD_STATS_FILTER
        };
        assert_eq!(card_stats(&finished, &dev_humans).games, 0);
    }

    /// The card the R1284000 tests force: a Core card, deckable on every build.
    const FORCED: &str = "core-090";

    #[test]
    fn r1284000_a_forced_run_deals_the_card_to_p1_in_odd_games_and_p2_in_even_ones() {
        register_cards();
        let series = "dev-force-core-090";
        let banned: AiDeckOptions = json_as(json!({ "banned": [FORCED] }));
        for n in 1..=20 {
            let config = forced_dev_game_config(n, series, None, FORCED);
            let plain = dev_game_config(n, series, None);
            let (holder, other, held_seat) = if n % 2 == 1 {
                (&config.decks.0, &config.decks.1, PlayerId::P1)
            } else {
                (&config.decks.1, &config.decks.0, PlayerId::P2)
            };
            let count = |deck: &[String]| deck.iter().filter(|id| id.as_str() == FORCED).count();
            assert_eq!(
                (count(holder), count(other)),
                (1, 0),
                "game {n}: {held_seat:?} holds it"
            );
            for deck in [holder, other] {
                assert!(
                    validate_deck(deck, registered_catalog(), "deck", DECK_SIZE).is_ok(),
                    "game {n}: a deck is not {DECK_SIZE} distinct deck-legal cards"
                );
            }
            // R258's deal with the card banned: the other seat's deck whole, the holder's but one slot.
            let seat_of = |seat: &str| {
                build_ai_deck(
                    &mut create_rng(&format!("{}:{seat}-deck", config.seed), 0),
                    DECK_SIZE,
                    &banned,
                )
            };
            let (dealt_holder, dealt_other) = match held_seat {
                PlayerId::P1 => (seat_of("p1"), seat_of("p2")),
                PlayerId::P2 => (seat_of("p2"), seat_of("p1")),
            };
            assert_eq!(other, &dealt_other, "game {n}");
            let replaced: Vec<usize> = (0..holder.len())
                .filter(|at| holder[*at] != dealt_holder[*at])
                .collect();
            assert_eq!(replaced.len(), 1, "game {n}");
            assert_eq!(holder[replaced[0]], FORCED, "game {n}");
            assert_eq!(config.seed, plain.seed);
            assert_eq!(config.controllers, plain.controllers);
            assert_eq!(config.handicaps, plain.handicaps);
        }
    }

    #[test]
    fn r1284000_a_forced_record_lists_the_card_in_its_holders_deck_and_repeats_byte_for_byte() {
        register_cards();
        let options = DevRunOptions {
            series: "dev-test".to_string(),
            patch: "v0.2.3".to_string(),
            budget: Some(QUICK),
            force: Some(FORCED.to_string()),
            even: None,
            commit: None,
        };
        for n in [1, 2] {
            let record = dev_game_record(n, &options)
                .unwrap_or_else(|| panic!("dev-test:{n} did not finish with {FORCED} forced"));
            let config = forced_dev_game_config(n, &options.series, options.budget, FORCED);
            assert_eq!(
                (
                    record.game.seats.p1.deck.clone(),
                    record.game.seats.p2.deck.clone()
                ),
                config.decks,
                "game {n}"
            );
            assert_eq!(record.id, format!("dev:v0.2.3:dev-test:{n}"));
            let again = dev_game_record(n, &options).expect("the same game finishes again");
            assert_eq!(
                serde_json::to_string(&record).expect("a record serializes"),
                serde_json::to_string(&again).expect("a record serializes"),
                "game {n}"
            );
        }
    }
}

mod r9133000_an_even_run {
    use std::collections::BTreeMap;

    use jackioh_ai::{
        AI_DECK_GATED_SETS, DEV_NEW_CARD_WEIGHT, EvenDeal, dev_run_config, even_dev_game_config,
    };
    use jackioh_engine::testkit::{
        CardDef, CardType, CatalogQueryArgs, SHIPPED_SETS, query, query_cost, validate_deck,
    };

    use super::*;

    const SERIES: &str = "even-test";
    const GAMES: i32 = 1500;
    /// How far a group's mean count may sit from the mean of the cards it is held against.
    const TOLERANCE: f64 = 0.15;

    /// How many decks of `GAMES` even games hold each card.
    fn dealt(even: &EvenDeal) -> BTreeMap<String, u32> {
        let mut counts = BTreeMap::new();
        for n in 1..=GAMES {
            let config = even_dev_game_config(n, SERIES, None, even);
            for id in config.decks.0.into_iter().chain(config.decks.1) {
                *counts.entry(id).or_insert(0) += 1;
            }
        }
        counts
    }

    fn mean(counts: &BTreeMap<String, u32>, keep: impl Fn(&CardDef) -> bool) -> f64 {
        let held: Vec<f64> = query(&CatalogQueryArgs::default())
            .into_iter()
            .filter(|def| keep(def))
            .map(|def| f64::from(counts.get(&def.id).copied().unwrap_or(0)))
            .collect();
        assert!(!held.is_empty());
        held.iter().sum::<f64>() / held.len() as f64
    }

    #[test]
    fn r9133000_deals_every_kind_of_card_about_as_often_and_a_new_one_twice_as_often() {
        register_cards();
        // R1390: a set still gated is dealt to no deck; the newest one dealt stands for the new cards.
        let gated = |def: &CardDef| AI_DECK_GATED_SETS.contains(&def.set);
        let newest = SHIPPED_SETS
            .into_iter()
            .rfind(|set| !AI_DECK_GATED_SETS.contains(set))
            .expect("a set is dealt");
        let new = |def: &CardDef| def.set == newest;
        let even = EvenDeal {
            new_cards: query(&CatalogQueryArgs::default())
                .into_iter()
                .filter(|def| new(def))
                .map(|def| def.id.clone())
                .collect(),
        };
        let counts = dealt(&even);
        let old = mean(&counts, |def| !new(def) && !gated(def));
        let near = |name: &str, got: f64, want: f64| {
            assert!(
                (got / want - 1.0).abs() < TOLERANCE,
                "{name}: {got:.1}, not about {want:.1}"
            );
        };
        near("a new card", mean(&counts, new), old * DEV_NEW_CARD_WEIGHT);
        let unit = |def: &CardDef| def.type_ == CardType::Unit;
        near(
            "a Unit",
            mean(&counts, |def| !new(def) && !gated(def) && unit(def)),
            old,
        );
        near(
            "any other",
            mean(&counts, |def| !new(def) && !gated(def) && !unit(def)),
            old,
        );
        for cost in 0..=4 {
            near(
                &format!("a ({cost})"),
                mean(&counts, |def| !new(def) && !gated(def) && query_cost(def) == cost),
                old,
            );
        }
        near(
            "a (6) or more",
            mean(&counts, |def| !new(def) && !gated(def) && query_cost(def) >= 6),
            old,
        );
        // No card is left far behind, the few games of a test allowed for.
        for def in query(&CatalogQueryArgs::default())
            .into_iter()
            .filter(|def| !gated(def))
        {
            let count = f64::from(counts.get(&def.id).copied().unwrap_or(0));
            assert!(
                count > old / 4.0,
                "{} is in {count} decks, a card in {old:.1}",
                def.id
            );
        }
    }

    #[test]
    fn r9133000_every_even_deck_is_legal_and_the_same_for_its_number() {
        register_cards();
        let even = EvenDeal {
            new_cards: vec![FORCED_NEW.to_string()],
        };
        for n in 1..=50 {
            let config = even_dev_game_config(n, SERIES, None, &even);
            for deck in [&config.decks.0, &config.decks.1] {
                assert!(
                    validate_deck(deck, registered_catalog(), "deck", DECK_SIZE).is_ok(),
                    "game {n}"
                );
            }
            assert_eq!(config, even_dev_game_config(n, SERIES, None, &even));
            assert!(config.handicaps.is_none());
        }
    }

    const FORCED_NEW: &str = "core-090";

    #[test]
    fn r9133000_only_a_run_that_asks_is_dealt_evenly() {
        register_cards();
        let plain: DevRunOptions = json_as(json!({ "series": SERIES, "patch": "v0.2.3" }));
        let even = EvenDeal {
            new_cards: Vec::new(),
        };
        let asked = DevRunOptions {
            even: Some(even.clone()),
            ..plain.clone()
        };
        for n in 1..=20 {
            assert_eq!(dev_run_config(n, &plain), dev_game_config(n, SERIES, None));
            assert_eq!(
                dev_run_config(n, &asked),
                even_dev_game_config(n, SERIES, None, &even)
            );
            assert_ne!(dev_run_config(n, &asked).decks, dev_run_config(n, &plain).decks);
        }
    }
}
