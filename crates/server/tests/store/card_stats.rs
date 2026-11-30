//! Card stats CLI tools (`src/cli/card_stats.rs`, SPEC §9.11, R377, R378, R1976000).

use std::path::PathBuf;

use indexmap::IndexMap;
use serde_json::{Value, json};

use jackioh_engine::wire::{GameRecord, GameSource, SourceFilter, StatsTotals, parse_game_record_lines};
use jackioh_server::cli::card_stats::{
    CardStatsOptions, card_stats_report, card_stats_versions, card_stats_window, parse_card_stats_args,
    render_card_stats, swing_text,
};
use jackioh_server::cli::export_records::{
    ExportOptions, export_records, parse_export_args, read_claim_counts, read_records, render_claim_counts,
    render_records,
};
use jackioh_server::cli::import_dev_records::{
    ImportArgs, batch_named, batch_of, import_dev_records, import_dev_records_totals_as,
    import_dev_records_totals_only, parse_import_args, run_file_path,
};
use jackioh_server::db::store::Db;
use jackioh_server::economy::practice::{ClaimBucket, ClaimRefusal};

/// `{ ...base, ...partial }` on two JSON objects.
fn spread(mut base: Value, partial: Value) -> Value {
    if let (Value::Object(into), Value::Object(from)) = (&mut base, partial) {
        for (key, value) in from {
            into.insert(key, value);
        }
    }
    base
}

fn game_record_json(id: &str, partial: Value) -> Value {
    spread(
        json!({
            "id": id,
            "source": "live",
            "mode": "bo1",
            "patch": "v0.2.3",
            "pilots": { "p1": "human", "p2": "human" },
            "game": {
                "first": "p1",
                "winner": "p1",
                "reason": "hero-death",
                "turns": 9,
                "seats": {
                    "p1": { "deck": ["core-001"], "opening": ["core-001"], "drawn": [], "played": ["core-001"] },
                    "p2": { "deck": ["core-002"], "opening": [], "drawn": ["core-002"], "played": [] }
                }
            }
        }),
        partial,
    )
}

fn record_of(value: Value) -> GameRecord {
    serde_json::from_value(value).expect("a well-formed game record")
}

fn game_record(id: &str, partial: Value) -> GameRecord {
    record_of(game_record_json(id, partial))
}

fn dev(id: &str, partial: Value) -> GameRecord {
    record_of(game_record_json(
        id,
        spread(
            json!({ "source": "dev", "mode": "random", "pilots": { "p1": "ai", "p2": "ai" } }),
            partial,
        ),
    ))
}

/// A record file as the build writes one, each line marked (R1371000).
fn lines(records: &[GameRecord]) -> String {
    records
        .iter()
        .map(jackioh_cards::versions::game_record_line)
        .collect::<Vec<_>>()
        .join("\n")
}

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|arg| (*arg).to_owned()).collect()
}

/// The ids `game_records` table holds, in table order.
async fn stored_ids(db: &Db) -> Vec<String> {
    let Db::Fake(data) = db else {
        panic!("these tests run on the fake store")
    };
    data.lock()
        .await
        .tables
        .game_records
        .iter()
        .map(|record| record.id.clone())
        .collect()
}

mod stats_cards_options {
    use super::*;

    fn filter_json(options: &CardStatsOptions) -> Value {
        serde_json::to_value(&options.filter).expect("a filter serializes")
    }

    #[test]
    fn r378_r807000_reads_the_merged_seats_of_live_games_of_every_mode_and_patch_when_it_names_nothing() {
        let options = parse_card_stats_args(&args(&[])).expect("no arguments parse");
        assert_eq!(
            filter_json(&options),
            json!({ "source": "live", "mode": null, "patch": null, "pilot": "unified" })
        );
        assert_eq!(options.card, None);
        assert!(!options.json);
    }

    #[test]
    fn r377_takes_any_combination_of_match_type_patch_and_pilot_and_one_card() {
        let options = parse_card_stats_args(&args(&[
            "--source=all",
            "--mode=random",
            "--patch=v0.2.3",
            "--pilot=ai",
            "--card=core-001",
            "--json",
        ]))
        .expect("every option parses");
        assert_eq!(
            filter_json(&options),
            json!({ "source": "all", "mode": "random", "patch": "v0.2.3", "pilot": "ai" })
        );
        assert_eq!(options.card.as_deref(), Some("core-001"));
        assert!(options.json);

        let human = parse_card_stats_args(&args(&["--pilot=human"])).expect("--pilot=human parses");
        assert_eq!(filter_json(&human)["pilot"], json!("human"));
        let dev = parse_card_stats_args(&args(&["--source=dev"])).expect("--source=dev parses");
        assert_eq!(filter_json(&dev)["source"], json!("dev"));
    }

    #[test]
    fn r807000_counts_every_seat_merged_unless_a_pilot_is_named() {
        for source in ["live", "dev", "all"] {
            let flag = format!("--source={source}");
            let options = parse_card_stats_args(&args(&[flag.as_str()])).expect("the source parses");
            assert_eq!(filter_json(&options)["pilot"], json!("unified"), "{flag}");
        }
        let named = parse_card_stats_args(&args(&["--source=dev", "--pilot=ai"])).expect("both parse");
        assert_eq!(filter_json(&named)["pilot"], json!("ai"));
    }

    fn refusal(argv: &[&str]) -> String {
        parse_card_stats_args(&args(argv))
            .expect_err("the arguments are refused")
            .to_string()
    }

    #[test]
    fn refuses_an_option_or_a_value_it_does_not_know_rather_than_reading_something_else() {
        assert!(refusal(&["--source=practice"]).contains("--source must be one of live, dev, all"));
        assert!(refusal(&["--mode=bo5"]).contains("--mode must be one of bo1, bo3, random"));
        assert!(refusal(&["--pilot=robot"]).contains("--pilot"));
        assert!(refusal(&["--deck=1"]).contains("Unrecognized option --deck"));
        assert!(refusal(&["--patch"]).contains("Unrecognized argument"));
        assert!(refusal(&["v0.2.3"]).contains("Unrecognized argument"));
    }

    #[test]
    fn r4552001_swing_prints_the_figures_after_the_table_and_never_with_json_or_window() {
        let options = parse_card_stats_args(&args(&["--swing"])).expect("--swing parses");
        assert!(options.swing);
        assert!(
            !parse_card_stats_args(&args(&[]))
                .expect("no arguments parse")
                .swing
        );
        assert!(refusal(&["--swing", "--json"]).contains("--swing prints a table"));
        assert!(refusal(&["--swing", "--window"]).contains("--swing prints a table"));
        // A live record whose p1 played core-001 on a turn its chance moved: the text names the card and
        // the typical card's Decisiveness.
        let mut record = game_record_json("swing-1", json!({}));
        record["game"]["seats"]["p1"]["swingTurns"] = json!([
            { "turn": 1, "eval": 0 },
            { "turn": 3, "eval": 2_000_000 },
        ]);
        record["game"]["seats"]["p1"]["playedTurns"] = json!([1]);
        let mut totals = StatsTotals::default();
        totals.fold(
            &jackioh_engine::wire::parse_game_record(&record).expect("a record"),
            false,
        );
        let text = swing_text(&totals, &options, &|_| None);
        assert!(text.contains("Decisiveness"), "{text}");
        assert!(text.contains("a typical card \u{b1}"), "{text}");
        assert!(text.contains("core-001"), "{text}");
    }
}

mod stats_cards_report {
    use super::*;

    async fn seeded() -> Db {
        let db = Db::fake();
        let mut winner_p2 = game_record_json("x", json!({}))["game"].clone();
        winner_p2["winner"] = json!("p2");
        let records = [
            game_record("live-1", json!({})),
            game_record("live-2", json!({ "patch": "v0.1.1" })),
            dev("dev:1", json!({})),
            dev("dev:2", json!({ "game": winner_p2 })),
        ];
        let mut tx = db.begin(None).await.expect("a transaction");
        for record in &records {
            tx.game_records_insert(record)
                .await
                .expect("the record is written");
        }
        tx.commit().await.expect("the records commit");
        db
    }

    fn options(argv: &[&str]) -> CardStatsOptions {
        parse_card_stats_args(&args(argv)).expect("the options parse")
    }

    /// The `inDeck` tally of `core-001`'s row, as JSON.
    fn first_in_deck(report: &jackioh_engine::wire::CardStatsReport) -> Value {
        let row = report
            .cards
            .iter()
            .find(|stats| stats.card == "core-001")
            .expect("core-001 has a row");
        serde_json::to_value(row).expect("a row serializes")["inDeck"].clone()
    }

    #[tokio::test]
    async fn r378_counts_a_development_run_only_when_it_is_asked_for_by_name() {
        let db = seeded().await;
        assert_eq!(
            card_stats_report(&db, &options(&[]))
                .await
                .expect("a report")
                .games,
            2
        );
        assert_eq!(
            card_stats_report(&db, &options(&["--source=dev"]))
                .await
                .expect("a report")
                .games,
            2
        );
        assert_eq!(
            card_stats_report(&db, &options(&["--source=all"]))
                .await
                .expect("a report")
                .games,
            4
        );
    }

    #[tokio::test]
    async fn r378_compares_a_pre_release_run_with_the_live_games_of_the_same_patch_one_query_each() {
        let db = seeded().await;
        let live = card_stats_report(&db, &options(&["--patch=v0.2.3"]))
            .await
            .expect("a report");
        let prerelease = card_stats_report(&db, &options(&["--patch=v0.2.3", "--source=dev"]))
            .await
            .expect("a report");
        assert_eq!(live.games, 1);
        assert_eq!(prerelease.games, 2);
        assert_eq!(first_in_deck(&live), json!({ "games": 1, "wins": 1, "draws": 0 }));
        assert_eq!(
            first_in_deck(&prerelease),
            json!({ "games": 2, "wins": 1, "draws": 0 })
        );
    }

    /// R1367000, R1368000: --window reads patch totals into each card window.
    #[tokio::test]
    async fn r1368000_window_reads_every_card_over_its_window_off_the_totals() {
        let db = seeded().await;
        let newest = options(&["--window"]);
        assert_eq!(newest.window.as_deref(), Some(jackioh_cards::catalog_version()));
        let at = options(&["--window=v0.2.3", "--card=core-001"]);
        let report = card_stats_window(&db, &at, "v0.2.3").await.expect("a report");
        assert_eq!(report.at, "v0.2.3");
        assert_eq!(report.patch.versions, ["v0.2.3"]);
        // The live game is short of the gate and v0.2.5 opens its window, so the development games pad it.
        assert_eq!(report.patch.live_games, 1);
        assert_eq!(report.cards.len(), 1);
        assert_eq!(report.cards[0].stats.card, "core-001");
        assert_eq!(report.cards[0].stats.in_deck.games, 3);
        let json = serde_json::to_string(&report).expect("serializes");
        assert_eq!(
            serde_json::from_str::<jackioh_engine::wire::WindowedReport>(&json).expect("reads back"),
            report
        );
        for refused in ["--patch=v0.2.3", "--source=dev", "--mode=bo1"] {
            assert!(
                parse_card_stats_args(&args(&["--window", refused])).is_err(),
                "{refused}"
            );
        }
    }

    /// R4675001: --versions sums each play version's span off the totals, as `GET /api/stats/versions` reads them.
    #[tokio::test]
    async fn r4675001_stats_cards_versions_sums_each_play_versions_span_off_the_totals() {
        let db = seeded().await;
        let one = options(&["--versions", "--card=core-001"]);
        assert!(one.versions);
        let table = card_stats_versions(&db, &one).await.expect("a table");
        let versions = jackioh_cards::deck_play_versions();
        let core: Vec<&jackioh_engine::wire::PlayVersion> = versions
            .iter()
            .filter(|version| version.card == "core-001")
            .collect();
        assert_eq!(
            table
                .versions
                .iter()
                .map(|row| row.id.as_str())
                .collect::<Vec<_>>(),
            core.iter().map(|version| version.id.as_str()).collect::<Vec<_>>()
        );
        let spanning = |at: &str| {
            core.iter()
                .find(|version| version.versions.iter().any(|version| version == at))
                .map(|version| version.id.as_str())
                .expect("a play version spans it")
        };
        let games = |table: &jackioh_engine::wire::PlayVersionTable, at: &str| {
            table
                .versions
                .iter()
                .find(|row| row.id == spanning(at))
                .map(|row| row.games)
                .expect("a row")
        };
        // v0.1.1 and v0.2.3 are one play version, a major apart: its two live games are short of the gate,
        // so the two development games count beside them.
        assert_eq!(spanning("v0.1.1"), spanning("v0.2.3"));
        assert_eq!(games(&table, "v0.2.3"), 4);
        assert_eq!(games(&table, jackioh_cards::catalog_version()), 0);
        // `--mode` names what it counts: the development games are All Random's.
        let bo1 = card_stats_versions(&db, &options(&["--versions", "--card=core-001", "--mode=bo1"]))
            .await
            .expect("a table");
        assert_eq!(games(&bo1, "v0.2.3"), 2);
        let text = jackioh_engine::wire::format_play_versions(&table);
        assert!(text.contains(&format!("{} ", spanning("v0.2.3"))), "{text}");
        for refused in ["--patch=v0.2.3", "--source=dev", "--window", "--window=v0.2.3"] {
            assert!(
                parse_card_stats_args(&args(&["--versions", refused])).is_err(),
                "{refused}"
            );
        }
    }

    /// The cards a report has rows for, by id.
    fn cards_of(report: &jackioh_engine::wire::CardStatsReport) -> Vec<&str> {
        report.cards.iter().map(|stats| stats.card.as_str()).collect()
    }

    #[tokio::test]
    async fn r807000_reads_a_live_game_merged_and_splits_its_sides_when_asked() {
        // A live game as `api::game_records` files one against a ladder bot (tests/api/bots.rs):
        // p1 a person holding core-001, p2 the bot holding core-002.
        let db = Db::fake();
        let record = game_record("live-bot", json!({ "pilots": { "p1": "human", "p2": "ai" } }));
        let mut tx = db.begin(None).await.expect("a transaction");
        tx.game_records_insert(&record)
            .await
            .expect("the record is written");
        tx.commit().await.expect("the record commits");

        let merged = card_stats_report(&db, &options(&[])).await.expect("a report");
        assert_eq!((merged.games, merged.decks), (1, 2));
        assert_eq!(cards_of(&merged), ["core-001", "core-002"]);
        let people = card_stats_report(&db, &options(&["--pilot=human"]))
            .await
            .expect("a report");
        assert_eq!((people.games, people.decks), (1, 1));
        assert_eq!(cards_of(&people), ["core-001"]);
        let bots = card_stats_report(&db, &options(&["--pilot=ai"]))
            .await
            .expect("a report");
        assert_eq!((bots.games, bots.decks), (1, 1));
        assert_eq!(cards_of(&bots), ["core-002"]);
        // A development query reads no live game, whoever piloted it.
        let dev = card_stats_report(&db, &options(&["--source=dev"]))
            .await
            .expect("a report");
        assert_eq!(dev.games, 0);
    }

    /// JS `line.split(/\s{2,}/)`: the line cut at every run of two or more whitespace characters.
    fn split_wide(line: &str) -> Vec<String> {
        let mut parts = Vec::new();
        let mut current = String::new();
        let mut gap = String::new();
        for ch in line.chars() {
            if ch.is_whitespace() {
                gap.push(ch);
                continue;
            }
            if gap.chars().count() >= 2 {
                parts.push(std::mem::take(&mut current));
            } else {
                current.push_str(&gap);
            }
            gap.clear();
            current.push(ch);
        }
        if gap.chars().count() >= 2 {
            parts.push(current);
            parts.push(String::new());
        } else {
            current.push_str(&gap);
            parts.push(current);
        }
        parts
    }

    #[tokio::test]
    async fn r377_prints_every_breakdown_of_one_card_named_with_its_games_beside_each_rate() {
        let db = seeded().await;
        let one = options(&["--card=core-001", "--patch=v0.2.3"]);
        let report = card_stats_report(&db, &one).await.expect("a report");
        assert_eq!(
            report
                .cards
                .iter()
                .map(|stats| stats.card.clone())
                .collect::<Vec<_>>(),
            vec!["core-001"]
        );

        let names = |card: &str| (card == "core-001").then(|| "Big D Fender".to_owned());
        let text = render_card_stats(&report, &one, &names);
        assert!(text.contains(
            "Card win rates: live games, every mode, patch v0.2.3, human and AI pilots (unified)."
        ));
        let row = text
            .split('\n')
            .find(|line| line.starts_with("core-001 Big D Fender"))
            .expect("core-001's row");
        assert_eq!(
            split_wide(row)[1..].to_vec(),
            vec![
                "100.0% (1)",
                "100.0% (1)",
                "100.0% (1)",
                "— (0)",
                "100.0% (1)",
                "— (0)",
                "— (0)",
                "— (0)",
                "— (0)",
                "—"
            ]
        );

        let absent = options(&["--card=core-099"]);
        let nobody = |_: &str| -> Option<String> { None };
        let absent_report = card_stats_report(&db, &absent).await.expect("a report");
        assert!(
            render_card_stats(&absent_report, &absent, &nobody)
                .contains("No deck the filter counts held core-099.")
        );
        let as_json = options(&["--json"]);
        let parsed: Value =
            serde_json::from_str(&render_card_stats(&report, &as_json, &nobody)).expect("--json prints JSON");
        assert_eq!(
            parsed,
            serde_json::to_value(&report).expect("a report serializes")
        );
    }

    /// R2089000: `stats-cards` prints the Created cards' table after the deck's and `--card` filters
    /// both alike.
    #[tokio::test]
    async fn r2089000_stats_cards_prints_and_filters_the_created_table() {
        let db = Db::fake();
        // p1 wins the first game having used a Rush Token, and loses the second having made one it
        // never used.
        let mut lost = game_record_json("x", json!({}))["game"].clone();
        lost["winner"] = json!("p2");
        lost["seats"]["p1"]["createdUnused"] = json!(["core-t-rush"]);
        let mut won = game_record_json("x", json!({}))["game"].clone();
        won["seats"]["p1"]["createdUsed"] = json!([{ "card": "core-t-rush", "turn": 2, "radiant": false }]);
        let records = [
            game_record("live-made-1", json!({ "game": won })),
            game_record("live-made-2", json!({ "game": lost })),
        ];
        let mut tx = db.begin(None).await.expect("a transaction");
        for record in &records {
            tx.game_records_insert(record)
                .await
                .expect("the record is written");
        }
        tx.commit().await.expect("the records commit");

        let every = options(&[]);
        let report = card_stats_report(&db, &every).await.expect("a report");
        assert_eq!(cards_of(&report), ["core-001", "core-002"]);
        let created: Vec<&str> = report.created.iter().map(|stats| stats.card.as_str()).collect();
        assert_eq!(created, ["core-t-rush"]);
        let names = |card: &str| (card == "core-t-rush").then(|| "Rush Token".to_owned());
        let text = render_card_stats(&report, &every, &names);
        let row = text
            .split('\n')
            .find(|line| line.starts_with("core-t-rush Rush Token"))
            .expect("the Rush Token's row");
        // Used, not used, used Radiant, used normal, and the Created delta.
        assert_eq!(
            split_wide(row)[1..].to_vec(),
            vec!["100.0% (1)", "0.0% (1)", "— (0)", "100.0% (1)", "+100.0"]
        );

        let one = options(&["--card=core-t-rush"]);
        let only = card_stats_report(&db, &one).await.expect("a report");
        assert!(only.cards.is_empty());
        assert_eq!(only.created.len(), 1);
        let text = render_card_stats(&only, &one, &names);
        assert!(text.contains("core-t-rush Rush Token"));
        assert!(!text.contains("No deck the filter counts held"));
        let deck_only = options(&["--card=core-001"]);
        assert!(
            card_stats_report(&db, &deck_only)
                .await
                .expect("a report")
                .created
                .is_empty()
        );

        let as_json = options(&["--json"]);
        let parsed: Value =
            serde_json::from_str(&render_card_stats(&report, &as_json, &names)).expect("--json prints JSON");
        assert_eq!(parsed["created"][0]["card"], json!("core-t-rush"));
        assert_eq!(
            parsed["created"][0]["createdNotPlayed"],
            json!({ "games": 1, "wins": 0, "draws": 0 })
        );
    }

    /// R4672003: `stats-cards --card` prints the card's variants table and its outputs table after its other
    /// tables, and `--json` writes both.
    #[tokio::test]
    async fn r4672003_stats_cards_card_prints_the_variants_and_outputs_tables_and_json_writes_them() {
        let db = Db::fake();
        // p1 wins having played its core-001 Radiant with one choice, used a Rush Token it made, and
        // picked core-003 of the two cards it offered.
        let mut game = game_record_json("x", json!({}))["game"].clone();
        let made_by = json!({ "card": "core-001", "radiant": true });
        game["seats"]["p1"]["playedRadiant"] = json!([true]);
        game["seats"]["p1"]["playedVariants"] = json!([{ "modes": ["bounce all enemy units"] }]);
        game["seats"]["p1"]["createdUsed"] =
            json!([{ "card": "core-t-rush", "turn": 2, "radiant": false, "source": made_by }]);
        game["seats"]["p1"]["picks"] =
            json!([{ "source": made_by, "offered": ["core-003", "core-004"], "picked": ["core-003"] }]);
        let mut tx = db.begin(None).await.expect("a transaction");
        tx.game_records_insert(&game_record("live-choices", json!({ "game": game })))
            .await
            .expect("the record is written");
        tx.commit().await.expect("the record commits");

        let one = options(&["--card=core-001"]);
        let report = card_stats_report(&db, &one).await.expect("a report");
        assert_eq!(
            report
                .choices
                .iter()
                .map(|row| row.card.as_str())
                .collect::<Vec<_>>(),
            ["core-001"]
        );
        let names = |card: &str| (card == "core-001").then(|| "Big D Fender".to_owned());
        let text = render_card_stats(&report, &one, &names);
        let (tables, choices) = text
            .split_once("\n\nVariants of core-001 Big D Fender:\n")
            .expect("the variants follow the card's other tables");
        assert!(
            tables
                .split('\n')
                .any(|line| line.starts_with("core-001 Big D Fender"))
        );
        let lines: Vec<&str> = choices.split('\n').collect();
        let variants = lines
            .iter()
            .position(|line| line.starts_with("Variant "))
            .expect("a header");
        assert_eq!(split_wide(lines[variants]), ["Variant", "Radiant", "Normal"]);
        assert_eq!(
            split_wide(lines[variants + 1]),
            ["bounce all enemy units", "100.0% (1)", "— (0)"]
        );
        assert_eq!(
            lines[variants + 2..variants + 4],
            ["", "Outputs of core-001 Big D Fender:"]
        );
        let outputs = lines
            .iter()
            .position(|line| line.starts_with("Made "))
            .expect("a header");
        assert_eq!(
            lines[outputs + 1..]
                .iter()
                .map(|line| split_wide(line))
                .collect::<Vec<_>>(),
            [
                ["core-003", "— (0)", "— (0)", "100.0% (1)", "100.0% (1)"],
                ["core-004", "— (0)", "— (0)", "100.0% (1)", "— (0)"],
                ["core-t-rush", "100.0% (1)", "— (0)", "— (0)", "— (0)"],
            ]
        );

        // A card nothing chose or made says so.
        let other = options(&["--card=core-002"]);
        let nobody = |_: &str| -> Option<String> { None };
        let text = render_card_stats(
            &card_stats_report(&db, &other).await.expect("a report"),
            &other,
            &nobody,
        );
        assert!(text.ends_with(
            "\n\nVariants of core-002:\nNo variant recorded.\n\nOutputs of core-002:\nNo output recorded."
        ));

        let as_json = options(&["--card=core-001", "--json"]);
        let parsed: Value =
            serde_json::from_str(&render_card_stats(&report, &as_json, &names)).expect("--json prints JSON");
        let won = json!({ "games": 1, "wins": 1, "draws": 0 });
        assert_eq!(
            parsed["choices"],
            json!([{
                "card": "core-001",
                "variants": { "bounce all enemy units": { "radiant": won } },
                "outputs": { "core-t-rush": { "radiant": won } },
                "offers": {
                    "core-003": { "offered": { "radiant": won }, "picked": { "radiant": won } },
                    "core-004": { "offered": { "radiant": won } },
                },
            }])
        );
        // No row the public report reads carries them.
        assert!(parsed["cards"][0].get("choices").is_none());
    }
}

mod stats_import {
    use super::*;

    #[tokio::test]
    async fn r378_adds_a_development_run_s_records_and_the_same_run_twice_adds_nothing_more() {
        let db = Db::fake();
        let run = [dev("dev:run:1", json!({})), dev("dev:run:2", json!({}))];
        let first = import_dev_records(&db, &format!("{}\n", lines(&run)))
            .await
            .expect("the run imports");
        assert_eq!((first.read, first.written, first.skipped), (2, 2, 0));
        let again = import_dev_records(&db, &lines(&run))
            .await
            .expect("the run imports again");
        assert_eq!((again.read, again.written, again.skipped), (2, 0, 2));
        assert_eq!(stored_ids(&db).await, vec!["dev:run:1", "dev:run:2"]);
    }

    async fn refusal(db: &Db, contents: &str) -> String {
        import_dev_records(db, contents)
            .await
            .expect_err("the file is refused")
            .to_string()
    }

    #[tokio::test]
    async fn r378_refuses_a_file_with_a_live_record_in_it_and_writes_none_of_it() {
        let db = Db::fake();
        let forged = lines(&[dev("dev:run:1", json!({})), game_record("forged-live", json!({}))]);
        assert!(
            refusal(&db, &forged)
                .await
                .contains("forged-live is a live record")
        );
        assert!(stored_ids(&db).await.is_empty());
        let half = format!("{}\n{{\"id\":\"half\"}}", lines(&[dev("dev:run:1", json!({}))]));
        assert!(refusal(&db, &half).await.starts_with("line 2: "));
        // A development record may not take the place of a live game, whose id is its match id.
        let misnamed = lines(&[
            dev("dev:run:1", json!({})),
            dev("5f0c3c1e-0000-4000-8000-000000000001", json!({})),
        ]);
        assert!(refusal(&db, &misnamed).await.contains("does not begin \"dev:\""));
        assert!(stored_ids(&db).await.is_empty());
    }

    #[tokio::test]
    async fn r1284000_refuses_a_file_with_a_forced_run_record_in_it_and_writes_none_of_it() {
        let db = Db::fake();
        let mixed = lines(&[
            dev("dev:run:1", json!({})),
            dev("dev:v0.2.3:dev-force-core-090:1", json!({})),
        ]);
        let refused = refusal(&db, &mixed).await;
        assert!(refused.contains("dev:v0.2.3:dev-force-core-090:1"), "{refused}");
        assert!(refused.contains("dev-force-core-090"), "{refused}");
        assert!(refused.contains("R1284000"), "{refused}");
        assert!(stored_ids(&db).await.is_empty());
        // A mistyped patch cannot hide a forced series: the id alone decides.
        let spoofed = lines(&[dev("dev:v0.2.3:dev-force-core-090:2", json!({"patch": "v9.9.9"}))]);
        let refused = refusal(&db, &spoofed).await;
        assert!(refused.contains("dev-force-core-090"), "{refused}");
        assert!(stored_ids(&db).await.is_empty());
    }

    /// The fake's totals and the batches `--totals-only` claimed.
    async fn totals_and_batches(db: &Db) -> (StatsTotals, IndexMap<String, usize>) {
        let Db::Fake(data) = db else {
            panic!("these tests run on the fake store")
        };
        let data = data.lock().await;
        (
            data.tables.stats_totals.clone(),
            data.tables.game_record_batches.clone(),
        )
    }

    /// The totals the records make, folded in memory.
    fn folded(records: &[GameRecord]) -> StatsTotals {
        let mut totals = StatsTotals::default();
        for record in records {
            totals.fold(record, true);
        }
        totals
    }

    fn dev_report(argv: &[&str]) -> CardStatsOptions {
        parse_card_stats_args(&args(argv)).expect("the options parse")
    }

    #[tokio::test]
    async fn r1976000_a_file_filed_as_totals_only_counts_once_reads_the_same_and_leaves_no_record() {
        let db = Db::fake();
        let won_by_p2 = json!({ "game": { "first": "p2", "winner": "p2", "reason": "hero-death", "turns": 7,
            "seats": {
                "p1": { "deck": ["core-001"], "opening": [], "drawn": ["core-001"], "played": [] },
                "p2": { "deck": ["core-002"], "opening": ["core-002"], "drawn": [], "played": ["core-002"] }
            } } });
        let run = [
            dev("dev:v0.2.3:gather:1", json!({})),
            dev("dev:v0.2.3:gather:2", won_by_p2),
        ];
        let text = lines(&run);

        let first = import_dev_records_totals_only(&db, &text)
            .await
            .expect("the file folds");
        assert_eq!(
            (first.read, first.folded, first.left_out, first.again),
            (2, 2, 0, false)
        );
        assert_eq!(first.batch, batch_of(&text));
        assert_eq!(first.batch.len(), 64);
        // No row per record: the file is the run's copy of every game.
        assert!(stored_ids(&db).await.is_empty());
        let (totals, batches) = totals_and_batches(&db).await;
        assert_eq!(totals, folded(&run));
        assert_eq!(
            batches,
            [(first.batch.clone(), 2)].into_iter().collect::<IndexMap<_, _>>()
        );

        // The same file again is the same batch: it folds nothing.
        let again = import_dev_records_totals_only(&db, &text)
            .await
            .expect("the file is read again");
        assert_eq!(
            (again.read, again.folded, again.left_out, again.again),
            (2, 0, 2, true)
        );
        assert_eq!(totals_and_batches(&db).await.0, folded(&run));

        // Every figure reads what the records imported a record at a time give.
        let rows = Db::fake();
        import_dev_records(&rows, &text).await.expect("the file imports");
        for argv in [
            &["--source=dev"][..],
            &["--source=dev", "--card=core-002", "--json"][..],
        ] {
            assert_eq!(
                card_stats_report(&db, &dev_report(argv)).await.expect("a report"),
                card_stats_report(&rows, &dev_report(argv))
                    .await
                    .expect("a report"),
                "{argv:?}"
            );
        }
    }

    #[tokio::test]
    async fn r1976000_leaves_out_a_record_imported_a_record_at_a_time_and_a_repeat_in_the_file() {
        let db = Db::fake();
        let one = dev("dev:v0.2.3:gather:1", json!({}));
        let two = dev("dev:v0.2.3:gather:2", json!({}));
        let three = dev("dev:v0.2.3:gather:3", json!({}));
        import_dev_records(&db, &lines(std::slice::from_ref(&one)))
            .await
            .expect("the record imports");
        let before = totals_and_batches(&db).await.0;

        let text = lines(&[one.clone(), two.clone(), three.clone(), two.clone()]);
        let outcome = import_dev_records_totals_only(&db, &text)
            .await
            .expect("the file folds");
        assert_eq!(
            (outcome.read, outcome.folded, outcome.left_out, outcome.again),
            (4, 2, 2, false)
        );
        assert_eq!(totals_and_batches(&db).await.0, folded(&[one, two, three]));
        assert_ne!(totals_and_batches(&db).await.0, before);
        assert_eq!(stored_ids(&db).await, vec!["dev:v0.2.3:gather:1"]);
    }

    #[tokio::test]
    async fn r1976000_refuses_what_a_record_at_a_time_refuses_and_claims_no_batch() {
        let db = Db::fake();
        for refused in [
            lines(&[dev("dev:run:1", json!({})), game_record("forged-live", json!({}))]),
            lines(&[dev("dev:v0.2.3:dev-force-core-090:1", json!({}))]),
            lines(&[dev("5f0c3c1e-0000-4000-8000-000000000001", json!({}))]),
        ] {
            assert!(import_dev_records_totals_only(&db, &refused).await.is_err());
        }
        assert_eq!(
            totals_and_batches(&db).await,
            (StatsTotals::default(), IndexMap::new())
        );
    }

    #[tokio::test]
    async fn r5335000_a_named_batch_folds_once_whatever_its_file_holds() {
        // gather-production.yml files each gather run into production as one file named for the run. A
        // part run again after that changes the run's file, and the name keeps it from folding twice.
        let db = Db::fake();
        let one = dev("dev:v0.2.3:gather:1", json!({}));
        let two = dev("dev:v0.2.3:gather:2", json!({}));
        let first = lines(std::slice::from_ref(&one));
        let batch = batch_named("gather-run:46125878731");
        assert_eq!(batch.len(), 64);
        assert_ne!(batch, batch_of(&first));
        assert_ne!(batch, batch_named("gather-run:46125878732"));

        let filed = import_dev_records_totals_as(&db, &first, batch.clone())
            .await
            .expect("the run's file folds");
        assert_eq!(
            (filed.folded, filed.again, filed.batch.as_str()),
            (1, false, batch.as_str())
        );

        let grown = lines(&[one.clone(), two]);
        let again = import_dev_records_totals_as(&db, &grown, batch.clone())
            .await
            .expect("the run's file is read again");
        assert_eq!((again.read, again.folded, again.again), (2, 0, true));
        let (totals, batches) = totals_and_batches(&db).await;
        assert_eq!(totals, folded(&[one]));
        assert_eq!(batches, [(batch, 1)].into_iter().collect::<IndexMap<_, _>>());
    }

    #[test]
    fn r5335000_stats_import_takes_a_batch_name_only_with_totals_only() {
        let argv = |words: &[&str]| words.iter().map(|word| (*word).to_owned()).collect::<Vec<_>>();
        assert_eq!(
            parse_import_args(&argv(&[
                "--totals-only",
                "--batch-name",
                "gather-run:7",
                "run.jsonl"
            ]))
            .expect("named"),
            ImportArgs {
                path: "run.jsonl".to_owned(),
                totals_only: true,
                batch_name: Some("gather-run:7".to_owned()),
            }
        );
        assert_eq!(
            parse_import_args(&argv(&["run.jsonl", "--totals-only"])).expect("unnamed"),
            ImportArgs {
                path: "run.jsonl".to_owned(),
                totals_only: true,
                batch_name: None,
            }
        );
        for refused in [
            &["--batch-name", "gather-run:7", "run.jsonl"][..],
            &["--totals-only", "--batch-name", "run.jsonl"][..],
            &["--totals-only", "run.jsonl", "--batch-name"][..],
            &["--totals-only", "--batch-name", "--totals-only", "run.jsonl"][..],
            &["--totals-only"][..],
            &["run.jsonl", "other.jsonl"][..],
            &["--totals", "run.jsonl"][..],
        ] {
            assert!(parse_import_args(&argv(refused)).is_err(), "{refused:?}");
        }
    }

    #[test]
    fn reads_a_relative_path_from_the_directory_the_command_was_started_in_where_ai_stats_out_wrote_it() {
        let init_cwd: IndexMap<String, String> = [("INIT_CWD".to_owned(), "/repo".to_owned())]
            .into_iter()
            .collect();
        let none: IndexMap<String, String> = IndexMap::new();
        assert_eq!(
            run_file_path("v0.2.3-dev.jsonl", &init_cwd, "/repo/apps/server"),
            PathBuf::from("/repo/v0.2.3-dev.jsonl")
        );
        assert_eq!(
            run_file_path("runs/a.jsonl", &none, "/repo/apps/server"),
            PathBuf::from("/repo/apps/server/runs/a.jsonl")
        );
        assert_eq!(
            run_file_path("/runs/a.jsonl", &init_cwd, "/repo/apps/server"),
            PathBuf::from("/runs/a.jsonl")
        );
    }
}

mod stats_export {
    use super::*;

    fn options(argv: &[&str]) -> ExportOptions {
        parse_export_args(&args(argv)).expect("the options parse")
    }

    fn refusal(argv: &[&str]) -> String {
        parse_export_args(&args(argv))
            .expect_err("the arguments are refused")
            .to_string()
    }

    /// Two live games, one of another patch and mode, and two development games, one with a human seat.
    async fn seeded() -> Db {
        let db = Db::fake();
        let records = [
            game_record("live-b", json!({})),
            game_record("live-a", json!({ "patch": "v0.1.1", "mode": "random" })),
            dev("dev:v0.2.3:dev:1", json!({})),
            dev(
                "dev:v0.2.3:dev:2",
                json!({ "pilots": { "p1": "human", "p2": "ai" } }),
            ),
        ];
        let mut tx = db.begin(None).await.expect("a transaction");
        for record in &records {
            tx.game_records_insert(record)
                .await
                .expect("the record is written");
        }
        tx.commit().await.expect("the records commit");
        db
    }

    async fn ids_read(db: &Db, argv: &[&str]) -> Vec<String> {
        let mut named = vec!["--out=unused.jsonl"];
        named.extend_from_slice(argv);
        read_records(db, &options(&named).query)
            .await
            .expect("the records are read")
            .into_iter()
            .map(|record| record.id)
            .collect()
    }

    #[test]
    fn r378_reads_live_games_of_every_mode_and_patch_when_it_names_only_a_file() {
        let read = options(&["--out=records.jsonl"]);
        assert_eq!(read.query.source, SourceFilter::Live);
        assert_eq!((read.query.mode, read.query.patch), (None, None));
        assert_eq!(read.out, PathBuf::from("records.jsonl"));

        let named = options(&[
            "--source=all",
            "--mode=random",
            "--patch=v0.2.3",
            "--out=/runs/all.jsonl",
        ]);
        assert_eq!(
            serde_json::to_value(&named.query).expect("a query serializes"),
            json!({ "source": "all", "mode": "random", "patch": "v0.2.3" })
        );
        assert_eq!(named.out, PathBuf::from("/runs/all.jsonl"));
    }

    #[test]
    fn refuses_a_call_without_a_file_and_an_option_or_a_value_it_does_not_know() {
        assert!(refusal(&[]).contains("--out=<file> is required"));
        assert!(refusal(&["--source=dev"]).contains("--out=<file> is required"));
        assert!(
            refusal(&["--out=a.jsonl", "--source=practice"])
                .contains("--source must be one of live, dev, all")
        );
        // The refusal carries stats-export's own usage, not stats-cards's.
        assert!(refusal(&["--out=a.jsonl", "--mode=bo5"]).contains("Usage: jackioh-server stats-export"));
        // The pilot is a seat's, and the card a report's: neither narrows which records are written.
        assert!(refusal(&["--out=a.jsonl", "--pilot=ai"]).contains("Unrecognized option --pilot"));
        assert!(refusal(&["--out=a.jsonl", "--card=core-001"]).contains("Unrecognized option --card"));
        assert!(refusal(&["--out=a.jsonl", "--json"]).contains("Unrecognized argument"));
        assert!(refusal(&["records.jsonl"]).contains("Unrecognized argument"));
    }

    #[tokio::test]
    async fn r378_writes_live_games_unless_a_development_run_is_asked_for_by_name() {
        let db = seeded().await;
        assert_eq!(ids_read(&db, &[]).await, vec!["live-a", "live-b"]);
        assert_eq!(
            ids_read(&db, &["--source=dev"]).await,
            vec!["dev:v0.2.3:dev:1", "dev:v0.2.3:dev:2"]
        );
        assert_eq!(
            ids_read(&db, &["--source=all"]).await,
            vec!["dev:v0.2.3:dev:1", "dev:v0.2.3:dev:2", "live-a", "live-b"]
        );
    }

    #[tokio::test]
    async fn r377_writes_the_records_stats_cards_reads_for_the_same_filters() {
        let db = seeded().await;
        assert_eq!(ids_read(&db, &["--mode=random"]).await, vec!["live-a"]);
        assert_eq!(ids_read(&db, &["--patch=v0.2.3"]).await, vec!["live-b"]);
        assert_eq!(
            ids_read(&db, &["--source=all", "--mode=random", "--patch=v0.2.3"]).await,
            vec!["dev:v0.2.3:dev:1", "dev:v0.2.3:dev:2"]
        );
        assert!(ids_read(&db, &["--mode=bo3"]).await.is_empty());
        // The records themselves are the store's, whole: a report over the file counts what the
        // database's report counts.
        for argv in [
            vec![],
            vec!["--source=all"],
            vec!["--source=dev", "--mode=random"],
        ] {
            let mut named = vec!["--out=unused.jsonl"];
            named.extend_from_slice(&argv);
            let read = read_records(&db, &options(&named).query).await.expect("records");
            let stats = parse_card_stats_args(&args(&argv)).expect("the same flags for stats-cards");
            let in_db = card_stats_report(&db, &stats).await.expect("a report");
            assert_eq!(jackioh_engine::wire::card_stats(&read, &stats.filter), in_db);
        }
    }

    #[tokio::test]
    async fn r378_writes_one_record_per_line_that_reads_back_whole_and_imports_unchanged() {
        let db = seeded().await;
        let dir = std::env::temp_dir().join(format!("jackioh-export-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("a scratch directory");
        let out = dir.join("dev.jsonl");
        let named = format!("--out={}", out.display());

        let written = export_records(&db, &options(&[&named, "--source=dev"]))
            .await
            .expect("the records are exported");
        assert_eq!(written, 2);
        let text = std::fs::read_to_string(&out).expect("the file exists");
        assert_eq!(text.matches('\n').count(), 2);
        assert!(text.ends_with('\n'));
        // Every seat of every game is in the file, whoever piloted it: the pilot is a column.
        let read = parse_game_record_lines(&text).expect("the file reads back");
        assert_eq!(
            read,
            read_records(&db, &options(&["--out=x", "--source=dev"]).query)
                .await
                .expect("records")
        );
        assert!(read.iter().all(|record| record.source == GameSource::Dev));
        assert_eq!(read[1].pilots.p1.as_str(), "human");

        // stats-import takes the file back unchanged: the same ids, nothing refused.
        let fresh = Db::fake();
        let imported = import_dev_records(&fresh, &text).await.expect("the file imports");
        assert_eq!((imported.read, imported.written, imported.skipped), (2, 2, 0));
        assert_eq!(
            stored_ids(&fresh).await,
            vec!["dev:v0.2.3:dev:1", "dev:v0.2.3:dev:2"]
        );
        assert_eq!(render_records(&read).expect("records render"), text);

        // A second export replaces the file, and a live export refuses nothing but writes live games.
        export_records(&db, &options(&[&named]))
            .await
            .expect("the live games are exported");
        let live = parse_game_record_lines(&std::fs::read_to_string(&out).expect("the file exists"))
            .expect("the file reads back");
        assert_eq!(live.len(), 2);
        assert!(live.iter().all(|record| record.source == GameSource::Live));
        std::fs::remove_dir_all(&dir).expect("the scratch directory goes");
    }

    #[tokio::test]
    async fn writes_an_empty_file_when_the_filter_names_no_game_and_says_so_when_it_cannot_write() {
        let db = seeded().await;
        let dir = std::env::temp_dir().join(format!("jackioh-export-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("a scratch directory");
        let out = dir.join("none.jsonl");
        let written = export_records(
            &db,
            &options(&[&format!("--out={}", out.display()), "--mode=bo3"]),
        )
        .await
        .expect("an empty export is not an error");
        assert_eq!(written, 0);
        assert_eq!(std::fs::read_to_string(&out).expect("the file exists"), "");

        let missing = dir.join("no-such-directory").join("a.jsonl");
        let error = export_records(&db, &options(&[&format!("--out={}", missing.display())]))
            .await
            .expect_err("the file cannot be written")
            .to_string();
        assert!(error.contains("no-such-directory"));
        std::fs::remove_dir_all(&dir).expect("the scratch directory goes");
    }

    /// #2884: `--claims` writes every day's practice claim counts, one `{ day, outcome, count }` per
    /// line and nothing of an account, and takes none of the records' filters.
    #[tokio::test]
    async fn claims_writes_the_daily_claim_counts_and_nothing_of_an_account() {
        assert!(options(&["--claims", "--out=claims.jsonl"]).claims);
        assert!(!options(&["--out=records.jsonl"]).claims);
        for filter in ["--source=dev", "--mode=bo1", "--patch=v0.2.3"] {
            assert!(
                refusal(&["--claims", "--out=a.jsonl", filter]).contains("--claims writes every day"),
                "{filter}"
            );
        }

        let day = 86_400_000_i64;
        let db = Db::fake();
        let mut tx = db.begin(None).await.expect("a transaction");
        for (bucket, at) in [
            (ClaimBucket::Paid, 10 * day),
            (ClaimBucket::Paid, 11 * day - 1),
            (ClaimBucket::Refused(ClaimRefusal::DoesNotFold), 10 * day + 1),
            (ClaimBucket::Refused(ClaimRefusal::Expired), 11 * day),
        ] {
            tx.economy_practice_claim_count(bucket, at)
                .await
                .expect("the claim is counted");
        }
        tx.commit().await.expect("the counts commit");

        let dir = std::env::temp_dir().join(format!("jackioh-export-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("a scratch directory");
        let out = dir.join("claims.jsonl");
        let written = export_records(&db, &options(&["--claims", &format!("--out={}", out.display())]))
            .await
            .expect("the counts are exported");
        assert_eq!(written, 3);
        let text = std::fs::read_to_string(&out).expect("the file exists");
        let lines: Vec<Value> = text
            .lines()
            .map(|line| serde_json::from_str(line).expect("a line is JSON"))
            .collect();
        assert_eq!(
            lines,
            vec![
                json!({ "day": "1970-01-11", "outcome": "does_not_fold", "count": 1 }),
                json!({ "day": "1970-01-11", "outcome": "paid", "count": 2 }),
                json!({ "day": "1970-01-12", "outcome": "expired", "count": 1 }),
            ]
        );
        let counts = read_claim_counts(&db).await.expect("the counts are read");
        assert_eq!(render_claim_counts(&counts).expect("the counts render"), text);
        std::fs::remove_dir_all(&dir).expect("the scratch directory goes");
    }
}
