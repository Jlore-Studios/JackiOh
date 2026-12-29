//! Public card and player statistics page tests (SPEC §9.11, R654).

use std::sync::Arc;

use axum::http::HeaderMap;
use jackioh_server::app::App;
use jackioh_server::config::{
    CARD_STATS_CACHE_TTL_SECONDS, CARD_STATS_MAX_AGE_SECONDS, CARD_STATS_MIN_SAMPLE, PLAYER_SEARCH_MAX_CHARS,
    PLAYER_STATS_BYTES_MAX, PLAYER_STATS_CACHE_TTL_SECONDS, PLAYER_STATS_PAGE_BOUND, PLAYER_STATS_PAGE_LIMIT,
    PLAYER_STATS_PAGE_MAX, PLAYER_STATS_SEARCH_MIN_CHARS, PUBLIC_STATS_MIN_LIVE_GAMES,
    USERNAME_CHANGE_COOLDOWN_MS,
};
use jackioh_server::db::store::{StatsAnswerRow, UsernameClaim, UsernameClaimOutcome};
use jackioh_server::username::{normalize_username, username_key};
use serde_json::{Map, Value, json};

use crate::support::deps::{call, test_app};
use crate::support::store::{from, q, record_calls};

const USER_TOKEN: &str = "e2e-token-p1";
const PENDING_TOKEN: &str = "e2e-token-pending";
/// R1310004: the dev account `e2e-econ`'s token; it reads every patch (R4677000).
const DEV_TOKEN: &str = "e2e-token-econ";

fn current_patch() -> String {
    jackioh_cards::catalog_version().to_string()
}

fn count<T>(value: T) -> usize
where
    usize: TryFrom<T>,
    <usize as TryFrom<T>>::Error: std::fmt::Debug,
{
    usize::try_from(value).expect("a count fits a usize")
}

#[derive(Default)]
struct RecordOptions {
    source: Option<&'static str>,
    mode: Option<&'static str>,
    patch: Option<String>,
    p1_deck: Option<Vec<&'static str>>,
    p2_deck: Option<Vec<&'static str>>,
    winner: Option<&'static str>,
    p1_played: Option<Vec<&'static str>>,
    p2_played: Option<Vec<&'static str>>,
    p1_played_turns: Option<Vec<usize>>,
    p2_played_turns: Option<Vec<usize>>,
    p1_played_radiant: Option<Vec<bool>>,
    p2_played_radiant: Option<Vec<bool>>,
    turns: Option<i32>,
    pilots: Option<[&'static str; 2]>,
    /// R2089000: p1's Created cards used (`createdUsed`) and made but never used (`createdUnused`).
    p1_created_used: Option<Value>,
    p1_created_unused: Option<Vec<&'static str>>,
    /// R2777002: the deck cards that reached p1's hand (first three the opening); default the whole deck.
    p1_hand: Option<Vec<&'static str>>,
    /// R4552000: p1's turn rows (`swingTurns`), absent by default.
    p1_swing_turns: Option<Value>,
    /// R4672000: p1's plays' variants (`playedVariants`).
    p1_played_variants: Option<Value>,
    /// R4672002: p1's picks (`picks`).
    p1_picks: Option<Value>,
}

fn seat(
    deck: &[&str],
    hand: &[&str],
    played: &[&str],
    played_turns: Option<Vec<usize>>,
    played_radiant: Option<Vec<bool>>,
) -> Value {
    let mut val = json!({
        "deck": deck,
        "opening": hand.iter().take(3).collect::<Vec<_>>(),
        "drawn": hand.iter().skip(3).collect::<Vec<_>>(),
        "played": played,
        "playedTurns": played_turns.unwrap_or_else(|| (1..=played.len()).collect()),
    });
    if let Some(flags) = played_radiant {
        // R5054000: a newer record lists the cards its seat held Radiant, once each.
        let mut held: Vec<&str> = Vec::new();
        for (card, _) in played.iter().zip(&flags).filter(|(_, radiant)| **radiant) {
            if !held.contains(card) {
                held.push(card);
            }
        }
        val["heldRadiant"] = json!(held);
        val["playedRadiant"] = json!(flags);
    }
    val
}

/// `make_game_record`'s p2 deck when `p2_deck` is unset.
const DEFAULT_P2_DECK: [&str; 2] = ["core-003", "core-004"];

fn make_game_record(id: &str, options: RecordOptions) -> Value {
    let p1_deck = options.p1_deck.unwrap_or_else(|| vec!["core-001", "core-002"]);
    let p2_deck = options.p2_deck.unwrap_or_else(|| DEFAULT_P2_DECK.to_vec());
    let source = options.source.unwrap_or("live");
    let patch = options.patch.unwrap_or_else(current_patch);
    let record_id = if source == "dev" {
        if id.starts_with("dev:") { id.to_string() } else { format!("dev:{patch}:{id}") }
    } else {
        id.to_string()
    };

    let p1_played = options.p1_played.unwrap_or_else(|| p1_deck.iter().take(2).copied().collect());
    let p2_played = options.p2_played.unwrap_or_else(|| p2_deck.iter().take(2).copied().collect());
    let pilot = if source == "dev" { "ai" } else { "human" };
    let [p1_pilot, p2_pilot] = options.pilots.unwrap_or([pilot, pilot]);
    let p1_hand = options.p1_hand.unwrap_or_else(|| p1_deck.clone());
    let mut p1 = seat(&p1_deck, &p1_hand, &p1_played, options.p1_played_turns, options.p1_played_radiant);
    if let Some(used) = options.p1_created_used {
        p1["createdUsed"] = used;
    }
    if let Some(unused) = options.p1_created_unused {
        p1["createdUnused"] = json!(unused);
    }
    if let Some(rows) = options.p1_swing_turns {
        p1["swingTurns"] = rows;
    }
    if let Some(variants) = options.p1_played_variants {
        p1["playedVariants"] = variants;
    }
    if let Some(picks) = options.p1_picks {
        p1["picks"] = picks;
    }

    json!({
        "id": record_id,
        "source": source,
        "mode": options.mode.unwrap_or("bo1"),
        "patch": patch,
        "pilots": { "p1": p1_pilot, "p2": p2_pilot },
        "game": {
            "first": "p1",
            "winner": options.winner.unwrap_or("p1"),
            "reason": "hero-death",
            "turns": options.turns.unwrap_or(5),
            "seats": {
                "p1": p1,
                "p2": seat(&p2_deck, &p2_deck, &p2_played, options.p2_played_turns, options.p2_played_radiant),
            }
        }
    })
}

async fn insert_records(app: &App, records: Vec<Value>) {
    let mut tx = app.db.begin(None).await.expect("a store transaction");
    for record in records {
        tx.game_records_insert(&from(record)).await.expect("gameRecords.insert");
    }
    tx.commit().await.expect("commit");
}

async fn kept_answer(app: &App, key: &str) -> Option<StatsAnswerRow> {
    q!(app, stats_answers_get(key, &current_patch()))
}

async fn seed_profile(app: &App, user_id: &str, username: &str) -> String {
    let mut tx = app.db.begin(None).await.expect("a store transaction");
    let profile = tx
        .profiles_create(&from(json!({
            "userId": user_id,
            "email": format!("{user_id}@example.test"),
            "rating": 1000,
            "at": 0,
        })))
        .await
        .expect("profiles.create");
    tx.profiles_set_status(&profile.id, from(json!("active"))).await.expect("profiles.setStatus");
    tx.commit().await.expect("commit");
    claim_username(app, &profile.id, username, 0).await;
    profile.id
}

/// R1435: `profile_id` claims the bare base `base` at `at`, through the store as a save does.
async fn claim_username(app: &App, profile_id: &str, base: &str, at: i64) {
    let mut tx = app.db.begin(Some(profile_id)).await.expect("a store transaction");
    let claimed = tx
        .profiles_claim_username(&UsernameClaim {
            profile_id: profile_id.to_string(),
            base: base.to_string(),
            key: username_key(base),
            expected_tag: None,
            at,
            cooldown_ms: USERNAME_CHANGE_COOLDOWN_MS,
        })
        .await
        .expect("profiles.claimUsername");
    assert_eq!(claimed, UsernameClaimOutcome::Claimed { tag: None });
    tx.commit().await.expect("commit");
}

async fn put_player_stats(app: &App, profile_id: &str, stats: Value, is_private: bool, at: i64) {
    q!(app, player_stats_put(profile_id, &from(stats), is_private, at));
}

async fn request(
    app: &Arc<App>,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (u16, HeaderMap, Value) {
    call(app, method, path, token, body.unwrap_or(Value::Null)).await
}

async fn get_public(app: &Arc<App>, path: &str) -> (u16, HeaderMap, Value) {
    request(app, "GET", path, None, None).await
}

/// R5245000: turns `settle` gives started refreshes; the fake store never waits, so each ends in one or two.
const SETTLE_TURNS: usize = 64;

/// R5245000: lets started refreshes finish without moving a paused clock (a sleep would pass the TTL).
async fn settle() {
    for _ in 0..SETTLE_TURNS {
        tokio::task::yield_now().await;
    }
}

/// R5245000: reads held figures take to show their next: one loads the snapshot, the next cuts from it.
const REFRESH_READS: usize = 2;

async fn refreshed(app: &Arc<App>, path: &str) -> Value {
    for _ in 0..REFRESH_READS {
        let (status, _, _) = get_public(app, path).await;
        assert_eq!(status, 200, "{path}");
        settle().await;
    }
    get_public(app, path).await.2
}

fn cache_control(headers: &HeaderMap) -> Option<&str> {
    headers.get("cache-control").and_then(|value| value.to_str().ok())
}

fn find<'a>(list: &'a Value, key: &str, value: &Value) -> Option<&'a Value> {
    list.as_array().and_then(|entries| entries.iter().find(|entry| &entry[key] == value))
}

fn ids_of(data: &Value) -> Vec<String> {
    let mut ids: Vec<String> = data["cards"]
        .as_array()
        .expect("cards is a list")
        .iter()
        .map(|card| card["id"].as_str().expect("a card id").to_string())
        .collect();
    ids.sort();
    ids
}

fn deckable() -> Map<String, Value> {
    let catalog: Map<String, Value> =
        serde_json::from_str(jackioh_cards::catalog_json()).expect("catalog.json");
    catalog.into_iter().filter(|(_, def)| def["token"] != json!(true) && ships(def)).collect()
}

/// R1420: whether an entry's set ships.
fn ships(def: &Value) -> bool {
    serde_json::from_value::<jackioh_engine::SetName>(def["set"].clone())
        .map_or(true, jackioh_engine::set_ships)
}

fn deckable_ids(keep: impl Fn(&Value) -> bool) -> Vec<String> {
    let mut ids: Vec<String> =
        deckable().into_iter().filter(|(_, def)| keep(def)).map(|(id, _)| id).collect();
    ids.sort();
    ids
}

fn numeric_cost(def: &Value) -> i64 {
    match &def["cost"] {
        Value::Number(cost) => cost.as_i64().unwrap_or(0),
        Value::Object(cost) => cost.get("base").and_then(Value::as_i64).unwrap_or(0),
        _ => 0,
    }
}

mod r654_public_card_and_player_stats {
    use super::*;

    #[tokio::test]
    async fn r654_get_api_stats_cards_pads_with_ai_development_runs_below_1000_live_games_provisional() {
        let app = test_app().await;
        let mut records = Vec::new();
        for i in 1..=999 {
            records.push(make_game_record(
                &format!("live-{i}"),
                RecordOptions {
                    source: Some("live"),
                    p1_deck: Some(vec!["core-001", "core-002"]),
                    winner: Some(if i % 2 == 0 { "p1" } else { "p2" }),
                    ..RecordOptions::default()
                },
            ));
        }
        for i in 1..=50 {
            records.push(make_game_record(
                &format!("dev-{i}"),
                RecordOptions {
                    source: Some("dev"),
                    p1_deck: Some(vec!["core-001", "core-002"]),
                    winner: Some("p1"),
                    ..RecordOptions::default()
                },
            ));
        }
        insert_records(&app, records).await;

        let (status, headers, data) = get_public(&app, "/api/stats/cards").await;
        assert_eq!(status, 200);
        assert_eq!(
            cache_control(&headers),
            Some(format!("public, max-age={CARD_STATS_MAX_AGE_SECONDS}").as_str())
        );

        assert_eq!(data["gate"]["cleared"], json!(false));
        assert_eq!(data["gate"]["liveGames"], json!(999));
        assert_eq!(data["gate"]["minLiveGames"], json!(PUBLIC_STATS_MIN_LIVE_GAMES));
        assert_eq!(data["source"], "provisional");
        assert_eq!(data["sourceLabel"], "AI games + live games (provisional)");
        assert_eq!(data["minSample"], json!(CARD_STATS_MIN_SAMPLE));

        assert_eq!(data["totalGames"], json!(1049));
        let card001 = find(&data["cards"], "id", &json!("core-001")).expect("core-001 is listed");
        assert_eq!(card001["games"], json!(1049));
        assert_eq!(card001["hasEnoughGames"], json!(true));
    }

    #[tokio::test]
    async fn r654_get_api_stats_cards_switches_strictly_to_live_games_only_at_exactly_1000_live_games() {
        let app = test_app().await;
        let mut records = Vec::new();
        for i in 1..=1000 {
            records.push(make_game_record(
                &format!("live-{i}"),
                RecordOptions {
                    source: Some("live"),
                    p1_deck: Some(vec!["core-001", "core-002"]),
                    winner: Some("p1"),
                    ..RecordOptions::default()
                },
            ));
        }
        for i in 1..=100 {
            records.push(make_game_record(
                &format!("dev-{i}"),
                RecordOptions {
                    source: Some("dev"),
                    p1_deck: Some(vec!["core-001", "core-002"]),
                    winner: Some("p2"),
                    ..RecordOptions::default()
                },
            ));
        }
        insert_records(&app, records).await;

        let (status, _, data) = get_public(&app, "/api/stats/cards").await;
        assert_eq!(status, 200);

        assert_eq!(data["gate"]["cleared"], json!(true));
        assert_eq!(data["gate"]["liveGames"], json!(1000));
        assert_eq!(data["source"], "live");
        assert_eq!(data["sourceLabel"], "Live games");

        assert_eq!(data["totalGames"], json!(1000));
        let card001 = find(&data["cards"], "id", &json!("core-001")).expect("core-001 is listed");
        assert_eq!(card001["games"], json!(1000));
        assert_eq!(card001["winRate"].as_f64(), Some(1.0));
    }

    #[tokio::test]
    async fn r654_respects_sample_floor_card_stats_min_sample_20_for_win_rate_and_best_worst_summary() {
        let app = test_app().await;
        let mut records = Vec::new();
        for i in 1..=19 {
            records.push(make_game_record(
                &format!("rec-19-{i}"),
                RecordOptions {
                    source: Some("live"),
                    p1_deck: Some(vec!["core-001"]),
                    winner: Some("p1"),
                    ..RecordOptions::default()
                },
            ));
        }
        for i in 1..=25 {
            records.push(make_game_record(
                &format!("rec-25-{i}"),
                RecordOptions {
                    source: Some("live"),
                    p1_deck: Some(vec!["core-002"]),
                    winner: Some(if i <= 15 { "p1" } else { "p2" }),
                    ..RecordOptions::default()
                },
            ));
        }
        insert_records(&app, records).await;

        let (_, _, data) = get_public(&app, "/api/stats/cards").await;

        let c1 = find(&data["cards"], "id", &json!("core-001")).expect("core-001 is listed");
        let c2 = find(&data["cards"], "id", &json!("core-002")).expect("core-002 is listed");

        assert_eq!(c1["games"], json!(19));
        assert_eq!(c1["hasEnoughGames"], json!(false));

        assert_eq!(c2["games"], json!(25));
        assert_eq!(c2["hasEnoughGames"], json!(true));
        assert_eq!(c2["winRate"].as_f64(), Some(15.0 / 25.0));

        // Best and worst count only `hasEnoughGames` cards: core-001 is 19/19, under 20 games.
        assert_eq!(data["summary"]["bestCard"]["id"], "core-002");
        assert_eq!(data["summary"]["bestCard"]["winRate"].as_f64(), Some(15.0 / 25.0));
        assert_eq!(data["summary"]["worstCard"]["winRate"].as_f64(), Some(10.0 / 44.0));
    }

    #[tokio::test]
    async fn r654_filters_cards_by_set_rarity_cost_source_and_card_id() {
        let app = test_app().await;
        let (_, _, all) = get_public(&app, "/api/stats/cards").await;
        assert_eq!(all["cards"].as_array().map_or(0, Vec::len), deckable().len());

        let (_, _, set_cards) = get_public(&app, "/api/stats/cards?set=Core").await;
        assert_eq!(ids_of(&set_cards), deckable_ids(|def| def["set"] == "Core"));

        let (_, _, rarity_cards) = get_public(&app, "/api/stats/cards?rarity=Legendary").await;
        assert_eq!(ids_of(&rarity_cards), deckable_ids(|def| def["rarity"] == "Legendary"));

        let (_, _, cost_cards) = get_public(&app, "/api/stats/cards?cost=3").await;
        assert_eq!(ids_of(&cost_cards), deckable_ids(|def| numeric_cost(def) == 3));

        let six_and_up = deckable_ids(|def| numeric_cost(def) >= 6);
        let (_, _, cost6_cards) = get_public(&app, "/api/stats/cards?cost=6").await;
        assert_eq!(ids_of(&cost6_cards), six_and_up);

        let (_, _, cost6_plus_cards) = get_public(&app, "/api/stats/cards?cost=6%2B").await;
        assert_eq!(ids_of(&cost6_plus_cards), six_and_up);

        let (_, _, single_card) = get_public(&app, "/api/stats/cards?card=core-001").await;
        assert_eq!(ids_of(&single_card), ["core-001"]);

        let (_, _, live_stats) = get_public(&app, "/api/stats/cards?source=live").await;
        assert_eq!(live_stats["source"], "live");
        assert_eq!(live_stats["sourceLabel"], "Live games");

        let (_, _, dev_stats) = get_public(&app, "/api/stats/cards?source=dev").await;
        assert_eq!(dev_stats["source"], "dev");
        assert_eq!(dev_stats["sourceLabel"], "AI development games");

        let (_, _, provisional_stats) = get_public(&app, "/api/stats/cards?source=provisional").await;
        assert_eq!(provisional_stats["source"], "provisional");
        assert_eq!(provisional_stats["sourceLabel"], "AI games + live games (provisional)");
    }

    #[tokio::test]
    async fn r654_filters_cards_by_each_shipped_set_alone_so_classic_keeps_classic_plus_out() {
        let app = test_app().await;
        for set in jackioh_engine::SHIPPED_SETS {
            let name = set.as_str();
            // `+` is a space in a query unless encoded (#2204).
            let param = name.to_lowercase().replace('+', "%2B").replace(' ', "%20");
            let prefix = format!("{}-", name.to_lowercase().replace('+', "plus").replace(' ', ""));
            let (status, _, data) = get_public(&app, &format!("/api/stats/cards?set={param}")).await;
            let ids = ids_of(&data);
            assert_eq!(status, 200, "set={param}");
            assert!(!ids.is_empty(), "set={param}");
            assert_eq!(ids, deckable_ids(|def| def["set"] == name), "set={param}");
            assert!(ids.iter().all(|id| id.starts_with(&prefix)), "set={param}");
        }
    }

    #[tokio::test]
    async fn r654_get_api_stats_cards_id_returns_drill_down_with_turn_played_and_co_played_cards() {
        let app = test_app().await;
        let records = (1..=30)
            .map(|i| {
                make_game_record(
                    &format!("rec-drill-{i}"),
                    RecordOptions {
                        source: Some("live"),
                        p1_deck: Some(vec!["core-001", "core-002"]),
                        p1_played: Some(if i % 2 == 0 {
                            vec!["core-002", "core-001"]
                        } else {
                            vec!["core-001"]
                        }),
                        p1_played_turns: Some(if i % 2 == 0 { vec![2, 3] } else { vec![1] }),
                        turns: Some(4),
                        winner: Some(if i <= 20 { "p1" } else { "p2" }),
                        ..RecordOptions::default()
                    },
                )
            })
            .collect();
        insert_records(&app, records).await;

        let (status, headers, drill) = get_public(&app, "/api/stats/cards/core-001").await;
        assert_eq!(status, 200);
        assert_eq!(
            cache_control(&headers),
            Some(format!("public, max-age={CARD_STATS_MAX_AGE_SECONDS}").as_str())
        );

        assert_eq!(drill["card"]["id"], "core-001");
        assert_eq!(drill["card"]["name"], "Big D-fender");

        let co_played = find(&drill["coPlayed"], "id", &json!("core-002")).expect("core-002 is co-played");
        assert_eq!(co_played["games"], json!(30));

        // core-001 was played on turn 1 in 15 games, and turn 3 in 15.
        let turn1 = find(&drill["byTurn"], "turn", &json!(1)).expect("turn 1 is tallied");
        let turn3 = find(&drill["byTurn"], "turn", &json!(3)).expect("turn 3 is tallied");
        assert_eq!(turn1["games"], json!(15));
        assert_eq!(turn3["games"], json!(15));

        let (not_found, _, _) = get_public(&app, "/api/stats/cards/nonexistent-card").await;
        assert_eq!(not_found, 404);
    }

    #[tokio::test]
    async fn r3185000_get_api_stats_cards_sends_only_the_figures_the_client_reads() {
        let app = test_app().await;
        // 50 games: core-001 played in 30 (21 won), drawn unplayed in 20 (10 won); core-002 never played.
        let mut records = Vec::new();
        for i in 1..=21 {
            records.push(make_game_record(
                &format!("rec-p-win-{i}"),
                RecordOptions {
                    source: Some("live"),
                    p1_deck: Some(vec!["core-001", "core-002"]),
                    p1_played: Some(vec!["core-001"]),
                    winner: Some("p1"),
                    ..RecordOptions::default()
                },
            ));
        }
        for i in 1..=9 {
            records.push(make_game_record(
                &format!("rec-p-loss-{i}"),
                RecordOptions {
                    source: Some("live"),
                    p1_deck: Some(vec!["core-001", "core-002"]),
                    p1_played: Some(vec!["core-001"]),
                    winner: Some("p2"),
                    ..RecordOptions::default()
                },
            ));
        }
        for i in 1..=10 {
            records.push(make_game_record(
                &format!("rec-u-win-{i}"),
                RecordOptions {
                    source: Some("live"),
                    p1_deck: Some(vec!["core-001", "core-002"]),
                    p1_played: Some(vec![]),
                    winner: Some("p1"),
                    ..RecordOptions::default()
                },
            ));
        }
        for i in 1..=10 {
            records.push(make_game_record(
                &format!("rec-u-loss-{i}"),
                RecordOptions {
                    source: Some("live"),
                    p1_deck: Some(vec!["core-001", "core-002"]),
                    p1_played: Some(vec![]),
                    winner: Some("p2"),
                    ..RecordOptions::default()
                },
            ));
        }
        insert_records(&app, records).await;

        let (status, _, data) = get_public(&app, "/api/stats/cards").await;
        assert_eq!(status, 200);

        // Every row carries exactly these keys: no breakdown or deltas, which no client reads.
        for row in data["cards"].as_array().expect("the cards") {
            let mut keys: Vec<&str> = row.as_object().expect("a row").keys().map(String::as_str).collect();
            keys.sort_unstable();
            assert_eq!(
                keys,
                [
                    "adjustedHigh",
                    "adjustedLow",
                    "adjustedWinRate",
                    "cost",
                    "decisiveness",
                    "games",
                    "hasEnoughGames",
                    "id",
                    "name",
                    "playRate",
                    "rarity",
                    "set",
                    "tier",
                    "traits",
                    "winRate",
                    "winRateHigh",
                    "winRateLow",
                    "window",
                ],
                "{}",
                row["id"]
            );
        }
        let card001 = find(&data["cards"], "id", &json!("core-001")).expect("core-001 is listed");
        assert_eq!(card001["games"], json!(50));
        assert_eq!(card001["winRate"].as_f64(), Some(31.0 / 50.0));
        assert_eq!(card001["hasEnoughGames"], json!(true));
        assert!(card001["adjustedWinRate"].as_f64().is_some());
        assert!(card001["tier"].is_string());
    }

    #[tokio::test]
    async fn r3185000_r2427000_the_adjusted_rate_and_tier_still_read_the_drawn_games_against_the_never_drawn_unsent()
     {
        let app = test_app().await;
        // 40 games, p1 holding core-001, 002, 005, 006, 007, playing none: 20 won drawing 006, 19 lost
        // drawing 007.
        let deck = vec!["core-001", "core-002", "core-005", "core-006", "core-007"];
        let mut records = Vec::new();
        let groups: [(&str, usize, Vec<&str>, &str); 3] = [
            ("drawn-six", 20, vec!["core-006"], "p1"),
            ("drawn-seven", 19, vec!["core-007"], "p2"),
            ("drawn-neither", 1, vec![], "p2"),
        ];
        for (name, count, drawn, winner) in groups {
            for i in 1..=count {
                let mut record = make_game_record(
                    &format!("rec-{name}-{i}"),
                    RecordOptions {
                        source: Some("live"),
                        p1_deck: Some(deck.clone()),
                        p1_played: Some(vec![]),
                        winner: Some(winner),
                        ..RecordOptions::default()
                    },
                );
                record["game"]["seats"]["p1"]["drawn"] = json!(&drawn);
                records.push(record);
            }
        }
        insert_records(&app, records).await;

        let (status, _, data) = get_public(&app, "/api/stats/cards").await;
        assert_eq!(status, 200);

        let card = |id: &str| find(&data["cards"], "id", &json!(id)).expect("the card is listed");
        // R2777000 at R3022000's prior field (too few games a side): 50% plus the drawn delta, shrunk.
        let adjusted = |seen: f64, never: f64, delta: f64| {
            let prior = 0.05_f64 * 0.05;
            0.5 + prior / (prior + 0.25 * (1.0 / seen + 1.0 / never)) * delta
        };
        let six = card("core-006");
        let rate = six["adjustedWinRate"].as_f64().expect("core-006 has both sides");
        assert!((rate - adjusted(20.0, 20.0, 1.0)).abs() < 1e-9, "{rate}");
        assert_eq!(six["tier"], json!("A"));
        let seven = card("core-007");
        let rate = seven["adjustedWinRate"].as_f64().expect("core-007 has both sides");
        assert!((rate - adjusted(19.0, 21.0, -20.0 / 21.0)).abs() < 1e-9, "{rate}");
        assert_eq!(seven["tier"], json!("D"));
        // R3185000: none of the tallies they were read from is sent.
        for row in [six, seven] {
            for gone in ["drawnGames", "notDrawnGames", "notDrawnWinRate", "drawnDelta"] {
                assert!(row.get(gone).is_none(), "{gone} is sent");
            }
        }
    }

    #[tokio::test]
    async fn r654_get_and_put_api_stats_player_requires_active_auth_stores_stats_and_privacy_opt_out() {
        let app = test_app().await;
        let (unauth_get, _, _) = request(&app, "GET", "/api/stats/player", None, None).await;
        assert_eq!(unauth_get, 401);
        let (unauth_put, _, _) =
            request(&app, "PUT", "/api/stats/player", None, Some(json!({ "stats": {} }))).await;
        assert_eq!(unauth_put, 401);

        let (pending_get, _, _) = request(&app, "GET", "/api/stats/player", Some(PENDING_TOKEN), None).await;
        assert_eq!(pending_get, 403);

        let (init_get, _, init_data) =
            request(&app, "GET", "/api/stats/player", Some(USER_TOKEN), None).await;
        assert_eq!(init_get, 200);
        assert_eq!(init_data["stats"], json!({}));
        assert_eq!(init_data["isPrivate"], json!(false));

        let sample_stats = json!({
            "games": 15,
            "wins": 10,
            "losses": 5,
            "cards": {
                "core-001": { "played": 12, "defeated": 4, "destroyed": 1 },
            },
        });
        let (put_status, _, put_data) = request(
            &app,
            "PUT",
            "/api/stats/player",
            Some(USER_TOKEN),
            Some(json!({ "stats": sample_stats, "isPrivate": true })),
        )
        .await;
        assert_eq!(put_status, 200);
        assert_eq!(put_data["stats"], sample_stats);
        assert_eq!(put_data["isPrivate"], json!(true));

        let (_, _, after_data) = request(&app, "GET", "/api/stats/player", Some(USER_TOKEN), None).await;
        assert_eq!(after_data["stats"], sample_stats);
        assert_eq!(after_data["isPrivate"], json!(true));

        let huge_stats = json!({ "data": "x".repeat(count(PLAYER_STATS_BYTES_MAX) + 10) });
        let (huge_status, _, _) =
            request(&app, "PUT", "/api/stats/player", Some(USER_TOKEN), Some(json!({ "stats": huge_stats })))
                .await;
        assert_eq!(huge_status, 400);
    }

    /// R1142000: a PUT body over PLAYER_STATS_BYTES_MAX (262144) gets 400.
    #[tokio::test]
    async fn r1142000_put_player_stats_accepts_body_under_new_cap_and_refuses_past_it() {
        let app = test_app().await;

        let base_prefix = r#"{"stats":{"games":20,"wins":15,"losses":5,"draws":0,"cards":{"core-001":{"played":10}},"pad":""#;
        let base_suffix = r#""},"isPrivate":false}"#;
        let overhead = base_prefix.len() + base_suffix.len();
        assert!(overhead < PLAYER_STATS_BYTES_MAX);

        let pad_len = PLAYER_STATS_BYTES_MAX - overhead;
        let body_str = format!("{base_prefix}{}{base_suffix}", "a".repeat(pad_len));
        let body: Value = serde_json::from_str(&body_str).expect("valid JSON");
        assert_eq!(body.to_string().len(), PLAYER_STATS_BYTES_MAX);

        let (status, _, put_res) =
            request(&app, "PUT", "/api/stats/player", Some(USER_TOKEN), Some(body)).await;
        assert_eq!(status, 200);
        assert_eq!(put_res["stats"]["games"], 20);

        let (list_status, _, list_body) = get_public(&app, "/api/stats/players").await;
        assert_eq!(list_status, 200);
        let players = list_body["players"].as_array().expect("players list");
        let found = players.iter().find(|p| p["games"] == 20);
        assert!(found.is_some(), "player summary found in public players list");
        let player = found.unwrap();
        assert_eq!(player["games"], 20);
        assert_eq!(player["wins"], 15);
        assert_eq!(player["losses"], 5);
        assert_eq!(player["favouriteCards"][0]["id"], "core-001");
        assert_eq!(player["favouriteCards"][0]["count"], 10);

        let over_body_str = format!("{base_prefix}{}{base_suffix}", "a".repeat(pad_len + 1));
        let over_body: Value = serde_json::from_str(&over_body_str).expect("valid JSON");
        assert_eq!(over_body.to_string().len(), PLAYER_STATS_BYTES_MAX + 1);

        let (over_status, _, _) =
            request(&app, "PUT", "/api/stats/player", Some(USER_TOKEN), Some(over_body)).await;
        assert_eq!(over_status, 400);
    }

    /// The stats cap counts the bytes of the parsed body's compact JSON (`parsed_body_bytes`), so a body
    /// of multibyte text is refused by its bytes, not by its UTF-16 units.
    #[tokio::test]
    async fn put_player_stats_cap_is_in_bytes_for_ascii_and_multibyte_bodies() {
        let app = test_app().await;
        let body_with =
            |pad: &str| -> Value { json!({ "stats": { "games": 1, "pad": pad }, "isPrivate": false }) };
        let overhead = body_with("").to_string().len();
        let room = PLAYER_STATS_BYTES_MAX - overhead;
        // `é` is two bytes; an odd room takes one `a` to land exactly on the cap.
        let exact_pad = format!("{}{}", "é".repeat(room / 2), "a".repeat(room % 2));
        let exact = body_with(&exact_pad);
        assert_eq!(exact.to_string().len(), PLAYER_STATS_BYTES_MAX);
        assert!(exact.to_string().encode_utf16().count() < PLAYER_STATS_BYTES_MAX);
        let (status, _, _) = request(&app, "PUT", "/api/stats/player", Some(USER_TOKEN), Some(exact)).await;
        assert_eq!(status, 200, "multibyte body at exactly the cap");

        let one_over = body_with(&format!("{exact_pad}a"));
        assert_eq!(one_over.to_string().len(), PLAYER_STATS_BYTES_MAX + 1);
        let (status, _, _) =
            request(&app, "PUT", "/api/stats/player", Some(USER_TOKEN), Some(one_over)).await;
        assert_eq!(status, 400, "one byte over");

        // Under the cap in UTF-16 units (the old measure), over it in bytes.
        let by_units = body_with(&"é".repeat(room / 2 + 10));
        assert!(by_units.to_string().encode_utf16().count() < PLAYER_STATS_BYTES_MAX);
        assert!(by_units.to_string().len() > PLAYER_STATS_BYTES_MAX);
        let (status, _, _) =
            request(&app, "PUT", "/api/stats/player", Some(USER_TOKEN), Some(by_units)).await;
        assert_eq!(status, 400, "over in bytes");
    }

    #[tokio::test]
    async fn r654_get_api_stats_players_lists_public_player_summaries_respects_privacy_and_search_omits_elo()
    {
        let app = test_app().await;
        let alice_id = seed_profile(&app, "u-alice", "Alice_Wonder").await;
        let bob_id = seed_profile(&app, "u-bob", "Bob_Builder").await;
        let charlie_id = seed_profile(&app, "u-charlie", "Charlie_Secret").await;

        put_player_stats(
            &app,
            &alice_id,
            json!({
                "games": 50,
                "wins": 30,
                "losses": 20,
                "cards": {
                    "core-001": { "played": 25, "defeated": 3, "destroyed": 2 },
                    "core-002": { "played": 15, "defeated": 1, "destroyed": 0 },
                    "core-nemesis": { "playedAgainst": 12 },
                },
            }),
            false,
            1000,
        )
        .await;

        put_player_stats(&app, &bob_id, json!({ "games": 100, "wins": 70, "losses": 30 }), false, 2000).await;

        put_player_stats(&app, &charlie_id, json!({ "games": 200, "wins": 150 }), true, 3000).await;

        let (status, headers, data) = get_public(&app, "/api/stats/players").await;
        assert_eq!(status, 200);
        assert_eq!(
            cache_control(&headers),
            Some(format!("public, max-age={PLAYER_STATS_CACHE_TTL_SECONDS}").as_str())
        );

        let players = data["players"].as_array().expect("players is a list");
        let ids: Vec<&str> =
            players.iter().map(|player| player["profileId"].as_str().unwrap_or_default()).collect();
        assert_eq!(ids, [bob_id.as_str(), alice_id.as_str()]);
        let (bob, alice) = (&players[0], &players[1]);
        assert_eq!(bob["username"], "Bob_Builder");
        assert_eq!(alice["username"], "Alice_Wonder");
        assert!(bob.get("displayName").is_none());

        assert!(bob.get("rating").is_none());
        assert!(alice.get("rating").is_none());

        assert_eq!(
            alice["favouriteCards"],
            json!([{ "id": "core-001", "count": 25 }, { "id": "core-002", "count": 15 }])
        );
        assert_eq!(
            alice["funStats"],
            json!({ "nemesisCardId": "core-nemesis", "totalDestroyed": 2, "totalDefeated": 4 })
        );

        let (_, _, search_data) = get_public(&app, "/api/stats/players?search=ALICE").await;
        let found: Vec<&str> = search_data["players"]
            .as_array()
            .expect("players is a list")
            .iter()
            .map(|player| player["profileId"].as_str().unwrap_or_default())
            .collect();
        assert_eq!(found, [alice_id.as_str()]);

        let (_, _, search_none_data) = get_public(&app, "/api/stats/players?search=Charlie").await;
        assert_eq!(search_none_data["players"], json!([]));
    }

    /// R1436: rows name nobody; `username` is joined from `profiles`, so a rename shows on the next read.
    #[tokio::test]
    async fn r1436_get_api_stats_players_shows_a_rename_at_once_and_rewrites_no_stats_row() {
        let app = test_app().await;
        let alice_id = seed_profile(&app, "u-alice", "Alice").await;
        let bob_id = seed_profile(&app, "u-bob", "Bob").await;
        put_player_stats(&app, &alice_id, json!({ "games": 5, "wins": 3, "losses": 2 }), false, 1000).await;
        put_player_stats(&app, &bob_id, json!({ "games": 9, "wins": 4, "losses": 5 }), false, 2000).await;
        let rows = |data: &Value| -> Vec<Value> {
            data["players"]
                .as_array()
                .expect("players is a list")
                .iter()
                .map(|player| json!([player["profileId"], player["username"], player["updatedAt"]]))
                .collect()
        };
        let (_, _, before) = get_public(&app, "/api/stats/players").await;
        assert_eq!(rows(&before), vec![json!([bob_id, "Bob", 2000]), json!([alice_id, "Alice", 1000])]);

        claim_username(&app, &alice_id, "Alicia", USERNAME_CHANGE_COOLDOWN_MS).await;

        let (_, _, after) = get_public(&app, "/api/stats/players").await;
        assert_eq!(rows(&after), vec![json!([bob_id, "Bob", 2000]), json!([alice_id, "Alicia", 1000])]);
        let (_, _, found) = get_public(&app, "/api/stats/players?search=alicia").await;
        assert_eq!(rows(&found), vec![json!([alice_id, "Alicia", 1000])]);
    }

    /// R6388000: a full page answers `nextBefore`, the cursor continues after it, `before` wins over `page`.
    #[tokio::test]
    async fn r6388000_get_api_stats_players_pages_by_before_and_a_full_page_answers_next_before() {
        let app = test_app().await;
        let total = PLAYER_STATS_PAGE_LIMIT + 1;
        for index in 0..total {
            let id = seed_profile(&app, &format!("u-page-{index}"), &format!("Pager_{index}")).await;
            // Distinct games, so the order is the games'.
            put_player_stats(&app, &id, json!({ "games": 1000 - index, "wins": 1 }), false, 1000).await;
        }
        let ids = |data: &Value| -> Vec<String> {
            data["players"]
                .as_array()
                .expect("players is a list")
                .iter()
                .map(|player| player["profileId"].as_str().unwrap_or_default().to_string())
                .collect()
        };

        let (status, _, first) = get_public(&app, "/api/stats/players").await;
        assert_eq!(status, 200);
        assert_eq!(ids(&first).len(), PLAYER_STATS_PAGE_LIMIT);
        let last_shown = ids(&first).pop().expect("a last row");
        let last_games = 1000 - (PLAYER_STATS_PAGE_LIMIT as i64 - 1);
        assert_eq!(first["nextBefore"], json!(format!("{last_games}_1000_{last_shown}")));

        // Memory ids are not uuids, so the continuing cursor is one Postgres would answer, a
        // millisecond past the last row so the ids need not compare.
        let edge = format!("{last_games}_999_00000000-0000-4000-8000-000000000000");
        let (status, _, by_cursor) = get_public(&app, &format!("/api/stats/players?before={edge}")).await;
        assert_eq!(status, 200);
        assert_eq!(by_cursor["nextBefore"], Value::Null, "a short page is the last");
        assert_eq!(by_cursor["page"], 1);
        let (_, _, by_page) = get_public(&app, "/api/stats/players?page=2").await;
        assert_eq!(ids(&by_cursor), ids(&by_page));
        assert_eq!(by_page["page"], 2);
        assert_eq!(by_page["nextBefore"], Value::Null);
        assert_eq!(ids(&by_cursor).len(), 1);

        // `before` wins over `page`.
        let (_, _, both) = get_public(&app, &format!("/api/stats/players?page=3&before={edge}")).await;
        assert_eq!(ids(&both), ids(&by_cursor));
    }

    /// R6388000: `?page=` alone answers as before; a foreign `before` is a 400.
    #[tokio::test]
    async fn r6388000_page_without_before_answers_as_before_and_a_bad_before_is_a_400() {
        let app = test_app().await;
        let alice_id = seed_profile(&app, "u-page-alice", "Alice_Page").await;
        put_player_stats(&app, &alice_id, json!({ "games": 5, "wins": 3 }), false, 1000).await;

        let (status, _, plain) = get_public(&app, "/api/stats/players").await;
        assert_eq!(status, 200);
        let (_, _, first_page) = get_public(&app, "/api/stats/players?page=1").await;
        assert_eq!(first_page["players"], plain["players"]);
        assert_eq!(first_page["page"], 1);
        assert_eq!(first_page["limit"], PLAYER_STATS_PAGE_LIMIT);
        assert_eq!(first_page["nextBefore"], Value::Null, "a short page is the last");
        let (_, _, past_the_end) = get_public(&app, "/api/stats/players?page=2").await;
        assert_eq!(past_the_end["players"], json!([]));
        assert_eq!(past_the_end["page"], 2);

        let well_formed = "5_1000_00000000-0000-4000-8000-000000000000";
        let (status, _, _) = get_public(&app, &format!("/api/stats/players?before={well_formed}")).await;
        assert_eq!(status, 200);
        for bad in [
            "x",
            "5_1000",
            "5_1000_not-a-uuid",
            "-1_1000_00000000-0000-4000-8000-000000000000",
            "5_-1_00000000-0000-4000-8000-000000000000",
            "5_99999999999999999_00000000-0000-4000-8000-000000000000",
            "05_1000_00000000-0000-4000-8000-000000000000",
            "5_1000_00000000-0000-4000-8000-00000000000A",
            "5_1000_profile-1",
        ] {
            let (status, _, _) = get_public(&app, &format!("/api/stats/players?before={bad}")).await;
            assert_eq!(status, 400, "before={bad}");
        }
    }

    /// R6745000, R8067000 (which subsumes the ceiling under the bound): a giant page past the
    /// offset ceiling is a 400 without a store read; the highest usable page is the bound now.
    #[tokio::test]
    async fn r6745000_giant_page_past_the_offset_ceiling_is_a_400_without_a_store_read() {
        let app = test_app().await;
        let alice_id = seed_profile(&app, "u-giant-page", "Alice_Giant").await;
        put_player_stats(&app, &alice_id, json!({ "games": 5, "wins": 3 }), false, 1000).await;

        let calls = record_calls(&app).await;
        for giant in ["99999999999999999999999".to_string(), format!("{}", PLAYER_STATS_PAGE_MAX + 1)] {
            let (status, _, _) = get_public(&app, &format!("/api/stats/players?page={giant}")).await;
            assert_eq!(status, 400, "page={giant}");
        }
        assert!(
            !calls.lock().expect("the call log").iter().any(|called| called == "playerStats.listPublic"),
            "the refusal reads no players"
        );

        let (status, _, bound) =
            get_public(&app, &format!("/api/stats/players?page={PLAYER_STATS_PAGE_BOUND}")).await;
        assert_eq!(status, 200);
        assert_eq!(bound["page"], json!(PLAYER_STATS_PAGE_BOUND));

        let edge = "5_1000_00000000-0000-4000-8000-000000000000";
        let (status, _, _) =
            get_public(&app, &format!("/api/stats/players?page=99999999999999999999999&before={edge}")).await;
        assert_eq!(status, 200);
    }

    /// R8067000: one past the bound is a 400 naming the bound and the `before` cursor, without a
    /// store read; the bound itself still answers, and a present `before` still wins over `page`.
    #[tokio::test]
    async fn r8067000_players_page_past_the_bound_is_a_400() {
        let app = test_app().await;
        let alice_id = seed_profile(&app, "u-bound-page", "Alice_Bound").await;
        put_player_stats(&app, &alice_id, json!({ "games": 5, "wins": 3 }), false, 1000).await;

        let (status, _, bound) =
            get_public(&app, &format!("/api/stats/players?page={PLAYER_STATS_PAGE_BOUND}")).await;
        assert_eq!(status, 200);
        assert_eq!(bound["page"], json!(PLAYER_STATS_PAGE_BOUND));

        let calls = record_calls(&app).await;
        let (status, _, refused) =
            get_public(&app, &format!("/api/stats/players?page={}", PLAYER_STATS_PAGE_BOUND + 1)).await;
        assert_eq!(status, 400);
        let message = refused["error"]["message"].as_str().expect("a 400 names its cause");
        assert!(message.contains("\"page\""), "{message:?}");
        assert!(message.contains(&PLAYER_STATS_PAGE_BOUND.to_string()), "{message:?}");
        assert!(message.contains("before"), "{message:?}");
        assert!(
            !calls.lock().expect("the call log").iter().any(|called| called == "playerStats.listPublic"),
            "the refusal reads no players"
        );

        let edge = "5_1000_00000000-0000-4000-8000-000000000000";
        let (status, _, wins) =
            get_public(&app, &format!("/api/stats/players?page={}&before={edge}", PLAYER_STATS_PAGE_MAX + 1))
                .await;
        assert_eq!(status, 200, "a present before wins over page");
        assert_eq!(wins["page"], 1);
    }

    /// R7617000, R8067000 (which moves the usable range's end to the bound): a present `page`
    /// that is not a usable number is a 400 naming `page` without a store read; an absent one reads as 1,
    /// a present `before` wins over it and the past-the-bound message names the bound and `before`.
    #[tokio::test]
    async fn r7617000_players_page_present_but_invalid_is_a_400() {
        let app = test_app().await;
        let alice_id = seed_profile(&app, "u-bad-page", "Alice_BadPage").await;
        put_player_stats(&app, &alice_id, json!({ "games": 5, "wins": 3 }), false, 1000).await;

        let calls = record_calls(&app).await;
        for bad in ["abc", "0", "-1", "1.5", "", "%2B1", "%201"] {
            let (status, _, body) = get_public(&app, &format!("/api/stats/players?page={bad}")).await;
            assert_eq!(status, 400, "page={bad}");
            assert!(
                body["error"]["message"].as_str().is_some_and(|message| message.contains("\"page\"")),
                "page={bad}: {body}"
            );
        }
        let (status, _, over) =
            get_public(&app, &format!("/api/stats/players?page={}", PLAYER_STATS_PAGE_BOUND + 1)).await;
        assert_eq!(status, 400);
        let over_message = over["error"]["message"].as_str().expect("a 400 names its cause");
        assert!(over_message.contains("\"page\""), "{over_message:?}");
        assert!(over_message.contains(&PLAYER_STATS_PAGE_BOUND.to_string()), "{over_message:?}");
        assert!(over_message.contains("before"), "{over_message:?}");
        assert!(
            !calls.lock().expect("the call log").iter().any(|called| called == "playerStats.listPublic"),
            "the refusal reads no players"
        );

        let (status, _, absent) = get_public(&app, "/api/stats/players").await;
        assert_eq!(status, 200);
        assert_eq!(absent["page"], 1);

        let edge = "5_1000_00000000-0000-4000-8000-000000000000";
        let (status, _, wins) = get_public(&app, &format!("/api/stats/players?page=abc&before={edge}")).await;
        assert_eq!(status, 200, "a present before wins over page");
        assert_eq!(wins["page"], 1);
        let (status, _, _) = get_public(&app, "/api/stats/players?page=abc&before=x").await;
        assert_eq!(status, 400, "a bad before stays a 400");
    }

    /// A search at `PLAYER_SEARCH_MAX_CHARS` answers as before (200), one past it is a 400; the
    /// cap counts characters, so a multibyte term gets the same room as an ASCII one.
    #[tokio::test]
    async fn players_search_at_cap_behaves_as_before_and_past_cap_is_400() {
        let app = test_app().await;
        let alice_id = seed_profile(&app, "u-cap-alice", "Alice_Cap").await;
        put_player_stats(&app, &alice_id, json!({ "games": 5, "wins": 3 }), false, 1000).await;

        // A short search still finds Alice: the control for the capped searches below.
        let (_, _, short) = get_public(&app, "/api/stats/players?search=alice_cap").await;
        let found: Vec<&str> = short["players"]
            .as_array()
            .expect("players is a list")
            .iter()
            .map(|player| player["profileId"].as_str().unwrap_or_default())
            .collect();
        assert_eq!(found, [alice_id.as_str()]);

        // At the cap: answered exactly as before (200, no match for an unmatchable term).
        let at_cap = "a".repeat(PLAYER_SEARCH_MAX_CHARS);
        assert_eq!(at_cap.chars().count(), PLAYER_SEARCH_MAX_CHARS);
        let (status, headers, data) = get_public(&app, &format!("/api/stats/players?search={at_cap}")).await;
        assert_eq!(status, 200);
        assert_eq!(data["players"], json!([]));
        assert_eq!(
            cache_control(&headers),
            Some(format!("public, max-age={PLAYER_STATS_CACHE_TTL_SECONDS}").as_str())
        );

        // The cap counts characters, not bytes: multibyte characters (`é` is two bytes
        // each, percent-encoded for the request line) get the same room as ASCII ones.
        let multi_at_cap = "%C3%A9".repeat(PLAYER_SEARCH_MAX_CHARS);
        let (status, _, data) = get_public(&app, &format!("/api/stats/players?search={multi_at_cap}")).await;
        assert_eq!(status, 200);
        assert_eq!(data["players"], json!([]));

        // Past the cap: 400 without touching the store.
        let past_cap = "a".repeat(PLAYER_SEARCH_MAX_CHARS + 1);
        let (status, _, _) = get_public(&app, &format!("/api/stats/players?search={past_cap}")).await;
        assert_eq!(status, 400);
        let multi_past_cap = "%C3%A9".repeat(PLAYER_SEARCH_MAX_CHARS + 1);
        let (status, _, _) = get_public(&app, &format!("/api/stats/players?search={multi_past_cap}")).await;
        assert_eq!(status, 400);
    }

    /// R1436, R6080000: a search under the username floor is a 400 naming it, before the store is
    /// read, and a valid `before` does not rescue it (the floor is judged before the cursor wins).
    #[tokio::test]
    async fn r1436_players_search_below_the_username_floor_is_a_400() {
        let app = test_app().await;
        let alice_id = seed_profile(&app, "u-floor-alice", "Alice_Floor").await;
        put_player_stats(&app, &alice_id, json!({ "games": 5, "wins": 3 }), false, 1000).await;

        let calls = record_calls(&app).await;
        let edge = "5_1000_00000000-0000-4000-8000-000000000000";
        for path in [
            "/api/stats/players?search=e".to_string(),
            "/api/stats/players?search=E".to_string(),
            format!("/api/stats/players?search=e&before={edge}"),
            "/api/stats/players?search=e&page=abc".to_string(),
        ] {
            let (status, _, body) = get_public(&app, &path).await;
            assert_eq!(status, 400, "{path}");
            let message = body["error"]["message"].as_str().unwrap_or_default();
            assert!(message.contains("\"search\""), "{path}: {message}");
            assert!(message.contains(&PLAYER_STATS_SEARCH_MIN_CHARS.to_string()), "{path}: {message}");
        }
        assert!(
            !calls.lock().expect("the call log").iter().any(|called| called == "playerStats.listPublic"),
            "the refusal reads no players"
        );
    }

    /// R1436: a search of exactly the username floor searches normally; an absent or blank one lists all.
    #[tokio::test]
    async fn r1436_players_search_at_the_username_floor_searches() {
        let app = test_app().await;
        let alice_id = seed_profile(&app, "u-floor-ok-alice", "Alice_Floor").await;
        put_player_stats(&app, &alice_id, json!({ "games": 5, "wins": 3 }), false, 1000).await;

        assert_eq!(PLAYER_STATS_SEARCH_MIN_CHARS, 2);
        let ids = |data: &Value| -> Vec<String> {
            data["players"]
                .as_array()
                .expect("players is a list")
                .iter()
                .map(|player| player["profileId"].as_str().unwrap_or_default().to_string())
                .collect()
        };
        let (status, _, found) = get_public(&app, "/api/stats/players?search=al").await;
        assert_eq!(status, 200);
        assert_eq!(ids(&found), vec![alice_id.clone()]);
        let (status, _, none) = get_public(&app, "/api/stats/players?search=zz").await;
        assert_eq!(status, 200);
        assert_eq!(none["players"], json!([]));
        for path in ["/api/stats/players", "/api/stats/players?search=", "/api/stats/players?search=%20"] {
            let (status, _, all) = get_public(&app, path).await;
            assert_eq!(status, 200, "{path}");
            assert_eq!(ids(&all), vec![alice_id.clone()], "{path}");
        }
    }

    /// A 65-character search still matches a stored username whose key is longer: the cap refuses
    /// only keyed terms longer than any searchable stored string, never a matchable one.
    #[tokio::test]
    async fn players_search_matches_a_long_username_past_sixty_four_chars() {
        let app = test_app().await;
        // Sixteen graphemes of `ß` plus three combining diaereses each: a valid base whose fold
        // widens every `ß` to `ss`, so the stored key is 80 characters with no tag.
        let base = "ß\u{308}\u{308}\u{308}".repeat(16);
        let stored = normalize_username(&base).expect("a long mark-heavy base is a valid username");
        assert_eq!(stored.chars().count(), 64);
        let key = username_key(&stored);
        assert_eq!(key.chars().count(), 80);
        let long_id = seed_profile(&app, "u-cap-long", &stored).await;
        put_player_stats(&app, &long_id, json!({ "games": 5, "wins": 3 }), false, 1000).await;

        // A 65-character substring of the stored key (past the old 64 cap) still finds the profile:
        // the term is already folded, so the guard keys it to itself and lets it through.
        let term: String = key.chars().take(65).collect();
        assert_eq!(username_key(&term), term);
        let encoded = term.replace('\u{308}', "%CC%88");
        let (status, _, data) = get_public(&app, &format!("/api/stats/players?search={encoded}")).await;
        assert_eq!(status, 200);
        let found: Vec<&str> = data["players"]
            .as_array()
            .expect("players is a list")
            .iter()
            .map(|player| player["profileId"].as_str().unwrap_or_default())
            .collect();
        assert_eq!(found, [long_id.as_str()]);
    }

    /// R3911000: a banned account leaves the list and search, and returns when unbanned; stats stay stored.
    #[tokio::test]
    async fn r3911000_get_api_stats_players_excludes_banned_profile_and_restores_when_unbanned() {
        let app = test_app().await;
        let alice_id = seed_profile(&app, "u-alice-banned", "Alice_Banned").await;
        let bob_id = seed_profile(&app, "u-bob-active", "Bob_Active").await;

        put_player_stats(&app, &alice_id, json!({ "games": 200, "wins": 150 }), false, 1000).await;
        put_player_stats(&app, &bob_id, json!({ "games": 100, "wins": 70 }), false, 2000).await;

        let (status, _, data) = get_public(&app, "/api/stats/players").await;
        assert_eq!(status, 200);
        let ids: Vec<&str> = data["players"]
            .as_array()
            .expect("players list")
            .iter()
            .map(|p| p["profileId"].as_str().unwrap_or_default())
            .collect();
        assert_eq!(ids, [alice_id.as_str(), bob_id.as_str()]);

        {
            let mut tx = app.db.begin(Some(&alice_id)).await.expect("tx");
            tx.profiles_set_status(&alice_id, from(json!("banned"))).await.expect("set banned");
            tx.commit().await.expect("commit");
        }

        let (_, _, banned_data) = get_public(&app, "/api/stats/players").await;
        let banned_ids: Vec<&str> = banned_data["players"]
            .as_array()
            .expect("players list")
            .iter()
            .map(|p| p["profileId"].as_str().unwrap_or_default())
            .collect();
        assert_eq!(banned_ids, [bob_id.as_str()]);

        let (_, _, search_data) = get_public(&app, "/api/stats/players?search=Alice").await;
        assert_eq!(search_data["players"], json!([]));

        {
            let mut tx = app.db.begin(Some(&alice_id)).await.expect("tx");
            tx.profiles_set_status(&alice_id, from(json!("active"))).await.expect("set active");
            tx.commit().await.expect("commit");
        }

        let (_, _, restored_data) = get_public(&app, "/api/stats/players").await;
        let restored_ids: Vec<&str> = restored_data["players"]
            .as_array()
            .expect("players list")
            .iter()
            .map(|p| p["profileId"].as_str().unwrap_or_default())
            .collect();
        assert_eq!(restored_ids, [alice_id.as_str(), bob_id.as_str()]);
    }
}

/// R1771000: the server keeps the account copy in R1142000's shape.
mod r1771000_player_stats_account_copy {
    use super::*;

    async fn put_and_read(app: &Arc<App>, stats: Value) -> (Value, Value) {
        let (status, _, put) = request(
            app,
            "PUT",
            "/api/stats/player",
            Some(USER_TOKEN),
            Some(json!({ "stats": stats, "isPrivate": false })),
        )
        .await;
        assert_eq!(status, 200);
        let (_, _, read) = request(app, "GET", "/api/stats/player", Some(USER_TOKEN), None).await;
        (put["stats"].clone(), read["stats"].clone())
    }

    #[tokio::test]
    async fn r1771000_put_player_stats_keeps_only_catalog_cards_and_whole_counts() {
        let app = test_app().await;
        let (put, read) = put_and_read(
            &app,
            json!({
                "games": 12, "wins": "7", "losses": -1, "draws": 2.0,
                "motto": "Visit example.test for free packs",
                "cards": {
                    "core-001": { "played": 9, "playedAgainst": 2.5, "destroyed": "3", "defeated": -4, "seen": 6 },
                    "Visit example.test for free packs": { "played": 1000 },
                    "core-002": { "played": 0, "seen": 5 },
                    "core-003": { "playedAgainst": 4, "destroyed": 1 },
                },
            }),
        )
        .await;
        let kept = json!({
            "games": 12,
            "draws": 2,
            "cards": { "core-001": { "played": 9 }, "core-003": { "playedAgainst": 4, "destroyed": 1 } },
        });
        assert_eq!(put, kept);
        assert_eq!(read, kept);

        let (_, _, list) = get_public(&app, "/api/stats/players").await;
        let player = find(&list["players"], "games", &json!(12)).expect("the caller's summary");
        assert_eq!(player["wins"], json!(0));
        assert_eq!(player["losses"], json!(0));
        assert_eq!(player["draws"], json!(2));
        assert_eq!(player["favouriteCards"], json!([{ "id": "core-001", "count": 9 }]));
        assert_eq!(
            player["funStats"],
            json!({ "nemesisCardId": "core-003", "totalDestroyed": 1, "totalDefeated": 0 })
        );
    }

    #[tokio::test]
    async fn r1771000_put_player_stats_stores_what_sync_payload_sends_unchanged() {
        let app = test_app().await;

        let first = json!({ "games": 0, "wins": 0, "losses": 0, "draws": 0, "cards": {} });
        let (put, read) = put_and_read(&app, first.clone()).await;
        assert_eq!(put, first);
        assert_eq!(read, first);

        let synced = json!({
            "games": 3, "wins": 2, "losses": 1, "draws": 0,
            "cards": {
                "core-001": { "played": 4, "playedAgainst": 1, "destroyed": 2, "defeated": 3 },
                "core-002": { "playedAgainst": 5 },
            },
        });
        let (put, read) = put_and_read(&app, synced.clone()).await;
        assert_eq!(put, synced);
        assert_eq!(read, synced);
    }
}

mod r5274000_fetch_live {
    use super::*;
    use crate::support::deps::{TestAppOptions, add_user, test_app_with};
    use crate::support::store::fake;

    /// An active dev account (`DEV_PROFILE_IDS`); the end-to-end fixture's is pending and refused dev routes.
    const DEV_ID: &str = "d0000000-0000-4000-8000-000000005274";

    async fn app_with_an_active_dev() -> (Arc<App>, String) {
        let app = test_app_with(TestAppOptions {
            env: vec![("DEV_PROFILE_IDS".to_string(), DEV_ID.to_string())],
            ..TestAppOptions::default()
        })
        .await;
        fake(&app).lock().await.seed_profile(json!({
            "id": DEV_ID,
            "userId": "user-5274",
            "status": "active",
            "username": "Dev5274",
            "usernamePrompted": true,
        }));
        let token = add_user(&app, "user-5274", "user-5274@example.test", true);
        (app, token)
    }

    fn live_game(id: &str) -> Value {
        make_game_record(id, RecordOptions { source: Some("live"), ..RecordOptions::default() })
    }

    /// R5274000: figures are kept six hours; a dev account's Fetch live drops them, anyone else is refused.
    #[tokio::test(start_paused = true)]
    async fn r5274000_fetch_live_answers_the_games_filed_since_and_is_a_dev_accounts_alone() {
        let (app, dev) = app_with_an_active_dev().await;
        insert_records(&app, vec![live_game("live-1")]).await;
        let (status, _, first) = get_public(&app, "/api/stats/cards").await;
        assert_eq!(status, 200);
        assert_eq!(first["totalGames"], json!(1));

        insert_records(&app, vec![live_game("live-2")]).await;
        for token in [None, Some(USER_TOKEN)] {
            let (status, _, refused) = request(&app, "POST", "/api/dev/stats-refresh", token, None).await;
            assert_ne!(status, 200, "{token:?}: {refused}");
        }
        let (_, _, kept) = get_public(&app, "/api/stats/cards").await;
        assert_eq!(kept, first, "anyone's ask let the figures go");

        let (status, _, loading) = request(&app, "POST", "/api/dev/stats-refresh", Some(&dev), None).await;
        assert_eq!(status, 200, "{loading}");
        assert_eq!(loading["steps"], json!(3));
        let (status, _, live) = get_public(&app, "/api/stats/cards").await;
        assert_eq!(status, 200);
        assert_eq!(live["totalGames"], json!(2));
    }

    /// R5481000: the loading route sends the snapshot's age: none before the first load, about zero after
    /// Fetch live.
    #[tokio::test(start_paused = true)]
    async fn r5481000_the_loading_route_sends_how_long_ago_the_snapshot_loaded() {
        const AGE_MS: u64 = 5_400_000;
        let (app, dev) = app_with_an_active_dev().await;
        let (status, headers, body) = get_public(&app, "/api/stats/loading").await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(cache_control(&headers), Some("no-store"));
        assert_eq!(body["loadedAgoMs"], json!(null), "{body}");

        let (status, _, _) = get_public(&app, "/api/stats/cards").await;
        assert_eq!(status, 200);
        let (_, _, body) = get_public(&app, "/api/stats/loading").await;
        assert_eq!(body["loadedAgoMs"], json!(0), "{body}");

        tokio::time::advance(std::time::Duration::from_millis(AGE_MS)).await;
        let (_, _, body) = get_public(&app, "/api/stats/loading").await;
        assert_eq!(body["loadedAgoMs"], json!(AGE_MS), "{body}");

        let (status, _, body) = request(&app, "POST", "/api/dev/stats-refresh", Some(&dev), None).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["loadedAgoMs"], json!(null), "{body}");
        let (status, _, _) = get_public(&app, "/api/stats/cards").await;
        assert_eq!(status, 200);
        let (_, _, body) = get_public(&app, "/api/stats/loading").await;
        assert_eq!(body["loadedAgoMs"], json!(0), "{body}");
    }

    /// R5364000: Fetch live drops the answers kept in the database too, so no server answers them again.
    #[tokio::test(start_paused = true)]
    async fn r5364000_fetch_live_drops_the_stored_answers() {
        const KEY: &str = "cards?mode=all&face=all";
        let (app, dev) = app_with_an_active_dev().await;
        insert_records(&app, vec![live_game("live-1")]).await;
        let (status, _, _) = get_public(&app, "/api/stats/cards?mode=all").await;
        assert_eq!(status, 200);
        assert!(kept_answer(&app, KEY).await.is_some(), "PREMISE: the load kept its answer");

        insert_records(&app, vec![live_game("live-2")]).await;
        let (status, _, loading) = request(&app, "POST", "/api/dev/stats-refresh", Some(&dev), None).await;
        assert_eq!(status, 200, "{loading}");
        assert_eq!(kept_answer(&app, KEY).await, None, "Fetch live left the kept answer");
        assert!(fake(&app).lock().await.tables.stats_answers.is_empty());

        let (status, _, live) = get_public(&app, "/api/stats/cards?mode=all").await;
        assert_eq!(status, 200);
        assert_eq!(live["totalGames"], json!(2));
        let kept = kept_answer(&app, KEY).await.expect("the next load kept its answer");
        let kept: Value = serde_json::from_slice(&kept.body).expect("the kept answer is JSON");
        assert_eq!(kept, live);
    }
}

mod r978000_kept_card_stats {
    use super::*;
    use std::time::Duration;

    fn ttl_ms() -> u64 {
        u64::try_from(CARD_STATS_CACHE_TTL_SECONDS).expect("the TTL is not negative") * 1000
    }

    fn live_game(id: &str, p1_deck: Vec<&'static str>, patch: Option<&str>) -> Value {
        make_game_record(
            id,
            RecordOptions {
                source: Some("live"),
                patch: patch.map(str::to_string),
                p1_deck: Some(p1_deck),
                ..RecordOptions::default()
            },
        )
    }

    fn games_of(data: &Value, card: &str) -> Value {
        find(&data["cards"], "id", &json!(card)).map(|stat| stat["games"].clone()).unwrap_or(json!(0))
    }

    #[tokio::test(start_paused = true)]
    async fn r978000_card_stats_are_kept_for_the_ttl_then_computed_again() {
        let app = test_app().await;
        insert_records(&app, vec![live_game("kept-1", vec!["core-001", "core-002"], None)]).await;

        let (status, headers, first) = get_public(&app, "/api/stats/cards").await;
        assert_eq!(status, 200);
        assert_eq!(
            cache_control(&headers),
            Some(format!("public, max-age={CARD_STATS_MAX_AGE_SECONDS}").as_str())
        );
        assert_eq!(first["totalGames"], json!(1));
        assert_eq!(first["gate"]["liveGames"], json!(1));
        assert_eq!(games_of(&first, "core-001"), json!(1));

        insert_records(&app, vec![live_game("kept-2", vec!["core-001", "core-002"], None)]).await;
        let (_, _, again) = get_public(&app, "/api/stats/cards").await;
        assert_eq!(again, first);
        let (_, _, core_only) = get_public(&app, "/api/stats/cards?set=Core").await;
        assert_eq!(core_only["totalGames"], json!(1));
        let (_, _, humans) = get_public(&app, "/api/stats/cards?pilot=human").await;
        assert_eq!(humans["totalGames"], json!(1));

        tokio::time::advance(Duration::from_millis(ttl_ms() - 1)).await;
        let (_, _, within) = get_public(&app, "/api/stats/cards").await;
        assert_eq!(within, first);

        tokio::time::advance(Duration::from_millis(1)).await;
        let (_, _, at_ttl) = get_public(&app, "/api/stats/cards").await;
        assert_eq!(at_ttl, first);
        let after = refreshed(&app, "/api/stats/cards").await;
        assert_eq!(after["totalGames"], json!(2));
        assert_eq!(after["gate"]["liveGames"], json!(2));
        assert_eq!(games_of(&after, "core-001"), json!(2));
        let humans = refreshed(&app, "/api/stats/cards?pilot=human").await;
        assert_eq!(humans["totalGames"], json!(2));
    }

    #[tokio::test(start_paused = true)]
    async fn r978000_card_drill_downs_share_the_kept_reports_across_cards() {
        let app = test_app().await;
        let gate = count(PUBLIC_STATS_MIN_LIVE_GAMES);
        let records: Vec<Value> = (0..gate)
            .map(|i| live_game(&format!("kept-drill-{i}"), vec!["core-001", "core-002"], None))
            .collect();
        insert_records(&app, records).await;
        let patch = json!(current_patch());

        let (status, _, first) = get_public(&app, "/api/stats/cards/core-001").await;
        assert_eq!(status, 200);
        assert_eq!(
            find(&first["patches"], "patch", &patch).expect("the current patch cleared the gate")["games"],
            json!(gate)
        );

        insert_records(&app, vec![live_game("kept-drill-late", vec!["core-002", "core-005"], None)]).await;
        let (_, _, kept) = get_public(&app, "/api/stats/cards/core-002").await;
        assert_eq!(
            find(&kept["patches"], "patch", &patch).expect("the current patch is listed")["games"],
            json!(gate)
        );
        assert_eq!(
            find(&kept["coPlayed"], "id", &json!("core-001")).expect("core-001 shared its deck")["games"],
            json!(gate)
        );
        assert!(find(&kept["coPlayed"], "id", &json!("core-005")).is_none());
        assert!(find(&kept["byTurn"], "turn", &json!(1)).is_none());

        tokio::time::advance(Duration::from_millis(ttl_ms())).await;
        let after = refreshed(&app, "/api/stats/cards/core-002").await;
        assert_eq!(
            find(&after["patches"], "patch", &patch).expect("the current patch is listed")["games"],
            json!(gate + 1)
        );
        assert_eq!(
            find(&after["coPlayed"], "id", &json!("core-005")).expect("core-005 shared its deck")["games"],
            json!(1)
        );
        assert_eq!(
            find(&after["byTurn"], "turn", &json!(1)).expect("core-002 was played on turn 1")["games"],
            json!(1)
        );
    }

    #[tokio::test(start_paused = true)]
    async fn r978000_a_patch_the_server_does_not_ship_is_never_kept() {
        let app = test_app().await;
        let patch = "v0.0.0-not-shipped";
        insert_records(&app, vec![live_game("kept-odd-1", vec!["core-001", "core-002"], Some(patch))]).await;

        let path = format!("/api/stats/cards?patch={patch}");
        let (status, _, first) = get_public(&app, &path).await;
        assert_eq!(status, 200);
        assert_eq!(first["patch"], json!(patch));
        assert_eq!(first["totalGames"], json!(1));

        insert_records(&app, vec![live_game("kept-odd-2", vec!["core-001", "core-002"], Some(patch))]).await;
        let (_, _, second) = get_public(&app, &path).await;
        assert_eq!(second["totalGames"], json!(2));
    }
}

mod r2491000_kept_card_history {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use jackioh_server::api::catalog::load_patch_versions;
    use jackioh_server::db::store::{Db, StoreError};

    /// What the fake store read: every `statsTotals.load`; all-patch loads (R3067000) also count as
    /// `statsTotals.loadAllPatches`. R5174000: unbounded ones also as `statsTotals.loadWholeTable`.
    #[derive(Default)]
    pub(super) struct Loads {
        pub(super) all: AtomicUsize,
        pub(super) full: AtomicUsize,
        pub(super) whole: AtomicUsize,
    }

    pub(super) async fn count_loads(app: &App) -> Arc<Loads> {
        let loads = Arc::new(Loads::default());
        let counter = Arc::clone(&loads);
        match &app.db {
            Db::Fake(data) => {
                data.lock().await.on_call = Some(Arc::new(move |method: &str| -> Result<(), StoreError> {
                    match method {
                        "statsTotals.load" => counter.all.fetch_add(1, Ordering::SeqCst),
                        "statsTotals.loadAllPatches" => counter.full.fetch_add(1, Ordering::SeqCst),
                        "statsTotals.loadWholeTable" => counter.whole.fetch_add(1, Ordering::SeqCst),
                        _ => 0,
                    };
                    Ok(())
                }));
            }
            Db::Pg(..) => panic!("the API tests run on the fake store"),
        }
        loads
    }

    /// The loads one 200 request to `path` made, as (all, all-patch); the counts reset after it.
    async fn reads_of(app: &Arc<App>, loads: &Loads, path: &str) -> (usize, usize) {
        let (status, _, _) = get_public(app, path).await;
        assert_eq!(status, 200, "{path}");
        settle().await;
        (loads.all.swap(0, Ordering::SeqCst), loads.full.swap(0, Ordering::SeqCst))
    }

    async fn loads_of(app: &Arc<App>, loads: &Loads, path: &str) -> usize {
        reads_of(app, loads, path).await.0
    }

    pub(super) fn game(id: String, patch: &str, mode: &'static str, winner: &'static str) -> Value {
        make_game_record(
            &id,
            RecordOptions {
                source: Some("live"),
                mode: Some(mode),
                patch: Some(patch.to_string()),
                p1_deck: Some(vec!["core-001", "core-002"]),
                winner: Some(winner),
                ..RecordOptions::default()
            },
        )
    }

    #[tokio::test(start_paused = true)]
    async fn r2491000_a_drill_down_reads_its_patch_history_in_one_load_kept_per_match_type() {
        let app = test_app().await;
        let loads = count_loads(&app).await;
        assert!(load_patch_versions().await.len() > 2);

        // R3067000: the first view loads every patch's totals and the current drills; later views load only
        // their drills.
        for (path, made) in [
            ("/api/stats/cards/core-001", 2),
            ("/api/stats/cards/core-001?mode=bo1", 1),
            ("/api/stats/cards/core-001?mode=bo3", 1),
            ("/api/stats/cards/core-001?mode=random", 1),
        ] {
            assert_eq!(loads_of(&app, &loads, path).await, made, "{path}");
        }

        for path in ["/api/stats/cards/core-001", "/api/stats/cards/core-002?mode=bo3"] {
            assert_eq!(loads_of(&app, &loads, path).await, 0, "{path}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r2491000_the_kept_history_lists_each_cleared_patch_as_its_own_load_did() {
        let app = test_app().await;
        let gate = count(PUBLIC_STATS_MIN_LIVE_GAMES);
        let current = current_patch();
        let versions = load_patch_versions().await;
        // R4677000: the newest past patches, which anyone may read, listed oldest first.
        let mut past = versions.iter().rev().filter(|version| **version != current);
        let short = past.next().expect("a past patch").clone();
        let old = past.next().expect("a second past patch").clone();

        let mut records: Vec<Value> =
            (0..gate).map(|i| game(format!("hist-old-{i}"), &old, "bo1", "p1")).collect();
        records.push(game("hist-short-0".to_string(), &short, "bo1", "p1"));
        records.extend((0..gate).map(|i| game(format!("hist-now-{i}"), &current, "bo3", "p2")));
        insert_records(&app, records).await;

        let row = |patch: &str, games: usize, rate: Value| json!({ "patch": patch, "games": games, "winRate": rate });

        let (_, _, all) = get_public(&app, "/api/stats/cards/core-001").await;
        assert_eq!(all["patches"], json!([row(&old, gate, json!(1.0)), row(&current, gate, json!(0.0))]));

        // The gate counts every mode, so a patch of other-mode games is listed with no games.
        let (_, _, bo1) = get_public(&app, "/api/stats/cards/core-001?mode=bo1").await;
        assert_eq!(bo1["patches"], json!([row(&old, gate, json!(1.0)), row(&current, 0, Value::Null)]));

        let (_, _, unheld) = get_public(&app, "/api/stats/cards/core-005").await;
        assert_eq!(unheld["patches"], json!([row(&old, 0, Value::Null), row(&current, 0, Value::Null)]));
    }

    fn ttl_ms() -> u64 {
        u64::try_from(CARD_STATS_CACHE_TTL_SECONDS).expect("the TTL is not negative") * 1000
    }

    /// A past shipped patch, not the current one: the newest, which anyone may read (R4677000).
    async fn past_patch() -> String {
        let current = current_patch();
        load_patch_versions()
            .await
            .into_iter()
            .rev()
            .find(|version| *version != current)
            .expect("a past patch")
    }

    /// Live games of three modes, a development game and a past patch's games, for the first R3067000 test.
    fn mixed_records(past: &str) -> Vec<Value> {
        let current = current_patch();
        let mut records: Vec<Value> =
            (0..3).map(|i| game(format!("mix-now-{i}"), &current, "bo1", "p1")).collect();
        records.push(game("mix-now-bo3".to_string(), &current, "bo3", "p2"));
        records.push(game("mix-now-random".to_string(), &current, "random", "p1"));
        records.push(make_game_record(
            "mix-now-dev",
            RecordOptions { source: Some("dev"), patch: Some(current), ..RecordOptions::default() },
        ));
        records.extend((0..2).map(|i| game(format!("mix-old-{i}"), past, "bo1", "p2")));
        records
    }

    #[tokio::test(start_paused = true)]
    async fn r3067000_distinct_known_keys_within_one_ttl_cost_one_load_of_every_patch() {
        let past = past_patch().await;
        let app = test_app().await;
        insert_records(&app, mixed_records(&past)).await;
        let loads = count_loads(&app).await;

        let mut paths: Vec<String> = Vec::new();
        for source in ["all", "live", "dev"] {
            for pilot in ["merged", "human", "ai"] {
                for mode in ["all", "bo1", "bo3", "random", "constructed"] {
                    paths.push(format!("/api/stats/cards?source={source}&pilot={pilot}&mode={mode}"));
                }
            }
        }
        assert!(paths.len() >= 30, "{} keys", paths.len());
        let past_modes = ["all", "bo1"];
        for mode in past_modes {
            paths.push(format!("/api/stats/cards?patch={past}&mode={mode}"));
        }
        for source in ["all", "live", "dev"] {
            for mode in ["all", "bo3"] {
                paths.push(format!("/api/stats/games?source={source}&mode={mode}"));
            }
        }
        let late = paths.pop().expect("a key");

        assert_eq!(reads_of(&app, &loads, &paths[0]).await, (1, 1), "{}", paths[0]);
        let mut bodies: Vec<Value> = Vec::new();
        for path in &paths {
            let (status, _, body) = get_public(&app, path).await;
            assert_eq!(status, 200, "{path}");
            bodies.push(body);
        }
        // R7748000: the snapshot holds the build's windows alone, so each key of a past patch loads that
        // patch's own windows once; every other key is cut from the snapshot.
        assert_eq!(
            (loads.all.load(Ordering::SeqCst), loads.full.load(Ordering::SeqCst)),
            (past_modes.len(), past_modes.len()),
            "{} keys",
            paths.len()
        );
        loads.all.store(0, Ordering::SeqCst);
        loads.full.store(0, Ordering::SeqCst);

        for path in ["/api/stats/cards/core-001", "/api/stats/cards/core-001?mode=bo1&pilot=ai"] {
            assert_eq!(reads_of(&app, &loads, path).await, (1, 0), "{path}");
        }

        // R654: under any key, a body equals what its own load gives from the same records.
        let sampled = [
            "/api/stats/cards?source=all&pilot=merged&mode=all".to_string(),
            "/api/stats/cards?source=live&pilot=human&mode=bo3".to_string(),
            format!("/api/stats/cards?patch={past}&mode=bo1"),
            "/api/stats/games?source=dev&mode=all".to_string(),
        ];
        for path in &sampled {
            let index = paths.iter().position(|held| held == path).expect("a sampled key");
            let reference = test_app().await;
            insert_records(&reference, mixed_records(&past)).await;
            let (_, _, own) = get_public(&reference, path).await;
            assert_eq!(bodies[index], own, "{path}");
        }

        // Within the TTL a new key is cut from the held snapshot; at the TTL it reloads beside the read
        // (R5245000).
        // R7809000: a fold, so no renewal.
        insert_records(
            &app,
            vec![make_game_record(
                "ttl-fold",
                RecordOptions { source: Some("live"), ..RecordOptions::default() },
            )],
        )
        .await;
        tokio::time::advance(Duration::from_millis(ttl_ms() - 1)).await;
        assert_eq!(reads_of(&app, &loads, &late).await, (0, 0), "{late}");
        tokio::time::advance(Duration::from_millis(1)).await;
        assert_eq!(reads_of(&app, &loads, &late).await, (1, 1), "{late}");
        assert_eq!(reads_of(&app, &loads, &paths[0]).await, (0, 0), "{}", paths[0]);
    }

    // R5174000: the public reads see only the versions the snapshot keeps as filed. The play versions' table
    // folds the older ones once, beside the cards' snapshot, and every figure matches an app that read them
    // first.
    #[tokio::test(start_paused = true)]
    async fn r5174000_only_the_play_versions_read_every_versions_card_totals() {
        let past = past_patch().await;
        let oldest = load_patch_versions().await.into_iter().next().expect("a first patch");
        let mut records = mixed_records(&past);
        records.extend((0..2).map(|i| game(format!("mix-oldest-{i}"), &oldest, "bo1", "p1")));
        let app = test_app().await;
        insert_records(&app, records.clone()).await;
        let loads = count_loads(&app).await;

        for path in ["/api/stats/cards?mode=all", "/api/stats/games?mode=all", "/api/stats/cards/core-001"] {
            let (status, _, _) = get_public(&app, path).await;
            assert_eq!(status, 200, "{path}");
        }
        let _table = jackioh_server::api::stats::match_win_rates(&app).await;
        assert_eq!(
            loads.whole.swap(0, Ordering::SeqCst),
            0,
            "a read of the versions kept as filed went over every version's card totals"
        );
        assert_eq!(loads.full.swap(0, Ordering::SeqCst), 1);
        loads.all.store(0, Ordering::SeqCst);

        assert_eq!(reads_of(&app, &loads, "/api/stats/versions").await, (1, 1));
        assert_eq!(loads.whole.swap(0, Ordering::SeqCst), 1);
        for path in [
            "/api/stats/hall-of-fame",
            "/api/stats/versions?mode=bo1",
            "/api/stats/cards?mode=bo1",
            "/api/stats/games?mode=bo1",
        ] {
            assert_eq!(reads_of(&app, &loads, path).await, (0, 0), "{path}");
        }
        assert_eq!(loads.whole.load(Ordering::SeqCst), 0);

        let reference = test_app().await;
        insert_records(&reference, records).await;
        for path in [
            "/api/stats/versions",
            "/api/stats/hall-of-fame",
            "/api/stats/cards?mode=all",
            "/api/stats/games?mode=all",
        ] {
            let (_, _, theirs) = get_public(&reference, path).await;
            let (_, _, ours) = get_public(&app, path).await;
            assert_eq!(ours, theirs, "{path}");
        }

        // R7809000: a fold, so no renewal.
        insert_records(
            &app,
            vec![make_game_record(
                "ttl-fold",
                RecordOptions { source: Some("live"), ..RecordOptions::default() },
            )],
        )
        .await;
        tokio::time::advance(Duration::from_millis(ttl_ms())).await;
        assert_eq!(reads_of(&app, &loads, "/api/stats/cards?mode=all").await, (1, 1));
        assert_eq!(loads.whole.load(Ordering::SeqCst), 0);
    }

    // R5368000: after the retention loop rolls up versions before the snapshot's filed run, every public
    // route answers as an app that never rolled them up. A second pass rolls up nothing.
    #[tokio::test(start_paused = true)]
    async fn r5368000_every_route_answers_the_same_after_the_roll_up() {
        let past = past_patch().await;
        let versions = load_patch_versions().await;
        let mut records = mixed_records(&past);
        for (at, oldest) in versions.iter().take(2).enumerate() {
            records.extend((0..2).map(|i| game(format!("mix-oldest-{at}-{i}"), oldest, "bo1", "p1")));
        }
        let app = test_app().await;
        insert_records(&app, records.clone()).await;
        let reference = test_app().await;
        insert_records(&reference, records).await;

        let rolled = jackioh_server::api::stats::roll_up_totals(&app).await.expect("a roll-up");
        assert!(rolled.versions >= 2, "{rolled:?}");
        assert!(rolled.rows > 0, "{rolled:?}");
        assert_eq!(
            jackioh_server::api::stats::roll_up_totals(&app).await.expect("a second roll-up"),
            jackioh_server::api::stats::RolledUp::default()
        );
        for path in [
            "/api/stats/versions",
            "/api/stats/versions?mode=bo1&pilot=human",
            "/api/stats/hall-of-fame",
            "/api/stats/cards?mode=all",
            "/api/stats/games?mode=all",
            "/api/stats/cards/core-001",
            "/api/stats/play-rates",
        ] {
            let (status, _, theirs) = get_public(&reference, path).await;
            assert_eq!(status, 200, "{path}");
            let (status, _, ours) = get_public(&app, path).await;
            assert_eq!(status, 200, "{path}");
            assert_eq!(ours, theirs, "{path}");
        }
    }

    // R4675001: the play versions' table is cut once per `?pilot=` and `?mode=` from one load.
    #[tokio::test(start_paused = true)]
    async fn r4675001_the_route_reads_every_patch_once() {
        let past = past_patch().await;
        let app = test_app().await;
        insert_records(&app, mixed_records(&past)).await;
        let loads = count_loads(&app).await;

        assert_eq!(reads_of(&app, &loads, "/api/stats/versions").await, (1, 1));
        for path in [
            "/api/stats/versions",
            "/api/stats/versions?mode=bo1&pilot=human",
            "/api/stats/versions?mode=constructed&pilot=ai",
            "/api/stats/hall-of-fame",
        ] {
            assert_eq!(reads_of(&app, &loads, path).await, (0, 0), "{path}");
        }
        let (_, _, kept) = get_public(&app, "/api/stats/versions?mode=bo1&pilot=human").await;
        let reference = test_app().await;
        insert_records(&reference, mixed_records(&past)).await;
        let (_, _, own) = get_public(&reference, "/api/stats/versions?mode=bo1&pilot=human").await;
        assert_eq!(kept, own);

        // R7809000: a fold, so no renewal.
        insert_records(
            &app,
            vec![make_game_record(
                "ttl-fold",
                RecordOptions { source: Some("live"), ..RecordOptions::default() },
            )],
        )
        .await;
        tokio::time::advance(Duration::from_millis(ttl_ms())).await;
        assert_eq!(reads_of(&app, &loads, "/api/stats/versions").await, (1, 1));
    }

    // R5040000: Major patch running's table is cut from the same snapshot, kept once per `?scope=`.
    #[tokio::test(start_paused = true)]
    async fn r5040000_each_scope_is_kept_once_and_cut_from_the_same_snapshot() {
        let past = past_patch().await;
        let app = test_app().await;
        insert_records(&app, mixed_records(&past)).await;
        let loads = count_loads(&app).await;

        assert_eq!(reads_of(&app, &loads, "/api/stats/versions?scope=major").await, (1, 1));
        for path in [
            "/api/stats/versions?scope=major",
            "/api/stats/versions",
            "/api/stats/versions?scope=major&mode=bo1&pilot=human",
        ] {
            assert_eq!(reads_of(&app, &loads, path).await, (0, 0), "{path}");
        }
        let (_, _, kept) = get_public(&app, "/api/stats/versions?scope=major&mode=bo1").await;
        let reference = test_app().await;
        insert_records(&reference, mixed_records(&past)).await;
        let (_, _, own) = get_public(&reference, "/api/stats/versions?scope=major&mode=bo1").await;
        assert_eq!(kept, own);
        let (_, _, bare) = get_public(&app, "/api/stats/versions").await;
        let (_, _, major) = get_public(&app, "/api/stats/versions?scope=major").await;
        assert_ne!(bare, major);
    }

    /// `mixed_records` and a game making a Coin, which has no play version.
    fn records_with_a_token(past: &str) -> Vec<Value> {
        let mut records = mixed_records(past);
        records.push(make_game_record(
            "mix-now-coin",
            RecordOptions {
                source: Some("live"),
                mode: Some("bo1"),
                patch: Some(current_patch()),
                p1_deck: Some(vec!["core-001", "core-002"]),
                p1_created_unused: Some(vec!["core-t-coin"]),
                ..RecordOptions::default()
            },
        ));
        records
    }

    // R8340000: whichever reads first, the cards and the play versions each load their own snapshot once.
    #[tokio::test(start_paused = true)]
    async fn r8340000_the_cards_and_the_play_versions_load_their_own_snapshots() {
        let past = past_patch().await;
        for first in ["/api/stats/versions", "/api/stats/cards"] {
            let app = test_app().await;
            insert_records(&app, records_with_a_token(&past)).await;
            let loads = count_loads(&app).await;
            assert_eq!(reads_of(&app, &loads, first).await, (1, 1), "{first}");
            let other = if first == "/api/stats/cards" { "/api/stats/versions" } else { "/api/stats/cards" };
            assert_eq!(reads_of(&app, &loads, other).await, (1, 1), "{other} after {first}");
            for path in
                ["/api/stats/cards", "/api/stats/games", "/api/stats/versions", "/api/stats/hall-of-fame"]
            {
                assert_eq!(reads_of(&app, &loads, path).await, (0, 0), "{path} after {first}");
            }
            for path in ["/api/stats/cards", "/api/stats/versions"] {
                let (_, _, kept) = get_public(&app, path).await;
                let reference = test_app().await;
                insert_records(&reference, records_with_a_token(&past)).await;
                let (_, _, own) = get_public(&reference, path).await;
                assert_eq!(kept, own, "{path} after {first}");
            }
            let (_, _, cards) = get_public(&app, "/api/stats/cards").await;
            assert!(
                cards.to_string().contains("core-t-coin"),
                "PREMISE: the cards answer the created Coin after {first}"
            );
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r3067000_distinct_unshipped_patches_cost_no_load_of_every_patch() {
        let app = test_app().await;
        let loads = count_loads(&app).await;
        let made_up = |i: usize| format!("v0.0.0-made-up-{i}");
        let mut records = vec![game("odd-now".to_string(), &current_patch(), "bo1", "p1")];
        records.extend((0..10).map(|i| game(format!("odd-{i}"), &made_up(i), "bo1", "p1")));
        insert_records(&app, records).await;

        // The first loads the page's report and its patch's totals; the nine after it load their totals
        // alone.
        for i in 0..10 {
            let patch = made_up(i);
            let path = format!("/api/stats/cards?patch={patch}");
            let (status, _, body) = get_public(&app, &path).await;
            assert_eq!(status, 200, "{path}");
            assert_eq!(body["patch"], json!(patch));
            assert_eq!(body["totalGames"], json!(1), "{path}");
            assert_eq!(body["summary"]["activePatch"], json!(patch));
            let expected = if i == 0 { (2, 1) } else { (1, 0) };
            let made = (loads.all.swap(0, Ordering::SeqCst), loads.full.swap(0, Ordering::SeqCst));
            assert_eq!(made, expected, "{path}");
        }
        let (_, _, games) = get_public(&app, &format!("/api/stats/games?patch={}", made_up(3))).await;
        assert_eq!(games["totalGames"], json!(1));
        assert_eq!((loads.all.swap(0, Ordering::SeqCst), loads.full.swap(0, Ordering::SeqCst)), (1, 0));

        assert_eq!(reads_of(&app, &loads, "/api/stats/cards").await, (0, 0));

        // R978000: an unshipped patch is still not kept.
        insert_records(&app, vec![game("odd-late".to_string(), &made_up(0), "bo1", "p1")]).await;
        let (_, _, again) = get_public(&app, &format!("/api/stats/cards?patch={}", made_up(0))).await;
        assert_eq!(again["totalGames"], json!(2));
    }

    #[tokio::test(start_paused = true)]
    async fn r3067000_an_unshipped_patch_answers_what_its_own_records_give() {
        let past = past_patch().await;
        let patch = "v0.0.0-not-shipped";
        let own: Vec<Value> = (0..3)
            .map(|i| game(format!("own-{i}"), patch, "bo1", if i == 0 { "p2" } else { "p1" }))
            .collect();

        let shipped = test_app().await;
        let mut records = mixed_records(&past);
        records.extend(own.clone());
        insert_records(&shipped, records).await;
        let alone = test_app().await;
        insert_records(&alone, own).await;

        // The page's figures are its patch's own; only its patch list counts every shipped patch's games.
        let path = format!("/api/stats/cards?patch={patch}");
        let (_, _, mut with) = get_public(&shipped, &path).await;
        let (_, _, mut without) = get_public(&alone, &path).await;
        assert_eq!(with["totalGames"], json!(3));
        let listed = with["patches"].take();
        without["patches"].take();
        assert_eq!(with, without);
        let (_, _, page) = get_public(&shipped, "/api/stats/cards").await;
        assert_eq!(listed, page["patches"]);
        assert_ne!(listed, json!([]));

        let path = format!("/api/stats/games?patch={patch}");
        let (_, _, with) = get_public(&shipped, &path).await;
        let (_, _, without) = get_public(&alone, &path).await;
        assert_eq!(with["totalGames"], json!(3));
        assert_eq!(with, without);
    }
}

mod r1044000_condensed_card_stats {
    use super::*;
    use std::time::Duration;

    use jackioh_server::api::retention::purge_expired;
    use jackioh_server::config::GAME_RECORD_RAW_RETENTION_DAYS;
    use jackioh_server::db::store::{Db, GameRecordQuery};

    const DAY_MS: i64 = 86_400_000;

    /// Every public card figure: the cards per source and pilot, and two drill-downs.
    async fn figures(app: &Arc<App>) -> Vec<Value> {
        let mut bodies = Vec::new();
        for path in [
            "/api/stats/cards",
            "/api/stats/cards?source=live",
            "/api/stats/cards?source=dev",
            "/api/stats/cards?pilot=human",
            "/api/stats/cards?pilot=ai",
            "/api/stats/cards/core-001",
            "/api/stats/cards/core-002?pilot=ai",
        ] {
            let (status, _, body) = get_public(app, path).await;
            assert_eq!(status, 200, "{path}");
            bodies.push(body);
        }
        bodies
    }

    #[tokio::test(start_paused = true)]
    async fn r1044000_r1044001_the_card_figures_stand_when_each_games_detail_is_purged() {
        let app = test_app().await;
        let decks = [
            vec!["core-001", "core-002", "core-003"],
            vec!["core-003", "core-002", "core-004"],
            vec!["core-004", "core-001", "core-005"],
        ];
        let mut records: Vec<Value> = Vec::new();
        for i in 0..24 {
            let mut record = make_game_record(
                &format!("cond-{i:02}"),
                RecordOptions {
                    source: Some(if i % 4 == 3 { "dev" } else { "live" }),
                    p1_deck: Some(decks[i % 3].clone()),
                    p2_deck: Some(decks[(i + 1) % 3].clone()),
                    winner: Some(["p1", "p2", "draw"][i % 3]),
                    p1_played_turns: Some(vec![1 + i % 4, 2 + i % 3]),
                    ..RecordOptions::default()
                },
            );
            if i % 4 == 1 {
                record["pilots"]["p2"] = json!("ai");
            }
            records.push(record);
        }
        insert_records(&app, records).await;
        let before = figures(&app).await;
        assert_eq!(before[0]["totalGames"], json!(24));

        match &app.db {
            Db::Fake(data) => {
                for row in data.lock().await.tables.game_record_ledger.values_mut() {
                    row.recorded_at -= (GAME_RECORD_RAW_RETENTION_DAYS + 1) * DAY_MS;
                }
            }
            Db::Pg(..) => panic!("the API tests run on the fake store"),
        }
        let purged = purge_expired(&app).await.expect("purgeExpired");
        assert_eq!(purged.game_records, 24);
        let mut tx = app.db.begin(None).await.expect("a store transaction");
        let held = tx
            .game_records_list(&from::<GameRecordQuery>(
                json!({ "source": "all", "mode": null, "patch": null }),
            ))
            .await
            .expect("gameRecords.list");
        tx.commit().await.expect("commit");
        assert!(held.is_empty(), "no record's detail is held");

        // Past the TTL every figure is recomputed from the totals (R5245000: beside reads answering what is
        // held).
        tokio::time::advance(Duration::from_secs(
            u64::try_from(CARD_STATS_CACHE_TTL_SECONDS).expect("a TTL") + 1,
        ))
        .await;
        for _ in 0..REFRESH_READS {
            figures(&app).await;
            settle().await;
        }
        assert_eq!(figures(&app).await, before);
    }
}

// R1367000: cards are read over their patch-history window. `?patch=` checks micro stability (#1832).
mod r1367000_card_stats_by_window {
    use super::*;
    use jackioh_engine::wire::stats::{PatchStep, PatchTier, WindowRequest, card_family, card_window};

    /// A card the page lists (no token) that a record counts once: outside `make_game_record`'s p2 deck.
    fn listed_once(id: &str) -> bool {
        jackioh_cards::CATALOG.get(id).is_some_and(|def| !def.is_token()) && !DEFAULT_P2_DECK.contains(&id)
    }

    /// The shipped history's X, its newest micro playing a `listed_once` card after X, that card, and a
    /// steady card.
    fn x_and_micro() -> (String, String, &'static str, &'static str) {
        x_and_micro_in(&jackioh_cards::patch_history())
    }

    /// `x_and_micro` over `history`. R646: a test reading the shipped history holds on the tree a promotion
    /// leaves, so the steady card is picked from the history, never named (#7546: a micro after X played
    /// core-001 there).
    fn x_and_micro_in(history: &[PatchStep]) -> (String, String, &'static str, &'static str) {
        for micro in (1..history.len()).rev() {
            if history[micro].tier != PatchTier::Micro {
                continue;
            }
            let Some(x) = history[..micro].iter().rposition(|step| step.tier != PatchTier::Micro) else {
                continue;
            };
            // The cards page lists no token, and a micro may play one alone (v0.9.4p's Axnit, #9107).
            for card in history[micro].plays.iter().filter(|card| listed_once(card)) {
                let previous = card_window(
                    history,
                    &history[micro - 1].version,
                    Some(card),
                    WindowRequest::Gated,
                    |_| 0,
                );
                if previous.versions.first() == Some(&history[x].version) {
                    let card: &'static str = card.clone().leak();
                    let (x, micro) = (&history[x].version, &history[micro].version);
                    return (x.clone(), micro.clone(), card, steady_card(history, x, micro, card));
                }
            }
        }
        panic!("the history holds a micro that plays a listed card after its X")
    }

    /// R1367000: the first `listed_once` card outside `card`'s family whose window at `micro` opens at `x`.
    fn steady_card(history: &[PatchStep], x: &str, micro: &str, card: &str) -> &'static str {
        let catalog: &'static jackioh_engine::wire::CardDefs = &jackioh_cards::CATALOG;
        catalog
            .keys()
            .find(|id| {
                let family = card_family(id);
                listed_once(id)
                    && family != card
                    && card_window(history, micro, Some(family), WindowRequest::Gated, |_| 0)
                        .versions
                        .first()
                        .map(String::as_str)
                        == Some(x)
            })
            .map(String::as_str)
            .unwrap_or_else(|| panic!("a catalog card no micro after {x} up to {micro} plays"))
    }

    fn live(id: String, patch: &str, card: &'static str, steady: &'static str) -> Value {
        make_game_record(
            &id,
            RecordOptions {
                source: Some("live"),
                patch: Some(patch.to_string()),
                p1_deck: Some(vec![card, steady]),
                ..RecordOptions::default()
            },
        )
    }

    fn dev(id: String, patch: &str, card: &'static str, steady: &'static str) -> Value {
        make_game_record(
            &id,
            RecordOptions {
                source: Some("dev"),
                patch: Some(patch.to_string()),
                p1_deck: Some(vec![card, steady]),
                ..RecordOptions::default()
            },
        )
    }

    /// The card page at the micro, its card, the steady card, X and the micro.
    async fn cards(x_games: i64, micro_games: i64) -> (Value, &'static str, &'static str, String, String) {
        let (x, micro, card, steady) = x_and_micro();
        let app = test_app().await;
        let mut records: Vec<Value> =
            (0..x_games).map(|n| live(format!("x-{n}"), &x, card, steady)).collect();
        records.extend((0..micro_games).map(|n| live(format!("micro-{n}"), &micro, card, steady)));
        records.extend((0..10).map(|n| dev(format!("pad-{n}"), &micro, card, steady)));
        insert_records(&app, records).await;
        let (status, _, data) = get_public(&app, &format!("/api/stats/cards?patch={micro}")).await;
        assert_eq!(status, 200);
        (data, card, steady, x, micro)
    }

    /// The newest X of `history`, and what the versions after it play.
    fn played_after_x(history: &[PatchStep]) -> (String, Vec<String>) {
        let at_x =
            history.iter().rposition(|step| step.tier != PatchTier::Micro).expect("a major has shipped");
        let played = history[at_x + 1..].iter().flat_map(|step| step.plays.clone()).collect();
        (history[at_x].version.clone(), played)
    }

    fn micro_step(version: &str, plays: &[&str]) -> PatchStep {
        PatchStep {
            version: version.to_string(),
            tier: PatchTier::Micro,
            plays: plays.iter().map(|family| family.to_string()).collect(),
        }
    }

    #[test]
    fn r1367000_the_steady_card_is_one_no_micro_after_x_plays() {
        // The shape #7523 shipped: after the history, a micro playing core-001 and core-002, then a newer
        // micro playing a family nothing after X plays.
        let mut history = jackioh_cards::patch_history();
        let (x, played) = played_after_x(&history);
        let newer = jackioh_cards::CATALOG
            .keys()
            .map(|id| card_family(id))
            .find(|family| {
                listed_once(family)
                    && !["core-001", "core-002"].contains(family)
                    && !played.iter().any(|p| p == family)
            })
            .expect("a family nothing after X plays");
        history.push(micro_step("steady-test-a", &["core-001", "core-002"]));
        history.push(micro_step("steady-test-b", &[newer]));
        // A newer micro that plays a token alone is passed over (#9107).
        let token = jackioh_cards::CATALOG
            .iter()
            .find(|(_, def)| def.is_token())
            .map(|(id, _)| id.as_str())
            .expect("a token");
        history.push(micro_step("steady-test-c", &[token]));
        let (got_x, got_micro, card, steady) = x_and_micro_in(&history);
        assert_eq!((got_x.as_str(), got_micro.as_str(), card), (x.as_str(), "steady-test-b", newer));
        assert!(!["core-001", "core-002"].contains(&card_family(steady)), "{steady} was played after X");
        assert_ne!(card_family(steady), card);
        assert!(!DEFAULT_P2_DECK.contains(&steady), "{steady} is in the p2 deck");
        assert!(!jackioh_cards::card_def(steady).is_token(), "{steady} is a token");
        let window =
            card_window(&history, "steady-test-b", Some(card_family(steady)), WindowRequest::Gated, |_| 0);
        assert_eq!(window.versions.first(), Some(&x));
    }

    #[test]
    fn r1367000_the_micros_card_is_one_the_page_lists() {
        // The shape #9107 shipped: the newest micro that plays anything plays only a token.
        let mut history = jackioh_cards::patch_history();
        let (x, played) = played_after_x(&history);
        let unplayed = |id: &&str| !played.iter().any(|p| p == id);
        let mut ids = jackioh_cards::CATALOG.keys().map(String::as_str);
        let listed = ids
            .clone()
            .find(|id| listed_once(id) && card_family(id) == *id && unplayed(id))
            .expect("a listed card nothing after X plays");
        let token = ids
            .find(|id| jackioh_cards::card_def(id).is_token() && unplayed(id))
            .expect("a token nothing after X plays");
        history.push(micro_step("listed-test", &[listed]));
        for skipped in [&[token][..], &DEFAULT_P2_DECK, &["no-such-card"]] {
            let mut history = history.clone();
            history.push(micro_step("skipped-test", skipped));
            let (got_x, got_micro, card, _) = x_and_micro_in(&history);
            assert_eq!(
                (got_x.as_str(), got_micro.as_str(), card),
                (x.as_str(), "listed-test", listed),
                "{skipped:?}"
            );
        }
    }

    #[tokio::test]
    async fn r1367000_the_provisional_label_follows_the_card_window_not_the_patch() {
        let short = PUBLIC_STATS_MIN_LIVE_GAMES - 300;
        let (data, card, steady, x, micro) = cards(300, short).await;
        assert_eq!(data["gate"]["liveGames"], json!(PUBLIC_STATS_MIN_LIVE_GAMES));
        assert_eq!(data["gate"]["cleared"], json!(true));
        assert_eq!(data["source"], "live");
        let core = find(&data["cards"], "id", &json!(steady)).expect("the steady card is listed");
        assert_eq!(core["window"]["from"], json!(x));
        assert_eq!(core["window"]["source"], "live");
        assert_eq!(core["games"], json!(PUBLIC_STATS_MIN_LIVE_GAMES));
        // The micro reopened the window: its 700 live games and the previous window's 300 are short, so AI
        // games pad it.
        let stat = find(&data["cards"], "id", &json!(card)).expect("the card is listed");
        assert_eq!(stat["window"]["from"], json!(micro));
        assert_eq!(stat["window"]["liveGames"], json!(short));
        assert_eq!(stat["window"]["source"], "provisional");
        assert_eq!(stat["games"], json!(short + 10));
    }

    #[tokio::test]
    async fn r1367000_a_short_card_window_shows_its_previous_window_once_that_one_clears() {
        let (data, card, _, x, _) = cards(PUBLIC_STATS_MIN_LIVE_GAMES, PUBLIC_STATS_MIN_LIVE_GAMES - 1).await;
        let stat = find(&data["cards"], "id", &json!(card)).expect("the card is listed");
        assert_eq!(stat["window"]["source"], "previous");
        assert_eq!(stat["window"]["counted"][0], json!(x));
        assert_eq!(stat["games"], json!(PUBLIC_STATS_MIN_LIVE_GAMES));
        let (data, card, _, _, micro) = cards(0, PUBLIC_STATS_MIN_LIVE_GAMES).await;
        let stat = find(&data["cards"], "id", &json!(card)).expect("the card is listed");
        assert_eq!(stat["window"]["source"], "live");
        assert_eq!(stat["window"]["counted"][0], json!(micro));
        assert_eq!(stat["games"], json!(PUBLIC_STATS_MIN_LIVE_GAMES));
    }

    #[tokio::test]
    async fn r9151000_a_card_short_of_games_since_its_last_change_shows_the_window_before() {
        let (x, micro, card, steady) = x_and_micro();
        let app = test_app().await;
        let mut records: Vec<Value> = (0..30).map(|n| dev(format!("x-{n}"), &x, card, steady)).collect();
        records.extend((0..5).map(|n| dev(format!("micro-{n}"), &micro, card, steady)));
        insert_records(&app, records).await;
        let (status, _, data) = get_public(&app, &format!("/api/stats/cards?patch={micro}")).await;
        assert_eq!(status, 200);
        let stat = find(&data["cards"], "id", &json!(card)).expect("the card is listed");
        assert_eq!(stat["window"]["from"], json!(micro));
        assert_eq!(stat["window"]["source"], "previousProvisional");
        assert_eq!(stat["window"]["counted"][0], json!(x));
        assert_eq!((&stat["games"], &stat["hasEnoughGames"]), (&json!(30), &json!(true)));
        let kept = find(&data["cards"], "id", &json!(steady)).expect("the steady card is listed");
        assert_eq!((&kept["games"], &kept["window"]["source"]), (&json!(35), &json!("provisional")));
        // The report's own source is the window every card shares.
        assert_eq!(data["source"], "provisional");
        // Asked for development games, the card's own window answers, short as it is.
        let (_, _, data) = get_public(&app, &format!("/api/stats/cards?patch={micro}&source=dev")).await;
        let stat = find(&data["cards"], "id", &json!(card)).expect("the card is listed");
        assert_eq!((&stat["games"], &stat["hasEnoughGames"]), (&json!(5), &json!(false)));
    }

    #[tokio::test]
    async fn r1973001_r1973002_the_route_lists_every_patch_newest_first_with_a_gameless_patch_folded_in() {
        let (x, micro, card, steady) = x_and_micro();
        let app = test_app().await;
        let mut records: Vec<Value> = (0..5).map(|n| live(format!("x-{n}"), &x, card, steady)).collect();
        records.extend((0..3).map(|n| dev(format!("pad-{n}"), &micro, card, steady)));
        insert_records(&app, records).await;
        // R4677000: a dev account is listed every patch.
        let (status, _, data) = request(&app, "GET", "/api/stats/cards", Some(DEV_TOKEN), None).await;
        assert_eq!(status, 200);
        let patches = data["patches"].as_array().expect("the patches are a list");
        let history = jackioh_cards::patch_history();
        let newest = &history.last().expect("a version has shipped").version;
        let versions = |window: &Value| -> Vec<String> {
            window["versions"]
                .as_array()
                .expect("a window lists its versions")
                .iter()
                .map(|version| version.as_str().expect("a version").to_string())
                .collect()
        };
        assert_eq!(versions(&patches[0]).last(), Some(newest));
        let held = patches.iter().find(|window| versions(window)[0] == x).expect("X opens a window");
        assert_eq!((&held["games"], &held["liveGames"]), (&json!(8), &json!(5)));
        assert!(versions(held).contains(&micro));
        // R1973001: no other patch had a game, so each folds into the window before; only a major, X or
        // (R3526000) the newest patch opens one.
        let newest_patch =
            &history.iter().rfind(|step| step.tier != PatchTier::Micro).expect("a major has shipped").version;
        for window in patches {
            let first = &versions(window)[0];
            let step = history.iter().find(|step| &step.version == first).expect("a shipped version");
            assert!(
                step.tier == PatchTier::Major || *first == x || first == newest_patch,
                "{first} opens a window with no game played on it"
            );
        }
        let listed: Vec<String> = patches.iter().rev().flat_map(versions).collect();
        let shipped: Vec<String> = history.iter().map(|step| step.version.clone()).collect();
        assert_eq!(listed, shipped);
    }

    #[tokio::test]
    async fn r3526000_a_patch_whose_games_are_its_micros_opens_its_window_as_does_the_newest_patch() {
        let history = jackioh_cards::patch_history();
        // A replaced patch with a micro after it: v0.5.11 shipped with v0.5.11b, so every game is under the
        // micro.
        let at = (0..history.len().saturating_sub(1))
            .rev()
            .find(|&at| {
                history[at].tier == PatchTier::Patch
                    && history[at + 1].tier == PatchTier::Micro
                    && history[at + 1..].iter().any(|step| step.tier != PatchTier::Micro)
            })
            .expect("a replaced patch has a micro after it");
        let (patch, micro) = (&history[at].version, &history[at + 1].version);
        let app = test_app().await;
        let records: Vec<Value> =
            (0..4).map(|n| live(format!("micro-{n}"), micro, "core-002", "core-001")).collect();
        insert_records(&app, records).await;
        let (status, _, data) = get_public(&app, "/api/stats/cards").await;
        assert_eq!(status, 200);
        let patches = data["patches"].as_array().expect("the patches are a list");
        let first = |window: &Value| window["versions"][0].as_str().expect("a version").to_string();
        let held = patches.iter().find(|window| first(window) == *patch).expect("the patch opens a window");
        assert_eq!((&held["games"], &held["liveGames"]), (&json!(4), &json!(4)));
        assert_eq!(held["versions"][1], json!(micro));
        let newest_patch =
            &history.iter().rfind(|step| step.tier != PatchTier::Micro).expect("a major has shipped").version;
        assert_eq!(first(&patches[0]), *newest_patch);
    }
}

// R4677000: non-dev readers see the newest line plus two of the line before, or the five newest, whichever is
// longer. A dev account reads every patch.
mod r4677000_patches_by_reader {
    use super::*;
    use std::time::Duration;

    use jackioh_engine::wire::stats::{PatchTier, PatchWindow};
    use jackioh_server::api::stats::public_patch_count;
    use jackioh_server::config::{PUBLIC_STATS_PATCHES_LINE_BEFORE, PUBLIC_STATS_PATCHES_NEWEST};

    use crate::support::deps::{TestAppOptions, add_user, test_app_with};
    use crate::support::store::fake;

    async fn get_as(app: &Arc<App>, path: &str, token: Option<&str>) -> (u16, HeaderMap, Value) {
        request(app, "GET", path, token, None).await
    }

    fn names(data: &Value) -> Vec<String> {
        data["patches"]
            .as_array()
            .expect("the patches are a list")
            .iter()
            .map(|window| window["versions"][0].as_str().expect("a version").to_string())
            .collect()
    }

    fn line(version: &str) -> String {
        version.split('.').take(2).collect::<Vec<_>>().join(".")
    }

    fn live_on(id: String, patch: &str) -> Value {
        make_game_record(
            &id,
            RecordOptions {
                source: Some("live"),
                patch: Some(patch.to_string()),
                ..RecordOptions::default()
            },
        )
    }

    fn window(name: &str) -> PatchWindow {
        PatchWindow { versions: vec![name.to_string()], games: 0, live_games: 0 }
    }

    fn windows(names: &[&str]) -> Vec<PatchWindow> {
        names.iter().map(|name| window(name)).collect()
    }

    /// Shipped versions that open a window once played on, newest first, of the newest line and the one
    /// before.
    fn the_two_newest_lines() -> (Vec<String>, Vec<String>) {
        let history = jackioh_cards::patch_history();
        let opening: Vec<String> = history
            .iter()
            .rev()
            .filter(|step| step.tier != PatchTier::Micro)
            .map(|step| step.version.clone())
            .collect();
        let newest = line(&opening[0]);
        let current: Vec<String> =
            opening.iter().take_while(|version| line(version) == newest).cloned().collect();
        let before_line = line(&opening[current.len()]);
        let before: Vec<String> = opening[current.len()..]
            .iter()
            .take_while(|version| line(version) == before_line)
            .cloned()
            .collect();
        (current, before)
    }

    #[test]
    fn r4677000_the_longer_run_of_the_newest_line_with_two_of_the_line_before_or_the_five_newest() {
        let after_a_major = windows(&["v0.7.0", "v0.6.3", "v0.6.2", "v0.6.1", "v0.6.0", "v0.5.1", "v0.5.0"]);
        assert_eq!(1 + PUBLIC_STATS_PATCHES_LINE_BEFORE, 3);
        assert_eq!(public_patch_count(&after_a_major), PUBLIC_STATS_PATCHES_NEWEST);
        let long_line =
            windows(&["v0.6.3", "v0.6.2", "v0.6.1", "v0.6.0", "v0.5.9", "v0.5.8", "v0.5.7", "v0.4.0"]);
        assert_eq!(public_patch_count(&long_line), 4 + PUBLIC_STATS_PATCHES_LINE_BEFORE);
        let thin_before =
            windows(&["v0.6.5", "v0.6.4", "v0.6.3", "v0.6.2", "v0.6.1", "v0.6.0", "v0.5.0", "v0.4.0"]);
        assert_eq!(public_patch_count(&thin_before), 7);
        assert_eq!(public_patch_count(&windows(&["v0.1.1", "v0.1.0"])), 2);
        assert_eq!(public_patch_count(&[]), 0);
        let tenth = windows(&["v0.10.2", "v0.10.1", "v0.10.0", "v0.1.9", "v0.1.8", "v0.1.7", "v0.1.6"]);
        assert_eq!(public_patch_count(&tenth), 3 + PUBLIC_STATS_PATCHES_LINE_BEFORE);
    }

    #[tokio::test]
    async fn r4677000_with_a_game_on_every_patch_of_the_two_newest_lines_anyone_reads_the_longer_run() {
        // Holds for any shipped history (#5339): the long newest line plus two before, or after a major the
        // five newest.
        let (current, before) = the_two_newest_lines();
        let app = test_app().await;
        // A game on each patch of the two lines opens its window (R1973001).
        let records: Vec<Value> = current
            .iter()
            .chain(&before)
            .enumerate()
            .map(|(n, version)| live_on(format!("line-{n}"), version))
            .collect();
        insert_records(&app, records).await;

        let (_, _, all) = get_as(&app, "/api/stats/cards", Some(DEV_TOKEN)).await;
        let every = names(&all);
        let two_lines: Vec<String> = current.iter().chain(&before).cloned().collect();
        assert_eq!(every[..two_lines.len()], two_lines[..]);
        let readable = (current.len() + before.len().min(PUBLIC_STATS_PATCHES_LINE_BEFORE))
            .max(PUBLIC_STATS_PATCHES_NEWEST);
        assert!(every.len() > readable, "{every:?}");
        for token in [None, Some(USER_TOKEN)] {
            let (status, _, data) = get_as(&app, "/api/stats/cards", token).await;
            assert_eq!(status, 200);
            assert_eq!(names(&data), every[..readable].to_vec(), "{token:?}");
            assert_eq!(data["olderPatchesForDevs"], json!(true));
        }
        let next = &every[readable];
        let (status, _, refused) = get_public(&app, &format!("/api/stats/cards?patch={next}")).await;
        assert_eq!((status, refused["error"]["code"].clone()), (403, json!("patch_dev_only")));
    }

    #[tokio::test]
    async fn r4677000_anyone_reads_the_five_newest_patches_when_that_run_is_longer() {
        // No games: each line folds to its major (R1973001), plus the newest patch on the newest line, so two
        // lines make at most three, short of five (#5339).
        let newest = jackioh_cards::patch_history()
            .into_iter()
            .rfind(|step| step.tier != PatchTier::Micro)
            .expect("a major has shipped");
        let newest_line_windows = if newest.tier == PatchTier::Major { 1 } else { 2 };
        let app = test_app().await;
        let (_, _, all) = get_as(&app, "/api/stats/cards", Some(DEV_TOKEN)).await;
        let every = names(&all);
        let newest_line = every.iter().take_while(|name| line(name) == line(&every[0])).count();
        assert_eq!(newest_line, newest_line_windows);
        assert!(newest_line + 1 < PUBLIC_STATS_PATCHES_NEWEST);
        assert!(every.len() > PUBLIC_STATS_PATCHES_NEWEST);
        let (status, _, data) = get_public(&app, "/api/stats/cards").await;
        assert_eq!(status, 200);
        assert_eq!(names(&data), every[..PUBLIC_STATS_PATCHES_NEWEST].to_vec());
    }

    #[tokio::test]
    async fn r4677000_a_dev_account_reads_every_patch_back_to_v0_1_0() {
        let history = jackioh_cards::patch_history();
        let first = &history[0].version;
        let app = test_app().await;
        insert_records(&app, vec![live_on("old-1".to_string(), first)]).await;

        // R1310004's dev fixture: every window, from the first version shipped.
        let (status, headers, data) = get_as(&app, "/api/stats/cards", Some(DEV_TOKEN)).await;
        assert_eq!(status, 200);
        let listed = names(&data);
        assert_eq!(listed.last(), Some(first));
        let versions: Vec<String> = data["patches"]
            .as_array()
            .expect("the patches are a list")
            .iter()
            .rev()
            .flat_map(|window| window["versions"].as_array().expect("versions").clone())
            .map(|version| version.as_str().expect("a version").to_string())
            .collect();
        let shipped: Vec<String> = history.iter().map(|step| step.version.clone()).collect();
        assert_eq!(versions, shipped);
        assert_eq!(data["olderPatchesForDevs"], json!(false));
        assert_eq!(cache_control(&headers), Some("private, no-store"));
        for path in [format!("/api/stats/cards?patch={first}"), format!("/api/stats/games?patch={first}")] {
            let (status, _, body) = get_as(&app, &path, Some(DEV_TOKEN)).await;
            assert_eq!(status, 200, "{path}");
            assert_eq!(body["totalGames"], json!(1), "{path}");
        }

        // An account `DEV_PROFILE_IDS` lists, whose profile id is not its user id, reads them too.
        let listed_id = "d0000000-0000-4000-8000-000004677000";
        let listed_app = test_app_with(TestAppOptions {
            env: vec![("DEV_PROFILE_IDS".to_string(), listed_id.to_string())],
            ..TestAppOptions::default()
        })
        .await;
        fake(&listed_app).lock().await.seed_profile(json!({
            "id": listed_id,
            "userId": "user-4677",
            "status": "active",
            "username": "Dev4677",
            "usernamePrompted": true,
        }));
        let token = add_user(&listed_app, "user-4677", "user-4677@example.test", true);
        let (status, _, body) =
            get_as(&listed_app, &format!("/api/stats/cards?patch={first}"), Some(&token)).await;
        assert_eq!(status, 200);
        assert_eq!(body["olderPatchesForDevs"], json!(false));
    }

    #[tokio::test]
    async fn r4677000_a_patch_past_the_callers_is_403_patch_dev_only_on_both_routes() {
        let history = jackioh_cards::patch_history();
        let first = &history[0].version;
        let micro =
            &history.iter().find(|step| step.tier == PatchTier::Micro).expect("a micro has shipped").version;
        let app = test_app().await;
        for token in [None, Some(USER_TOKEN)] {
            for patch in [first, micro] {
                for route in ["cards", "games"] {
                    let path = format!("/api/stats/{route}?patch={patch}");
                    let (status, _, body) = get_as(&app, &path, token).await;
                    assert_eq!(status, 403, "{path} {token:?}");
                    assert_eq!(body["error"]["code"], json!("patch_dev_only"), "{path}");
                }
            }
        }
        // An unverified token reads as none: the route stays open and the limit holds.
        let (status, _, _) = get_as(&app, "/api/stats/cards", Some("not-a-token")).await;
        assert_eq!(status, 200);
        let (status, _, _) =
            get_as(&app, &format!("/api/stats/cards?patch={first}"), Some("not-a-token")).await;
        assert_eq!(status, 403);
        let (status, _, _) = get_public(&app, &format!("/api/stats/cards?patch={}", current_patch())).await;
        assert_eq!(status, 200);

        let (_, _, page) = get_public(&app, "/api/stats/cards").await;
        let oldest = names(&page).last().expect("a patch").clone();
        let path = format!("/api/stats/cards?patch={oldest}");
        let (_, _, anyone) = get_public(&app, &path).await;
        assert_eq!(anyone["previousPatch"], Value::Null);
        let (_, _, dev) = get_as(&app, &path, Some(DEV_TOKEN)).await;
        assert!(dev["previousPatch"].is_string(), "{}", dev["previousPatch"]);
    }

    #[tokio::test]
    async fn r4677000_the_drill_down_lists_only_the_callers_patches() {
        let history = jackioh_cards::patch_history();
        let first = history[0].version.clone();
        let current = current_patch();
        let gate = count(PUBLIC_STATS_MIN_LIVE_GAMES);
        // R4965000: the window just past anyone's patches; its first version's totals are folded by play
        // version.
        let windows_with = |played: &[&str]| {
            jackioh_engine::wire::stats::patch_windows(
                &history,
                |version| i64::from(played.contains(&version)),
                |version| i64::from(played.contains(&version)),
            )
        };
        let before = windows_with(&[first.as_str(), current.as_str()]);
        let beyond = before[public_patch_count(&before)].versions[0].clone();
        let after = windows_with(&[first.as_str(), beyond.as_str(), current.as_str()]);
        assert_eq!(after[public_patch_count(&after)].versions[0], beyond);
        assert_ne!(beyond, first);
        let app = test_app().await;
        let mut records: Vec<Value> = (0..gate).map(|n| live_on(format!("first-{n}"), &first)).collect();
        records.extend((0..gate).map(|n| live_on(format!("beyond-{n}"), &beyond)));
        records.extend((0..gate).map(|n| live_on(format!("now-{n}"), &current)));
        insert_records(&app, records).await;
        let patches = |data: &Value| -> Vec<Value> {
            data["patches"]
                .as_array()
                .expect("the patches are a list")
                .iter()
                .map(|row| row["patch"].clone())
                .collect()
        };
        // R4965000: a dev account's list stops at the snapshot's filed patches; the first version is a
        // `?patch=` away.
        let (_, _, dev) = get_as(&app, "/api/stats/cards/core-001", Some(DEV_TOKEN)).await;
        assert_eq!(patches(&dev), vec![json!(beyond), json!(current)]);
        for token in [None, Some(USER_TOKEN)] {
            let (status, _, anyone) = get_as(&app, "/api/stats/cards/core-001", token).await;
            assert_eq!(status, 200);
            assert_eq!(patches(&anyone), vec![json!(current)], "{token:?}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r4677000_the_kept_figures_never_cross_from_one_reader_to_another() {
        let history = jackioh_cards::patch_history();
        let first = history[0].version.clone();
        let app = test_app().await;
        insert_records(&app, vec![live_on("old-1".to_string(), &first)]).await;
        let old_cards = format!("/api/stats/cards?patch={first}");
        let old_games = format!("/api/stats/games?patch={first}");

        // A dev account reads first; anyone after it, in the same TTL, is still refused and sees the newest
        // patches.
        let (_, _, dev_page) = get_as(&app, "/api/stats/cards", Some(DEV_TOKEN)).await;
        for path in [&old_cards, &old_games] {
            assert_eq!(get_as(&app, path, Some(DEV_TOKEN)).await.0, 200, "{path}");
        }
        tokio::time::advance(Duration::from_secs(1)).await;
        for path in [&old_cards, &old_games] {
            assert_eq!(get_public(&app, path).await.0, 403, "{path}");
        }
        let (_, anyone_headers, anyone_page) = get_public(&app, "/api/stats/cards").await;
        assert!(names(&anyone_page).len() < names(&dev_page).len());
        // What anyone was answered never stands in for the dev account's.
        let (_, dev_headers, dev_again) = get_as(&app, "/api/stats/cards", Some(DEV_TOKEN)).await;
        assert_eq!(names(&dev_again), names(&dev_page));

        assert_eq!(cache_control(&dev_headers), Some("private, no-store"));
        assert_eq!(
            cache_control(&anyone_headers),
            Some(format!("public, max-age={CARD_STATS_MAX_AGE_SECONDS}").as_str())
        );
        for path in ["/api/stats/cards", "/api/stats/games", "/api/stats/cards/core-001"] {
            for token in [None, Some(DEV_TOKEN)] {
                let (status, headers, _) = get_as(&app, path, token).await;
                assert_eq!(status, 200, "{path}");
                let vary = headers.get("vary").and_then(|value| value.to_str().ok()).unwrap_or("");
                assert!(vary.contains("Authorization"), "{path} {token:?}: {vary}");
                let expected = if token.is_some() {
                    "private, no-store".to_string()
                } else {
                    format!("public, max-age={CARD_STATS_MAX_AGE_SECONDS}")
                };
                assert_eq!(cache_control(&headers), Some(expected.as_str()), "{path} {token:?}");
            }
        }
    }
}

mod r4675001_play_versions {
    use super::*;
    use jackioh_engine::wire::stats::{PatchTier, major_line_versions};

    fn keys(value: &Value) -> Vec<String> {
        let mut keys: Vec<String> = value.as_object().expect("an object").keys().cloned().collect();
        keys.sort();
        keys
    }

    #[tokio::test]
    async fn r4675001_the_route_lists_every_play_version_and_an_old_one_with_no_totals() {
        let app = test_app().await;
        let floor = count(CARD_STATS_MIN_SAMPLE);
        let records: Vec<Value> =
            (0..floor).map(|i| make_game_record(&format!("pv-{i}"), RecordOptions::default())).collect();
        insert_records(&app, records).await;

        let (status, headers, data) = get_public(&app, "/api/stats/versions").await;
        assert_eq!(status, 200);
        let ttl = format!("public, max-age={CARD_STATS_MAX_AGE_SECONDS}");
        assert_eq!(cache_control(&headers), Some(ttl.as_str()));
        // Figures only, and no source (R661).
        assert_eq!(
            keys(&data),
            [
                "bandHigh",
                "bandLow",
                "createdDecisiveness",
                "decisiveness",
                "field",
                "minSample",
                "mode",
                "pilot",
                "versions"
            ]
        );
        assert_eq!((&data["pilot"], &data["mode"]), (&json!("merged"), &json!("all")));
        assert_eq!(data["minSample"], json!(CARD_STATS_MIN_SAMPLE));
        let rows = data["versions"].as_array().expect("versions is a list");
        let versions = jackioh_cards::deck_play_versions();
        // R8230000: the tokens' rows after the deck cards'.
        assert_eq!(rows.len(), versions.len() + jackioh_cards::token_play_versions().len());
        assert_eq!(
            keys(&rows[0]),
            [
                "adjustedHigh",
                "adjustedLow",
                "adjustedWinRate",
                "card",
                "decisiveness",
                "first",
                "firstShipped",
                "games",
                "hasEnoughGames",
                "id",
                "iteration",
                "iterationSort",
                "last",
                "live",
                "name",
                "patches",
                "playRate",
                "tier",
                "token",
                "winRate"
            ]
        );
        for (row, version) in rows.iter().zip(&versions) {
            assert_eq!(row["token"], json!(false));
            assert_eq!(row["id"], json!(version.id));
            assert_eq!(row["iteration"], json!(version.iteration_label()));
            // R5479000: its separate sortable key; the client parses no label.
            assert_eq!(row["iterationSort"], json!(version.iteration_sort_key()));
        }

        let core: Vec<&Value> = rows.iter().filter(|row| row["card"] == json!("core-001")).collect();
        let live = core.last().expect("core-001 has play versions");
        assert_eq!(live["live"], json!(true));
        assert_eq!(live["last"], json!(current_patch()));
        assert_eq!(live["games"], json!(floor));
        assert_eq!(live["hasEnoughGames"], json!(true));
        assert!(live["tier"].is_string(), "{live}");
        assert!(live["adjustedWinRate"].is_number(), "{live}");
        // R4678001: the patches its versions reach.
        assert!(live["patches"].as_u64().is_some_and(|patches| patches >= 1), "{live}");
        let shipped = jackioh_cards::shipped_versions();
        let first = live["first"].as_str().expect("first is a version");
        assert_eq!(live["firstShipped"], json!(shipped.iter().position(|version| *version == first)));

        let oldest = core[0];
        assert_eq!(oldest["first"], json!(jackioh_cards::shipped_versions()[0]));
        assert_eq!(oldest["firstShipped"], json!(0));
        assert_eq!(oldest["iteration"], json!("v1"));
        let oldest_version = versions
            .iter()
            .find(|version| oldest["id"] == json!(version.id))
            .expect("the oldest core-001 play version");
        assert_eq!(oldest["iterationSort"], json!(oldest_version.iteration_sort_key()));
        assert_eq!(oldest["live"], json!(false));
        assert_eq!(oldest["games"], json!(0));
        assert_eq!(oldest["hasEnoughGames"], json!(false));
        for figure in ["adjustedWinRate", "adjustedLow", "adjustedHigh", "tier", "winRate", "playRate"] {
            assert_eq!(oldest[figure], Value::Null, "{figure}");
        }
        // R5036000: nor a Decisiveness, sent as null.
        assert_eq!(oldest["decisiveness"], Value::Null);

        let (_, _, conquest) = get_public(&app, "/api/stats/versions?mode=bo3&pilot=human").await;
        assert_eq!((&conquest["pilot"], &conquest["mode"]), (&json!("human"), &json!("bo3")));
        let row = find(&conquest["versions"], "id", &live["id"]).expect("the live row");
        assert_eq!(row["games"], json!(0));
        // R5035000: a match type moves no number.
        assert_eq!(row["iteration"], live["iteration"]);
        assert_eq!(row["iterationSort"], live["iterationSort"]);
    }

    // R5040000: `?scope=major` sends live play versions cut to the newest major's line; no or unknown scope
    // answers the whole table.
    #[tokio::test]
    async fn r5040000_scope_major_answers_the_live_play_versions_cut_to_the_newest_major_and_no_scope_answers_as_before()
     {
        let history = jackioh_cards::patch_history();
        let major =
            history.iter().rposition(|step| step.tier == PatchTier::Major).expect("a major has shipped");
        assert!(major > 0, "a version shipped before the newest major");
        let before = history[major - 1].version.clone();
        let plays = jackioh_cards::deck_play_versions();
        let spanning = plays
            .iter()
            .find(|play| play.live && play.versions.contains(&before))
            .expect("a live play version crosses the newest major");
        let card: &'static str = jackioh_cards::CATALOG_IDS
            .iter()
            .find(|id| **id == spanning.card)
            .map(String::as_str)
            .expect("a catalog card");
        let other: &'static str = jackioh_cards::CATALOG_IDS
            .iter()
            .find(|id| **id != spanning.card)
            .map(String::as_str)
            .expect("another catalog card");
        let floor = count(CARD_STATS_MIN_SAMPLE);
        let on = |patch: String, from: usize| {
            (from..from + floor).map(move |i| {
                make_game_record(
                    &format!("scope-{i}"),
                    RecordOptions {
                        patch: Some(patch.clone()),
                        p1_deck: Some(vec![card]),
                        p2_deck: Some(vec![other]),
                        ..RecordOptions::default()
                    },
                )
            })
        };
        let app = test_app().await;
        insert_records(&app, on(before.clone(), 0).chain(on(current_patch(), floor)).collect()).await;

        let (_, _, whole) = get_public(&app, "/api/stats/versions").await;
        let (status, headers, cut) = get_public(&app, "/api/stats/versions?scope=major").await;
        assert_eq!(status, 200);
        let ttl = format!("public, max-age={CARD_STATS_MAX_AGE_SECONDS}");
        assert_eq!(cache_control(&headers), Some(ttl.as_str()));
        assert_eq!(keys(&cut), keys(&whole));
        // R8230000: the deck cards' rows, then the tokens' cut alike.
        let tokens = jackioh_cards::token_play_versions();
        let expected: Vec<Value> = major_line_versions(&plays, &history)
            .iter()
            .chain(&major_line_versions(&tokens, &history))
            .map(|play| json!(play.id))
            .collect();
        let every: Vec<Value> = cut["versions"].as_array().expect("versions is a list").clone();
        assert_eq!(every.iter().map(|row| row["id"].clone()).collect::<Vec<_>>(), expected);
        let rows: Vec<&Value> = every.iter().filter(|row| row["token"] == json!(false)).collect();
        assert!(!rows.is_empty());
        assert!(rows.len() < plays.len(), "the closed play versions have no row");
        let line: Vec<Value> = history[major..].iter().map(|step| json!(step.version)).collect();
        for row in rows {
            assert_eq!(row["live"], json!(true), "{row}");
            assert!(line.contains(&row["first"]), "{row}");
            assert_eq!(row["last"], json!(current_patch()), "{row}");
        }
        let id = json!(spanning.id);
        let cut_row = find(&cut["versions"], "id", &id).expect("the spanning row, cut");
        assert_eq!(cut_row["first"], json!(history[major].version));
        assert_eq!(cut_row["iteration"], json!(spanning.iteration_label()));
        assert_eq!(cut_row["iterationSort"], json!(spanning.iteration_sort_key()));
        assert_eq!(cut_row["games"], json!(floor));

        let all = whole["versions"].as_array().expect("versions is a list");
        assert_eq!(all.iter().filter(|row| row["token"] == json!(false)).count(), plays.len());
        let whole_row = find(&whole["versions"], "id", &id).expect("the spanning row");
        assert_eq!(whole_row["first"], json!(spanning.first()));
        assert_eq!(whole_row["games"], json!(2 * floor));
        let patches = |row: &Value| row["patches"].as_u64().expect("a patch count");
        assert!(patches(whole_row) > patches(cut_row), "{whole_row} {cut_row}");

        let (_, _, unknown) = get_public(&app, "/api/stats/versions?scope=nonsense").await;
        assert_eq!(unknown, whole);
    }
}

mod r377_public_stats_match_type {
    use super::*;

    fn mode_games(mode: &'static str, winner: &'static str, from: usize, count: usize) -> Vec<Value> {
        (from..from + count)
            .map(|i| {
                make_game_record(
                    &format!("mode-{mode}-{i}"),
                    RecordOptions {
                        source: Some("live"),
                        mode: Some(mode),
                        p1_deck: Some(vec!["core-001", "core-002"]),
                        winner: Some(winner),
                        ..RecordOptions::default()
                    },
                )
            })
            .collect()
    }

    /// 25 live games of each of R257's three modes: `bo1` won by p1, `bo3` by p2, `random` by p1.
    async fn seed_three_modes(app: &App) {
        let mut records = Vec::new();
        records.extend(mode_games("bo1", "p1", 1, 25));
        records.extend(mode_games("bo3", "p2", 101, 25));
        records.extend(mode_games("random", "p1", 201, 25));
        insert_records(app, records).await;
    }

    #[tokio::test]
    async fn r377_get_api_stats_cards_filters_cards_by_match_type() {
        let app = test_app().await;
        seed_three_modes(&app).await;

        let (_, _, bo1) = get_public(&app, "/api/stats/cards?source=live&mode=bo1").await;
        assert_eq!(bo1["totalGames"], json!(25));
        assert_eq!(bo1["mode"], json!("bo1"));
        assert_eq!(bo1["modeLabel"], json!("Best of 1"));
        assert_eq!(bo1["summary"]["mode"], json!("bo1"));
        let bo1_card = find(&bo1["cards"], "id", &json!("core-001")).expect("core-001 is listed");
        assert_eq!(bo1_card["games"], json!(25));
        assert_eq!(bo1_card["winRate"].as_f64(), Some(1.0));

        let (_, _, bo3) = get_public(&app, "/api/stats/cards?source=live&mode=bo3").await;
        assert_eq!(bo3["totalGames"], json!(25));
        assert_eq!(bo3["mode"], json!("bo3"));
        assert_eq!(bo3["modeLabel"], json!("Conquest"));
        let bo3_card = find(&bo3["cards"], "id", &json!("core-001")).expect("core-001 is listed");
        assert_eq!(bo3_card["games"], json!(25));
        assert_eq!(bo3_card["winRate"].as_f64(), Some(0.0));

        let (_, _, random) = get_public(&app, "/api/stats/cards?source=live&mode=random").await;
        assert_eq!(random["totalGames"], json!(25));
        assert_eq!(random["mode"], json!("random"));
        assert_eq!(random["modeLabel"], json!("All random"));
        let random_card = find(&random["cards"], "id", &json!("core-001")).expect("core-001 is listed");
        assert_eq!(random_card["games"], json!(25));
    }

    #[tokio::test]
    async fn r377_get_api_stats_cards_defaults_to_every_mode() {
        let app = test_app().await;
        seed_three_modes(&app).await;

        let (_, _, missing) = get_public(&app, "/api/stats/cards?source=live").await;
        let (_, _, all) = get_public(&app, "/api/stats/cards?source=live&mode=all").await;
        let (_, _, bogus) = get_public(&app, "/api/stats/cards?source=live&mode=bogus").await;
        assert_eq!(missing, all);
        assert_eq!(bogus, all);
        assert_eq!(all["totalGames"], json!(75));
        assert_eq!(all["mode"], json!("all"));
        assert_eq!(all["modeLabel"], json!("All modes"));
        assert_eq!(all["summary"]["mode"], json!("all"));
    }

    #[tokio::test]
    async fn r978000_kept_reports_are_keyed_by_match_type() {
        let app = test_app().await;
        seed_three_modes(&app).await;

        let (_, _, bo1_first) = get_public(&app, "/api/stats/cards?source=live&mode=bo1").await;
        let (_, _, bo3) = get_public(&app, "/api/stats/cards?source=live&mode=bo3").await;
        assert_ne!(bo1_first, bo3);
        let (_, _, bo1_again) = get_public(&app, "/api/stats/cards?source=live&mode=bo1").await;
        assert_eq!(bo1_again, bo1_first);
    }

    #[tokio::test]
    async fn r377_get_api_stats_cards_answers_empty_figures_when_a_mode_has_no_games() {
        let app = test_app().await;
        insert_records(&app, mode_games("bo1", "p1", 1, 25)).await;

        let (status, _, random) = get_public(&app, "/api/stats/cards?source=live&mode=random").await;
        assert_eq!(status, 200);
        assert_eq!(random["totalGames"], json!(0));
        assert_eq!(random["mode"], json!("random"));
        for card in random["cards"].as_array().expect("cards is a list") {
            assert_eq!(card["games"], json!(0));
            assert_eq!(card["hasEnoughGames"], json!(false));
        }
        assert_eq!(random["summary"]["bestCard"], Value::Null);
        assert_eq!(random["summary"]["worstCard"], Value::Null);
    }

    #[tokio::test]
    async fn r377_get_api_stats_cards_id_scopes_the_drill_down_by_match_type() {
        let app = test_app().await;
        let mut records = Vec::new();
        for i in 1..=5 {
            records.push(make_game_record(
                &format!("drill-bo1-{i}"),
                RecordOptions {
                    source: Some("live"),
                    mode: Some("bo1"),
                    p1_deck: Some(vec!["core-001", "core-002"]),
                    p1_played: Some(vec!["core-001"]),
                    p1_played_turns: Some(vec![1]),
                    winner: Some("p1"),
                    ..RecordOptions::default()
                },
            ));
        }
        for i in 1..=5 {
            records.push(make_game_record(
                &format!("drill-bo3-{i}"),
                RecordOptions {
                    source: Some("live"),
                    mode: Some("bo3"),
                    p1_deck: Some(vec!["core-001", "core-002"]),
                    p1_played: Some(vec!["core-001"]),
                    p1_played_turns: Some(vec![3]),
                    winner: Some("p1"),
                    ..RecordOptions::default()
                },
            ));
        }
        insert_records(&app, records).await;

        let (status, _, bo1) = get_public(&app, "/api/stats/cards/core-001?mode=bo1").await;
        assert_eq!(status, 200);
        let bo1_turn1 = find(&bo1["byTurn"], "turn", &json!(1)).expect("turn 1 is tallied");
        assert_eq!(bo1_turn1["games"], json!(5));
        assert!(find(&bo1["byTurn"], "turn", &json!(3)).is_none());

        let (_, _, bo3) = get_public(&app, "/api/stats/cards/core-001?mode=bo3").await;
        let bo3_turn3 = find(&bo3["byTurn"], "turn", &json!(3)).expect("turn 3 is tallied");
        assert_eq!(bo3_turn3["games"], json!(5));
        assert!(find(&bo3["byTurn"], "turn", &json!(1)).is_none());
    }
}

mod r3070000_every_card {
    use super::*;

    fn card<'a>(data: &'a Value, id: &str) -> &'a Value {
        find(&data["cards"], "id", &json!(id)).expect("the card is listed")
    }

    /// `count` live Bo1 games p1 wins when `won`: p1 holds core-001..041, sees `hand`, plays none; p2 holds
    /// core-100; p1 makes and uses `made` Dormant Starships.
    fn games(tag: &str, hand: &[&'static str], won: bool, made: usize, count: usize) -> Vec<Value> {
        let mut deck: Vec<&'static str> = FIELD.to_vec();
        deck.push("core-041");
        (0..count)
            .map(|i| {
                let starships: Vec<Value> = (0..made)
                    .map(|_| json!({ "card": "stinkyscape-t-dormant-starship", "turn": 5, "radiant": false }))
                    .collect();
                make_game_record(
                    &format!("every-{tag}-{i}"),
                    RecordOptions {
                        source: Some("live"),
                        mode: Some("bo1"),
                        p1_deck: Some(deck.clone()),
                        p1_hand: Some(hand.to_vec()),
                        p1_played: Some(Vec::new()),
                        p2_deck: Some(vec!["core-100"]),
                        p2_played: Some(Vec::new()),
                        p1_created_used: (made > 0).then(|| json!(starships)),
                        winner: Some(if won { "p1" } else { "p2" }),
                        ..RecordOptions::default()
                    },
                )
            })
            .collect()
    }

    const FIELD: [&str; 40] = [
        "core-001", "core-002", "core-003", "core-004", "core-005", "core-006", "core-007", "core-008",
        "core-009", "core-010", "core-011", "core-012", "core-013", "core-014", "core-015", "core-016",
        "core-017", "core-018", "core-019", "core-020", "core-021", "core-022", "core-023", "core-024",
        "core-025", "core-026", "core-027", "core-028", "core-029", "core-030", "core-031", "core-032",
        "core-033", "core-034", "core-035", "core-036", "core-037", "core-038", "core-039", "core-040",
    ];

    #[tokio::test]
    async fn r3070000_a_card_always_in_hand_and_the_dormant_starship_each_answer_an_adjusted_rate_and_a_tier()
    {
        let app = test_app().await;
        let (top, bottom) = FIELD.split_at(20);
        // core-041 is in every hand, as Quickdraw is. A Starship is made in the 48 seen-and-won top-half
        // games only.
        let with = |half: &[&'static str]| {
            let mut hand = half.to_vec();
            hand.push("core-041");
            hand
        };
        let mut records = Vec::new();
        records.extend(games("top-won", &with(top), true, 1, 48));
        records.extend(games("top-lost", &with(top), false, 0, 12));
        records.extend(games("bottom-won", &with(bottom), true, 0, 24));
        records.extend(games("bottom-lost", &with(bottom), false, 0, 36));
        insert_records(&app, records).await;

        let (status, _, page) = get_public(&app, "/api/stats/cards?source=live&mode=bo1").await;
        assert_eq!(status, 200);
        let tiers = &page["tiers"];
        let spread = tiers["spread"].as_f64().expect("the field's spread");
        let baseline = tiers["baseline"].as_f64().expect("the average deck's win rate");
        // The average deck: p1's 41 cards won 72 of 120 decks each, and p2's core-100 48 of 120.
        assert!((baseline - (41.0 * 72.0 + 48.0) / (42.0 * 120.0)).abs() < 1e-9, "{tiers}");
        let held = |rate: f64, games: f64| {
            let noise = 0.25 / games;
            0.5 + spread * spread / (spread * spread + noise) * (rate - baseline)
        };

        let always = card(&page, "core-041");
        let rate = always["adjustedWinRate"].as_f64().expect("read against the average deck");
        assert!((rate - held(0.6, 120.0)).abs() < 1e-9, "{always}");
        assert!(always["tier"].is_string(), "{always}");

        let starship = card(&page, "stinkyscape-t-dormant-starship");
        assert_eq!(starship["games"], json!(48));
        assert_eq!(starship["winRate"].as_f64(), Some(1.0));
        let made = starship["adjustedWinRate"].as_f64().expect("read against the average deck");
        assert!((made - held(1.0, 48.0)).abs() < 1e-9, "{starship}");
        assert!(starship["adjustedLow"].as_f64().is_some());
        assert_eq!(starship["hasEnoughGames"], json!(true));
        assert_eq!(starship["tier"], json!("S"));
    }
}

mod r4082000_created_tiers {
    use super::*;

    /// Thirty-two Core cards made as Created copies: the first sixteen in one group's games, the rest in the
    /// other's.
    const MADE: [&str; 32] = [
        "core-050", "core-051", "core-052", "core-053", "core-054", "core-055", "core-056", "core-057",
        "core-058", "core-059", "core-060", "core-061", "core-062", "core-063", "core-064", "core-065",
        "core-066", "core-067", "core-068", "core-069", "core-070", "core-071", "core-072", "core-073",
        "core-074", "core-075", "core-076", "core-077", "core-078", "core-079", "core-080", "core-081",
    ];

    /// `count` Bo1 games p1 wins `won` of: p1 plays core-001 and core-002, uses a Created copy of each of
    /// `made` and makes an unused Coin.
    fn games(tag: &str, made: &[&str], won: usize, count: usize) -> Vec<Value> {
        (0..count)
            .map(|i| {
                let used: Vec<Value> =
                    made.iter().map(|card| json!({ "card": card, "turn": 5, "radiant": false })).collect();
                make_game_record(
                    &format!("created-{tag}-{i}"),
                    RecordOptions {
                        source: Some("live"),
                        mode: Some("bo1"),
                        p1_created_used: Some(json!(used)),
                        p1_created_unused: Some(vec!["core-t-coin"]),
                        winner: Some(if i < won { "p1" } else { "p2" }),
                        ..RecordOptions::default()
                    },
                )
            })
            .collect()
    }

    #[tokio::test]
    async fn r4082000_a_created_card_answers_an_adjusted_rate_and_a_tier_read_against_the_created_cards() {
        let app = test_app().await;
        let (top, bottom) = MADE.split_at(16);
        let mut records = Vec::new();
        records.extend(games("top", top, 35, 50));
        records.extend(games("bottom", bottom, 25, 50));
        insert_records(&app, records).await;

        let (status, _, page) = get_public(&app, "/api/stats/cards?source=live&mode=bo1").await;
        assert_eq!(status, 200);
        let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
        // The average deck: p1's two cards won 60 of 100 decks each, and p2's two 40.
        let deck = page["tiers"]["baseline"].as_f64().expect("the average deck's win rate");
        assert!(close(deck, 0.5), "{}", page["tiers"]);
        // Created seats won 70% and 50%, 50 games each: centre is the mean lift, spread the lifts' variance
        // less noise.
        let field = &page["tiers"]["created"];
        assert_eq!(field["cards"], json!(32), "{field}");
        let noise: f64 = 0.25 / 50.0;
        let spread = (32.0 * 0.1 * 0.1 / 31.0 - noise).sqrt();
        assert!(close(field["center"].as_f64().unwrap(), 0.6 - deck), "{field}");
        assert!(close(field["spread"].as_f64().unwrap(), spread), "{field}");
        assert!(close(field["baseline"].as_f64().unwrap(), 0.6), "{field}");

        let weight = spread * spread / (spread * spread + noise);
        let row =
            |id: &str| find(&page["created"], "id", &json!(id)).expect("the Created card is listed").clone();
        // 70% over the average 60%: shrunk by the spread, A, as its range reaches an even game; 50% likewise
        // D.
        let high = row("core-050");
        assert_eq!(high["games"], json!(50));
        let rate = high["adjustedWinRate"].as_f64().expect("an adjusted rate");
        assert!(close(rate, 0.5 + weight * 0.1), "{high}");
        let half = jackioh_engine::config::STATS_INTERVAL_Z * (weight * noise).sqrt();
        assert!(close(high["adjustedLow"].as_f64().unwrap(), rate - half), "{high}");
        assert!(close(high["adjustedHigh"].as_f64().unwrap(), rate + half), "{high}");
        assert_eq!(high["tier"], json!("A"));
        let low = row("core-081");
        assert!(close(low["adjustedWinRate"].as_f64().unwrap(), 0.5 - weight * 0.1), "{low}");
        assert_eq!(low["tier"], json!("D"));

        // The Coin, made in every game before any play, is read against the average deck: 60% of 100.
        let coin = row("core-t-coin");
        let deck_spread = page["tiers"]["spread"].as_f64().unwrap();
        let kept = deck_spread * deck_spread / (deck_spread * deck_spread + 0.25 / 100.0);
        assert!(close(coin["adjustedWinRate"].as_f64().unwrap(), 0.5 + kept * (0.6 - deck)), "{coin}");
        assert!(coin["tier"].is_string(), "{coin}");
    }

    #[tokio::test]
    async fn r4082000_below_the_floor_a_created_card_answers_its_adjusted_rate_and_no_tier() {
        let app = test_app().await;
        insert_records(&app, games("few", &["core-050"], 10, 10)).await;
        let (status, _, page) = get_public(&app, "/api/stats/cards?source=live&mode=bo1").await;
        assert_eq!(status, 200);
        assert_eq!(page["tiers"]["created"]["cards"], json!(0));
        assert_eq!(page["tiers"]["created"]["center"], json!(0.0));
        let row = find(&page["created"], "id", &json!("core-050")).expect("listed");
        assert_eq!(row["hasEnoughGames"], json!(false));
        assert!(row["adjustedWinRate"].as_f64().is_some(), "{row}");
        assert_eq!(row["tier"], Value::Null);
    }
}

mod r3022000_tiers {
    use super::*;

    const FIELD: [&str; 40] = [
        "core-001", "core-002", "core-003", "core-004", "core-005", "core-006", "core-007", "core-008",
        "core-009", "core-010", "core-011", "core-012", "core-013", "core-014", "core-015", "core-016",
        "core-017", "core-018", "core-019", "core-020", "core-021", "core-022", "core-023", "core-024",
        "core-025", "core-026", "core-027", "core-028", "core-029", "core-030", "core-031", "core-032",
        "core-033", "core-034", "core-035", "core-036", "core-037", "core-038", "core-039", "core-040",
    ];

    /// `count` Bo1 games: p1 holds the forty, sees `hand`, plays none, wins when `won`.
    fn games(tag: &str, hand: &[&'static str], won: bool, count: usize) -> Vec<Value> {
        (0..count)
            .map(|i| {
                make_game_record(
                    &format!("tiers-{tag}-{i}"),
                    RecordOptions {
                        source: Some("live"),
                        mode: Some("bo1"),
                        p1_deck: Some(FIELD.to_vec()),
                        p1_hand: Some(hand.to_vec()),
                        p1_played: Some(Vec::new()),
                        p2_deck: Some(vec!["core-100"]),
                        p2_played: Some(Vec::new()),
                        winner: Some(if won { "p1" } else { "p2" }),
                        ..RecordOptions::default()
                    },
                )
            })
            .collect()
    }

    fn card<'a>(data: &'a Value, id: &str) -> &'a Value {
        find(&data["cards"], "id", &json!(id)).expect("the card is listed")
    }

    #[tokio::test]
    async fn r3022000_the_cards_read_against_the_whole_field_and_each_answers_its_tier() {
        let app = test_app().await;
        let (top, bottom) = FIELD.split_at(20);
        let mut records = Vec::new();
        // First twenty seen in 60 games (48 won), last twenty in 60 (24 won), all forty in 60 (all won):
        // drawn deltas +50 and −10 points. Decks seeing more cards win more, so the average delta is +20, not
        // 0.
        records.extend(games("top-won", top, true, 48));
        records.extend(games("top-lost", top, false, 12));
        records.extend(games("bottom-won", bottom, true, 24));
        records.extend(games("bottom-lost", bottom, false, 36));
        records.extend(games("all", &FIELD, true, 60));
        insert_records(&app, records).await;

        let (status, _, page) = get_public(&app, "/api/stats/cards?source=live&mode=bo1").await;
        assert_eq!(status, 200);
        // Equal games, equal weights: centre is the mean delta, τ² the sample variance less sampling
        // variance.
        let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
        let noise: f64 = 0.25 * (1.0 / 120.0 + 1.0 / 60.0);
        let spread_squared = 40.0 * 0.3 * 0.3 / 39.0 - noise;
        let tiers = &page["tiers"];
        assert_eq!(tiers["cards"], json!(40));
        assert!(close(tiers["center"].as_f64().unwrap(), 0.2), "{tiers}");
        assert!(close(tiers["spread"].as_f64().unwrap(), spread_squared.sqrt()), "{tiers}");
        assert_eq!((tiers["bandLow"].as_f64(), tiers["bandHigh"].as_f64()), (Some(0.45), Some(0.55)));

        // Each half keeps its 30 points from the centre as its games back it: top S, bottom F, where a raw
        // −10 would read C under R2777000's centre of 0.
        let weight = spread_squared / (spread_squared + noise);
        let first = card(&page, "core-001");
        let last = card(&page, "core-040");
        assert!(close(first["adjustedWinRate"].as_f64().unwrap(), 0.5 + weight * 0.3), "{first}");
        assert!(close(last["adjustedWinRate"].as_f64().unwrap(), 0.5 - weight * 0.3), "{last}");
        assert_eq!((first["tier"].clone(), last["tier"].clone()), (json!("S"), json!("F")));
        // R3070000: p2's always-seen card reads against the average deck: 48 of 180 against 40 · 132 + 48 of
        // 41 · 180, F.
        assert!((tiers["baseline"].as_f64().unwrap() - 5328.0 / 7380.0).abs() < 1e-9, "{tiers}");
        assert_eq!(card(&page, "core-100")["tier"], json!("F"));

        let (_, _, one) = get_public(&app, "/api/stats/cards?source=live&mode=bo1&card=core-040").await;
        assert_eq!(ids_of(&one), vec!["core-040".to_string()]);
        assert_eq!(one["tiers"], page["tiers"]);
        assert_eq!(card(&one, "core-040")["adjustedWinRate"], last["adjustedWinRate"]);
        assert_eq!(card(&one, "core-040")["tier"], json!("F"));
    }

    #[tokio::test]
    async fn r3022000_below_the_floor_a_card_has_no_tier_and_a_small_field_keeps_r2777000_s_prior() {
        let app = test_app().await;
        let mut records = Vec::new();
        // 15 games, below R654's floor of 20: core-001 seen in 8 (all won) and never drawn in 7 (none won).
        records.extend(games("seen", &["core-001"], true, 8));
        records.extend(games("unseen", &["core-002"], false, 7));
        insert_records(&app, records).await;

        let (_, _, page) = get_public(&app, "/api/stats/cards?source=live&mode=bo1").await;
        // No card has the floor's games on both sides: R2777000's centre and prior.
        assert_eq!(page["tiers"]["cards"], json!(0));
        assert_eq!(page["tiers"]["center"].as_f64(), Some(0.0));
        assert_eq!(page["tiers"]["spread"].as_f64(), Some(0.05));
        let a = card(&page, "core-001");
        assert_eq!(a["hasEnoughGames"], json!(false));
        assert!(a["adjustedWinRate"].as_f64().is_some());
        assert_eq!(a["tier"], Value::Null);
    }
}

mod r3950000_play_rate {
    use super::*;

    const STARSHIP: &str = "stinkyscape-t-dormant-starship";

    fn card<'a>(data: &'a Value, id: &str) -> &'a Value {
        find(&data["cards"], "id", &json!(id)).expect("the card is listed")
    }

    /// `count` All Random games p1 wins: holds core-001..004, sees `hand`, plays `played`, and makes a
    /// Starship it uses (`Some(true)`), never uses (`Some(false)`), or none.
    fn games(
        tag: &str,
        hand: &[&'static str],
        played: &[&'static str],
        starship: Option<bool>,
        count: usize,
    ) -> Vec<Value> {
        games_won_by("p1", tag, hand, played, starship, count)
    }

    fn games_won_by(
        winner: &'static str,
        tag: &str,
        hand: &[&'static str],
        played: &[&'static str],
        starship: Option<bool>,
        count: usize,
    ) -> Vec<Value> {
        (0..count)
            .map(|i| {
                make_game_record(
                    &format!("play-rate-{tag}-{i}"),
                    RecordOptions {
                        source: Some("live"),
                        mode: Some("random"),
                        p1_deck: Some(vec!["core-001", "core-002", "core-003", "core-004"]),
                        p1_hand: Some(hand.to_vec()),
                        p1_played: Some(played.to_vec()),
                        p2_deck: Some(vec!["core-005"]),
                        p2_played: Some(Vec::new()),
                        p1_created_used: (starship == Some(true))
                            .then(|| json!([{ "card": STARSHIP, "turn": 5, "radiant": false }])),
                        p1_created_unused: (starship == Some(false)).then(|| vec![STARSHIP]),
                        winner: Some(winner),
                        ..RecordOptions::default()
                    },
                )
            })
            .collect()
    }

    #[tokio::test]
    async fn r3950000_a_cards_play_rate_is_its_played_games_over_its_seen_games_in_every_mode() {
        let app = test_app().await;
        let mut records = Vec::new();
        // core-001 held in 80, seen in 40, played in 10. core-002 seen in all 80, never played; core-004
        // never seen. Starship made in 40 games, used in 30.
        let seen = ["core-001", "core-002", "core-003"];
        records.extend(games("played", &seen, &["core-001"], Some(true), 10));
        records.extend(games("held-used", &seen, &[], Some(true), 20));
        records.extend(games("held-unused", &seen, &[], Some(false), 10));
        records.extend(games("unseen", &["core-002", "core-003"], &[], None, 40));
        insert_records(&app, records).await;

        // All Random counts the 40 seen games (R2777002), and 10 of them played it.
        let (status, _, random) = get_public(&app, "/api/stats/cards?source=live&mode=random").await;
        assert_eq!(status, 200);
        let a = card(&random, "core-001");
        assert_eq!(a["games"], json!(40));
        assert_eq!(a["playRate"].as_f64(), Some(0.25));
        // Every mode counts all 80 holding decks, and the play rate is still 10 of 40 seen.
        let (_, _, all) = get_public(&app, "/api/stats/cards?source=live").await;
        let a = card(&all, "core-001");
        assert_eq!(a["games"], json!(80));
        assert_eq!(a["playRate"].as_f64(), Some(0.25));
        assert_eq!(card(&all, "core-002")["playRate"].as_f64(), Some(0.0));
        assert_eq!(card(&all, "core-004")["playRate"].as_f64(), Some(0.0));
        // A card only a rule makes (R3070000): used in 30 of the 40 games a seat made one.
        assert_eq!(card(&all, STARSHIP)["playRate"].as_f64(), Some(0.75));
    }

    // R5037000: a play version's Win rate and Play rate are the Cards tab's over the same records.
    #[tokio::test]
    async fn r5037000_a_play_versions_win_rate_and_play_rate_are_the_cards_tabs_over_the_same_records() {
        let app = test_app().await;
        let mut records = Vec::new();
        // The Cards test's groups, but p1 loses the 30 Starship games: core-001 seen in 40, wins and plays in
        // 10.
        let seen = ["core-001", "core-002", "core-003"];
        records.extend(games("played", &seen, &["core-001"], Some(true), 10));
        records.extend(games_won_by("p2", "held-used", &seen, &[], Some(true), 20));
        records.extend(games_won_by("p2", "held-unused", &seen, &[], Some(false), 10));
        records.extend(games("unseen", &["core-002", "core-003"], &[], None, 40));
        insert_records(&app, records).await;

        let (_, _, cards) = get_public(&app, "/api/stats/cards?source=live&mode=random").await;
        let (status, _, versions) = get_public(&app, "/api/stats/versions?mode=random").await;
        assert_eq!(status, 200);
        let live = |id: &str| {
            versions["versions"]
                .as_array()
                .expect("versions is a list")
                .iter()
                .find(|row| row["card"] == json!(id) && row["live"] == json!(true))
                .expect("the card has a live play version")
        };

        let a = card(&cards, "core-001");
        let row = live("core-001");
        assert_eq!(row["games"], a["games"]);
        assert_eq!(a["winRate"].as_f64(), Some(0.25));
        assert_eq!(row["winRate"], a["winRate"]);
        assert_eq!(a["playRate"].as_f64(), Some(0.25));
        assert_eq!(row["playRate"], a["playRate"]);

        let b = card(&cards, "core-002");
        let row = live("core-002");
        assert_eq!(row["winRate"], b["winRate"]);
        assert_eq!(row["playRate"].as_f64(), Some(0.0));
        assert_eq!(row["playRate"], b["playRate"]);

        let never = live("core-004");
        assert_eq!(card(&cards, "core-004")["playRate"].as_f64(), Some(0.0));
        assert_eq!(never["playRate"], Value::Null);
        assert_eq!(never["winRate"], Value::Null);

        // The Dormant Starship (R3070000): used in 30 of the 40 games a seat made one, won in 10.
        assert_eq!(live(STARSHIP)["playRate"].as_f64(), Some(0.75));
        assert_eq!(live(STARSHIP)["playRate"], card(&cards, STARSHIP)["playRate"]);
        assert_eq!(live(STARSHIP)["winRate"], card(&cards, STARSHIP)["winRate"]);
    }
}

mod r2777000_adjusted_and_split_card_stats {
    use super::*;

    /// `count` live games of `mode`: p1 holds `core-001`..`core-004`, sees `hand`, plays none, wins when
    /// `won`.
    fn games(tag: &str, mode: &'static str, hand: Vec<&'static str>, won: bool, count: usize) -> Vec<Value> {
        (0..count)
            .map(|i| {
                make_game_record(
                    &format!("adjusted-{tag}-{i}"),
                    RecordOptions {
                        source: Some("live"),
                        mode: Some(mode),
                        p1_deck: Some(vec!["core-001", "core-002", "core-003", "core-004"]),
                        p1_hand: Some(hand.clone()),
                        p1_played: Some(Vec::new()),
                        p2_deck: Some(vec!["core-005"]),
                        p2_played: Some(Vec::new()),
                        winner: Some(if won { "p1" } else { "p2" }),
                        ..RecordOptions::default()
                    },
                )
            })
            .collect()
    }

    fn card<'a>(data: &'a Value, id: &str) -> &'a Value {
        find(&data["cards"], "id", &json!(id)).expect("the card is listed")
    }

    #[tokio::test]
    async fn r2777000_r2777001_r2777002_constructed_pools_bo1_and_conquest_random_counts_a_card_once_seen_and_cards_list_by_adjusted_rate()
     {
        let app = test_app().await;
        let mut records = Vec::new();
        // Constructed: core-001 seen in 30 Bo1 (24 won) and 30 Conquest (24 won), undrawn in 60 (30 won);
        // core-002 seen in all 120 (78 won).
        let all = vec!["core-001", "core-002", "core-003", "core-004"];
        let without = vec!["core-002", "core-003", "core-004"];
        records.extend(games("bo1-seen-won", "bo1", all.clone(), true, 24));
        records.extend(games("bo1-seen-lost", "bo1", all.clone(), false, 6));
        records.extend(games("bo3-seen-won", "bo3", all.clone(), true, 24));
        records.extend(games("bo3-seen-lost", "bo3", all.clone(), false, 6));
        records.extend(games("bo1-unseen-won", "bo1", without.clone(), true, 30));
        records.extend(games("bo1-unseen-lost", "bo1", without.clone(), false, 30));
        // All Random: core-001 dealt in 40 games, seen in 10 (all won), never drawn in 30 (10 won).
        records.extend(games("random-seen", "random", all.clone(), true, 10));
        records.extend(games("random-unseen-won", "random", without.clone(), true, 10));
        records.extend(games("random-unseen-lost", "random", without.clone(), false, 20));
        insert_records(&app, records).await;

        // R2777001: Constructed is Best of 1 and Conquest together, and no All Random game.
        let (status, _, constructed) =
            get_public(&app, "/api/stats/cards?source=live&mode=constructed").await;
        assert_eq!(status, 200);
        assert_eq!(constructed["mode"], json!("constructed"));
        assert_eq!(constructed["modeLabel"], json!("Constructed"));
        assert_eq!(constructed["totalGames"], json!(120));
        let a = card(&constructed, "core-001");
        assert_eq!(a["games"], json!(120));
        // R2777000: 50% plus the 30-point drawn delta, kept as far as 60 games a side back it.
        let prior = 0.05_f64 * 0.05;
        let kept = prior / (prior + 0.25 * (1.0 / 60.0 + 1.0 / 60.0));
        let adjusted = a["adjustedWinRate"].as_f64().expect("both sides have games");
        assert!((adjusted - (0.5 + kept * 0.3)).abs() < 1e-9, "{adjusted}");
        // R3070000: core-002 was always seen, so it reads against the average deck: p1's four cards won 78 of
        // 120 each, p2's core-005 42 of 120, a baseline of 354/600.
        let held = prior / (prior + 0.25 / 120.0);
        let always = card(&constructed, "core-002")["adjustedWinRate"]
            .as_f64()
            .expect("read against the average deck");
        assert!((always - (0.5 + held * (0.65 - 354.0 / 600.0))).abs() < 1e-9, "{always}");
        let order = ids_of(&constructed);
        let at = |id: &str| order.iter().position(|listed| listed == id);
        assert!(at("core-001") < at("core-002"), "{order:?}");

        // R2777002: All Random counts a card once seen: 10 games, all won, below the floor.
        let (_, _, random) = get_public(&app, "/api/stats/cards?source=live&mode=random").await;
        let a = card(&random, "core-001");
        assert_eq!(a["games"], json!(10));
        assert_eq!(a["winRate"].as_f64(), Some(1.0));
        assert_eq!(a["hasEnoughGames"], json!(false));
        // R3950000 amends R2777002's play rate: played over seen, and none of its 10 seen games played it.
        assert_eq!(a["playRate"].as_f64(), Some(0.0));
        let (_, _, bo1) = get_public(&app, "/api/stats/cards?source=live&mode=bo1").await;
        assert_eq!(card(&bo1, "core-001")["games"], json!(90));

        let (_, _, games) = get_public(&app, "/api/stats/games?source=live&mode=constructed").await;
        assert_eq!(games["totalGames"], json!(120));
        let (status, _, drill) = get_public(&app, "/api/stats/cards/core-001?mode=constructed").await;
        assert_eq!(status, 200);
        assert_eq!(drill["card"]["id"], json!("core-001"));
    }

    #[tokio::test]
    async fn r2895000_each_card_answers_the_95_percent_ranges_of_its_win_rate_and_adjusted_rate() {
        use jackioh_engine::wire::stats::wilson_interval;

        let app = test_app().await;
        let mut records = Vec::new();
        // Constructed: core-001 seen in 60 games (48 won) and never drawn in 60 (30 won); core-002 seen in all.
        let all = vec!["core-001", "core-002", "core-003", "core-004"];
        let without = vec!["core-002", "core-003", "core-004"];
        records.extend(games("seen-won", "bo1", all.clone(), true, 48));
        records.extend(games("seen-lost", "bo1", all.clone(), false, 12));
        records.extend(games("unseen-won", "bo1", without.clone(), true, 30));
        records.extend(games("unseen-lost", "bo1", without.clone(), false, 30));
        // All Random: core-001 seen in 10 games (all won), never drawn in 30.
        records.extend(games("random-seen", "random", all.clone(), true, 10));
        records.extend(games("random-unseen", "random", without.clone(), false, 30));
        insert_records(&app, records).await;
        let range = |card: &Value, low: &str, high: &str| (card[low].as_f64(), card[high].as_f64());

        let (status, _, constructed) =
            get_public(&app, "/api/stats/cards?source=live&mode=constructed").await;
        assert_eq!(status, 200);
        let a = card(&constructed, "core-001");
        let (low, high) = wilson_interval(78, 120);
        assert_eq!(range(a, "winRateLow", "winRateHigh"), (Some(low), Some(high)));
        let adjusted = a["adjustedWinRate"].as_f64().expect("both sides have games");
        let prior = 0.05_f64 * 0.05;
        let noise = 0.25 * (1.0 / 60.0 + 1.0 / 60.0);
        let half = 1.96 * (prior / (prior + noise) * noise).sqrt();
        let (from, to) = range(a, "adjustedLow", "adjustedHigh");
        assert!((adjusted - from.unwrap() - half).abs() < 1e-9, "{from:?}");
        assert!((to.unwrap() - adjusted - half).abs() < 1e-9, "{to:?}");
        // R3070000: always seen, so read against the average deck, its range its seen games'; no games, no
        // range.
        let b = card(&constructed, "core-002");
        assert!(b["winRateLow"].as_f64().is_some());
        let always = b["adjustedWinRate"].as_f64().expect("read against the average deck");
        let held_noise = 0.25 / 120.0;
        let held_half = 1.96 * (prior / (prior + held_noise) * held_noise).sqrt();
        let (from, to) = range(b, "adjustedLow", "adjustedHigh");
        assert!((always - from.unwrap() - held_half).abs() < 1e-9, "{from:?}");
        assert!((to.unwrap() - always - held_half).abs() < 1e-9, "{to:?}");
        let unheld = card(&constructed, "core-006");
        assert_eq!(unheld["winRate"], Value::Null);
        assert_eq!(range(unheld, "winRateLow", "winRateHigh"), (None, None));

        // R2777002: under All Random the win rate's range counts only the seen games, as the rate does.
        let (_, _, random) = get_public(&app, "/api/stats/cards?source=live&mode=random").await;
        let (low, high) = wilson_interval(10, 10);
        assert_eq!(range(card(&random, "core-001"), "winRateLow", "winRateHigh"), (Some(low), Some(high)));
    }
}

mod r1583000_play_rates {
    use super::*;
    use std::time::Duration;

    use jackioh_server::config::{PLAY_RATES_MIN_GAMES, PLAY_RATES_REFRESH_SECONDS};

    const PATH: &str = "/api/stats/play-rates";

    fn refresh_ms() -> u64 {
        u64::try_from(PLAY_RATES_REFRESH_SECONDS).expect("the refresh is not negative") * 1000
    }

    /// A live current-patch game: p1 holds core-001/002, p2 core-003/004, each playing the cards given.
    fn game(id: &str, p1_played: Vec<&'static str>, p2_played: Vec<&'static str>) -> Value {
        make_game_record(
            id,
            RecordOptions {
                source: Some("live"),
                p1_played: Some(p1_played),
                p2_played: Some(p2_played),
                ..RecordOptions::default()
            },
        )
    }

    fn rate_of(data: &Value, card: &str) -> Option<f64> {
        find(&data["cards"], "id", &json!(card)).and_then(|stat| stat["rate"].as_f64())
    }

    /// `PLAY_RATES_MIN_GAMES` games, each card held by just enough seats: p1 plays core-001 every other game,
    /// p2 plays both its cards each game.
    async fn base(app: &App) -> usize {
        let n = count(PLAY_RATES_MIN_GAMES);
        let records = (0..n)
            .map(|i| {
                let p1_played = if i % 2 == 0 { vec!["core-001"] } else { vec![] };
                game(&format!("pr-{i}"), p1_played, vec!["core-003", "core-004"])
            })
            .collect();
        insert_records(app, records).await;
        n
    }

    #[tokio::test]
    async fn r1583000_a_cards_rate_is_the_share_of_human_live_seats_that_played_it() {
        let app = test_app().await;
        let n = base(&app).await;

        let (status, headers, data) = get_public(&app, PATH).await;
        assert_eq!(status, 200);
        assert_eq!(
            cache_control(&headers),
            Some(format!("public, max-age={PLAY_RATES_REFRESH_SECONDS}").as_str())
        );
        assert_eq!(data["decks"], json!(2 * n));
        let listed: Vec<(&str, f64)> = data["cards"]
            .as_array()
            .expect("cards is a list")
            .iter()
            .map(|card| (card["id"].as_str().expect("a card id"), card["rate"].as_f64().expect("a rate")))
            .collect();
        assert_eq!(
            listed,
            vec![("core-001", 0.25), ("core-002", 0.0), ("core-003", 0.5), ("core-004", 0.5),]
        );

        let keys = |value: &Value| {
            let mut keys: Vec<String> = value.as_object().expect("an object").keys().cloned().collect();
            keys.sort();
            keys
        };
        assert_eq!(keys(&data), vec!["cards", "decks"]);
        for card in data["cards"].as_array().expect("cards is a list") {
            assert_eq!(keys(card), vec!["id", "rate"]);
        }
    }

    #[tokio::test]
    async fn r1583000_only_human_seats_of_live_games_count_on_every_patch_and_mode() {
        let app = test_app().await;
        base(&app).await;
        let dev = make_game_record(
            "pr-dev",
            RecordOptions {
                source: Some("dev"),
                p1_played: Some(vec!["core-001"]),
                p2_played: Some(vec![]),
                ..RecordOptions::default()
            },
        );
        let mut bot = game("pr-bot", vec!["core-001"], vec!["core-003"]);
        bot["pilots"]["p2"] = json!("ai");
        let older = make_game_record(
            "pr-older",
            RecordOptions {
                source: Some("live"),
                mode: Some("bo3"),
                patch: Some("v0.0.0-older".to_string()),
                p1_played: Some(vec!["core-001"]),
                p2_played: Some(vec![]),
                ..RecordOptions::default()
            },
        );
        insert_records(&app, vec![dev, bot, older]).await;

        let (_, _, data) = get_public(&app, PATH).await;
        // The base's 40 seats, the bot game's human seat and both older Conquest seats; no dev or bot seat.
        assert_eq!(data["decks"], json!(43));
        assert_eq!(rate_of(&data, "core-001"), Some(12.0 / 43.0));
        assert_eq!(rate_of(&data, "core-003"), Some(20.0 / 43.0));
    }

    #[tokio::test(start_paused = true)]
    async fn r1583000_a_card_is_listed_once_play_rates_min_games_seats_held_it() {
        let app = test_app().await;
        let n = count(PLAY_RATES_MIN_GAMES);

        let (status, _, empty) = get_public(&app, PATH).await;
        assert_eq!(status, 200);
        assert_eq!(empty, json!({ "decks": 0, "cards": [] }));

        tokio::time::advance(Duration::from_millis(refresh_ms())).await;
        let records = (0..n - 1).map(|i| game(&format!("pr-short-{i}"), vec!["core-001"], vec![])).collect();
        insert_records(&app, records).await;
        let short = refreshed(&app, PATH).await;
        assert_eq!(short["decks"], json!(2 * (n - 1)));
        assert_eq!(short["cards"], json!([]));

        tokio::time::advance(Duration::from_millis(refresh_ms())).await;
        insert_records(&app, vec![game("pr-short-last", vec!["core-001"], vec![])]).await;
        let held = refreshed(&app, PATH).await;
        assert_eq!(ids_of(&held), vec!["core-001", "core-002", "core-003", "core-004"]);
        assert_eq!(rate_of(&held, "core-001"), Some(0.5));
    }

    #[tokio::test(start_paused = true)]
    async fn r1583000_rates_are_kept_for_the_refresh_interval_then_computed_again() {
        let app = test_app().await;
        let n = base(&app).await;

        let (_, _, first) = get_public(&app, PATH).await;
        insert_records(&app, vec![game("pr-late", vec!["core-001"], vec![])]).await;
        let (_, _, again) = get_public(&app, PATH).await;
        assert_eq!(again, first);

        tokio::time::advance(Duration::from_millis(refresh_ms() - 1)).await;
        let (_, _, within) = get_public(&app, PATH).await;
        assert_eq!(within, first);

        // R5245000: a read at the refresh interval answers what is held and refreshes beside it.
        tokio::time::advance(Duration::from_millis(1)).await;
        let (_, _, at_refresh) = get_public(&app, PATH).await;
        assert_eq!(at_refresh, first);
        let after = refreshed(&app, PATH).await;
        assert_eq!(after["decks"], json!(2 * n + 2));
    }
}

mod r1994000_game_figures {
    use super::*;

    fn games(
        prefix: &str,
        count: usize,
        source: &'static str,
        pilots: [&'static str; 2],
        p1_wins: impl Fn(usize) -> bool,
    ) -> Vec<Value> {
        (1..=count)
            .map(|i| {
                make_game_record(
                    &format!("{prefix}-{i}"),
                    RecordOptions {
                        source: Some(source),
                        winner: Some(if p1_wins(i) { "p1" } else { "p2" }),
                        pilots: Some(pilots),
                        ..RecordOptions::default()
                    },
                )
            })
            .collect()
    }

    #[tokio::test]
    async fn r1994000_get_api_stats_games_is_provisional_below_1000_live_games_and_live_at_1000() {
        let short = count(PUBLIC_STATS_MIN_LIVE_GAMES) - 1;
        let app = test_app().await;
        let mut records = games("live", short, "live", ["human", "human"], |i| i % 2 == 0);
        records.extend(games("dev", 50, "dev", ["ai", "ai"], |_| true));
        insert_records(&app, records).await;

        let (status, headers, data) = get_public(&app, "/api/stats/games").await;
        assert_eq!(status, 200);
        assert_eq!(
            cache_control(&headers),
            Some(format!("public, max-age={CARD_STATS_MAX_AGE_SECONDS}").as_str())
        );
        assert_eq!(data["patch"], json!(current_patch()));
        assert_eq!(data["source"], "provisional");
        assert_eq!(data["sourceLabel"], "AI games + live games (provisional)");
        assert_eq!(data["minSample"], json!(CARD_STATS_MIN_SAMPLE));
        assert_eq!(data["totalGames"], json!(short + 50));
        assert_eq!(data["figures"]["games"], json!(short + 50));
        assert_eq!(data["figures"]["firstWins"], json!(short / 2 + 50));
        assert_eq!(data["figures"]["turnQuartiles"], json!([5, 5, 5]));
        assert_eq!(data["figures"]["reasons"]["hero-death"], json!(short + 50));
        // These records carry none of R1256000's counts: unknown, not zero.
        assert_eq!(data["figures"]["counted"], json!(0));
        assert_eq!(data["figures"]["fatigueShare"], Value::Null);

        let app = test_app().await;
        let gate = count(PUBLIC_STATS_MIN_LIVE_GAMES);
        let mut records = games("live", gate, "live", ["human", "human"], |i| i % 2 == 0);
        records.extend(games("dev", 100, "dev", ["ai", "ai"], |_| true));
        insert_records(&app, records).await;
        let (_, _, data) = get_public(&app, "/api/stats/games").await;
        assert_eq!(data["source"], "live");
        assert_eq!(data["sourceLabel"], "Live games");
        assert_eq!(data["totalGames"], json!(gate));
        assert_eq!(data["figures"]["games"], json!(gate));
        assert_eq!(data["figures"]["firstWins"], json!(gate / 2));
    }

    #[tokio::test]
    async fn r1994000_get_api_stats_games_splits_games_against_a_ladder_bot_by_pilot_pair() {
        let app = test_app().await;
        let mut records = games("people", 30, "live", ["human", "human"], |i| i % 3 == 0);
        records.extend(games("bot-second", 20, "live", ["human", "ai"], |_| false));
        records.extend(games("bot-first", 10, "live", ["ai", "human"], |_| true));
        insert_records(&app, records).await;

        let (status, _, data) = get_public(&app, "/api/stats/games").await;
        assert_eq!(status, 200);
        assert_eq!(data["totalGames"], json!(60));
        assert_eq!(data["figures"]["games"], json!(60));
        assert_eq!(data["figures"]["firstWins"], json!(20));
        let pairs: Vec<(Value, Value, Value)> = data["pairs"]
            .as_array()
            .expect("pairs is a list")
            .iter()
            .map(|pair| {
                (
                    pair["pilots"].clone(),
                    pair["figures"]["games"].clone(),
                    pair["figures"]["firstWins"].clone(),
                )
            })
            .collect();
        assert_eq!(
            pairs,
            [
                (json!(["human", "human"]), json!(30), json!(10)),
                (json!(["human", "ai"]), json!(20), json!(0)),
                (json!(["ai", "human"]), json!(10), json!(10)),
            ]
        );

        let (_, _, conquest) = get_public(&app, "/api/stats/games?mode=bo3").await;
        assert_eq!(conquest["mode"], "bo3");
        assert_eq!(conquest["figures"], Value::Null);
        assert_eq!(conquest["pairs"], json!([]));
        assert_eq!(conquest["totalGames"], json!(0));
    }
}

// R2089000: `GET /api/stats/cards` lists Created cards (tokens too) apart from deck cards, same filters.
mod r2089000_created_card_stats {
    use super::*;

    #[tokio::test]
    async fn r2089000_get_api_stats_cards_lists_created_cards_apart_from_the_deck_table() {
        let app = test_app().await;
        // p1 plays dealt core-001 in both games with Rush tokens and a Created card.
        let records = vec![
            make_game_record(
                "live-1",
                RecordOptions {
                    p1_played: Some(vec!["core-001"]),
                    p1_played_radiant: Some(vec![false]),
                    p1_created_used: Some(json!([
                        { "card": "core-t-rush", "turn": 2, "radiant": false },
                        { "card": "core-001", "turn": 3, "radiant": true },
                    ])),
                    winner: Some("p1"),
                    ..RecordOptions::default()
                },
            ),
            make_game_record(
                "live-2",
                RecordOptions {
                    p1_played: Some(vec!["core-001"]),
                    p1_played_radiant: Some(vec![false]),
                    p1_created_unused: Some(vec!["core-t-rush"]),
                    winner: Some("p2"),
                    ..RecordOptions::default()
                },
            ),
        ];
        insert_records(&app, records).await;

        let (status, _, data) = get_public(&app, "/api/stats/cards?source=live").await;
        assert_eq!(status, 200);
        let card001 = find(&data["cards"], "id", &json!("core-001")).expect("core-001 is listed");
        assert_eq!(card001["games"], json!(2));
        assert!(find(&data["cards"], "id", &json!("core-t-rush")).is_none());

        let created = data["created"].as_array().expect("a Created table");
        let ids: Vec<&str> = created.iter().filter_map(|row| row["id"].as_str()).collect();
        assert_eq!(ids, ["core-t-rush", "core-001"]);
        let rush = &created[0];
        assert_eq!(rush["name"], json!(jackioh_cards::CATALOG["core-t-rush"].name));
        assert_eq!(rush["games"], json!(2));
        assert_eq!(rush["hasEnoughGames"], json!(false));
        assert!(rush["window"]["from"].is_string());
        let made001 = &created[1];
        assert_eq!(made001["games"], json!(1));

        let (status, _, only) = get_public(&app, "/api/stats/cards?source=live&card=core-t-rush").await;
        assert_eq!(status, 200);
        assert_eq!(only["cards"], json!([]));
        let ids: Vec<&str> = only["created"]
            .as_array()
            .expect("a Created table")
            .iter()
            .filter_map(|row| row["id"].as_str())
            .collect();
        assert_eq!(ids, ["core-t-rush"]);
    }

    #[tokio::test]
    async fn r4083000_a_created_row_answers_only_the_fields_the_client_reads() {
        let app = test_app().await;
        // R2089000's two games: p1 makes a Rush token in both (used in the first) and a Created core-001 in
        // the first.
        let records = vec![
            make_game_record(
                "live-1",
                RecordOptions {
                    p1_played: Some(vec!["core-001"]),
                    p1_played_radiant: Some(vec![false]),
                    p1_created_used: Some(json!([
                        { "card": "core-t-rush", "turn": 2, "radiant": false },
                        { "card": "core-001", "turn": 3, "radiant": true },
                    ])),
                    winner: Some("p1"),
                    ..RecordOptions::default()
                },
            ),
            make_game_record(
                "live-2",
                RecordOptions {
                    p1_played: Some(vec!["core-001"]),
                    p1_played_radiant: Some(vec![false]),
                    p1_created_unused: Some(vec!["core-t-rush"]),
                    winner: Some("p2"),
                    ..RecordOptions::default()
                },
            ),
        ];
        insert_records(&app, records).await;

        let (status, _, data) = get_public(&app, "/api/stats/cards?source=live").await;
        assert_eq!(status, 200);
        // Every Created row carries exactly these keys: no used/unused, Radiant split or played delta.
        let created = data["created"].as_array().expect("a Created table");
        assert_eq!(created.len(), 2);
        for row in created {
            let mut keys: Vec<&str> = row.as_object().expect("a row").keys().map(String::as_str).collect();
            keys.sort_unstable();
            assert_eq!(
                keys,
                [
                    "adjustedHigh",
                    "adjustedLow",
                    "adjustedWinRate",
                    "cost",
                    "decisiveness",
                    "games",
                    "hasEnoughGames",
                    "id",
                    "name",
                    "rarity",
                    "set",
                    "tier",
                    "traits",
                    "window",
                ],
                "{}",
                row["id"]
            );
        }
        let rush = find(&data["created"], "id", &json!("core-t-rush")).expect("the Rush token is listed");
        assert_eq!(rush["games"], json!(2));
        let mut field: Vec<&str> = data["tiers"]["created"]
            .as_object()
            .expect("the Created field")
            .keys()
            .map(String::as_str)
            .collect();
        field.sort_unstable();
        // R4552003: and the typical Created card's Decisiveness.
        assert_eq!(field, ["baseline", "cards", "center", "decisiveness", "spread"]);
    }
}

// R3049000, R6004001: the win-rate snapshot a match starts with is the table the last load of the report
// `/api/stats/cards` shows kept, read with no load.
mod r3049000_the_win_rate_snapshot {
    use super::*;
    use jackioh_engine::{WinRateSource, WinRateTable};
    use jackioh_server::api::stats::match_win_rates;

    use crate::support::store::record_calls;

    /// The store reads a load of the card statistics makes, its start and its reads of the card totals
    /// (`card_tallies`, `card_totals`), as the fake counts them.
    const CARD_TOTAL_LOADS: [&str; 4] = [
        "statsTotals.loadRecords",
        "statsTotals.load",
        "statsTotals.loadAllPatches",
        "statsTotals.loadWholeTable",
    ];

    /// `count` records of `source`, p1 deck core-001/002, p1 winning even ones; ids `prefix` plus a number.
    fn records(prefix: &str, source: &'static str, count: usize) -> Vec<Value> {
        (1..=count)
            .map(|i| {
                make_game_record(
                    &format!("{prefix}-{i}"),
                    RecordOptions {
                        source: Some(source),
                        p1_deck: Some(vec!["core-001", "core-002"]),
                        winner: Some(if i % 2 == 0 { "p1" } else { "p2" }),
                        ..RecordOptions::default()
                    },
                )
            })
            .collect()
    }

    /// The first `/api/stats/cards` read: the load that keeps the table.
    async fn load(app: &Arc<App>) -> Value {
        let (status, _, data) = get_public(app, "/api/stats/cards").await;
        assert_eq!(status, 200);
        data
    }

    #[tokio::test]
    async fn r3049000_r6004001_the_snapshot_is_the_kept_reports_in_deck_figures() {
        let app = test_app().await;
        insert_records(&app, records("live", "live", 30)).await;
        let data = load(&app).await;
        let snapshot = match_win_rates(&app).await;
        assert_eq!(snapshot.patch, current_patch());
        let row = snapshot.cards.iter().find(|row| row.id == "core-001").expect("core-001's row");
        assert_eq!((row.wins, row.games), (15, 30));
        assert!(snapshot.cards.windows(2).all(|pair| pair[0].id < pair[1].id), "sorted by id");
        assert!(snapshot.cards.iter().all(|row| row.games > 0));
        let card = find(&data["cards"], "id", &json!("core-001")).expect("core-001 is listed");
        assert_eq!(card["games"], json!(row.games));
        assert_eq!(card["winRate"], json!(0.5));
        // The kept table stays until a load writes it again.
        insert_records(&app, records("late", "live", 10)).await;
        assert_eq!(match_win_rates(&app).await, snapshot);
    }

    #[tokio::test]
    async fn r2386000_r3049000_a_snapshot_taken_while_the_window_is_short_counts_development_games() {
        let app = test_app().await;
        let mut both = records("live", "live", 30);
        both.extend(records("dev", "dev", 20));
        insert_records(&app, both).await;
        let data = load(&app).await;
        let snapshot = match_win_rates(&app).await;
        let row = snapshot.cards.iter().find(|row| row.id == "core-001").expect("core-001's row");
        assert_eq!(row.games, 50, "the live games and the development games that pad them");
        assert_eq!(snapshot.source, WinRateSource::Provisional);
        assert_eq!(data["source"], "provisional");
        let card = find(&data["cards"], "id", &json!("core-001")).expect("core-001 is listed");
        assert_eq!(card["games"], json!(row.games));
    }

    /// Before any load has kept a table, a start reads the empty one and loads nothing; after one, it reads
    /// the kept table, still loading nothing.
    #[tokio::test]
    async fn r6004001_a_match_start_reads_the_kept_table_and_never_loads_card_totals() {
        let app = test_app().await;
        insert_records(&app, records("live", "live", 30)).await;
        let calls = record_calls(&app).await;
        let loads = |calls: &std::sync::Mutex<Vec<String>>| {
            let calls = calls.lock().expect("the call log");
            calls.iter().filter(|call| CARD_TOTAL_LOADS.contains(&call.as_str())).count()
        };

        assert_eq!(match_win_rates(&app).await, WinRateTable::default(), "no table kept: the empty one");
        assert_eq!(loads(&calls), 0, "a start with no kept table loaded card totals");

        load(&app).await;
        let loaded = loads(&calls);
        assert!(loaded > 0, "PREMISE: the statistics read loaded card totals");
        let kept = match_win_rates(&app).await;
        assert!(kept.cards.iter().any(|row| row.id == "core-001"), "the kept table holds the figures");
        assert_eq!(loads(&calls), loaded, "a start with a kept table loaded card totals");
    }
}

/// #4011 (cache poisoning): `cached_ok` routes are `public`, so caches key on the URL: the same path and
/// query must answer byte-identical bodies whatever else the request carries.
mod cache_poisoning {
    use super::*;
    use axum::http::{HeaderName, HeaderValue};
    use jackioh_server::config::PLAY_RATES_REFRESH_SECONDS;

    use crate::support::deps::{json_request, send};

    async fn get_with(
        app: &Arc<App>,
        path: &str,
        token: Option<&str>,
        headers: &[(&str, &str)],
    ) -> (u16, HeaderMap, Value) {
        let mut request = json_request("GET", path, &Value::Null, token, None);
        for (name, value) in headers {
            request.headers_mut().insert(
                name.parse::<HeaderName>().expect("a header name"),
                HeaderValue::from_str(value).expect("a header value"),
            );
        }
        send(app, request).await
    }

    /// `path` seven ways: bare, signed in, another language, a cookie, forged forward headers, an unknown
    /// query parameter, and all at once.
    async fn seven_ways(app: &Arc<App>, path: &str) -> Vec<(u16, HeaderMap, Value)> {
        let poisoned =
            if path.contains('?') { format!("{path}&poison=1") } else { format!("{path}?poison=1") };
        let forwarded = [
            ("x-forwarded-host", "evil.example"),
            ("x-forwarded-for", "203.0.113.9"),
            ("x-original-url", "/api/admin"),
            ("x-rewrite-url", "/api/admin"),
        ];
        let mut all = vec![("accept-language", "fr-FR"), ("cookie", "sid=abc")];
        all.extend(forwarded);
        vec![
            get_with(app, path, None, &[]).await,
            get_with(app, path, Some(USER_TOKEN), &[]).await,
            get_with(app, path, None, &[("accept-language", "fr-FR")]).await,
            get_with(app, path, None, &[("cookie", "sid=abc")]).await,
            get_with(app, path, None, &forwarded).await,
            get_with(app, &poisoned, None, &[]).await,
            get_with(app, &poisoned, Some(USER_TOKEN), &all).await,
        ]
    }

    /// Every variant answers 200, `public, max-age=<ttl>`, with the same bytes (`cached_ok` sends
    /// `body.to_string()`).
    fn assert_same_bytes(responses: &[(u16, HeaderMap, Value)], ttl: i64) {
        let expected = format!("public, max-age={ttl}");
        let mut bodies = Vec::with_capacity(responses.len());
        for (status, headers, body) in responses {
            assert_eq!(*status, 200);
            assert_eq!(cache_control(headers), Some(expected.as_str()));
            bodies.push(serde_json::to_string(body).expect("a body serializes"));
        }
        for body in &bodies[1..] {
            assert_eq!(body, &bodies[0]);
        }
    }

    #[tokio::test]
    async fn cache_poisoning_cards_same_bytes_whatever_the_caller_carries() {
        let app = test_app().await;
        insert_records(&app, vec![make_game_record("poison-1", RecordOptions::default())]).await;
        let responses = seven_ways(&app, "/api/stats/cards").await;
        assert_same_bytes(&responses, CARD_STATS_MAX_AGE_SECONDS);
    }

    #[tokio::test]
    async fn cache_poisoning_card_same_bytes_whatever_the_caller_carries() {
        let app = test_app().await;
        insert_records(&app, vec![make_game_record("poison-1", RecordOptions::default())]).await;
        let responses = seven_ways(&app, "/api/stats/cards/core-001").await;
        assert_same_bytes(&responses, CARD_STATS_MAX_AGE_SECONDS);
    }

    #[tokio::test]
    async fn cache_poisoning_play_rates_same_bytes_whatever_the_caller_carries() {
        let app = test_app().await;
        insert_records(&app, vec![make_game_record("poison-1", RecordOptions::default())]).await;
        let responses = seven_ways(&app, "/api/stats/play-rates").await;
        assert_same_bytes(&responses, PLAY_RATES_REFRESH_SECONDS);
    }

    #[tokio::test]
    async fn cache_poisoning_games_same_bytes_whatever_the_caller_carries() {
        let app = test_app().await;
        insert_records(&app, vec![make_game_record("poison-1", RecordOptions::default())]).await;
        let responses = seven_ways(&app, "/api/stats/games").await;
        assert_same_bytes(&responses, CARD_STATS_MAX_AGE_SECONDS);
    }

    #[tokio::test]
    async fn cache_poisoning_versions_same_bytes_whatever_the_caller_carries() {
        let app = test_app().await;
        insert_records(&app, vec![make_game_record("poison-1", RecordOptions::default())]).await;
        let responses = seven_ways(&app, "/api/stats/versions").await;
        assert_same_bytes(&responses, CARD_STATS_MAX_AGE_SECONDS);
    }

    #[tokio::test]
    async fn cache_poisoning_players_same_bytes_whatever_the_caller_carries() {
        let app = test_app().await;
        let alice_id = seed_profile(&app, "u-alice", "Alice_Wonder").await;
        put_player_stats(&app, &alice_id, json!({ "games": 50, "wins": 30, "losses": 20 }), false, 1000)
            .await;
        let responses = seven_ways(&app, "/api/stats/players").await;
        assert_same_bytes(&responses, PLAYER_STATS_CACHE_TTL_SECONDS);
    }
}

// R4673000, R4673001: `?face=` on both card routes: each face against its own field and band, the drill-down
// following it.
mod r4673000_card_faces {
    use super::*;
    use jackioh_engine::config::{RADIANT_TIER_BAND_HIGH, RADIANT_TIER_BAND_LOW, STATS_INTERVAL_Z};

    const FIELD: [&str; 40] = [
        "core-001", "core-002", "core-003", "core-004", "core-005", "core-006", "core-007", "core-008",
        "core-009", "core-010", "core-011", "core-012", "core-013", "core-014", "core-015", "core-016",
        "core-017", "core-018", "core-019", "core-020", "core-021", "core-022", "core-023", "core-024",
        "core-025", "core-026", "core-027", "core-028", "core-029", "core-030", "core-031", "core-032",
        "core-033", "core-034", "core-035", "core-036", "core-037", "core-038", "core-039", "core-040",
    ];

    #[derive(Clone, Copy)]
    enum Met {
        Radiant,
        Normal,
        Unseen,
    }

    fn games(tag: &str, met: Met, won: usize, count: usize) -> Vec<Value> {
        (0..count)
            .map(|i| {
                let (hand, played, radiant): (Vec<&'static str>, Vec<&'static str>, Option<bool>) = match met
                {
                    Met::Radiant => (FIELD.to_vec(), FIELD.to_vec(), Some(true)),
                    Met::Normal => (FIELD.to_vec(), FIELD.to_vec(), Some(false)),
                    Met::Unseen => (Vec::new(), Vec::new(), None),
                };
                make_game_record(
                    &format!("faces-{tag}-{i}"),
                    RecordOptions {
                        source: Some("live"),
                        mode: Some("bo1"),
                        p1_deck: Some(FIELD.to_vec()),
                        p1_hand: Some(hand),
                        p1_played: Some(played),
                        p1_played_radiant: radiant.map(|flag| vec![flag; FIELD.len()]),
                        p1_created_used: radiant
                            .map(|flag| json!([{ "card": "core-050", "turn": 3, "radiant": flag }])),
                        p2_deck: Some(vec!["core-100"]),
                        p2_played: Some(Vec::new()),
                        winner: Some(if i < won { "p1" } else { "p2" }),
                        ..RecordOptions::default()
                    },
                )
            })
            .collect()
    }

    fn card<'a>(data: &'a Value, id: &str) -> &'a Value {
        find(&data["cards"], "id", &json!(id)).expect("the card is listed")
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[tokio::test]
    async fn r4673000_each_face_reads_its_own_field_and_band() {
        let app = test_app().await;
        // Every card: Radiant in 30 games (24 won), normal in 30 (18 won), undrawn in 30 (12 won): +40 and
        // +20 points.
        let mut records = games("radiant", Met::Radiant, 24, 30);
        records.extend(games("normal", Met::Normal, 18, 30));
        records.extend(games("unseen", Met::Unseen, 12, 30));
        insert_records(&app, records).await;

        let (status, _, all) = get_public(&app, "/api/stats/cards?source=live&mode=bo1").await;
        assert_eq!(status, 200);
        let (status, _, radiant) =
            get_public(&app, "/api/stats/cards?source=live&mode=bo1&face=radiant").await;
        assert_eq!(status, 200);
        let (_, _, normal) = get_public(&app, "/api/stats/cards?source=live&mode=bo1&face=normal").await;

        // Each face's field: its own centre, every card alike so its spread is the floor.
        let floor = jackioh_engine::config::ADJUSTED_FIELD_SPREAD_FLOOR;
        for (page, center) in [(&radiant, 0.4), (&normal, 0.2)] {
            let tiers = &page["tiers"];
            assert_eq!(tiers["cards"], json!(40), "{tiers}");
            assert!(close(tiers["center"].as_f64().unwrap(), center), "{tiers}");
            assert!(close(tiers["spread"].as_f64().unwrap(), floor), "{tiers}");
            assert_eq!(tiers["baseline"], all["tiers"]["baseline"]);
        }
        assert_eq!(
            (radiant["tiers"]["bandLow"].as_f64(), radiant["tiers"]["bandHigh"].as_f64()),
            (Some(RADIANT_TIER_BAND_LOW), Some(RADIANT_TIER_BAND_HIGH))
        );
        assert!(close(all["tiers"]["center"].as_f64().unwrap(), 0.3), "{}", all["tiers"]);

        // Each card reads even on each face over that face's 30 games; its play rate is All's.
        let noise = 0.25 * (1.0 / 30.0 + 1.0 / 30.0);
        let weight = floor * floor / (floor * floor + noise);
        let half = STATS_INTERVAL_Z * (weight * noise).sqrt();
        for (page, rate) in [(&radiant, 0.8), (&normal, 0.6)] {
            let row = card(page, "core-001");
            assert_eq!(row["games"], json!(30), "{row}");
            assert_eq!(row["hasEnoughGames"], json!(true));
            assert!(close(row["winRate"].as_f64().unwrap(), rate), "{row}");
            let adjusted = row["adjustedWinRate"].as_f64().unwrap();
            assert!(close(adjusted, 0.5), "{row}");
            assert!(close(row["adjustedHigh"].as_f64().unwrap(), adjusted + half), "{row}");
            assert_eq!(row["tier"], json!(if adjusted >= 0.5 { "B" } else { "C" }));
            assert_eq!(row["playRate"], card(&all, "core-001")["playRate"]);
        }
        assert_eq!(card(&all, "core-001")["games"], json!(90));
        for page in [&radiant, &normal] {
            let unplayed = card(page, "core-100");
            assert_eq!(unplayed["games"], json!(0), "{unplayed}");
            assert_eq!(unplayed["adjustedWinRate"], Value::Null);
            assert_eq!(unplayed["tier"], Value::Null);
            assert_eq!(unplayed["hasEnoughGames"], json!(false));
        }

        let created =
            |page: &Value| find(&page["created"], "id", &json!("core-050")).expect("listed").clone();
        assert_eq!(created(&all)["games"], json!(60));
        assert_eq!(created(&radiant)["games"], json!(30));
        assert_eq!(created(&normal)["games"], json!(30));
        assert_ne!(created(&radiant)["adjustedWinRate"], created(&normal)["adjustedWinRate"]);
    }

    #[tokio::test]
    async fn r5054000_a_face_reads_the_games_its_card_was_seen_on_that_face_not_only_its_plays() {
        let app = test_app().await;
        let mut records = games("radiant", Met::Radiant, 24, 30);
        records.extend(games("normal", Met::Normal, 18, 30));
        records.extend(games("unseen", Met::Unseen, 12, 30));
        // Win-more: core-001 also sat Radiant in hand through 30 lost games, unplayed.
        for i in 0..30 {
            let mut record = make_game_record(
                &format!("faces-held-{i}"),
                RecordOptions {
                    source: Some("live"),
                    mode: Some("bo1"),
                    p1_deck: Some(vec!["core-001"]),
                    p1_hand: Some(vec!["core-001"]),
                    p1_played: Some(Vec::new()),
                    p2_deck: Some(vec!["core-100"]),
                    p2_played: Some(Vec::new()),
                    winner: Some("p2"),
                    ..RecordOptions::default()
                },
            );
            record["game"]["seats"]["p1"]["heldRadiant"] = json!(["core-001"]);
            records.push(record);
        }
        insert_records(&app, records).await;

        let (status, _, radiant) =
            get_public(&app, "/api/stats/cards?source=live&mode=bo1&face=radiant").await;
        assert_eq!(status, 200);
        let held = card(&radiant, "core-001");
        let typical = card(&radiant, "core-002");
        // Its Radiant face is its 60 seen games at 40%, not its 30 plays at 80%.
        assert_eq!((held["games"].clone(), typical["games"].clone()), (json!(60), json!(30)));
        assert!(close(held["winRate"].as_f64().unwrap(), 0.4), "{held}");
        assert!(close(typical["winRate"].as_f64().unwrap(), 0.8), "{typical}");
        assert!(
            held["adjustedWinRate"].as_f64().unwrap() < typical["adjustedWinRate"].as_f64().unwrap(),
            "{held} {typical}"
        );
        let (_, _, normal) = get_public(&app, "/api/stats/cards?source=live&mode=bo1&face=normal").await;
        assert_eq!(card(&normal, "core-001")["games"], json!(30));
    }

    #[tokio::test]
    async fn r4673001_face_all_and_no_face_answer_the_same_bytes_and_an_unknown_face_reads_all() {
        let app = test_app().await;
        let mut records = games("radiant", Met::Radiant, 24, 30);
        records.extend(games("unseen", Met::Unseen, 12, 30));
        insert_records(&app, records).await;

        for base in ["/api/stats/cards?source=live&mode=bo1", "/api/stats/cards/core-001?mode=bo1"] {
            let (_, _, plain) = get_public(&app, base).await;
            for face in ["all", "ALL", "sideways", ""] {
                let (status, _, asked) = get_public(&app, &format!("{base}&face={face}")).await;
                assert_eq!(status, 200);
                assert_eq!(asked, plain, "{base} face={face}");
            }
            let (_, _, radiant) = get_public(&app, &format!("{base}&face=Radiant")).await;
            let (_, _, lower) = get_public(&app, &format!("{base}&face=radiant")).await;
            assert_eq!(radiant, lower, "{base}");
            assert_ne!(radiant, plain, "{base}");
        }
        let (_, _, page) = get_public(&app, "/api/stats/cards?source=live&mode=bo1").await;
        let keys: Vec<&String> = card(&page, "core-001").as_object().unwrap().keys().collect();
        assert!(!keys.iter().any(|key| key.to_lowercase().contains("face")), "{keys:?}");
        assert!(page.get("face").is_none());
        let (_, _, drill) = get_public(&app, "/api/stats/cards/core-001").await;
        assert_eq!(drill["face"], json!("all"));
    }

    #[tokio::test]
    async fn r4673001_the_drill_down_follows_the_face_and_a_drill_with_no_face_split_reads_empty() {
        let app = test_app().await;
        let radiant_games = count(PUBLIC_STATS_MIN_LIVE_GAMES) / 2;
        let normal_games = count(PUBLIC_STATS_MIN_LIVE_GAMES) - radiant_games;
        let played = |id: String, turn: usize, radiant: Option<bool>, winner: &'static str| {
            make_game_record(
                &id,
                RecordOptions {
                    source: Some("live"),
                    mode: Some("bo1"),
                    p1_played_turns: Some(vec![turn, turn]),
                    p1_played_radiant: radiant.map(|flag| vec![flag, flag]),
                    winner: Some(winner),
                    ..RecordOptions::default()
                },
            )
        };
        // p1 plays core-001 and core-002 Radiant on turn 2 (wins), normal on turn 3 (loses), unflagged on
        // turn 4 (wins). p2's plays carry no flags.
        let mut records: Vec<Value> =
            (0..radiant_games).map(|i| played(format!("drill-radiant-{i}"), 2, Some(true), "p1")).collect();
        records.extend((0..normal_games).map(|i| played(format!("drill-normal-{i}"), 3, Some(false), "p2")));
        records.extend((0..10).map(|i| played(format!("drill-flagless-{i}"), 4, None, "p1")));
        insert_records(&app, records).await;
        let current = current_patch();

        let turn =
            |turn: i32, games: usize, rate: f64| json!({ "turn": turn, "games": games, "winRate": rate });
        let (_, _, all) = get_public(&app, "/api/stats/cards/core-001").await;
        let name = all["coPlayed"][0]["name"].clone();
        let co = |games: usize, rate: f64| json!([{ "id": "core-002", "name": name, "games": games, "winRate": rate }]);
        let patch =
            |games: usize, rate: Value| json!([{ "patch": current, "games": games, "winRate": rate }]);

        let (status, _, radiant) = get_public(&app, "/api/stats/cards/core-001?face=radiant").await;
        assert_eq!(status, 200);
        assert_eq!(radiant["face"], json!("radiant"));
        assert_eq!(radiant["patches"], patch(radiant_games, json!(1.0)));
        assert_eq!(radiant["byTurn"], json!([turn(2, radiant_games, 1.0)]));
        assert_eq!(radiant["coPlayed"], co(radiant_games, 1.0));

        let (_, _, normal) = get_public(&app, "/api/stats/cards/core-001?face=normal").await;
        assert_eq!(normal["face"], json!("normal"));
        assert_eq!(normal["patches"], patch(normal_games, json!(0.0)));
        assert_eq!(normal["byTurn"], json!([turn(3, normal_games, 0.0)]));
        assert_eq!(normal["coPlayed"], co(normal_games, 0.0));

        let every = radiant_games + normal_games + 10;
        let won = radiant_games + 10;
        assert_eq!(all["patches"][0]["games"], json!(every));
        assert_eq!(
            all["byTurn"],
            json!([turn(2, radiant_games, 1.0), turn(3, normal_games, 0.0), turn(4, 10, 1.0)])
        );
        assert_eq!(all["coPlayed"][0]["games"], json!(every));
        assert!(close(all["coPlayed"][0]["winRate"].as_f64().unwrap(), won as f64 / every as f64));

        let (_, _, unsplit) = get_public(&app, "/api/stats/cards/core-003?face=radiant").await;
        assert_eq!(unsplit["byTurn"], json!([]));
        assert_eq!(unsplit["coPlayed"], json!([]));
        assert_eq!(unsplit["patches"], patch(0, Value::Null));
        let (_, _, unsplit_all) = get_public(&app, "/api/stats/cards/core-003").await;
        assert_ne!(unsplit_all["byTurn"], json!([]));

        for page in [&all, &radiant, &normal] {
            let faces = &page["faces"];
            assert_eq!(faces["radiant"]["games"], json!(radiant_games), "{faces}");
            assert_eq!(faces["normal"]["games"], json!(normal_games), "{faces}");
            assert_eq!(faces["radiant"]["adjustedWinRate"], Value::Null, "{faces}");
            assert_eq!(faces["normal"]["tier"], Value::Null, "{faces}");
            assert_eq!(faces["gap"], Value::Null, "{faces}");
        }
    }

    #[tokio::test]
    async fn r4673001_the_face_line_reads_each_faces_rate_and_the_gap_at_the_page_s_patch() {
        let app = test_app().await;
        let mut records = games("radiant", Met::Radiant, 24, 30);
        records.extend(games("normal", Met::Normal, 18, 30));
        records.extend(games("unseen", Met::Unseen, 12, 30));
        insert_records(&app, records).await;

        // Every card is the field's on each face: rates even, gap about 0, range the half-widths in
        // quadrature.
        let (_, _, drill) = get_public(&app, "/api/stats/cards/core-001?mode=bo1").await;
        let (_, _, radiant) = get_public(&app, "/api/stats/cards?source=live&mode=bo1&face=radiant").await;
        let (_, _, normal) = get_public(&app, "/api/stats/cards?source=live&mode=bo1&face=normal").await;
        let faces = &drill["faces"];
        for (face, page) in [("radiant", &radiant), ("normal", &normal)] {
            let row = card(page, "core-001");
            for key in ["games", "adjustedWinRate", "adjustedLow", "adjustedHigh", "tier", "hasEnoughGames"] {
                assert_eq!(faces[face][key], row[key], "{face} {key}");
            }
        }
        let gap = &faces["gap"];
        let half = |face: &str| {
            (faces[face]["adjustedHigh"].as_f64().unwrap() - faces[face]["adjustedLow"].as_f64().unwrap())
                / 2.0
        };
        let spread = half("normal").hypot(half("radiant"));
        let value = gap["gap"].as_f64().expect("a gap");
        assert!(close(value, 0.0), "{gap}");
        assert!(close(gap["low"].as_f64().unwrap(), value - spread), "{gap}");
        assert!(close(gap["high"].as_f64().unwrap(), value + spread), "{gap}");

        // A patch without these games: each face below the floor. R4677000: the newest past patch anyone may
        // read.
        let (_, _, page) = get_public(&app, "/api/stats/cards").await;
        let past = page["patches"][1]["versions"]
            .as_array()
            .and_then(|versions| versions.last())
            .and_then(Value::as_str)
            .expect("a past patch anyone reads")
            .to_string();
        assert_ne!(past, current_patch());
        let (status, _, before) =
            get_public(&app, &format!("/api/stats/cards/core-001?mode=bo1&patch={past}")).await;
        assert_eq!(status, 200);
        assert_eq!(before["faces"]["radiant"]["games"], json!(0));
        assert_eq!(before["faces"]["gap"], Value::Null);
        assert_eq!(before["byTurn"], drill["byTurn"]);
    }

    #[tokio::test]
    async fn r4673001_the_face_lines_patch_past_the_callers_is_403_patch_dev_only() {
        // R4677000: the oldest patch is dev-only, so the face line cannot read it.
        let app = test_app().await;
        let first = jackioh_cards::patch_history()[0].version.clone();
        let path = format!("/api/stats/cards/core-001?patch={first}");
        for token in [None, Some(USER_TOKEN)] {
            let (status, _, body) = request(&app, "GET", &path, token, None).await;
            assert_eq!((status, body["error"]["code"].clone()), (403, json!("patch_dev_only")), "{token:?}");
        }
        let (status, _, dev) = request(&app, "GET", &path, Some(DEV_TOKEN), None).await;
        assert_eq!(status, 200);
        assert_eq!(dev["faces"]["radiant"]["games"], json!(0));
        assert_eq!(get_public(&app, "/api/stats/cards/core-001").await.0, 200);
    }

    #[tokio::test]
    async fn r4673000_decisiveness_reads_all_s_on_every_face() {
        // R4552001's turn rows name no face, so a face reads All's Decisiveness: half the games use the Rush
        // Token Radiant, half normal, each swinging far.
        let app = test_app().await;
        let records: Vec<Value> = (0..40)
            .map(|i| {
                let won = i % 2 == 0;
                let radiant = i % 4 < 2;
                make_game_record(
                    &format!("faces-swing-{i}"),
                    RecordOptions {
                        source: Some("live"),
                        p1_deck: Some(vec!["core-001", "core-002", "core-015"]),
                        p1_played: Some(vec!["core-001"]),
                        p1_played_radiant: Some(vec![radiant]),
                        winner: Some(if won { "p1" } else { "p2" }),
                        p1_swing_turns: Some(json!([
                            { "turn": 1, "eval": 0 },
                            {
                                "turn": 3,
                                "eval": if won { 5_000_000 } else { -5_000_000 },
                                "acting": ["core-001", { "card": "core-t-rush", "maker": "core-015" }],
                            },
                        ])),
                        p1_created_used: Some(
                            json!([{ "card": "core-t-rush", "turn": 1, "radiant": radiant }]),
                        ),
                        ..RecordOptions::default()
                    },
                )
            })
            .collect();
        insert_records(&app, records).await;

        let (_, _, all) = get_public(&app, "/api/stats/cards").await;
        let decisive = card(&all, "core-001")["decisiveness"].clone();
        assert!(decisive.is_f64(), "{decisive}");
        let token = |data: &Value| {
            find(&data["created"], "id", &json!("core-t-rush")).expect("the Rush Token is listed")["decisiveness"]
                .clone()
        };
        assert!(token(&all).is_f64());
        for face in ["normal", "radiant"] {
            let (status, _, data) = get_public(&app, &format!("/api/stats/cards?face={face}")).await;
            assert_eq!(status, 200);
            // The face's own games, but All's Decisiveness.
            assert_eq!(card(&data, "core-001")["games"], json!(20), "{face}");
            assert_eq!(card(&data, "core-001")["decisiveness"], decisive, "{face}");
            assert_eq!(token(&data), token(&all), "{face}");
            assert_eq!(data["tiers"]["decisiveness"], all["tiers"]["decisiveness"], "{face}");
            assert_eq!(
                data["tiers"]["created"]["decisiveness"], all["tiers"]["created"]["decisiveness"],
                "{face}"
            );
        }
    }
}

// R4552003: the cards route sends each card's Decisiveness and each field's typical value, and nothing else
// of R4552001's.
mod r4552003_decisiveness {
    use super::*;

    fn keys_of(value: &Value, out: &mut Vec<String>) {
        match value {
            Value::Object(map) => {
                for (key, inner) in map {
                    out.push(key.clone());
                    keys_of(inner, out);
                }
            }
            Value::Array(items) => items.iter().for_each(|item| keys_of(item, out)),
            _ => {}
        }
    }

    /// 40 games `<prefix>-<i>`: p1 plays core-001 turn 1 and its chance swings far; a Rush Token from
    /// core-015 acts turn 2. core-002 is never played.
    fn swing_records(prefix: &str) -> Vec<Value> {
        let mut records = Vec::new();
        for i in 0..40 {
            let won = i % 2 == 0;
            let after = if won { 5_000_000 } else { -5_000_000 };
            records.push(make_game_record(
                &format!("{prefix}-{i}"),
                RecordOptions {
                    source: Some("live"),
                    p1_deck: Some(vec!["core-001", "core-002", "core-015"]),
                    p1_played: Some(vec!["core-001"]),
                    winner: Some(if won { "p1" } else { "p2" }),
                    p1_swing_turns: Some(json!([
                        { "turn": 1, "eval": 0 },
                        {
                            "turn": 3,
                            "eval": after,
                            "acting": ["core-001", { "card": "core-t-rush", "maker": "core-015" }],
                        },
                    ])),
                    p1_created_used: Some(json!([{ "card": "core-t-rush", "turn": 1, "radiant": false }])),
                    ..RecordOptions::default()
                },
            ));
        }
        records
    }

    #[tokio::test]
    async fn r4552003_cards_answer_decisiveness_and_the_typical_value_and_no_swing() {
        let app = test_app().await;
        insert_records(&app, swing_records("rec-swing")).await;

        let (status, _, data) = get_public(&app, "/api/stats/cards").await;
        assert_eq!(status, 200);
        let played = find(&data["cards"], "id", &json!("core-001")).expect("core-001 is listed");
        let decisive = played["decisiveness"].as_f64().expect("a Decisiveness");
        assert!(decisive > 0.0 && decisive <= 1.0, "{decisive}");
        let quiet = find(&data["cards"], "id", &json!("core-002")).expect("core-002 is listed");
        assert_eq!(quiet["decisiveness"], Value::Null);
        assert!(data["tiers"]["decisiveness"].as_f64().is_some_and(|typical| typical > 0.0));
        assert!(data["tiers"]["created"]["decisiveness"].as_f64().is_some_and(|typical| typical > 0.0));
        let token = find(&data["created"], "id", &json!("core-t-rush")).expect("the Rush Token is listed");
        assert!(token["decisiveness"].as_f64().is_some(), "{token}");
        let mut keys = Vec::new();
        keys_of(&data, &mut keys);
        assert!(keys.iter().all(|key| !key.to_lowercase().contains("swing")), "{keys:?}");
    }

    // R5036000: one patch, so a live play version's span and the Cards window count the same turns and
    // Decisiveness matches in both scopes.
    #[tokio::test]
    async fn r5036000_the_versions_route_sends_a_rows_decisiveness_as_the_cards_tab_reads_it() {
        let app = test_app().await;
        insert_records(&app, swing_records("rec-pv-swing")).await;

        let (_, _, cards) = get_public(&app, "/api/stats/cards").await;
        let card = |id: &str| find(&cards["cards"], "id", &json!(id)).expect("the card is listed");
        let decisive = card("core-001")["decisiveness"].clone();
        assert!(decisive.is_number(), "{decisive}");
        for path in ["/api/stats/versions", "/api/stats/versions?scope=major"] {
            let (status, _, data) = get_public(&app, path).await;
            assert_eq!(status, 200, "{path}");
            let live = |id: &str| {
                data["versions"]
                    .as_array()
                    .expect("versions is a list")
                    .iter()
                    .find(|row| row["card"] == json!(id) && row["live"] == json!(true))
                    .cloned()
                    .expect("the card has a live play version")
            };
            assert_eq!(live("core-001")["decisiveness"], decisive, "{path}");
            assert_eq!(data["decisiveness"], cards["tiers"]["decisiveness"], "{path}");
            assert_eq!(live("core-002")["decisiveness"], Value::Null, "{path}");
        }
    }

    #[tokio::test]
    async fn stats_queries_refuse_nul_characters_with_bad_request() {
        let app = test_app().await;

        let (status, _, body) = get_public(&app, "/api/stats/players?search=%00").await;
        assert_eq!(status, 400);
        assert_eq!(body["error"]["message"], "a query parameter may not contain a NUL character");

        let (status, _, body) = get_public(&app, "/api/stats/cards?patch=%00").await;
        assert_eq!(status, 400);
        assert_eq!(body["error"]["message"], "a query parameter may not contain a NUL character");

        let (status, _, body) = get_public(&app, "/api/stats/cards/core-001?patch=%00").await;
        assert_eq!(status, 400);
        assert_eq!(body["error"]["message"], "a query parameter may not contain a NUL character");

        let (status, _, body) = get_public(&app, "/api/stats/games?patch=%00").await;
        assert_eq!(status, 400);
        assert_eq!(body["error"]["message"], "a query parameter may not contain a NUL character");
    }
}

mod r4681001_hall_of_fame {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use jackioh_server::api::catalog::load_patch_versions;
    use jackioh_server::config::HALL_OF_FAME_LIST_LEN;

    fn ttl_ms() -> u64 {
        u64::try_from(CARD_STATS_CACHE_TTL_SECONDS).expect("the TTL is not negative") * 1000
    }

    /// What the fake store read: every `statsTotals.load`; all-patch loads (R3067000) also count as
    /// `statsTotals.loadAllPatches`.
    #[derive(Default)]
    struct Loads {
        all: AtomicUsize,
        full: AtomicUsize,
    }

    async fn count_loads(app: &App) -> Arc<Loads> {
        use jackioh_server::db::store::{Db, StoreError};
        let loads = Arc::new(Loads::default());
        let counter = Arc::clone(&loads);
        match &app.db {
            Db::Fake(data) => {
                data.lock().await.on_call = Some(Arc::new(move |method: &str| -> Result<(), StoreError> {
                    match method {
                        "statsTotals.load" => counter.all.fetch_add(1, Ordering::SeqCst),
                        "statsTotals.loadAllPatches" => counter.full.fetch_add(1, Ordering::SeqCst),
                        _ => 0,
                    };
                    Ok(())
                }));
            }
            Db::Pg(..) => panic!("the API tests run on the fake store"),
        }
        loads
    }

    /// The loads one 200 request to `path` made, as (all, all-patch); the counts reset after it.
    async fn reads_of(app: &Arc<App>, loads: &Loads, path: &str) -> (usize, usize) {
        let (status, _, _) = get_public(app, path).await;
        assert_eq!(status, 200, "{path}");
        settle().await;
        (loads.all.swap(0, Ordering::SeqCst), loads.full.swap(0, Ordering::SeqCst))
    }

    fn game(id: String, patch: &str, winner: &'static str) -> Value {
        make_game_record(
            &id,
            RecordOptions {
                source: Some("live"),
                mode: Some("bo1"),
                patch: Some(patch.to_string()),
                p1_deck: Some(vec!["core-001", "core-002"]),
                winner: Some(winner),
                ..RecordOptions::default()
            },
        )
    }

    /// A past shipped patch, not the current one: the newest, which anyone may read (R4677000).
    async fn past_patch() -> String {
        let current = current_patch();
        load_patch_versions()
            .await
            .into_iter()
            .rev()
            .find(|version| *version != current)
            .expect("a past patch")
    }

    fn assert_entry(entry: &Value) {
        for side in ["before", "after"] {
            let row = &entry[side];
            for key in [
                "id",
                "card",
                "name",
                "first",
                "last",
                "live",
                "patches",
                "games",
                "adjustedWinRate",
                "adjustedLow",
                "adjustedHigh",
                "tier",
                "hasEnoughGames",
            ] {
                assert!(row.get(key).is_some(), "{side}.{key} of {entry}");
            }
        }
        assert_eq!(entry["before"]["card"], entry["after"]["card"]);
        for key in ["beforeDate", "afterDate"] {
            assert!(entry[key].is_null() || entry[key].is_string(), "{key} of {entry}");
        }
        assert!(entry["balance"].is_null() || entry["balance"].is_string(), "balance of {entry}");
        if entry["before"]["id"] == entry["after"]["id"] {
            assert_eq!(entry["balance"], Value::Null, "one face needs no line: {entry}");
        }
    }

    fn rate(row: &Value) -> Option<f64> {
        row["adjustedWinRate"].as_f64()
    }

    #[tokio::test(start_paused = true)]
    async fn r4681001_hall_of_fame_is_public_cached_and_shaped() {
        let past = past_patch().await;
        let current = current_patch();
        let app = test_app().await;
        // The floor's games: past patch all won, current all lost; live versions read both, closed ones the
        // past.
        let floor = count(CARD_STATS_MIN_SAMPLE);
        let mut records: Vec<Value> =
            (0..floor).map(|i| game(format!("hall-old-{i}"), &past, "p1")).collect();
        records.extend((0..floor).map(|i| game(format!("hall-now-{i}"), &current, "p2")));
        insert_records(&app, records).await;
        let loads = count_loads(&app).await;

        assert_eq!(reads_of(&app, &loads, "/api/stats/hall-of-fame").await, (1, 1));
        let (status, headers, data) = get_public(&app, "/api/stats/hall-of-fame").await;
        assert_eq!(status, 200);
        let ttl = format!("public, max-age={CARD_STATS_MAX_AGE_SECONDS}");
        assert_eq!(cache_control(&headers), Some(ttl.as_str()));
        assert_eq!((&data["pilot"], &data["mode"]), (&json!("merged"), &json!("all")));
        assert_eq!(data["minSample"], json!(CARD_STATS_MIN_SAMPLE));
        assert!(data["bandLow"].as_f64().is_some());
        assert!(data["bandHigh"].as_f64().is_some());
        let top = count(HALL_OF_FAME_LIST_LEN);
        for list in ["broken", "nerfed", "buffed", "changed"] {
            let entries = data[list].as_array().expect("{list} is a list");
            assert!(entries.len() <= top, "{list}");
            for entry in entries {
                assert_entry(entry);
            }
        }
        // Definitions are tested in the engine; here only the shape: broken and changed are non-empty, pairs
        // ranked.
        assert!(!data["broken"].as_array().expect("a list").is_empty());
        assert!(!data["changed"].as_array().expect("a list").is_empty());
        let broken = data["broken"].as_array().expect("a list");
        assert_eq!(broken[0]["before"]["hasEnoughGames"], json!(true));
        let lows: Vec<f64> =
            broken.iter().map(|entry| entry["before"]["adjustedLow"].as_f64().expect("a bound")).collect();
        let mut ordered = lows.clone();
        ordered.sort_by(|a, b| b.partial_cmp(a).expect("no NaN"));
        assert_eq!(lows, ordered, "Most broken ranks by the lower bound");
        for entry in data["nerfed"].as_array().expect("a list") {
            let (before, after) = (&entry["before"], &entry["after"]);
            assert!(rate(before).expect("a rate") > rate(after).expect("a rate"), "{entry}");
            assert_eq!(entry["changesBetween"], Value::Null);
        }
        for entry in data["buffed"].as_array().expect("a list") {
            let (before, after) = (&entry["before"], &entry["after"]);
            assert!(rate(after).expect("a rate") > rate(before).expect("a rate"), "{entry}");
            assert_eq!(entry["changesBetween"], Value::Null);
        }
        for entry in data["changed"].as_array().expect("a list") {
            assert!(entry["changesBetween"].as_u64().is_some(), "{entry}");
        }

        let (_, _, bo1) = get_public(&app, "/api/stats/hall-of-fame?mode=bo1").await;
        assert_eq!((&bo1["pilot"], &bo1["mode"]), (&json!("merged"), &json!("bo1")));

        // Within the TTL a repeat read folds nothing new; the Hall of Fame's table is the versions' table.
        assert_eq!(reads_of(&app, &loads, "/api/stats/hall-of-fame").await, (0, 0));
        assert_eq!(reads_of(&app, &loads, "/api/stats/hall-of-fame?mode=bo1").await, (0, 0));
        assert_eq!(reads_of(&app, &loads, "/api/stats/versions").await, (0, 0));
        // R7809000: a fold, so no renewal.
        insert_records(
            &app,
            vec![make_game_record(
                "ttl-fold",
                RecordOptions { source: Some("live"), ..RecordOptions::default() },
            )],
        )
        .await;
        tokio::time::advance(Duration::from_millis(ttl_ms())).await;
        assert_eq!(reads_of(&app, &loads, "/api/stats/hall-of-fame").await, (1, 1));
    }
}

// R4676000: the drill-down's `variants`: each choice of a Choose One, X and Embiggen card, by patch and face.
mod r4676000_extended_stats {
    use super::*;

    const FLOOD: &str = "core-017";
    const DIVIDEND: &str = "core-024";
    const PREP: &str = "classic-035";
    const PLAIN: &str = "core-001";
    const DECK: [&str; 4] = [FLOOD, DIVIDEND, PREP, PLAIN];

    /// `count` Bo1 games, p1 winning the first `won`. With `variants`, p1 plays the four cards with them,
    /// Flood Radiant when `radiant`; without, it draws none.
    fn games(tag: &str, variants: Option<[Value; 3]>, radiant: bool, won: usize, count: usize) -> Vec<Value> {
        (0..count)
            .map(|i| {
                let (hand, played, flags, chosen) = match &variants {
                    Some([flood, dividend, prep]) => (
                        DECK.to_vec(),
                        DECK.to_vec(),
                        Some(vec![radiant, false, false, false]),
                        Some(json!([flood, dividend, prep, null])),
                    ),
                    None => (Vec::new(), Vec::new(), None, None),
                };
                make_game_record(
                    &format!("variants-{tag}-{i}"),
                    RecordOptions {
                        source: Some("live"),
                        mode: Some("bo1"),
                        p1_deck: Some(DECK.to_vec()),
                        p1_hand: Some(hand),
                        p1_played: Some(played),
                        p1_played_radiant: flags,
                        p1_played_variants: chosen,
                        p2_deck: Some(vec!["core-100"]),
                        p2_played: Some(Vec::new()),
                        winner: Some(if i < won { "p1" } else { "p2" }),
                        ..RecordOptions::default()
                    },
                )
            })
            .collect()
    }

    async fn seeded() -> Arc<App> {
        let app = test_app().await;
        let mut records = games(
            "a",
            Some([
                json!({ "modes": ["bounce all units"] }),
                json!({ "modes": ["deal"], "x": 2 }),
                json!({ "embiggened": true }),
            ]),
            true,
            24,
            30,
        );
        records.extend(games(
            "b",
            Some([
                json!({ "modes": ["destroy all enemy units"] }),
                json!({ "modes": ["heal"], "x": 6 }),
                json!({ "embiggened": false }),
            ]),
            false,
            12,
            30,
        ));
        records.extend(games(
            "c",
            Some([
                json!({ "modes": ["bounce all enemy units"] }),
                json!({ "modes": ["heal"], "x": 7 }),
                json!({ "embiggened": false }),
            ]),
            false,
            5,
            10,
        ));
        records.extend(games("unseen", None, false, 15, 30));
        insert_records(&app, records).await;
        app
    }

    fn kinds(drill: &Value) -> Vec<&str> {
        drill["variants"]
            .as_array()
            .expect("variants")
            .iter()
            .map(|group| group["kind"].as_str().expect("a kind"))
            .collect()
    }

    fn rows<'a>(drill: &'a Value, kind: &str) -> &'a Vec<Value> {
        drill["variants"]
            .as_array()
            .and_then(|groups| groups.iter().find(|group| group["kind"] == json!(kind)))
            .and_then(|group| group["rows"].as_array())
            .expect("the kind's rows")
    }

    fn keys(rows: &[Value]) -> Vec<&str> {
        rows.iter().map(|row| row["key"].as_str().expect("a key")).collect()
    }

    #[tokio::test]
    async fn r4676000_a_choose_one_card_answers_each_option_by_share_with_its_figures() {
        let app = seeded().await;
        let (status, _, drill) = get_public(&app, &format!("/api/stats/cards/{FLOOD}?mode=bo1")).await;
        assert_eq!(status, 200);
        assert_eq!(kinds(&drill), ["mode"]);
        let modes = rows(&drill, "mode");
        assert_eq!(keys(modes), ["bounce all units", "destroy all enemy units", "bounce all enemy units"]);
        assert_eq!(modes[0]["label"], json!("bounce all units"));
        assert_eq!(modes[0]["options"], json!(["bounce all units"]));
        assert_eq!(modes[0]["games"], json!(30));
        let share = modes[0]["share"].as_f64().expect("a share");
        assert!((share - 30.0 / 70.0).abs() < 1e-3, "{share}");
        assert_eq!(modes[0]["hasEnoughGames"], json!(true));
        assert!(modes[0]["tier"].is_string());
        let rate = |row: &Value| row["adjustedWinRate"].as_f64().expect("a rate");
        assert!(rate(&modes[0]) > rate(&modes[1]));
        assert!(modes[0]["adjustedLow"].as_f64().unwrap() < rate(&modes[0]));
        assert!(modes[0]["adjustedHigh"].as_f64().unwrap() > rate(&modes[0]));
        assert_eq!(modes[2]["hasEnoughGames"], json!(false));
        assert_eq!(modes[2]["tier"], Value::Null);
        let (_, _, plain) = get_public(&app, &format!("/api/stats/cards/{PLAIN}?mode=bo1")).await;
        assert_eq!(plain["variants"], json!([]));
    }

    #[tokio::test]
    async fn r4676000_an_x_card_groups_its_top_x_and_an_embiggen_card_splits_both_ways() {
        let app = seeded().await;
        let (_, _, dividend) = get_public(&app, &format!("/api/stats/cards/{DIVIDEND}?mode=bo1")).await;
        assert_eq!(kinds(&dividend), ["mode", "x"]);
        let x = rows(&dividend, "x");
        // X=6 and X=7 are one row, X ≥ 5, its 40 seats ahead of X=2's 30.
        assert_eq!(keys(x), ["top", "2"]);
        assert_eq!(x[0]["label"], json!("X ≥ 5"));
        assert_eq!(x[0]["games"], json!(40));
        assert_eq!(x[1]["label"], json!("X = 2"));
        assert!(x[0].get("options").is_none());
        assert_eq!(keys(rows(&dividend, "mode")), ["heal", "deal"]);

        let (_, _, prep) = get_public(&app, &format!("/api/stats/cards/{PREP}?mode=bo1")).await;
        assert_eq!(kinds(&prep), ["embiggen"]);
        let embiggen = rows(&prep, "embiggen");
        assert_eq!(keys(embiggen), ["notEmbiggened", "embiggened"]);
        assert_eq!(embiggen[1]["label"], json!("Embiggened"));
        assert_eq!(embiggen[1]["games"], json!(30));
    }

    #[tokio::test]
    async fn r8850004_a_share_counts_the_plays_of_created_copies_and_never_passes_a_whole() {
        let app = test_app().await;
        let chosen = |options: &str| json!({ "modes": [options] });
        // 20 games play the dealt Flood and 10 others a Created copy, every play choosing the same: over the
        // dealt plays alone the choice read 150%.
        let mut records =
            games("copy", Some([chosen("bounce all units"), Value::Null, Value::Null]), false, 10, 20);
        let mut copies = games("made", None, false, 5, 10);
        for record in &mut copies {
            record["game"]["seats"]["p1"]["createdUsed"] = json!([{
                "card": FLOOD, "turn": 5, "radiant": false, "variant": chosen("bounce all units"),
            }]);
        }
        records.extend(copies);
        insert_records(&app, records).await;
        for face in ["", "&face=normal"] {
            let (_, _, drill) = get_public(&app, &format!("/api/stats/cards/{FLOOD}?mode=bo1{face}")).await;
            assert_eq!(rows(&drill, "mode")[0]["share"], json!(1.0), "{face}");
        }
    }

    /// `count` games p1 wins `won` of, playing `card` normal with `variant`.
    fn choosing(card: &'static str, tag: &str, variant: Value, won: usize, count: usize) -> Vec<Value> {
        (0..count)
            .map(|i| {
                make_game_record(
                    &format!("choosing-{card}-{tag}-{i}"),
                    RecordOptions {
                        source: Some("live"),
                        mode: Some("bo1"),
                        p1_deck: Some(vec![card]),
                        p1_hand: Some(vec![card]),
                        p1_played: Some(vec![card]),
                        p1_played_radiant: Some(vec![false]),
                        p1_played_variants: Some(json!([variant])),
                        p2_deck: Some(vec!["core-100"]),
                        p2_played: Some(Vec::new()),
                        winner: Some(if i < won { "p1" } else { "p2" }),
                        ..RecordOptions::default()
                    },
                )
            })
            .collect()
    }

    #[tokio::test]
    async fn r9123001_an_activate_answers_each_option_with_its_uses_a_game_and_a_side_each_side() {
        const PUNISH: &str = "classic-020";
        const PIPE: &str = "vainglorious-116";
        const TREANT: &str = "vainglorious-141";
        let app = test_app().await;
        let punish = |mode: &str| json!({ "ability": "punish", "modes": [mode] });
        let (damage, discard) = (punish("deal damage"), punish("opponent discards"));
        let mut records = choosing(PUNISH, "damage", json!({ "activated": [damage, damage] }), 25, 30);
        records.extend(choosing(PUNISH, "discard", json!({ "activated": [discard] }), 10, 25));
        records.extend(choosing(PUNISH, "never", json!({ "activated": [] }), 2, 45));
        // One ability with no options of its own reads by the card's words for it.
        records.extend(choosing(PIPE, "used", json!({ "activated": [{ "ability": "tinker" }] }), 20, 30));
        records.extend(choosing(PIPE, "gone", json!({ "activated": [{ "ability": "retired" }] }), 2, 4));
        records.extend(choosing(TREANT, "own", json!({ "otherSide": false }), 10, 30));
        records.extend(choosing(TREANT, "other", json!({ "otherSide": true }), 20, 25));
        insert_records(&app, records).await;

        let (status, _, drill) = get_public(&app, &format!("/api/stats/cards/{PUNISH}?mode=bo1")).await;
        assert_eq!(status, 200);
        assert_eq!(kinds(&drill), ["activate"]);
        let activated = rows(&drill, "activate");
        assert_eq!(keys(activated), ["never", "punish:deal damage", "punish:opponent discards"]);
        let field = |key: &str| -> Vec<&Value> { activated.iter().map(|row| &row[key]).collect() };
        assert_eq!(field("games"), [&json!(45), &json!(30), &json!(25)]);
        assert_eq!(field("share"), [&json!(0.45), &json!(0.3), &json!(0.25)]);
        assert_eq!(field("uses"), [&Value::Null, &json!(2.0), &json!(1.0)]);
        assert_eq!(field("options"), [&Value::Null, &json!(["deal damage"]), &json!(["opponent discards"])]);
        assert_eq!(activated[0]["label"], json!("Never activated"));
        // An ability used with an option reads by the option, not by the ability's words.
        assert_eq!(activated[1]["label"], json!("deal damage"));
        assert_eq!(activated[2]["label"], json!("opponent discards"));
        // Never using it is no choice to read the others against, nor one with a tier.
        assert_eq!((&activated[0]["tier"], &activated[0]["adjustedWinRate"]), (&Value::Null, &Value::Null));
        let rate = |at: usize| activated[at]["adjustedWinRate"].as_f64().expect("a rate");
        assert!(rate(1) > 0.5 && rate(2) < 0.5, "{activated:?}");

        let (_, _, drill) = get_public(&app, &format!("/api/stats/cards/{PIPE}?mode=bo1")).await;
        let activated = rows(&drill, "activate");
        assert_eq!(keys(activated), ["tinker", "retired"]);
        assert_eq!(
            activated[0]["label"],
            json!("Discover a ({spellCost}) Cost Spell and fuse it with a Scout Mine or Scout Trap")
        );
        // An ability the card no longer has keeps its row, under its id.
        assert_eq!(activated[1]["label"], json!("retired"));
        assert!(activated[0].get("options").is_none());

        let (_, _, drill) = get_public(&app, &format!("/api/stats/cards/{TREANT}?mode=bo1")).await;
        assert_eq!(kinds(&drill), ["side"]);
        let sides = rows(&drill, "side");
        assert_eq!(keys(sides), ["yourSide", "otherSide"]);
        assert_eq!(sides[1]["label"], json!("Enemy side"));
        assert!(sides[1]["adjustedWinRate"].as_f64() > sides[0]["adjustedWinRate"].as_f64());
        assert!(sides[0].get("uses").is_none());

        // R5694001: each has the Choices trait, as its page has the section.
        let (_, _, data) = get_public(&app, "/api/stats/cards?mode=bo1").await;
        for id in [PUNISH, PIPE, TREANT] {
            let row = find(&data["cards"], "id", &json!(id)).expect("the card's row");
            assert!(row["traits"].as_array().unwrap().contains(&json!("choices")), "{id}");
        }
    }

    #[tokio::test]
    async fn r4676000_a_choice_on_a_face_with_no_games_of_its_own_has_no_share() {
        let app = test_app().await;
        // Each game plays Flood on both faces: the card's game counts as Radiant (R1147000), its normal play's
        // choice on Normal, where the card then has no game to be a share of.
        let mut records = choosing(FLOOD, "both", Value::Null, 2, 3);
        for record in &mut records {
            let seat = &mut record["game"]["seats"]["p1"];
            seat["played"] = json!([FLOOD, FLOOD]);
            seat["playedTurns"] = json!([1, 2]);
            seat["playedRadiant"] = json!([false, true]);
            seat["heldRadiant"] = json!([FLOOD]);
            seat["playedVariants"] =
                json!([{ "modes": ["bounce all enemy units"] }, { "modes": ["bounce all units"] }]);
        }
        insert_records(&app, records).await;
        for (face, key, share) in
            [("normal", "bounce all enemy units", 0.0), ("radiant", "bounce all units", 1.0)]
        {
            let (_, _, drill) =
                get_public(&app, &format!("/api/stats/cards/{FLOOD}?mode=bo1&face={face}")).await;
            let modes = rows(&drill, "mode");
            assert_eq!(keys(modes), [key], "{face}");
            assert_eq!(modes[0]["games"], json!(3), "{face}");
            assert_eq!(modes[0]["share"], json!(share), "{face}");
        }
    }

    #[tokio::test]
    async fn r4676000_the_face_and_the_patch_scope_the_variants() {
        let app = seeded().await;
        // Flood was played Radiant only with its first option: on Radiant that is its one row.
        let (_, _, radiant) =
            get_public(&app, &format!("/api/stats/cards/{FLOOD}?mode=bo1&face=radiant")).await;
        let modes = rows(&radiant, "mode");
        assert_eq!(keys(modes), ["bounce all units"]);
        assert_eq!(modes[0]["share"], json!(1.0));
        let (_, _, normal) =
            get_public(&app, &format!("/api/stats/cards/{FLOOD}?mode=bo1&face=normal")).await;
        assert_eq!(keys(rows(&normal, "mode")), ["destroy all enemy units", "bounce all enemy units"]);
        let (_, _, page) = get_public(&app, "/api/stats/cards").await;
        let past = page["patches"][1]["versions"]
            .as_array()
            .and_then(|versions| versions.last())
            .and_then(Value::as_str)
            .expect("a past patch anyone reads")
            .to_string();
        let (status, _, before) =
            get_public(&app, &format!("/api/stats/cards/{FLOOD}?mode=bo1&patch={past}")).await;
        assert_eq!(status, 200);
        assert_eq!(before["variants"], json!([]));
    }
}

// R4679000: the drill-down's `outputs`: each card a random-output or Discover card made, against its other
// outputs, by patch and face.
mod r4679000_outputs {
    use super::*;

    const PANCAKE: &str = "classicplus-012";
    const BLUEPRINTS: &str = "meditative-097";
    const PLAIN: &str = "core-001";

    fn made(card: &str, source: &str, radiant: bool) -> Value {
        json!({ "card": card, "turn": 3, "radiant": false, "source": { "card": source, "radiant": radiant } })
    }

    /// `count` Bo1 games of p1 playing `source`, winning the first `won`, making `used` and asking `picks`.
    fn games(
        tag: &str,
        source: &'static str,
        used: Value,
        picks: Option<Value>,
        won: usize,
        count: usize,
    ) -> Vec<Value> {
        (0..count)
            .map(|i| {
                make_game_record(
                    &format!("outputs-{tag}-{i}"),
                    RecordOptions {
                        source: Some("live"),
                        mode: Some("bo1"),
                        p1_deck: Some(vec![source, PLAIN]),
                        p1_created_used: Some(used.clone()),
                        p1_picks: picks.clone(),
                        p2_deck: Some(vec!["core-100"]),
                        p2_played: Some(Vec::new()),
                        winner: Some(if i < won { "p1" } else { "p2" }),
                        ..RecordOptions::default()
                    },
                )
            })
            .collect()
    }

    fn outputs(drill: &Value) -> &Vec<Value> {
        drill["outputs"].as_array().expect("outputs")
    }

    fn keys(rows: &[Value]) -> Vec<&str> {
        rows.iter().map(|row| row["key"].as_str().expect("a key")).collect()
    }

    fn rate(row: &Value) -> f64 {
        row["adjustedWinRate"].as_f64().expect("a rate")
    }

    #[tokio::test]
    async fn r4679000_a_random_output_card_answers_each_output_against_its_siblings() {
        let app = test_app().await;
        let pancake = |n: u8| format!("{PANCAKE}-{n}");
        let mut records = games("a", PANCAKE, json!([made(&pancake(1), PANCAKE, true)]), None, 24, 30);
        records.extend(games("b", PANCAKE, json!([made(&pancake(2), PANCAKE, false)]), None, 12, 30));
        records.extend(games("c", PANCAKE, json!([made(&pancake(3), PANCAKE, false)]), None, 5, 10));
        insert_records(&app, records).await;

        let (status, _, drill) = get_public(&app, &format!("/api/stats/cards/{PANCAKE}?mode=bo1")).await;
        assert_eq!(status, 200);
        let rows = outputs(&drill);
        assert_eq!(keys(rows), [pancake(1), pancake(2), pancake(3)]);
        let devour = &rows[0];
        assert_eq!(devour["label"], json!("Devour"));
        assert_eq!(devour["rarity"], json!("Token"));
        assert_eq!(devour["cost"], json!(0));
        assert_eq!(devour["games"], json!(30));
        let share = devour["share"].as_f64().expect("a share");
        assert!((share - 30.0 / 70.0).abs() < 1e-3, "{share}");
        assert_eq!(devour["hasEnoughGames"], json!(true));
        assert!(devour["tier"].is_string());
        assert!(devour["adjustedLow"].as_f64().unwrap() < rate(devour));
        assert!(devour["adjustedHigh"].as_f64().unwrap() > rate(devour));
        assert!(rate(devour) > rate(&rows[1]));
        assert_eq!(rows[2]["hasEnoughGames"], json!(false));
        assert_eq!(rows[2]["tier"], Value::Null);
        assert!(rows.iter().all(|row| row.get("offered").is_none() && row.get("pickRate").is_none()));

        // Devour was made only by a Radiant Mother Pancake: on Radiant it is every output, with no sibling.
        let (_, _, radiant) =
            get_public(&app, &format!("/api/stats/cards/{PANCAKE}?mode=bo1&face=radiant")).await;
        let rows = outputs(&radiant);
        assert_eq!(keys(rows), [pancake(1)]);
        assert_eq!(rows[0]["share"], json!(1.0));
        assert_eq!(rows[0]["adjustedWinRate"], Value::Null);
        let (_, _, normal) =
            get_public(&app, &format!("/api/stats/cards/{PANCAKE}?mode=bo1&face=normal")).await;
        assert_eq!(keys(outputs(&normal)), [pancake(2), pancake(3)]);
        let (_, _, page) = get_public(&app, "/api/stats/cards").await;
        let past = page["patches"][1]["versions"]
            .as_array()
            .and_then(|versions| versions.last())
            .and_then(Value::as_str)
            .expect("a past patch anyone reads")
            .to_string();
        let (status, _, before) =
            get_public(&app, &format!("/api/stats/cards/{PANCAKE}?mode=bo1&patch={past}")).await;
        assert_eq!(status, 200);
        assert_eq!(before["outputs"], json!([]));

        let (_, _, plain) = get_public(&app, &format!("/api/stats/cards/{PLAIN}?mode=bo1")).await;
        assert_eq!(plain["outputs"], json!([]));
    }

    #[tokio::test]
    async fn r4679000_a_discover_card_answers_each_offer_with_its_pick_rate() {
        let app = test_app().await;
        let building = |n: u8| format!("{BLUEPRINTS}-{n}");
        let pick = |offered: [u8; 3], picked: u8| {
            json!([{
                "source": { "card": BLUEPRINTS, "radiant": false },
                "offered": offered.map(building),
                "picked": [building(picked)],
            }])
        };
        let mut records = games(
            "a",
            BLUEPRINTS,
            json!([made(&building(1), BLUEPRINTS, false)]),
            Some(pick([1, 2, 3], 1)),
            20,
            30,
        );
        records.extend(games(
            "b",
            BLUEPRINTS,
            json!([made(&building(2), BLUEPRINTS, false)]),
            Some(pick([1, 2, 4], 2)),
            8,
            20,
        ));
        records.extend(games(
            "c",
            BLUEPRINTS,
            json!([made(&building(1), BLUEPRINTS, false)]),
            Some(pick([1, 2, 3], 1)),
            5,
            10,
        ));
        insert_records(&app, records).await;

        let (status, _, drill) = get_public(&app, &format!("/api/stats/cards/{BLUEPRINTS}?mode=bo1")).await;
        assert_eq!(status, 200);
        let rows = outputs(&drill);
        assert_eq!(keys(rows), [building(1), building(2), building(3), building(4)]);
        assert!(rate(&rows[0]) > rate(&rows[1]));
        let pick_rate = |row: &Value| row["pickRate"].as_f64().expect("a pick rate");
        assert_eq!(rows[0]["offered"], json!(60));
        assert!((pick_rate(&rows[0]) - 40.0 / 60.0).abs() < 1e-3);
        assert_eq!(rows[1]["offered"], json!(60));
        assert!((pick_rate(&rows[1]) - 20.0 / 60.0).abs() < 1e-3);
        // School was offered in 40 seat-games and never picked: no seat built it, so it has no rate.
        let school = &rows[2];
        assert_eq!(school["label"], json!("School"));
        assert_eq!(school["offered"], json!(40));
        assert_eq!(school["pickRate"], json!(0.0));
        assert_eq!(school["games"], json!(0));
        assert_eq!(school["share"], json!(0.0));
        assert_eq!(school["adjustedWinRate"], Value::Null);
        assert_eq!(school["tier"], Value::Null);
        assert_eq!(rows[3]["offered"], json!(20));
    }

    #[tokio::test]
    async fn r5697000_each_output_row_says_whether_relevant_only_shows_it() {
        let app = test_app().await;
        let building = |n: u8| format!("{BLUEPRINTS}-{n}");
        let pick = |offered: [u8; 2], picked: u8| {
            json!([{
                "source": { "card": BLUEPRINTS, "radiant": false },
                "offered": offered.map(building),
                "picked": [building(picked)],
            }])
        };
        let mut records = games(
            "a",
            BLUEPRINTS,
            json!([made(&building(1), BLUEPRINTS, false)]),
            Some(pick([1, 2], 1)),
            12,
            25,
        );
        records.extend(games(
            "b",
            BLUEPRINTS,
            json!([made(&building(2), BLUEPRINTS, false)]),
            Some(pick([2, 3], 2)),
            2,
            5,
        ));
        // A stray: unoffered in 5 games, like mk4's Top Hat.
        records.extend(games("c", BLUEPRINTS, json!([made(&building(4), BLUEPRINTS, false)]), None, 2, 5));
        insert_records(&app, records).await;

        let (status, _, drill) = get_public(&app, &format!("/api/stats/cards/{BLUEPRINTS}?mode=bo1")).await;
        assert_eq!(status, 200);
        let rows = outputs(&drill);
        let relevant = |n: u8| {
            let key = building(n);
            let row = rows.iter().find(|row| row["key"] == json!(key)).expect("the row");
            row["relevant"].clone()
        };
        // 25 games of its own; 5 games but offered in 30 seat-games; offered in 5; 5 games, never offered.
        assert_eq!(
            [relevant(1), relevant(2), relevant(3), relevant(4)],
            [json!(true), json!(true), json!(false), json!(false)]
        );
        assert_eq!(rows.len(), 4);
    }
}

// R4707001: the drill-down's `rolled`: each outcome of a Call to Chaos or dice card against its others, with
// its expected share, by patch and face.
mod r4707001_rolled {
    use super::*;

    const CHAOS: &str = "core-095";
    const CLASSIC_CHAOS: &str = "classicplus-073";
    const DOOM: &str = "stinkyscape-154";
    const PLAIN: &str = "core-001";

    /// `count` Bo1 games of p1 playing `card` normal once, rolling `rolled`, winning the first `won`.
    fn games(tag: &str, card: &'static str, rolled: Value, won: usize, count: usize) -> Vec<Value> {
        (0..count)
            .map(|i| {
                make_game_record(
                    &format!("rolled-{tag}-{i}"),
                    RecordOptions {
                        source: Some("live"),
                        mode: Some("bo1"),
                        p1_deck: Some(vec![card, PLAIN]),
                        p1_played: Some(vec![card]),
                        p1_played_radiant: Some(vec![false]),
                        p1_played_variants: Some(json!([{ "rolled": rolled }])),
                        p2_deck: Some(vec!["core-100"]),
                        p2_played: Some(Vec::new()),
                        winner: Some(if i < won { "p1" } else { "p2" }),
                        ..RecordOptions::default()
                    },
                )
            })
            .collect()
    }

    fn effect(card: &str, at: i32, label: &str) -> Value {
        json!({ "kind": "effect", "card": card, "picked": [at], "labels": [label], "of": 10 })
    }

    fn die(kept: i32) -> Value {
        json!({ "kind": "die", "card": DOOM, "sides": 100, "lucky": 0, "hit": { "from": 67, "to": 67 }, "kept": [kept] })
    }

    fn group<'a>(drill: &'a Value, kind: &str) -> &'a Vec<Value> {
        drill["rolled"]
            .as_array()
            .and_then(|groups| groups.iter().find(|group| group["kind"] == json!(kind)))
            .and_then(|group| group["rows"].as_array())
            .expect("the kind's rows")
    }

    fn keys(rows: &[Value]) -> Vec<&str> {
        rows.iter().map(|row| row["key"].as_str().expect("a key")).collect()
    }

    fn number(row: &Value, field: &str) -> f64 {
        row[field].as_f64().unwrap_or_else(|| panic!("{field} of {row}"))
    }

    #[tokio::test]
    async fn r4707001_a_call_to_chaos_answers_each_rolled_effect_with_its_expected_share() {
        let app = test_app().await;
        let mut records = games("heal", CHAOS, json!([effect(CHAOS, 1, "Heal your hero 30")]), 24, 30);
        records.extend(games(
            "add",
            CHAOS,
            json!([effect(CHAOS, 3, "Add 3 random cards to your hand, which cost (0)")]),
            32,
            60,
        ));
        records.extend(games(
            "chain",
            CHAOS,
            json!([
                effect(CHAOS, 3, "Add 3 random cards to your hand, which cost (0)"),
                effect(CLASSIC_CHAOS, 2, "Gain 5 mana"),
            ]),
            0,
            10,
        ));
        insert_records(&app, records).await;

        let (status, _, drill) = get_public(&app, &format!("/api/stats/cards/{CHAOS}?mode=bo1")).await;
        assert_eq!(status, 200);
        let kinds: Vec<&str> = drill["rolled"]
            .as_array()
            .expect("rolled")
            .iter()
            .map(|group| group["kind"].as_str().expect("a kind"))
            .collect();
        assert_eq!(kinds, ["effect"]);
        let rows = group(&drill, "effect");
        // A Recursion's cast rolls one of its own table's (R28).
        assert_eq!(keys(rows), ["core-095:1", "core-095:3", "classicplus-073:2"]);
        let heal = &rows[0];
        assert_eq!(heal["label"], json!("Heal your hero 30"));
        assert_eq!(heal["games"], json!(30));
        assert!((number(heal, "share") - 30.0 / 100.0).abs() < 1e-3, "{heal}");
        assert!((number(&rows[1], "share") - 70.0 / 100.0).abs() < 1e-3);
        assert!((number(heal, "expected") - 0.1).abs() < 1e-9, "{heal}");
        assert!((number(&rows[1], "expected") - 0.1).abs() < 1e-9);
        assert_eq!(heal["hasEnoughGames"], json!(true));
        assert!(heal["tier"].is_string());
        assert!(number(heal, "adjustedWinRate") > number(&rows[1], "adjustedWinRate"));
        assert!(number(heal, "adjustedLow") < number(heal, "adjustedWinRate"));
        assert!(number(heal, "adjustedHigh") > number(heal, "adjustedWinRate"));
        let chain = &rows[2];
        assert_eq!(chain["label"], json!("Call to Chaos (Classic Edition): Gain 5 mana"));
        assert_eq!(chain["share"], json!(1.0));
        assert_eq!(chain["adjustedWinRate"], Value::Null);
        assert_eq!(chain["hasEnoughGames"], json!(false));

        let (_, _, radiant) =
            get_public(&app, &format!("/api/stats/cards/{CHAOS}?mode=bo1&face=radiant")).await;
        assert_eq!(radiant["rolled"], json!([]));
        let (_, _, plain) = get_public(&app, &format!("/api/stats/cards/{PLAIN}?mode=bo1")).await;
        assert_eq!(plain["rolled"], json!([]));
    }

    #[tokio::test]
    async fn r4707001_dice_of_doom_answers_67_and_not_67() {
        let app = test_app().await;
        let mut records = games("hit", DOOM, json!([die(67)]), 25, 30);
        records.extend(games("miss", DOOM, json!([die(12)]), 30, 70));
        insert_records(&app, records).await;

        let (status, _, drill) = get_public(&app, &format!("/api/stats/cards/{DOOM}?mode=bo1")).await;
        assert_eq!(status, 200);
        let rows = group(&drill, "die");
        assert_eq!(keys(rows), ["stinkyscape-154:hit", "stinkyscape-154:miss"]);
        assert_eq!(rows[0]["label"], json!("Lands on 67"));
        assert_eq!(rows[1]["label"], json!("Misses 67"));
        // Expected 1 in 100 against 30 in 100 observed: a fixture's gap, not a balance figure.
        assert!((number(&rows[0], "expected") - 0.01).abs() < 1e-9);
        assert!((number(&rows[1], "expected") - 0.99).abs() < 1e-9);
        assert!((number(&rows[0], "share") - 0.3).abs() < 1e-9);
        assert!(number(&rows[0], "adjustedWinRate") > number(&rows[1], "adjustedWinRate"));
        assert!(drill["rolled"].as_array().is_some_and(|groups| groups.len() == 1));
    }

    #[tokio::test]
    async fn r5698000_each_rolled_row_says_whether_it_is_the_cards_own_and_its_entrys_group() {
        let app = test_app().await;
        let mut records = games("golem", CHAOS, json!([effect(CHAOS, 7, "Summon a Chaos Golem")]), 10, 20);
        records.extend(games("heal", CHAOS, json!([effect(CHAOS, 1, "Heal your hero 30")]), 5, 10));
        // The recast's Classic+ cast rolled its entry 8, more Calls to Chaos (R4707000).
        records.extend(games(
            "chain",
            CHAOS,
            json!([
                effect(CHAOS, 9, "Cast a random Call to Chaos"),
                effect(CLASSIC_CHAOS, 8, "Replace your deck with random Call to Chaos cards, which cost (0)"),
            ]),
            5,
            10,
        ));
        records.extend(games("doom", DOOM, json!([die(67)]), 5, 10));
        insert_records(&app, records).await;

        let (status, _, drill) = get_public(&app, &format!("/api/stats/cards/{CHAOS}?mode=bo1")).await;
        assert_eq!(status, 200);
        let rows = group(&drill, "effect");
        let read = |key: &str| {
            let row = rows.iter().find(|row| row["key"] == json!(key)).unwrap_or_else(|| panic!("{key}"));
            (row["relevant"].clone(), row.get("group").cloned(), row.get("unique").cloned())
        };
        assert_eq!(read("core-095:7"), (json!(true), Some(json!("golem")), None));
        assert_eq!(read("core-095:9"), (json!(true), Some(json!("other")), None));
        assert_eq!(read("core-095:1"), (json!(true), Some(json!("unique")), Some(json!(2))));
        assert_eq!(read("classicplus-073:8"), (json!(false), Some(json!("more")), None));

        // A die is the card's own and no table's entry.
        let (_, _, doom) = get_public(&app, &format!("/api/stats/cards/{DOOM}?mode=bo1")).await;
        let dice = group(&doom, "die");
        assert!(dice.iter().all(|row| row["relevant"] == json!(true)
            && row.get("group").is_none()
            && row.get("unique").is_none()));
    }
}

mod r4965000_bounded_snapshot {
    use super::*;
    use indexmap::{IndexMap, IndexSet};
    use jackioh_cards::{deck_play_versions, patch_history};
    use jackioh_engine::GameRecord;
    use jackioh_engine::wire::stats::{
        GameMode, ModeFilter, PatchStep, PatchWindow, PilotFilter, PlayVersion, PlayVersionQuery,
        StatsTotals, WindowQuery, WindowRequest, patch_windows, play_version_figures, windowed_card_stats,
    };
    use jackioh_server::api::stats::{public_patch_count, reach_of, snapshot_filing};
    use jackioh_server::config::CARD_STATS_MIN_SAMPLE;
    use jackioh_server::db::store::{CardFiling, CardRows, file_card_totals};

    const MODES: [&str; 3] = ["bo1", "bo3", "random"];

    pub(super) fn game_on(n: usize, patch: &str, p1: &[&str], p2: &[&str]) -> GameRecord {
        let (source, pilots): (&'static str, [&'static str; 2]) = match n % 3 {
            0 => ("dev", ["ai", "ai"]),
            1 => ("live", ["human", "human"]),
            _ => ("live", ["human", "ai"]),
        };
        let mut record = make_game_record(
            &format!("r4965000-{n}"),
            RecordOptions {
                source: Some(source),
                mode: Some(MODES[n % MODES.len()]),
                patch: Some(patch.to_string()),
                pilots: Some(pilots),
                winner: Some(if n.is_multiple_of(2) { "p1" } else { "p2" }),
                ..RecordOptions::default()
            },
        );
        record["game"]["seats"]["p1"] = seat(p1, p1, &p1[..2], None, None);
        record["game"]["seats"]["p2"] = seat(p2, p2, &p2[..2], None, None);
        from(record)
    }

    /// Every shipped version's totals: two games each of every source, mode and pilot, on the first version's
    /// deck cards (one a version lacked counts too), plus a card no deck can hold.
    pub(super) fn every_version_totals(history: &[PatchStep], plays: &[PlayVersion]) -> StatsTotals {
        let first = history[0].version.as_str();
        let mut cards: Vec<&str> =
            plays.iter().filter(|play| play.first() == first).map(|play| play.card.as_str()).collect();
        cards.dedup();
        assert!(cards.len() >= 8, "{} deck cards from the first version", cards.len());
        let mut totals = StatsTotals::default();
        for (at, step) in history.iter().enumerate() {
            for turn in 0..2 {
                let n = at * 2 + turn;
                let p1 = [cards[n % 4], cards[4], "r4965000-no-deck-card", cards[5]];
                let p2 = [cards[6], cards[7], cards[(n + 1) % 4], cards[5]];
                totals.fold(&game_on(n, &step.version, &p1, &p2), false);
            }
        }
        totals
    }

    fn windows_of(history: &[PatchStep], totals: &StatsTotals) -> Vec<PatchWindow> {
        patch_windows(history, |version| totals.games(version), |version| totals.live_games(version))
    }

    pub(super) fn same_play_versions(
        filed: &StatsTotals,
        whole: &StatsTotals,
        history: &[PatchStep],
        plays: &[PlayVersion],
    ) {
        for live_pilot in [PilotFilter::Unified, PilotFilter::Human, PilotFilter::Ai] {
            for mode in [
                ModeFilter::All,
                ModeFilter::Only(GameMode::Bo1),
                ModeFilter::Only(GameMode::Bo3),
                ModeFilter::Only(GameMode::Random),
                ModeFilter::Constructed,
            ] {
                let query = PlayVersionQuery {
                    versions: plays,
                    tokens: &[],
                    history,
                    live_pilot,
                    mode,
                    min_sample: CARD_STATS_MIN_SAMPLE,
                };
                assert_eq!(
                    play_version_figures(filed, &query),
                    play_version_figures(whole, &query),
                    "{live_pilot:?} {mode:?}"
                );
            }
        }
    }

    pub(super) fn same_windows(filed: &StatsTotals, whole: &StatsTotals, history: &[PatchStep], at: &str) {
        for live_pilot in [PilotFilter::Unified, PilotFilter::Human] {
            for mode in [ModeFilter::All, ModeFilter::Only(GameMode::Bo3)] {
                let query = WindowQuery { history, at, live_pilot, mode, request: WindowRequest::Gated };
                assert_eq!(
                    windowed_card_stats(filed, &query),
                    windowed_card_stats(whole, &query),
                    "{at} {live_pilot:?} {mode:?}"
                );
            }
        }
    }

    #[test]
    fn r4965000_the_snapshot_keeps_its_reach_as_filed_and_one_total_per_play_version_before_it() {
        let history = patch_history();
        let plays = deck_play_versions();
        let whole = every_version_totals(&history, &plays);
        let filing = snapshot_filing(&history, &whole, &plays, &current_patch());
        let filed = file_card_totals(whole.clone(), &CardRows::Filed(filing.clone()));

        let windows = windows_of(&history, &whole);
        let public = public_patch_count(&windows);
        assert!(public + 1 < windows.len(), "patches older than the reach");
        assert_eq!(filing.versions.get_index_of(&windows[public].versions[0]), Some(filing.kept_from));
        assert_eq!(filing.kept_to, history.len() - 1);
        let place = |patch: &str| filing.versions.get_index_of(patch).unwrap_or(usize::MAX);

        for (key, cards) in &whole.cards {
            if place(&key.patch) >= filing.kept_from {
                assert_eq!(filed.cards.get(key), Some(cards), "{key:?}");
            }
        }

        // Before it, a deck card's totals are one per play version and key, under its first version; no
        // others kept.
        let firsts: IndexSet<(&str, &str)> =
            plays.iter().map(|play| (play.card.as_str(), play.first())).collect();
        let rows_before = |totals: &StatsTotals| -> usize {
            totals
                .cards
                .iter()
                .filter(|(key, _)| place(&key.patch) < filing.kept_from)
                .map(|(_, cards)| cards.len())
                .sum()
        };
        for (key, cards) in &filed.cards {
            if place(&key.patch) < filing.kept_from {
                for card in cards.keys() {
                    assert!(firsts.contains(&(card.as_str(), key.patch.as_str())), "{card} under {key:?}");
                }
            }
        }
        let keys: IndexSet<_> = whole.cards.keys().map(|key| (key.source, key.mode, key.pilot)).collect();
        let play_versions_before = plays.iter().filter(|play| place(play.first()) < filing.kept_from).count();
        assert!(rows_before(&filed) <= play_versions_before * keys.len());
        assert!(
            rows_before(&filed) * 4 < rows_before(&whole),
            "{} totals before the reach folded into {}",
            rows_before(&whole),
            rows_before(&filed)
        );

        same_play_versions(&filed, &whole, &history, &plays);
        for window in &windows[..public] {
            for at in &window.versions {
                same_windows(&filed, &whole, &history, at);
            }
        }
    }

    #[test]
    fn r4965000_a_patch_past_the_snapshot_reads_its_reach_alone_as_the_whole_totals_give() {
        let history = patch_history();
        let plays = deck_play_versions();
        let whole = every_version_totals(&history, &plays);
        let filing = snapshot_filing(&history, &whole, &plays, &current_patch());
        let windows = windows_of(&history, &whole);
        let public = public_patch_count(&windows);

        // The newest patch past the snapshot's, which only a dev account reads (R4677000), and the oldest.
        for window in [&windows[public + 1], windows.last().expect("a window")] {
            let at = window.versions.last().expect("a version");
            let (from, to) = reach_of(&windows, &filing.versions, at).expect("a shipped version");
            assert!(from < filing.kept_from, "{at} is past the snapshot");
            let rows = CardRows::Filed(CardFiling {
                versions: filing.versions.clone(),
                kept_from: from,
                kept_to: to,
                also_kept: Vec::new(),
                folded: IndexMap::new(),
            });
            let own = file_card_totals(whole.clone(), &rows);
            for key in own.cards.keys() {
                let place = filing.versions.get_index_of(&key.patch).expect("a shipped version");
                assert!((from..=to).contains(&place), "{key:?} outside {at}'s reach");
            }
            assert_eq!(own.records, whole.records);
            same_windows(&own, &whole, &history, at);
        }
    }
}

mod r7748000_snapshot_by_windows {
    use super::r2491000_kept_card_history::{Loads, count_loads, game};
    use super::r4965000_bounded_snapshot::{every_version_totals, game_on, same_play_versions, same_windows};
    use super::*;
    use std::sync::atomic::Ordering;

    use indexmap::{IndexMap, IndexSet};
    use jackioh_cards::{deck_play_versions, patch_history};
    use jackioh_engine::wire::stats::{
        GameMode, GameSource, ModeFilter, PatchStep, PatchTier, PatchWindow, Pilot, PilotFilter, PlayVersion,
        RecordsKey, StatsTotals, WindowQuery, WindowRequest, WindowSource, card_family, card_window,
        collapse_gameless, major_line_versions, patch_windows, play_version_id, windowed_card_stats,
        windowed_game_figures, windowed_swing_rows,
    };
    use jackioh_server::api::catalog::load_patch_versions;
    use jackioh_server::api::stats::window_folds;
    use jackioh_server::db::store::{CardRows, file_card_totals};

    fn windows_of(history: &[PatchStep], totals: &StatsTotals) -> Vec<PatchWindow> {
        patch_windows(history, |version| totals.games(version), |version| totals.live_games(version))
    }

    /// Lifts `version`'s live games past R654's gate, so a window holding it clears and the one after it
    /// can read it (`WindowSource::Previous`).
    fn gate(totals: &mut StatsTotals, version: &str) {
        let key = RecordsKey {
            patch: version.to_string(),
            source: GameSource::Live,
            mode: GameMode::Bo1,
            pilots: (Pilot::Human, Pilot::Human),
        };
        *totals.records.entry(key).or_default() += PUBLIC_STATS_MIN_LIVE_GAMES;
    }

    /// Every request, pilot and mode's windows at `at` over `filed` are those over `whole`.
    fn same_every_window(filed: &StatsTotals, whole: &StatsTotals, history: &[PatchStep], at: &str) {
        same_windows(filed, whole, history, at);
        for request in [WindowRequest::Gated, WindowRequest::Live, WindowRequest::Dev] {
            for live_pilot in [PilotFilter::Unified, PilotFilter::Human, PilotFilter::Ai] {
                for mode in [ModeFilter::All, ModeFilter::Only(GameMode::Random), ModeFilter::Constructed] {
                    let query = WindowQuery { history, at, live_pilot, mode, request };
                    assert_eq!(
                        windowed_card_stats(filed, &query),
                        windowed_card_stats(whole, &query),
                        "{at} {request:?} {live_pilot:?} {mode:?}"
                    );
                }
            }
        }
    }

    /// R9292000: the windows `card` can show at `at`, by the engine's `card_window`: its own and the one before,
    /// and while neither clears R654's gate each earlier one, back to the start of the window every card
    /// shared before the current one.
    fn windows_in_reach(history: &[PatchStep], games: &StatsTotals, at: &str, card: &str) -> usize {
        let played = collapse_gameless(history, |version| games.games(version));
        let place = |version: &str| {
            played.iter().position(|step| step.version == version).expect("a version of the line")
        };
        let start = |to: usize, family: Option<&str>| {
            let window = card_window(&played, &played[to].version, family, WindowRequest::Live, |_| 0);
            place(&window.versions[0])
        };
        let to = place(at);
        let oldest = start(to, None).checked_sub(1).map_or(0, |last| start(last, None));
        let family = Some(card_family(card));
        let gated =
            card_window(&played, at, family, WindowRequest::Gated, |version| games.live_games(version));
        let searched = gated.source == WindowSource::Provisional;
        let mut first = start(to, family);
        let mut windows = 1;
        while first > oldest && (searched || windows < 2) {
            first = start(first - 1, family);
            windows += 1;
        }
        windows
    }

    /// No card's totals are held under more patches, in one source, mode and pilot, than it has windows to
    /// show at `at`.
    fn held_by_window(filed: &StatsTotals, history: &[PatchStep], at: &str) {
        let mut held: IndexMap<(GameSource, GameMode, Pilot, &str), usize> = IndexMap::new();
        for (key, cards) in &filed.cards {
            for card in cards.keys() {
                *held.entry((key.source, key.mode, key.pilot, card.as_str())).or_default() += 1;
            }
        }
        assert!(!held.is_empty(), "{at}: no card held");
        for ((.., card), patches) in held {
            let windows = windows_in_reach(history, filed, at, card);
            assert!(patches <= windows, "{at}: {card} is held under {patches} patches, {windows} windows");
        }
    }

    #[test]
    fn r7748000_the_snapshot_folds_each_card_into_its_window_and_the_one_before_as_the_whole_totals_give() {
        let history = patch_history();
        let plays = deck_play_versions();
        let mut whole = every_version_totals(&history, &plays);
        let at = current_patch();
        let windows = windows_of(&history, &whole);
        assert!(windows.len() > 3, "patches older than the build's reach");
        // The window before the build's clears, so the build's reads it under R654's gate.
        gate(&mut whole, windows[1].versions.last().expect("a version"));

        let folds = window_folds(&history, &whole, None, &at);
        let reach: Vec<String> = windows[1].versions.iter().chain(&windows[0].versions).cloned().collect();
        assert_eq!(folds.patches(), Some(reach), "the build's window and the one before, read by key");
        let rows = CardRows::Folds(folds);
        assert!(!rows.reads_rollups(None));
        let filed = file_card_totals(whole.clone(), &rows);
        assert_eq!(filed.records, whole.records);
        held_by_window(&filed, &history, &at);
        let rows_of = |totals: &StatsTotals| totals.cards.values().map(IndexMap::len).sum::<usize>();
        assert!(
            rows_of(&filed) * 4 < rows_of(&whole),
            "{} totals folded into {}",
            rows_of(&whole),
            rows_of(&filed)
        );
        same_every_window(&filed, &whole, &history, &at);
    }

    /// SPEC §11 R8340004: another patch's own windows, as a live or development read folds them, count what
    /// the whole totals give; the gated read falls back to the window before, which they leave out.
    #[test]
    fn r8340004_a_read_never_falling_back_folds_its_windows_alone_as_the_whole_totals_give() {
        let history = patch_history();
        let mut whole = every_version_totals(&history, &deck_play_versions());
        let windows = windows_of(&history, &whole);
        assert!(windows.len() > 2, "a patch before the build's, and one before that");
        let at = windows[1].versions.last().expect("a version").clone();
        gate(&mut whole, windows[2].versions.last().expect("a version"));

        let mut folds = window_folds(&history, &whole, None, &at);
        folds.own_windows();
        assert_eq!(folds.patches(), Some(windows[1].versions.clone()), "its window alone, read by key");
        let filed = file_card_totals(whole.clone(), &CardRows::Folds(folds));
        for request in [WindowRequest::Live, WindowRequest::Dev] {
            for mode in [ModeFilter::All, ModeFilter::Only(GameMode::Random), ModeFilter::Constructed] {
                for live_pilot in [PilotFilter::Unified, PilotFilter::Human, PilotFilter::Ai] {
                    let query = WindowQuery { history: &history, at: &at, live_pilot, mode, request };
                    assert_eq!(windowed_card_stats(&filed, &query), windowed_card_stats(&whole, &query));
                }
                let figures = |totals| windowed_game_figures(totals, &history, &at, mode, request);
                assert_eq!(figures(&filed), figures(&whole), "{request:?} {mode:?}");
                let swings = |totals| windowed_swing_rows(totals, &history, &at, mode, request);
                assert_eq!(swings(&filed), swings(&whole), "{request:?} {mode:?}");
            }
        }
        let gated = WindowQuery {
            history: &history,
            at: &at,
            live_pilot: PilotFilter::Unified,
            mode: ModeFilter::All,
            request: WindowRequest::Gated,
        };
        assert_ne!(windowed_card_stats(&filed, &gated), windowed_card_stats(&whole, &gated), "PREMISE");
    }

    /// A synthetic line: micros playing families, a patch shipped with its micro before any game
    /// (R1973001), and two majors.
    fn synthetic(cards: &[&str]) -> Vec<PatchStep> {
        let fam = |n: usize| vec![card_family(cards[n]).to_string()];
        let step = |version: &str, tier: PatchTier, plays: Vec<String>| PatchStep {
            version: version.to_string(),
            tier,
            plays,
        };
        vec![
            step("v9.0.0", PatchTier::Major, Vec::new()),
            step("v9.0.0a", PatchTier::Micro, fam(0)),
            step("v9.0.1", PatchTier::Patch, Vec::new()),
            step("v9.0.1a", PatchTier::Micro, fam(1)),
            step("v9.0.2", PatchTier::Patch, fam(2)),
            step("v9.0.2a", PatchTier::Micro, fam(2)),
            step("v9.0.3", PatchTier::Patch, Vec::new()),
            step("v9.0.3a", PatchTier::Micro, [fam(0), fam(3)].concat()),
            step("v9.0.3b", PatchTier::Micro, fam(1)),
            step("v9.1.0", PatchTier::Major, Vec::new()),
            step("v9.1.0a", PatchTier::Micro, fam(0)),
            step("v9.1.1", PatchTier::Patch, Vec::new()),
            step("v9.1.1a", PatchTier::Micro, fam(2)),
            step("v9.1.1b", PatchTier::Micro, fam(5)),
        ]
    }

    /// Each card's play versions on `history`, a new one where a micro plays its family.
    fn plays_on(history: &[PatchStep], cards: &[&str]) -> Vec<PlayVersion> {
        let mut plays = Vec::new();
        for card in cards {
            let starts: Vec<usize> = history
                .iter()
                .enumerate()
                .filter(|(at, step)| {
                    *at == 0
                        || (step.tier == PatchTier::Micro
                            && step.plays.iter().any(|f| f == card_family(card)))
                })
                .map(|(at, _)| at)
                .collect();
            for (n, from) in starts.iter().enumerate() {
                let to = starts.get(n + 1).copied().unwrap_or(history.len());
                let versions: Vec<String> =
                    history[*from..to].iter().map(|step| step.version.clone()).collect();
                plays.push(PlayVersion {
                    id: play_version_id(card, &versions[0]),
                    card: card.to_string(),
                    name: card.to_string(),
                    live: to == history.len(),
                    versions,
                    iteration: 1,
                    iteration_letters: String::new(),
                });
            }
        }
        plays
    }

    #[test]
    fn r7748000_a_micro_playing_a_family_moves_its_fold_as_it_moves_its_window() {
        let catalog = deck_play_versions();
        let cards: Vec<&str> = catalog
            .iter()
            .map(|play| play.card.as_str())
            .collect::<IndexSet<&str>>()
            .into_iter()
            .take(8)
            .collect();
        let families: IndexSet<&str> = cards.iter().map(|card| card_family(card)).collect();
        assert_eq!(families.len(), cards.len(), "eight cards of eight families");
        let history = synthetic(&cards);
        let plays = plays_on(&history, &cards);
        // v9.0.2 and its micro have no game, so the patch reads as a micro playing its family (R1973001).
        let played: Vec<PatchStep> =
            history.iter().filter(|step| !step.version.starts_with("v9.0.2")).cloned().collect();
        let mut whole = every_version_totals(&played, &plays);
        for version in ["v9.0.1a", "v9.0.3", "v9.1.0a"] {
            gate(&mut whole, version);
        }

        for step in &history {
            let at = step.version.as_str();
            let rows = CardRows::Folds(window_folds(&history, &whole, None, at));
            let filed = file_card_totals(whole.clone(), &rows);
            held_by_window(&filed, &history, at);
            same_every_window(&filed, &whole, &history, at);

            // R8340000: folding the play versions in, their cards alone.
            let folded = file_card_totals(
                whole.clone(),
                &CardRows::Folds(window_folds(&history, &whole, Some(&plays), at)),
            );
            same_play_versions(&folded, &whole, &history, &plays);
        }
        let newest = history.last().expect("a version").version.as_str();
        let folded = file_card_totals(
            whole.clone(),
            &CardRows::Folds(window_folds(&history, &whole, Some(&plays), newest)),
        );
        same_play_versions(&folded, &whole, &history, &plays);
        same_play_versions(&folded, &whole, &history, &major_line_versions(&plays, &history));
    }

    /// SPEC §11 R9292000: a card a micro plays inside the newest patch's line has three windows in reach, and
    /// one short of games in the later two shows the third (R9151000), so the fold keeps it.
    #[test]
    fn r9292000_a_card_played_twice_in_reach_keeps_every_window_it_can_show() {
        let catalog = deck_play_versions();
        let cards: Vec<&str> = catalog
            .iter()
            .map(|play| play.card.as_str())
            .collect::<IndexSet<&str>>()
            .into_iter()
            .take(8)
            .collect();
        let history = synthetic(&cards);
        let mut whole = every_version_totals(&history, &plays_on(&history, &cards));
        let (card, at) = (cards[2], "v9.1.1b");
        for n in 0..usize::try_from(CARD_STATS_MIN_SAMPLE).expect("a count") {
            whole.fold(&game_on(n, "v9.1.0", &[card, cards[4]], &[cards[6], cards[7]]), false);
        }

        let query = WindowQuery {
            history: &history,
            at,
            live_pilot: PilotFilter::Unified,
            mode: ModeFilter::All,
            request: WindowRequest::Gated,
        };
        let shown = windowed_card_stats(&whole, &query);
        let window = &shown.card(card).expect("a card played").window;
        assert_eq!(window.versions, ["v9.1.1a", "v9.1.1b"], "PREMISE: its own window");
        assert_eq!(window.source, WindowSource::PreviousProvisional, "PREMISE: short of games");
        assert_eq!(window.counted, ["v9.1.0", "v9.1.0a"], "PREMISE: past the window before its own");
        assert_eq!(windows_in_reach(&history, &whole, at, card), 3);
        assert_eq!(windows_in_reach(&history, &whole, at, cards[4]), 2, "no micro plays it");

        let filed =
            file_card_totals(whole.clone(), &CardRows::Folds(window_folds(&history, &whole, None, at)));
        held_by_window(&filed, &history, at);
        same_every_window(&filed, &whole, &history, at);

        // Once the window before its own clears the gate no card is searched for further back, so two are kept.
        gate(&mut whole, "v9.1.1");
        let folds = window_folds(&history, &whole, None, at);
        assert_eq!(folds.families[card_family(card)].len(), 2, "its window and the one before");
        let filed = file_card_totals(whole.clone(), &CardRows::Folds(folds));
        held_by_window(&filed, &history, at);
        same_every_window(&filed, &whole, &history, at);
    }

    #[test]
    fn r7748000_the_folded_snapshot_gives_every_play_version_and_its_major_line_cut() {
        let history = patch_history();
        let plays = deck_play_versions();
        let whole = every_version_totals(&history, &plays);
        let at = current_patch();
        let folds = window_folds(&history, &whole, Some(&plays), &at);
        let rows = CardRows::Folds(folds.clone());
        assert_eq!(rows.patches(), None, "the play versions read every patch");
        assert!(rows.reads_rollups(None), "and take the rolled-up play versions whole");
        let filed = file_card_totals(whole.clone(), &rows);

        // At most one total per span and key: a card's play versions cut at the newest major (R8714000), and
        // the build's two windows for the rest.
        let mut held: IndexMap<(GameSource, GameMode, Pilot, &str), usize> = IndexMap::new();
        for (key, cards) in &filed.cards {
            for card in cards.keys() {
                *held.entry((key.source, key.mode, key.pilot, card.as_str())).or_default() += 1;
            }
        }
        for ((.., card), patches) in held {
            let spans = folds.cards.get(card).map_or(0, Vec::len) + 2;
            assert!(patches <= spans, "{card} under {patches} patches, {spans} spans");
        }
        let rows_of = |totals: &StatsTotals| totals.cards.values().map(IndexMap::len).sum::<usize>();
        assert!(
            rows_of(&filed) * 2 < rows_of(&whole),
            "{} totals folded into {}",
            rows_of(&whole),
            rows_of(&filed)
        );

        same_play_versions(&filed, &whole, &history, &plays);
        same_play_versions(&filed, &whole, &history, &major_line_versions(&plays, &history));
        // R8340000: no card without a play version.
        let held =
            |totals: &StatsTotals, card: &str| totals.cards.values().any(|cards| cards.contains_key(card));
        assert!(held(&whole, "r4965000-no-deck-card"), "PREMISE: a card with no play version");
        assert!(
            !held(&filed, "r4965000-no-deck-card"),
            "the play versions' snapshot kept a card with no play version"
        );
    }

    /// The spans R8714000 folds `plays` into: each play version's own, split where one crosses the newest major.
    fn major_cut_spans(
        history: &[PatchStep],
        plays: &[PlayVersion],
    ) -> IndexMap<String, Vec<(usize, usize)>> {
        let place = |version: &str| {
            history.iter().position(|step| step.version == version).expect("a shipped version")
        };
        let major = history.iter().rposition(|step| step.tier == PatchTier::Major).unwrap_or(0);
        let mut spans: IndexMap<String, Vec<(usize, usize)>> = IndexMap::new();
        for play in plays {
            let (first, last) = (place(play.first()), place(play.last()));
            let own = if first < major && major <= last {
                vec![(first, major - 1), (major, last)]
            } else {
                vec![(first, last)]
            };
            spans.entry(play.card.clone()).or_default().extend(own);
        }
        spans
    }

    #[test]
    fn r8714000_the_folded_snapshot_cuts_a_play_version_at_the_newest_major_alone() {
        let shipped = patch_history();
        let shipped_plays = deck_play_versions();
        let catalog: IndexSet<&str> = shipped_plays.iter().map(|play| play.card.as_str()).collect();
        let cards: Vec<&str> = catalog.into_iter().take(8).collect();
        let line = synthetic(&cards);
        let line_plays = plays_on(&line, &cards);
        let newest = current_patch();
        let line_at: Vec<&str> = line.iter().map(|step| step.version.as_str()).collect();
        for (history, plays, builds) in
            [(&shipped, &shipped_plays, vec![newest.as_str()]), (&line, &line_plays, line_at)]
        {
            let whole = every_version_totals(history, plays);
            let spans = major_cut_spans(history, plays);
            assert!(
                spans.values().map(Vec::len).sum::<usize>() > plays.len(),
                "PREMISE: one crosses the major"
            );
            for at in builds {
                let folds = window_folds(history, &whole, Some(plays), at);
                assert_eq!(folds.cards.len(), spans.len(), "{at}");
                for (card, own) in &spans {
                    assert_eq!(folds.cards.get(card), Some(own), "{at}: {card} is cut off the newest major");
                }
                // The build's windows are the kept snapshot's, as without the play versions.
                let kept = window_folds(history, &whole, None, at);
                assert_eq!((&folds.shared, &folds.families), (&kept.shared, &kept.families), "{at}");
                let filed = file_card_totals(whole.clone(), &CardRows::Folds(folds));
                same_play_versions(&filed, &whole, history, plays);
                same_play_versions(&filed, &whole, history, &major_line_versions(plays, history));
            }
        }
    }

    /// The loads one request made, as (all, all-patch, whole-table); the counts reset after it.
    async fn reads_of(
        app: &Arc<App>,
        loads: &Loads,
        path: &str,
        token: Option<&str>,
    ) -> (usize, usize, usize) {
        let (status, _, _) = request(app, "GET", path, token, None).await;
        assert_eq!(status, 200, "{path}");
        settle().await;
        (
            loads.all.swap(0, Ordering::SeqCst),
            loads.full.swap(0, Ordering::SeqCst),
            loads.whole.swap(0, Ordering::SeqCst),
        )
    }

    #[tokio::test(start_paused = true)]
    async fn r7748000_another_patch_reads_its_own_reach_and_the_history_each_listed_patch_alone() {
        let gated = count(PUBLIC_STATS_MIN_LIVE_GAMES);
        let current = current_patch();
        let versions = load_patch_versions().await;
        let mut past = versions.iter().rev().filter(|version| **version != current);
        let short = past.next().expect("a past patch").clone();
        let old = past.next().expect("a second past patch").clone();
        let oldest = versions.first().expect("a first patch").clone();
        let mut records: Vec<Value> =
            (0..gated).map(|i| game(format!("r7748-old-{i}"), &old, "bo1", "p1")).collect();
        records.push(game("r7748-short".to_string(), &short, "bo3", "p2"));
        records.extend((0..gated).map(|i| game(format!("r7748-now-{i}"), &current, "bo3", "p2")));
        records.extend((0..2).map(|i| game(format!("r7748-oldest-{i}"), &oldest, "bo1", "p1")));
        let app = test_app().await;
        insert_records(&app, records.clone()).await;
        let loads = count_loads(&app).await;

        // The snapshot (one bounded load of every patch), the current drills, then each listed patch past
        // R654's gate read alone: `old` and the current one, never `short`.
        let drill = "/api/stats/cards/core-001";
        assert_eq!(reads_of(&app, &loads, drill, None).await, (4, 1, 0), "{drill}");
        assert_eq!(reads_of(&app, &loads, &format!("{drill}?face=radiant"), None).await, (0, 0, 0));
        assert_eq!(reads_of(&app, &loads, &format!("{drill}?mode=bo1"), None).await, (3, 0, 0));

        // Another patch, for anyone or a dev account, loads its own reach once per key, never the whole table.
        for (path, token) in [
            (format!("/api/stats/cards?patch={short}"), None),
            (format!("/api/stats/cards?patch={short}&mode=bo3"), None),
            (format!("/api/stats/games?patch={old}"), None),
            (format!("/api/stats/cards?patch={oldest}"), Some(DEV_TOKEN)),
        ] {
            assert_eq!(reads_of(&app, &loads, &path, token).await, (1, 1, 0), "{path}");
            assert_eq!(reads_of(&app, &loads, &path, token).await, (0, 0, 0), "{path} again");
        }

        let reference = test_app().await;
        insert_records(&reference, records).await;
        for (path, token) in [
            (drill.to_string(), None),
            (format!("{drill}?mode=bo1&face=normal"), None),
            (format!("/api/stats/cards?patch={short}&mode=bo3"), None),
            (format!("/api/stats/cards?patch={oldest}"), Some(DEV_TOKEN)),
        ] {
            let (_, _, theirs) = request(&reference, "GET", &path, token, None).await;
            let (_, _, ours) = request(&app, "GET", &path, token, None).await;
            assert_eq!(ours, theirs, "{path}");
        }
        let row = |patch: &str, games: usize, rate: Value| json!({ "patch": patch, "games": games, "winRate": rate });
        let (_, _, body) = get_public(&app, drill).await;
        assert_eq!(body["patches"], json!([row(&old, gated, json!(1.0)), row(&current, gated, json!(0.0))]));
    }
}

mod r5186000_load_progress {
    use super::*;
    use jackioh_server::app::now_ms;
    use jackioh_server::db::store::{Db, StoreError};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Mutex, mpsc};
    use std::time::{Duration, Instant};

    const STUCK: Duration = Duration::from_secs(20);

    #[tokio::test]
    async fn r5186000_the_loading_route_at_rest_and_after_a_load() {
        let app = test_app().await;
        let (status, headers, body) = get_public(&app, "/api/stats/loading").await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(cache_control(&headers), Some("no-store"));
        assert_eq!(
            body,
            json!({ "loading": false, "step": 0, "steps": 3, "elapsedMs": 0, "expectedMs": null, "loadedAgoMs": null })
        );
        let (status, _, _) = get_public(&app, "/api/stats/cards?mode=all").await;
        assert_eq!(status, 200);
        let (_, _, body) = get_public(&app, "/api/stats/loading").await;
        assert_eq!(body["loading"], json!(false), "{body}");
        assert!(body["loadedAgoMs"].as_i64().is_some_and(|ms| ms >= 0), "{body}");
        assert!(body["expectedMs"].as_i64().is_some_and(|ms| ms >= 0), "{body}");
    }

    /// A read that gives up mid-load leaves the load running: it finishes once the store answers, for the
    /// next read.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn r5186000_a_read_that_gives_up_leaves_the_load_to_finish() {
        let app = test_app().await;
        let (entered_tx, entered) = mpsc::channel::<()>();
        let (release, release_rx) = mpsc::channel::<()>();
        let release_rx = Mutex::new(release_rx);
        let held = AtomicBool::new(false);
        let whole_loads = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&whole_loads);
        match &app.db {
            Db::Fake(data) => {
                data.lock().await.on_call = Some(Arc::new(move |method: &str| -> Result<(), StoreError> {
                    if method == "statsTotals.loadAllPatches" {
                        counted.fetch_add(1, Ordering::SeqCst);
                    }
                    // The load's first step waits, once, until the test lets it go on.
                    if method == "statsTotals.loadRecords" && !held.swap(true, Ordering::SeqCst) {
                        entered_tx.send(()).ok();
                        release_rx.lock().unwrap().recv_timeout(STUCK).ok();
                    }
                    Ok(())
                }));
            }
            Db::Pg(..) => panic!("the API tests run on the fake store"),
        }

        let reader = Arc::clone(&app);
        let read = tokio::spawn(async move { get_public(&reader, "/api/stats/cards?mode=all").await });
        entered.recv_timeout(STUCK).expect("the load reached the store");
        // The read gives up, as a client's timeout or a proxy closing the connection does.
        read.abort();
        assert!(read.await.is_err(), "the read was not cut short");
        let during = app.card_stats.loading(now_ms());
        assert_eq!((during.loading, during.step, during.steps), (true, 1, 3), "{during:?}");

        release.send(()).expect("the load waits on the test");
        let deadline = Instant::now() + STUCK;
        while app.card_stats.loading(now_ms()).loading {
            assert!(Instant::now() < deadline, "the load never finished");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let after = app.card_stats.loading(now_ms());
        assert!(after.expected_ms.is_some(), "the load that was left did not finish: {after:?}");
        assert_eq!(whole_loads.load(Ordering::SeqCst), 1);
        let (status, _, _) = get_public(&app, "/api/stats/cards?mode=all").await;
        assert_eq!(status, 200);
        assert_eq!(
            whole_loads.load(Ordering::SeqCst),
            1,
            "the next read loaded every patch's card totals again"
        );
    }

    /// Holds the first call of each of `methods` until released, sending its name; counts all-patch card
    /// loads.
    async fn hold_once(app: &App, methods: &'static [&'static str]) -> Held {
        let (entered_tx, entered) = mpsc::channel::<String>();
        let (release, release_rx) = mpsc::channel::<()>();
        let release_rx = Mutex::new(release_rx);
        let seen = Mutex::new(Vec::<String>::new());
        let whole_loads = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&whole_loads);
        match &app.db {
            Db::Fake(data) => {
                data.lock().await.on_call = Some(Arc::new(move |method: &str| -> Result<(), StoreError> {
                    if method == "statsTotals.loadAllPatches" {
                        counted.fetch_add(1, Ordering::SeqCst);
                    }
                    if methods.contains(&method) {
                        let first = {
                            let mut seen = seen.lock().unwrap();
                            let first = !seen.iter().any(|held| held == method);
                            seen.push(method.to_string());
                            first
                        };
                        if first {
                            entered_tx.send(method.to_string()).ok();
                            release_rx.lock().unwrap().recv_timeout(STUCK).ok();
                        }
                    }
                    Ok(())
                }));
            }
            Db::Pg(..) => panic!("the API tests run on the fake store"),
        }
        Held { entered, release, whole_loads }
    }

    /// What `hold_once` returns: held call names, each one's release key, and the all-patch card load count.
    struct Held {
        entered: mpsc::Receiver<String>,
        release: mpsc::Sender<()>,
        whole_loads: Arc<AtomicUsize>,
    }

    /// R3067000: reads missing the snapshot together join one load: all wait on it, then all answer, and
    /// every patch's card totals were read once.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn r3067000_reads_that_miss_together_join_one_load() {
        const PATHS: [&str; 4] = [
            "/api/stats/cards?mode=all",
            "/api/stats/cards?pilot=human",
            "/api/stats/games?mode=bo1",
            "/api/stats/cards/core-001",
        ];
        let app = test_app().await;
        let held = hold_once(&app, &["statsTotals.loadRecords"]).await;
        let reads: Vec<_> = PATHS
            .iter()
            .map(|path| {
                let reader = Arc::clone(&app);
                tokio::spawn(async move { get_public(&reader, path).await })
            })
            .collect();
        assert_eq!(
            held.entered.recv_timeout(STUCK).expect("the load reached the store"),
            "statsTotals.loadRecords"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(reads.iter().all(|read| !read.is_finished()), "a read answered before the load it missed");

        held.release.send(()).expect("the load waits on the test");
        for (path, read) in PATHS.iter().zip(reads) {
            let (status, _, body) = read.await.expect("the read ran");
            assert_eq!(status, 200, "{path}: {body}");
        }
        assert_eq!(
            held.whole_loads.load(Ordering::SeqCst),
            1,
            "the reads that missed together loaded every patch's card totals more than once"
        );
    }

    /// R5186000: mid-load, `GET /api/stats/loading` names the step, with no expected time before a first
    /// load; after one, no load and its duration.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn r5186000_the_loading_route_follows_the_loads_steps() {
        let app = test_app().await;
        let held = hold_once(&app, &["statsTotals.loadRecords", "statsTotals.loadAllPatches"]).await;
        let reader = Arc::clone(&app);
        let read = tokio::spawn(async move { get_public(&reader, "/api/stats/cards?mode=all").await });

        for (step, method) in [(1, "statsTotals.loadRecords"), (2, "statsTotals.loadAllPatches")] {
            assert_eq!(held.entered.recv_timeout(STUCK).expect("the load reached the store"), method);
            let (status, headers, body) = tokio::time::timeout(STUCK, get_public(&app, "/api/stats/loading"))
                .await
                .expect("the loading route waited on the load");
            assert_eq!(status, 200, "{body}");
            assert_eq!(cache_control(&headers), Some("no-store"));
            assert_eq!(
                (&body["loading"], &body["step"], &body["steps"], &body["expectedMs"]),
                (&json!(true), &json!(step), &json!(3), &Value::Null),
                "{body}"
            );
            held.release.send(()).expect("the load waits on the test");
        }

        let (status, _, _) = read.await.expect("the read ran");
        assert_eq!(status, 200);
        let (_, _, body) = get_public(&app, "/api/stats/loading").await;
        assert_eq!((&body["loading"], &body["step"]), (&json!(false), &json!(0)), "{body}");
        assert!(body["expectedMs"].as_i64().is_some_and(|ms| ms >= 0), "{body}");
    }
}

// R5245000: once figures are held, no read waits on the next. Past the TTL a read answers what is held and
// one all-patch load refreshes beside it; the next reads see the new figures.
mod r5245000_kept_while_they_refresh {
    use super::*;
    use jackioh_server::config::CARD_STATS_KEPT_IDLE_SECONDS;
    use jackioh_server::db::store::{Db, StoreError};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::time::Duration;

    const PATH: &str = "/api/stats/cards?mode=all";

    const READS_AT_TTL: usize = 3;

    fn live_game(id: &str) -> Value {
        make_game_record(
            id,
            RecordOptions {
                source: Some("live"),
                p1_deck: Some(vec!["core-001", "core-002"]),
                ..RecordOptions::default()
            },
        )
    }

    async fn count_snapshot_loads(app: &App) -> Arc<AtomicUsize> {
        let loads = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&loads);
        match &app.db {
            Db::Fake(data) => {
                data.lock().await.on_call = Some(Arc::new(move |method: &str| -> Result<(), StoreError> {
                    if method == "statsTotals.loadAllPatches" {
                        counter.fetch_add(1, Ordering::SeqCst);
                    }
                    Ok(())
                }));
            }
            Db::Pg(..) => panic!("the API tests run on the fake store"),
        }
        loads
    }

    #[tokio::test(start_paused = true)]
    async fn r5245000_a_read_past_the_ttl_answers_at_once_and_one_load_refreshes_beside_it() {
        let app = test_app().await;
        insert_records(&app, vec![live_game("refresh-1")]).await;
        let (status, _, first) = get_public(&app, PATH).await;
        assert_eq!(status, 200);
        assert_eq!(first["totalGames"], json!(1));
        let loads = count_snapshot_loads(&app).await;

        insert_records(&app, vec![live_game("refresh-2")]).await;
        tokio::time::advance(Duration::from_secs(
            u64::try_from(CARD_STATS_CACHE_TTL_SECONDS).expect("a TTL"),
        ))
        .await;
        let (status, _, at_ttl) = get_public(&app, PATH).await;
        assert_eq!(status, 200);
        assert_eq!(at_ttl, first, "the read at the TTL waited for the next figures");
        for _ in 1..READS_AT_TTL {
            let (status, _, _) = get_public(&app, PATH).await;
            assert_eq!(status, 200);
        }
        settle().await;
        assert_eq!(
            loads.load(Ordering::SeqCst),
            1,
            "the reads at the TTL loaded every patch's totals more than once"
        );

        let fresh = refreshed(&app, PATH).await;
        assert_eq!(fresh["totalGames"], json!(2));
        let table = jackioh_server::api::stats::match_win_rates(&app).await;
        let row = table.cards.iter().find(|row| row.id == "core-001").expect("core-001's row");
        assert_eq!(row.games, 2);
        assert_eq!(loads.load(Ordering::SeqCst), 1);
    }

    /// A failed refresh keeps the held figures: that read and the next answer them, the next retrying.
    #[tokio::test(start_paused = true)]
    async fn r5245000_a_failed_refresh_keeps_the_held_figures_and_the_next_read_loads_again() {
        let app = test_app().await;
        insert_records(&app, vec![live_game("failed-1")]).await;
        let (status, _, first) = get_public(&app, PATH).await;
        assert_eq!(status, 200);
        assert_eq!(first["totalGames"], json!(1));

        let loads = Arc::new(AtomicUsize::new(0));
        let failing = Arc::new(AtomicBool::new(true));
        let (counter, fails) = (Arc::clone(&loads), Arc::clone(&failing));
        match &app.db {
            Db::Fake(data) => {
                data.lock().await.on_call = Some(Arc::new(move |method: &str| -> Result<(), StoreError> {
                    if method == "statsTotals.loadAllPatches" {
                        counter.fetch_add(1, Ordering::SeqCst);
                        if fails.load(Ordering::SeqCst) {
                            return Err(StoreError::Other("the store is down".to_string()));
                        }
                    }
                    Ok(())
                }));
            }
            Db::Pg(..) => panic!("the API tests run on the fake store"),
        }

        insert_records(&app, vec![live_game("failed-2")]).await;
        tokio::time::advance(Duration::from_secs(
            u64::try_from(CARD_STATS_CACHE_TTL_SECONDS).expect("a TTL"),
        ))
        .await;
        for loaded in 1..=2 {
            let (status, _, held) = get_public(&app, PATH).await;
            assert_eq!(status, 200);
            assert_eq!(held, first, "a failed refresh lost the figures held");
            settle().await;
            assert_eq!(
                loads.load(Ordering::SeqCst),
                loaded,
                "the read after a failed refresh did not load again"
            );
        }

        failing.store(false, Ordering::SeqCst);
        let fresh = refreshed(&app, PATH).await;
        assert_eq!(fresh["totalGames"], json!(2));
    }

    #[tokio::test(start_paused = true)]
    async fn r5481000_the_loading_route_answers_no_age_after_a_failed_refresh_beside_the_held_figures() {
        let app = test_app().await;
        insert_records(&app, vec![live_game("aged-1")]).await;
        let (_, _, first) = get_public(&app, PATH).await;
        match &app.db {
            Db::Fake(data) => {
                data.lock().await.on_call = Some(Arc::new(|method: &str| -> Result<(), StoreError> {
                    if method == "statsTotals.loadAllPatches" {
                        return Err(StoreError::Other("the store is down".to_string()));
                    }
                    Ok(())
                }));
            }
            Db::Pg(..) => panic!("the API tests run on the fake store"),
        }
        // R7809000: a fold, so no renewal.
        insert_records(&app, vec![live_game("aged-2")]).await;
        tokio::time::advance(Duration::from_secs(
            u64::try_from(CARD_STATS_CACHE_TTL_SECONDS).expect("a TTL"),
        ))
        .await;
        let (status, _, held) = get_public(&app, PATH).await;
        assert_eq!((status, held), (200, first));
        settle().await;

        let (status, _, body) = get_public(&app, "/api/stats/loading").await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["loadedAgoMs"], json!(null), "{body}");
    }

    /// A figure unread for `CARD_STATS_KEPT_IDLE_SECONDS` past its time is dropped; the next read waits, as
    /// after boot.
    #[tokio::test(start_paused = true)]
    async fn r5245000_a_figure_no_read_renewed_for_an_idle_hour_past_its_time_waits_for_the_next() {
        let app = test_app().await;
        insert_records(&app, vec![live_game("idle-1")]).await;
        let (status, _, first) = get_public(&app, PATH).await;
        assert_eq!(status, 200);
        assert_eq!(first["totalGames"], json!(1));

        insert_records(&app, vec![live_game("idle-2")]).await;
        tokio::time::advance(Duration::from_secs(
            u64::try_from(CARD_STATS_CACHE_TTL_SECONDS + CARD_STATS_KEPT_IDLE_SECONDS + 1).expect("a TTL"),
        ))
        .await;
        let (status, _, after_idle) = get_public(&app, PATH).await;
        assert_eq!(status, 200);
        assert_eq!(after_idle["totalGames"], json!(2), "a figure let go past its idle time was answered");
    }
}

// R7809000: a refresh with no fold since the held snapshot's load reads no totals.
mod r7809000_renewed_snapshot {
    use super::*;
    use crate::support::deps::{TestAppOptions, add_user, test_app_with};
    use crate::support::store::fake;
    use jackioh_server::db::store::{Db, StoreError};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::time::Duration;

    const PATH: &str = "/api/stats/cards?mode=all";

    const DEV_ID: &str = "d0000000-0000-4000-8000-000000007809";

    fn live_game(id: &str) -> Value {
        make_game_record(
            id,
            RecordOptions {
                source: Some("live"),
                p1_deck: Some(vec!["core-001", "core-002"]),
                ..RecordOptions::default()
            },
        )
    }

    fn ttl() -> Duration {
        Duration::from_secs(u64::try_from(CARD_STATS_CACHE_TTL_SECONDS).expect("a TTL"))
    }

    /// A load's totals reads; with `failing`, the generation's read fails.
    struct Reads {
        records: Arc<AtomicUsize>,
        cards: Arc<AtomicUsize>,
        failing: Arc<AtomicBool>,
    }

    async fn count_reads(app: &App) -> Reads {
        let reads = Reads { records: Arc::default(), cards: Arc::default(), failing: Arc::default() };
        let (records, cards, failing) =
            (Arc::clone(&reads.records), Arc::clone(&reads.cards), Arc::clone(&reads.failing));
        match &app.db {
            Db::Fake(data) => {
                data.lock().await.on_call = Some(Arc::new(move |method: &str| -> Result<(), StoreError> {
                    match method {
                        "statsTotals.loadRecords" => {
                            records.fetch_add(1, Ordering::SeqCst);
                        }
                        "statsTotals.loadAllPatches" => {
                            cards.fetch_add(1, Ordering::SeqCst);
                        }
                        "statsTotals.generation" if failing.load(Ordering::SeqCst) => {
                            return Err(StoreError::Other("the store is down".to_string()));
                        }
                        _ => {}
                    }
                    Ok(())
                }));
            }
            Db::Pg(..) => panic!("the API tests run on the fake store"),
        }
        reads
    }

    fn totals_reads(reads: &Reads) -> (usize, usize) {
        (reads.records.load(Ordering::SeqCst), reads.cards.load(Ordering::SeqCst))
    }

    #[tokio::test(start_paused = true)]
    async fn r7809000_a_refresh_with_no_fold_since_reads_no_totals_and_keeps_the_figures_from_then() {
        let app = test_app().await;
        insert_records(&app, vec![live_game("renew-1")]).await;
        let (status, _, first) = get_public(&app, PATH).await;
        assert_eq!(status, 200);
        assert_eq!(first["totalGames"], json!(1));
        let reads = count_reads(&app).await;

        tokio::time::advance(ttl()).await;
        let after = refreshed(&app, PATH).await;
        assert_eq!(after, first);
        assert_eq!(totals_reads(&reads), (0, 0), "a refresh with no fold since read the totals again");
        let (status, _, loading) = get_public(&app, "/api/stats/loading").await;
        assert_eq!(status, 200, "{loading}");
        assert_eq!(loading["loadedAgoMs"], json!(0), "the renewed snapshot is not kept from its renewal");

        tokio::time::advance(ttl() - Duration::from_millis(1)).await;
        let (_, _, within) = get_public(&app, PATH).await;
        assert_eq!(within, first);
        settle().await;
        assert_eq!(totals_reads(&reads), (0, 0));

        insert_records(&app, vec![live_game("renew-2")]).await;
        tokio::time::advance(Duration::from_millis(1)).await;
        let fresh = refreshed(&app, PATH).await;
        assert_eq!(fresh["totalGames"], json!(2), "a refresh after a fold renewed the old figures");
        assert_eq!(totals_reads(&reads), (1, 1), "a refresh after a fold did not load the totals once");
    }

    #[tokio::test(start_paused = true)]
    async fn r7809000_a_refresh_that_cannot_read_the_generation_loads_the_totals() {
        let app = test_app().await;
        insert_records(&app, vec![live_game("unread-1")]).await;
        let (status, _, first) = get_public(&app, PATH).await;
        assert_eq!(status, 200);
        assert_eq!(first["totalGames"], json!(1));
        let reads = count_reads(&app).await;
        reads.failing.store(true, Ordering::SeqCst);

        tokio::time::advance(ttl()).await;
        let after = refreshed(&app, PATH).await;
        assert_eq!(after, first);
        assert_eq!(totals_reads(&reads), (1, 1), "a refresh with no generation read did not load");
    }

    #[tokio::test(start_paused = true)]
    async fn r7809000_fetch_live_loads_the_totals_though_no_fold_moved_them() {
        let app = test_app_with(TestAppOptions {
            env: vec![("DEV_PROFILE_IDS".to_string(), DEV_ID.to_string())],
            ..TestAppOptions::default()
        })
        .await;
        fake(&app).lock().await.seed_profile(json!({
            "id": DEV_ID,
            "userId": "user-7809",
            "status": "active",
            "username": "Dev7809",
            "usernamePrompted": true,
        }));
        let dev = add_user(&app, "user-7809", "user-7809@example.test", true);
        insert_records(&app, vec![live_game("live-1")]).await;
        let (status, _, first) = get_public(&app, PATH).await;
        assert_eq!(status, 200);
        let reads = count_reads(&app).await;

        let (status, _, loading) = request(&app, "POST", "/api/dev/stats-refresh", Some(&dev), None).await;
        assert_eq!(status, 200, "{loading}");
        let (status, _, live) = get_public(&app, PATH).await;
        assert_eq!(status, 200);
        assert_eq!(live, first);
        assert_eq!(totals_reads(&reads), (1, 1), "Fetch live renewed the held figures");
    }
}

// R5364000: the first public card answers are kept in the database with the totals' generation, so a booting
// server answers them at once and refreshes beside them if the totals or build changed.
mod r5364000_stored_answers {
    use super::*;
    use crate::support::deps::{TestAppOptions, add_user, json_request, test_app_with};
    use crate::support::store::{fake, record_calls};
    use tower::ServiceExt;

    const CARDS: &str = "/api/stats/cards?mode=all";
    const GAMES: &str = "/api/stats/games?mode=all";
    const CARDS_KEY: &str = "cards?mode=all&face=all";
    const GAMES_KEY: &str = "games?mode=all";

    const DEV_ID: &str = "d0000000-0000-4000-8000-000000005364";

    const LOADS: [&str; 2] = ["statsTotals.loadRecords", "statsTotals.load"];

    fn live_game(id: &str) -> Value {
        make_game_record(id, RecordOptions { source: Some("live"), ..RecordOptions::default() })
    }

    async fn get_bytes(app: &Arc<App>, path: &str, token: Option<&str>) -> (u16, HeaderMap, Vec<u8>) {
        let response = jackioh_server::app::router(Arc::clone(app))
            .oneshot(json_request("GET", path, &Value::Null, token, None))
            .await
            .unwrap_or_else(|error: std::convert::Infallible| match error {});
        let status = response.status().as_u16();
        let headers = response.headers().clone();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX).await.expect("a response body");
        (status, headers, body.to_vec())
    }

    fn cache_headers(headers: &HeaderMap) -> (Option<String>, Vec<String>) {
        (
            cache_control(headers).map(str::to_string),
            headers
                .get_all("vary")
                .iter()
                .filter_map(|value| value.to_str().ok().map(str::to_string))
                .collect(),
        )
    }

    async fn first_server() -> Arc<App> {
        let app = test_app().await;
        fake(&app).lock().await.seed_profile(json!({
            "id": DEV_ID,
            "userId": "user-5364",
            "status": "active",
            "username": "Dev5364",
            "usernamePrompted": true,
        }));
        insert_records(&app, vec![live_game("kept-1")]).await;
        app
    }

    /// A server booted over `app`'s store with `env`, holding no figures, as a deploy or wake boots one.
    async fn boot(app: &Arc<App>, env: &[(&str, &str)]) -> Arc<App> {
        let mut env: Vec<(String, String)> =
            env.iter().map(|(name, value)| ((*name).to_string(), (*value).to_string())).collect();
        env.push(("DEV_PROFILE_IDS".to_string(), DEV_ID.to_string()));
        test_app_with(TestAppOptions { db: Some(app.db.clone()), env, ..TestAppOptions::default() }).await
    }

    fn calls_of(calls: &std::sync::Mutex<Vec<String>>, names: &[&str]) -> usize {
        calls.lock().expect("the call log").iter().filter(|call| names.contains(&call.as_str())).count()
    }

    async fn generation(app: &App) -> i64 {
        fake(app).lock().await.tables.stats_totals_generation
    }

    /// The first two `/stats` reads are kept with the store's generation as sent bytes; a booted server
    /// answers each at once, byte for byte with the same headers, without loading totals.
    #[tokio::test(start_paused = true)]
    async fn r5364000_a_server_that_boots_on_an_answer_at_the_current_generation_answers_it_without_loading()
    {
        let first = first_server().await;
        let mut sent = Vec::new();
        for (path, key) in [(CARDS, CARDS_KEY), (GAMES, GAMES_KEY)] {
            let (status, headers, body) = get_bytes(&first, path, None).await;
            assert_eq!(status, 200, "{path}");
            sent.push((path, key, headers, body));
        }
        let at = generation(&first).await;
        assert!(at > 0, "PREMISE: the filed game moved the generation");
        for (_, key, _, body) in &sent {
            let kept = kept_answer(&first, key).await.expect("the load kept the answer");
            assert_eq!(&kept.body, body, "{key}");
            assert_eq!(kept.generation, at, "{key}");
            assert_eq!(kept.catalog_version, current_patch());
        }

        let booted = boot(&first, &[]).await;
        let calls = record_calls(&booted).await;
        for (path, _, headers, body) in &sent {
            let (status, again_headers, again) = get_bytes(&booted, path, None).await;
            assert_eq!(status, 200, "{path}");
            assert_eq!(&again, body, "{path}: the kept answer is not what the load answered");
            assert_eq!(cache_headers(&again_headers), cache_headers(headers), "{path}");
            assert_eq!(
                cache_control(&again_headers),
                Some(format!("public, max-age={CARD_STATS_MAX_AGE_SECONDS}").as_str())
            );
        }
        settle().await;
        assert_eq!(calls_of(&calls, &LOADS), 0, "the booted server loaded the totals");
        assert_eq!(calls_of(&calls, &["statsTotals.loadAllPatches"]), 0);
    }

    /// An answer kept before the totals moved is still answered at once, and one refresh keeps the new one.
    #[tokio::test(start_paused = true)]
    async fn r5364000_an_answer_at_an_older_generation_answers_at_once_and_one_refresh_writes_the_new_one() {
        let first = first_server().await;
        let (_, _, cards) = get_bytes(&first, CARDS, None).await;
        insert_records(&first, vec![live_game("kept-2")]).await;
        let moved = generation(&first).await;
        let kept = kept_answer(&first, CARDS_KEY).await.expect("the load kept the answer");
        assert!(kept.generation < moved, "PREMISE: the totals moved since");

        let booted = boot(&first, &[]).await;
        let calls = record_calls(&booted).await;
        let (status, _, at_once) = get_bytes(&booted, CARDS, None).await;
        assert_eq!(status, 200);
        assert_eq!(at_once, cards, "the read waited for the next figures");
        settle().await;
        assert_eq!(calls_of(&calls, &["statsTotals.loadRecords"]), 1);

        let kept = kept_answer(&first, CARDS_KEY).await.expect("the refresh kept its answer");
        assert_eq!(kept.generation, moved);
        let (status, _, fresh) = get_bytes(&booted, CARDS, None).await;
        assert_eq!(status, 200);
        assert_eq!(kept.body, fresh, "the kept answer is not what the server answers");
        let fresh: Value = serde_json::from_slice(&fresh).expect("JSON");
        assert_eq!(fresh["totalGames"], json!(2));
        assert_eq!(
            calls_of(&calls, &["statsTotals.loadRecords"]),
            1,
            "the read after the refresh loaded again"
        );
        let kept_games = kept_answer(&first, GAMES_KEY).await.expect("the refresh kept the game figures");
        assert_eq!(kept_games.generation, moved);
    }

    /// A dev read, any non-first query, and another catalog version each load the totals as before, then keep
    /// answers under their own catalog version.
    #[tokio::test(start_paused = true)]
    async fn r5364000_a_dev_account_the_other_queries_and_another_catalog_version_load_as_before() {
        let first = first_server().await;
        for path in [CARDS, GAMES] {
            assert_eq!(get_bytes(&first, path, None).await.0, 200, "{path}");
        }
        for (path, dev) in [
            (CARDS, true),
            (GAMES, true),
            ("/api/stats/cards?mode=all&face=normal", false),
            ("/api/stats/cards?pilot=ai", false),
            ("/api/stats/cards?mode=bo1", false),
            ("/api/stats/cards?set=core", false),
            ("/api/stats/games?mode=bo1", false),
            ("/api/stats/versions?mode=bo1", false),
        ] {
            let booted = boot(&first, &[]).await;
            let token = dev.then(|| add_user(&booted, "user-5364", "user-5364@example.test", true));
            let calls = record_calls(&booted).await;
            let (status, _, _) = get_bytes(&booted, path, token.as_deref()).await;
            assert_eq!(status, 200, "{path} dev={dev}");
            assert_eq!(calls_of(&calls, &["statsTotals.loadRecords"]), 1, "{path} dev={dev}: no load");
        }

        let mut kept = kept_answer(&first, CARDS_KEY).await.expect("PREMISE: an answer is kept");
        kept.catalog_version = "v0.0.1-another".to_string();
        fake(&first).lock().await.tables.stats_answers.insert(CARDS_KEY.to_string(), kept);
        let booted = boot(&first, &[]).await;
        let calls = record_calls(&booted).await;
        let (status, _, body) = get_bytes(&booted, CARDS, None).await;
        assert_eq!(status, 200);
        assert_eq!(calls_of(&calls, &["statsTotals.loadRecords"]), 1, "another catalog's answer was read");
        let kept = kept_answer(&first, CARDS_KEY).await.expect("the load kept its answer again");
        assert_eq!(kept.catalog_version, current_patch());
        assert_eq!(kept.body, body);
    }

    #[tokio::test(start_paused = true)]
    async fn r5364000_an_answer_another_build_kept_answers_at_once_and_refreshes() {
        let first = first_server().await;
        let (_, _, cards) = get_bytes(&first, CARDS, None).await;
        let commit = "a".repeat(40);
        let booted = boot(&first, &[("DEPLOYED_COMMIT", commit.as_str())]).await;
        assert_eq!(booted.catalog.commit.as_deref(), Some(commit.as_str()), "PREMISE");
        assert_ne!(
            kept_answer(&first, CARDS_KEY).await.expect("kept").build,
            booted.catalog.commit,
            "PREMISE: another build kept the answer"
        );

        let calls = record_calls(&booted).await;
        let (status, _, at_once) = get_bytes(&booted, CARDS, None).await;
        assert_eq!(status, 200);
        assert_eq!(at_once, cards);
        settle().await;
        assert_eq!(calls_of(&calls, &["statsTotals.loadRecords"]), 1);
        let kept = kept_answer(&first, CARDS_KEY).await.expect("the refresh kept its answer");
        assert_eq!(kept.build, Some(commit));
    }

    /// The Versions tables and play rates are kept too; a booted server answers each byte for byte without
    /// reading card or live totals.
    #[tokio::test(start_paused = true)]
    async fn r5364000_the_play_versions_tables_and_the_play_rates_are_stored() {
        let first = first_server().await;
        let mut sent = Vec::new();
        for path in [
            "/api/stats/versions?mode=all&scope=major",
            "/api/stats/versions?mode=all",
            "/api/stats/play-rates",
        ] {
            let (status, headers, body) = get_bytes(&first, path, None).await;
            assert_eq!(status, 200, "{path}");
            sent.push((path, headers, body));
        }
        for key in ["versions?mode=all&scope=major", "versions?mode=all&scope=all", "play-rates"] {
            assert!(kept_answer(&first, key).await.is_some(), "{key} was not kept");
        }

        let booted = boot(&first, &[]).await;
        let calls = record_calls(&booted).await;
        for (path, headers, body) in &sent {
            let (status, again_headers, again) = get_bytes(&booted, path, None).await;
            assert_eq!(status, 200, "{path}");
            assert_eq!(&again, body, "{path}");
            assert_eq!(cache_headers(&again_headers), cache_headers(headers), "{path}");
        }
        settle().await;
        assert_eq!(calls_of(&calls, &LOADS), 0, "the booted server loaded the totals");
        assert_eq!(calls_of(&calls, &["statsTotals.loadWholeTable"]), 0);
    }
}

// R5694000, R5694001: cost X and each row's traits, read as the drill-down does.
mod r5694000_traits {
    use super::*;

    const FLOOD: &str = "core-017"; // Flood: Choose one of three, its choices recorded.
    const CHAOS: &str = "core-095"; // Call to Chaos (Core Edition): one random effect of ten.
    const BLUEPRINTS: &str = "meditative-097"; // Jlockeed's Evil Blueprints: Discover a building.
    const STRAY: &str = "core-002"; // a Unit whose only output is a few-game stray.
    const PLAIN: &str = "core-001";
    const CARDS: [&str; 5] = [FLOOD, CHAOS, BLUEPRINTS, STRAY, PLAIN];

    fn is_x(def: &Value) -> bool {
        def["cost"] == json!("X")
    }

    /// `count` Bo1 games: p1 plays `card` as `variant` (normal face), its seat makes `used`; p1 wins the first half.
    fn games(tag: &str, card: &'static str, variant: Value, used: Value, count: usize) -> Vec<Value> {
        (0..count)
            .map(|i| {
                make_game_record(
                    &format!("traits-{tag}-{i}"),
                    RecordOptions {
                        source: Some("live"),
                        mode: Some("bo1"),
                        p1_deck: Some(vec![card, PLAIN]),
                        p1_hand: Some(vec![card]),
                        p1_played: Some(vec![card]),
                        p1_played_radiant: Some(vec![false]),
                        p1_played_variants: Some(json!([variant])),
                        p1_created_used: Some(used.clone()),
                        p2_deck: Some(vec!["core-100"]),
                        p2_played: Some(Vec::new()),
                        winner: Some(if i < count / 2 { "p1" } else { "p2" }),
                        ..RecordOptions::default()
                    },
                )
            })
            .collect()
    }

    fn made(card: &str, source: &str) -> Value {
        json!([{ "card": card, "turn": 3, "radiant": false, "source": { "card": source, "radiant": false } }])
    }

    fn traits_of(data: &Value, id: &str) -> Vec<String> {
        let row = data["cards"]
            .as_array()
            .expect("cards")
            .iter()
            .find(|row| row["id"] == json!(id))
            .expect("the card's row");
        row["traits"]
            .as_array()
            .expect("traits")
            .iter()
            .map(|t| t.as_str().expect("a trait").to_string())
            .collect()
    }

    #[tokio::test]
    async fn r5694000_cost_x_lists_every_x_cost_card_and_cost_0_none() {
        let app = test_app().await;
        let x_ids = deckable_ids(is_x);
        assert!(x_ids.contains(&"classic-087".to_string()));

        let (status, _, x_cards) = get_public(&app, "/api/stats/cards?cost=x").await;
        assert_eq!(status, 200);
        assert_eq!(ids_of(&x_cards), x_ids);
        // The badge reads it as X.
        for id in &x_ids {
            assert!(traits_of(&x_cards, id).contains(&"xCost".to_string()), "{id}");
        }
        let (_, _, upper) = get_public(&app, "/api/stats/cards?cost=X").await;
        assert_eq!(ids_of(&upper), x_ids);

        let (_, _, zero) = get_public(&app, "/api/stats/cards?cost=0").await;
        let zero_ids = ids_of(&zero);
        assert!(!zero_ids.is_empty());
        assert_eq!(zero_ids, deckable_ids(|def| !is_x(def) && numeric_cost(def) == 0));
        assert!(!zero_ids.contains(&"classic-087".to_string()));
    }

    #[tokio::test]
    async fn r5694001_choices_outputs_and_outcomes_are_the_sections_the_drill_down_shows() {
        let app = test_app().await;
        let building = format!("{BLUEPRINTS}-1");
        let mut records = games("flood", FLOOD, json!({ "modes": ["bounce all units"] }), json!([]), 25);
        records.extend(games(
            "chaos",
            CHAOS,
            json!({ "rolled": [{ "kind": "effect", "card": CHAOS, "picked": [2], "labels": ["deal"], "of": 10 }] }),
            json!([]),
            25,
        ));
        records.extend(games("blueprints", BLUEPRINTS, Value::Null, made(&building, BLUEPRINTS), 25));
        // A stray: unoffered in 5 games, like mk4's Top Hat.
        records.extend(games("stray", STRAY, Value::Null, made(&building, STRAY), 5));
        records.extend(games("plain", PLAIN, Value::Null, json!([]), 25));
        insert_records(&app, records).await;

        let section = |traits: &[String], name: &str| traits.iter().any(|t| t == name);
        for face in ["", "&face=normal", "&face=radiant"] {
            let (status, _, data) = get_public(&app, &format!("/api/stats/cards?mode=bo1{face}")).await;
            assert_eq!(status, 200);
            for id in CARDS {
                let (status, _, drill) =
                    get_public(&app, &format!("/api/stats/cards/{id}?mode=bo1{face}")).await;
                assert_eq!(status, 200);
                let traits = traits_of(&data, id);
                let shown = |key: &str| drill[key].as_array().is_some_and(|rows| !rows.is_empty());
                let relevant_output = drill["outputs"]
                    .as_array()
                    .is_some_and(|rows| rows.iter().any(|row| row["relevant"] == json!(true)));
                assert_eq!(section(&traits, "choices"), shown("variants"), "{id}{face}");
                // R8850003: the segment a card that rolls shows before any came up.
                let outcomes = shown("rolled") || drill["rollsOutcomes"] == json!(true);
                assert_eq!(section(&traits, "outcomes"), outcomes, "{id}{face}");
                assert_eq!(section(&traits, "outputs"), relevant_output, "{id}{face}");
            }
        }

        // R8850003: Gary (#4) was never in a game and has the segment all the same, empty.
        let (_, _, gary) = get_public(&app, "/api/stats/cards/core-004?mode=bo1").await;
        assert_eq!((&gary["rollsOutcomes"], &gary["rolled"]), (&json!(true), &json!([])));

        // Each card's traits on every face.
        let (_, _, data) = get_public(&app, "/api/stats/cards?mode=bo1").await;
        assert!(section(&traits_of(&data, FLOOD), "choices"));
        assert!(section(&traits_of(&data, CHAOS), "outcomes"));
        assert!(section(&traits_of(&data, BLUEPRINTS), "outputs"));
        // The stray's row is sent but not relevant: no Outputs.
        let (_, _, stray) = get_public(&app, &format!("/api/stats/cards/{STRAY}?mode=bo1")).await;
        assert!(!stray["outputs"].as_array().expect("outputs").is_empty());
        assert!(!section(&traits_of(&data, STRAY), "outputs"));
        let plain = traits_of(&data, PLAIN);
        assert!(!section(&plain, "choices") && !section(&plain, "outputs") && !section(&plain, "outcomes"));
    }

    // Records filed before R8850001 kept these on the card that did not roll them.
    #[tokio::test]
    async fn r8850001_r8850003_another_card_s_choices_and_rolls_already_stored_are_never_shown() {
        const ECHO: &str = "classic-057";
        // Stockpile, whose text names no roll: rows of its own stand for YileGPT Prime's (M #49.1).
        const UNSAID: &str = "core-005";
        let app = test_app().await;
        let roll = |card: &str| {
            json!({ "modes": ["deal"], "rolled": [
                { "kind": "effect", "card": card, "picked": [2], "labels": ["deal"], "of": 10 },
            ] })
        };
        let mut records = games("echo", ECHO, roll(CHAOS), json!([]), 25);
        // A card fused in play into the plain one, under a name no catalog holds.
        records.extend(games("fused", PLAIN, roll("t-34:core-001+core-095"), json!([]), 25));
        records.extend(games("unsaid", UNSAID, roll(UNSAID), json!([]), 25));
        insert_records(&app, records).await;
        let (_, _, data) = get_public(&app, "/api/stats/cards?mode=bo1").await;
        for (id, choices) in [(ECHO, false), (PLAIN, true)] {
            let (_, _, drill) = get_public(&app, &format!("/api/stats/cards/{id}?mode=bo1")).await;
            assert_eq!(drill["rolled"], json!([]), "{id}");
            assert_eq!(drill["rollsOutcomes"], json!(false), "{id}");
            assert_eq!(drill["variants"].as_array().is_some_and(|rows| !rows.is_empty()), choices, "{id}");
            let traits = traits_of(&data, id);
            assert!(!traits.iter().any(|one| one == "outcomes"), "{id}: {traits:?}");
            assert_eq!(traits.iter().any(|one| one == "choices"), choices, "{id}: {traits:?}");
        }
        let traits = traits_of(&data, UNSAID);
        assert!(traits.iter().any(|one| one == "outcomes"), "{traits:?}");
        assert!(traits.iter().any(|one| one == "multipleOutcomes"), "{traits:?}");
        assert!(!traits.iter().any(|one| one == "oneOutcome"), "{traits:?}");
    }
}

// R8230000: the tokens' play versions in `GET /api/stats/versions`, each read as a Created card against a
// field of its own, after the deck cards' rows, which they leave as they were.
mod r8230000_token_play_versions {
    use super::*;
    use jackioh_cards::{deck_play_versions, patch_history, token_play_versions};
    use jackioh_engine::GameRecord;
    use jackioh_engine::wire::stats::{
        ModeFilter, PilotFilter, PlayVersion, PlayVersionQuery, StatsTotals, major_line_versions,
        play_version_figures,
    };
    use jackioh_server::api::catalog::load_patch_versions;
    use jackioh_server::api::stats::{RolledUp, roll_up_totals};

    const TOKEN: &str = "core-t-rush";

    /// A live game on `patch`, p1 holding core-001 and core-002 and making `TOKEN` (using it when `used`) and a
    /// Created copy of core-001, a deck card's, which is no token's row.
    fn token_game(id: String, patch: &str, used: bool, winner: &'static str) -> Value {
        let mut record = make_game_record(
            &id,
            RecordOptions {
                source: Some("live"),
                patch: Some(patch.to_string()),
                p1_deck: Some(vec!["core-001", "core-002"]),
                winner: Some(winner),
                ..RecordOptions::default()
            },
        );
        let p1 = &mut record["game"]["seats"]["p1"];
        let copy = json!({ "card": "core-001", "turn": 3, "radiant": false });
        if used {
            p1["createdUsed"] = json!([{ "card": TOKEN, "turn": 2, "radiant": false }, copy]);
        } else {
            p1["createdUsed"] = json!([copy]);
            p1["createdUnused"] = json!([TOKEN]);
        }
        record
    }

    /// `table` as the route's body reads back, so floats compare as sent.
    fn sent<T: serde::Serialize>(table: &T) -> Value {
        serde_json::from_str(&serde_json::to_string(table).expect("serializes")).expect("parses")
    }

    fn rows_of(body: &Value, token: bool) -> Vec<Value> {
        body["versions"]
            .as_array()
            .expect("versions is a list")
            .iter()
            .filter(|row| row["token"] == json!(token))
            .cloned()
            .collect()
    }

    #[tokio::test]
    async fn r8230000_both_scopes_send_token_rows_marked_and_leave_deck_tiers_unchanged() {
        let floor = count(CARD_STATS_MIN_SAMPLE);
        let current = current_patch();
        let records: Vec<Value> = (0..floor)
            .map(|i| {
                token_game(format!("r8230-{i}"), &current, i % 2 == 0, if i % 3 == 0 { "p2" } else { "p1" })
            })
            .collect();
        let mut totals = StatsTotals::default();
        for record in &records {
            let game: GameRecord = from(record.clone());
            totals.fold(&game, false);
        }
        let app = test_app().await;
        insert_records(&app, records).await;

        let history = patch_history();
        let deck = deck_play_versions();
        let tokens = token_play_versions();
        assert!(
            tokens.iter().any(|play| play.card == TOKEN && play.live),
            "PREMISE: {TOKEN} has a live version"
        );
        for (path, deck, tokens) in [
            ("/api/stats/versions", deck.clone(), tokens.clone()),
            (
                "/api/stats/versions?scope=major",
                major_line_versions(&deck, &history),
                major_line_versions(&tokens, &history),
            ),
        ] {
            let (status, _, body) = get_public(&app, path).await;
            assert_eq!(status, 200, "{path}");
            let read = |tokens: &[PlayVersion]| {
                sent(&play_version_figures(
                    &totals,
                    &PlayVersionQuery {
                        versions: &deck,
                        tokens,
                        history: &history,
                        live_pilot: PilotFilter::Unified,
                        mode: ModeFilter::All,
                        min_sample: CARD_STATS_MIN_SAMPLE,
                    },
                ))
            };
            let with = read(&tokens);
            let without = read(&[]);
            // The deck rows, field and Decisiveness as without the tokens.
            assert_eq!(
                rows_of(&body, false),
                without["versions"].as_array().expect("a list").clone(),
                "{path}"
            );
            assert_eq!(body["field"], without["field"], "{path}");
            assert_eq!(body["decisiveness"], without["decisiveness"], "{path}");
            let deck_rows = rows_of(&body, false);
            let live =
                deck_rows.iter().rfind(|row| row["card"] == json!("core-001")).expect("core-001's live row");
            assert_eq!(live["games"], json!(floor), "{path}");
            assert!(live["tier"].is_string(), "{path}: {live}");
            assert_eq!(deck_rows.len(), deck.len(), "{path}");
            // The tokens' rows after them, marked, each a token's, read as the engine reads them.
            let token_rows = rows_of(&body, true);
            assert_eq!(token_rows.len(), tokens.len(), "{path}");
            assert_eq!(&body["versions"].as_array().expect("a list")[deck.len()..], &token_rows[..]);
            assert_eq!(body["versions"], with["versions"], "{path}");
            assert_eq!(body["createdDecisiveness"], with["createdDecisiveness"], "{path}");
            for row in &token_rows {
                let card = row["card"].as_str().expect("a card id");
                assert!(jackioh_cards::card_def(card).token, "{path}: {card}");
            }
            let rush: Vec<&Value> = token_rows.iter().filter(|row| row["card"] == json!(TOKEN)).collect();
            let rush = rush.last().expect("the token's live row");
            assert_eq!(rush["last"], json!(current), "{path}");
            assert_eq!(rush["games"], json!(floor), "{path}");
            assert!(rush["tier"].is_string(), "{path}: {rush}");
            assert!(rush["playRate"].is_number(), "{path}: {rush}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r8230000_the_kept_answers_hold_the_token_rows() {
        let current = current_patch();
        let app = test_app().await;
        insert_records(&app, vec![token_game("r8230-kept".to_string(), &current, true, "p1")]).await;
        for (path, key) in [
            ("/api/stats/versions?mode=all", "versions?mode=all&scope=all"),
            ("/api/stats/versions?mode=all&scope=major", "versions?mode=all&scope=major"),
        ] {
            let (status, _, body) = get_public(&app, path).await;
            assert_eq!(status, 200, "{path}");
            let kept = kept_answer(&app, key).await.expect("the answer is kept");
            let kept: Value = serde_json::from_slice(&kept.body).expect("a JSON body");
            assert_eq!(kept, body, "{key}");
            assert!(kept["createdDecisiveness"].is_number(), "{key}");
            let rush: Vec<&Value> = kept["versions"]
                .as_array()
                .expect("a list")
                .iter()
                .filter(|row| row["card"] == json!(TOKEN))
                .collect();
            let rush = rush.last().expect("the token's live row");
            assert_eq!((&rush["token"], &rush["games"]), (&json!(true), &json!(1)), "{key}");
        }
    }

    /// The token's play version spanning `version`.
    fn spanning(version: &str) -> PlayVersion {
        token_play_versions()
            .into_iter()
            .find(|play| play.card == TOKEN && play.versions.iter().any(|shipped| shipped == version))
            .expect("the token's play version over the version")
    }

    // The snapshot's folds and the roll-up file a token's totals by its play versions, as a deck card's: one
    // before the build's windows keeps its games, rolled up or not.
    #[tokio::test(start_paused = true)]
    async fn r8230000_a_token_version_before_the_build_windows_keeps_its_totals_through_the_fold_and_the_roll_up()
     {
        let current = current_patch();
        let versions = load_patch_versions().await;
        let past = versions.iter().rev().find(|version| **version != current).expect("a past patch").clone();
        let mut records: Vec<Value> = (0..3)
            .map(|i| token_game(format!("r8230-now-{i}"), &current, i == 0, "p1"))
            .chain((0..2).map(|i| token_game(format!("r8230-past-{i}"), &past, false, "p2")))
            .collect();
        let oldest = versions[..2].to_vec();
        for (at, version) in oldest.iter().enumerate() {
            records
                .extend((0..2).map(|i| token_game(format!("r8230-oldest-{at}-{i}"), version, i == 0, "p1")));
        }
        let old = spanning(&oldest[0]);
        let made = records
            .iter()
            .filter(|record| old.versions.iter().any(|version| record["patch"] == json!(version)))
            .count();
        assert!(made >= 2, "PREMISE: {} spans the oldest games", old.id);
        assert!(!old.versions.contains(&current), "PREMISE: {} ends before the build", old.id);

        let app = test_app().await;
        insert_records(&app, records.clone()).await;
        let reference = test_app().await;
        insert_records(&reference, records).await;
        let rolled = roll_up_totals(&app).await.expect("a roll-up");
        assert!(rolled.versions >= 2, "{rolled:?}");
        assert_eq!(roll_up_totals(&app).await.expect("a second roll-up"), RolledUp::default());

        let path = "/api/stats/versions";
        let (status, _, theirs) = get_public(&reference, path).await;
        assert_eq!(status, 200);
        let (status, _, ours) = get_public(&app, path).await;
        assert_eq!(status, 200);
        assert_eq!(ours, theirs);
        let row = find(&ours["versions"], "id", &json!(old.id)).expect("the old token row");
        assert_eq!((&row["token"], &row["games"]), (&json!(true), &json!(made)), "{row}");
    }
}

/// SPEC §11 R8150003: a server reading the development games from a site's files (`DEV_TOTALS_URL`) answers
/// every public statistics route as one whose database holds them.
mod r8150003_development_files {
    use super::*;
    use crate::support::deps::{TestAppOptions, test_app_with};
    use jackioh_server::api::catalog::load_patch_versions;
    use jackioh_server::cli::import_dev_records::batch_named;
    use jackioh_server::cli::stats_files::fold_file;

    const DECKS: [[&str; 2]; 3] =
        [["core-001", "core-002"], ["core-003", "core-004"], ["core-001", "core-005"]];

    fn games_on(patch: Option<&str>) -> (Vec<Value>, Vec<Value>) {
        let live = (0..30)
            .map(|i| {
                make_game_record(
                    &format!("live-{i}"),
                    RecordOptions {
                        source: Some("live"),
                        patch: patch.map(str::to_string),
                        p1_deck: Some(DECKS[i % 3].to_vec()),
                        winner: Some(if i % 2 == 0 { "p1" } else { "p2" }),
                        ..RecordOptions::default()
                    },
                )
            })
            .collect();
        let dev = (0..60)
            .map(|i| {
                make_game_record(
                    &format!("g{i}"),
                    RecordOptions {
                        source: Some("dev"),
                        patch: patch.map(str::to_string),
                        mode: Some(if i % 2 == 0 { "bo1" } else { "random" }),
                        p1_deck: Some(DECKS[(i + 1) % 3].to_vec()),
                        winner: Some(if i % 3 == 0 { "p2" } else { "p1" }),
                        ..RecordOptions::default()
                    },
                )
            })
            .collect();
        (live, dev)
    }

    #[tokio::test]
    async fn r8150003_the_stats_routes_answer_alike_from_the_files_and_the_database() {
        let (live, dev) = games_on(None);
        let whole = test_app().await;
        insert_records(&whole, live.iter().chain(&dev).cloned().collect()).await;
        let dir = std::env::temp_dir().join(format!("jackioh-r8150003-{}", uuid::Uuid::new_v4()));
        let text = (dev.iter())
            .map(|record| jackioh_cards::versions::game_record_line(&from(record.clone())))
            .collect::<Vec<_>>()
            .join("\n");
        fold_file(&dir, &text, batch_named("gather-day:r8150003"), false, &[]).expect("the files fold");
        let split = test_app_with(TestAppOptions {
            env: vec![("DEV_TOTALS_URL".to_string(), dir.display().to_string())],
            ..TestAppOptions::default()
        })
        .await;
        insert_records(&split, live).await;
        for path in [
            "/api/stats/cards",
            "/api/stats/cards?source=all",
            "/api/stats/cards?source=dev",
            "/api/stats/cards?source=live",
            "/api/stats/cards?mode=all",
            "/api/stats/cards?mode=bo1",
            "/api/stats/cards/core-001",
            "/api/stats/cards/core-001?mode=random",
            "/api/stats/versions",
            "/api/stats/play-rates",
            "/api/stats/hall-of-fame",
        ] {
            let answer = refreshed(&split, path).await;
            assert_eq!(answer, refreshed(&whole, path).await, "{path}");
            if path == "/api/stats/cards?source=dev" {
                assert!(!ids_of(&answer).is_empty(), "the files' games answer: {answer}");
            }
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    /// SPEC §11 R8340004: a live read of another patch opens none of the files' parts, and answers as the
    /// database holding every game; a development read still opens them.
    #[tokio::test]
    async fn r8340004_a_live_read_of_another_patch_opens_no_part_of_the_files() {
        let current = current_patch();
        let versions = load_patch_versions().await;
        let old = versions.iter().rev().find(|version| **version != current).expect("a past patch").clone();
        let (live, dev) = games_on(Some(&old));
        let whole = test_app().await;
        insert_records(&whole, live.iter().chain(&dev).cloned().collect()).await;
        let dir = std::env::temp_dir().join(format!("jackioh-r8340004-{}", uuid::Uuid::new_v4()));
        let text = (dev.iter())
            .map(|record| jackioh_cards::versions::game_record_line(&from(record.clone())))
            .collect::<Vec<_>>()
            .join("\n");
        fold_file(&dir, &text, batch_named("gather-day:r8340004"), false, &[]).expect("the files fold");
        let split = test_app_with(TestAppOptions {
            env: vec![("DEV_TOTALS_URL".to_string(), dir.display().to_string())],
            ..TestAppOptions::default()
        })
        .await;
        insert_records(&split, live).await;
        assert_eq!(refreshed(&split, "/api/stats/cards").await, refreshed(&whole, "/api/stats/cards").await);

        for entry in std::fs::read_dir(&dir).expect("the files") {
            let path = entry.expect("a file").path();
            if path.is_dir() {
                std::fs::remove_dir_all(&path).expect("a folder of parts");
            } else if path.file_name().is_some_and(|name| name.to_string_lossy().starts_with("rollups")) {
                std::fs::remove_file(&path).expect("a roll-up part");
            }
        }
        let path = format!("/api/stats/cards?source=live&patch={old}");
        let answer = refreshed(&split, &path).await;
        assert_eq!(answer, refreshed(&whole, &path).await, "{path}");
        assert!(!ids_of(&answer).is_empty(), "the live games answer: {answer}");
        let (status, _, _) = get_public(&split, &format!("/api/stats/cards?source=dev&patch={old}")).await;
        assert_ne!(status, 200, "PREMISE: a development read opens the parts");
        std::fs::remove_dir_all(&dir).ok();
    }
}

// Issue #8850: real games through the whole chain, the engine's events, the game record, the folded totals and
// `GET /api/stats/cards/:id`, each Outcomes row read back against the events themselves.
mod outcomes_end_to_end {
    use super::*;
    use indexmap::IndexMap;
    use jackioh_ai::random_action;
    use jackioh_engine::{
        Action, FoldArgs, GameEvent, Rng, begin_game, recorded_start, reduce, seat_to_act, summarize_game,
    };

    const GARY: &str = "core-004"; // Cry: flips six coins.
    const DOOM: &str = "stinkyscape-154"; // Rolls a d100 for 67; Embiggen.
    const ALEX: &str = "vainglorious-068"; // Rush, Crit 50.
    const LEAGUE: &str = "classicplus-019"; // Summons Mid Loser and triggers its Cry's coin.
    const MID_LOSER: &str = "classicplus-019-3";
    const FLESH: &str = "stinkyscape-145"; // Gains a rolled amount of Armor.
    const PLAGUE: &str = "classic-070"; // Choose one of two.
    const CHAOS: &str = "core-095";

    /// The rest of a 25-card deck: Units that roll and choose nothing.
    const PLAIN: [&str; 24] = [
        "core-008",
        "core-011",
        "core-012",
        "core-015",
        "core-020",
        "core-025",
        "core-045",
        "core-066",
        "classic-041",
        "classic-073",
        "classic-086",
        "classicplus-006",
        "classicplus-051",
        "meditative-100",
        "stinkyscape-068",
        "stinkyscape-069",
        "stinkyscape-072",
        "stinkyscape-094",
        "traininggrounds-001",
        "traininggrounds-004",
        "traininggrounds-006",
        "traininggrounds-007",
        "traininggrounds-008",
        "traininggrounds-043",
    ];
    const GAMES: usize = 8;
    const STEPS_MAX: usize = 4000;

    /// What `card`'s events said over every game: each row's key and how often it came up.
    type Counted = IndexMap<String, i64>;

    fn count(into: &mut Counted, key: String) {
        *into.entry(key).or_default() += 1;
    }

    fn note(counted: &mut Counted, card: &str, events: &[GameEvent]) {
        for event in events {
            match event {
                GameEvent::Rolled { def_id, rolls, hit: Some(hit), .. } if def_id == card => {
                    let landed = rolls.iter().any(|roll| hit.holds(roll.kept_face()));
                    count(counted, format!("{card}:{}", if landed { "hit" } else { "miss" }));
                }
                GameEvent::Rolled { def_id, rolls, .. } if def_id == card => {
                    let heads = rolls.iter().filter(|roll| roll.heads()).count();
                    count(counted, format!("{card}:{heads}/{}", rolls.len()));
                }
                GameEvent::CritRolled { def_id, crit, .. } if def_id == card => {
                    count(counted, format!("{card}:{}", if *crit { "crit" } else { "miss" }));
                }
                GameEvent::OutcomeRolled { def_id, landed, .. } if def_id == card => {
                    count(counted, format!("{card}:{landed}"));
                }
                GameEvent::ChaosRolled { def_id, indices: Some(places), .. } if def_id == card => {
                    for place in places {
                        count(counted, format!("{card}:{place}"));
                    }
                }
                _ => {}
            }
        }
    }

    /// `GAMES` random games of `deck_card` among `PLAIN` on both seats: the records, and what `rolls_card`
    /// rolled.
    fn games(deck_card: &str, rolls_card: &str) -> (Vec<Value>, Counted) {
        jackioh_cards::register_all();
        let deck: Vec<String> = PLAIN.iter().chain(&[deck_card]).map(|id| id.to_string()).collect();
        let mut counted = Counted::new();
        let records = (0..GAMES)
            .map(|game| {
                let mut args = FoldArgs {
                    seed: format!("outcomes-{deck_card}-{game}"),
                    decks: (deck.clone(), deck.clone()),
                    ..FoldArgs::default()
                };
                let mut policy = Rng::new(&format!("policy-{}", args.seed), 0);
                let begun = begin_game(&recorded_start(&args));
                note(&mut counted, rolls_card, &begun.events);
                let mut state = begun.state;
                while state.result.is_none() {
                    assert!(args.log.len() < STEPS_MAX, "{} did not finish", args.seed);
                    let player = seat_to_act(&state).unwrap_or(state.active);
                    let body = random_action(&state, player, &mut policy).expect("a legal action");
                    let action = Action::new(body, player, format!("a{}", args.log.len()));
                    let done = reduce(&state, &action);
                    assert_eq!(done.error, None, "{}", args.seed);
                    note(&mut counted, rolls_card, &done.events);
                    args.log.push(action);
                    state = done.state;
                }
                let summary = summarize_game(&args).expect("a finished game");
                let mut record = make_game_record(
                    &format!("e2e-{deck_card}-{game}"),
                    RecordOptions { source: Some("live"), ..RecordOptions::default() },
                );
                record["game"] = serde_json::to_value(summary).expect("a summary serializes");
                record
            })
            .collect();
        (records, counted)
    }

    async fn drill(app: &Arc<App>, card: &str) -> Value {
        let (status, _, drill) = get_public(app, &format!("/api/stats/cards/{card}?mode=bo1")).await;
        assert_eq!(status, 200, "{card}");
        drill
    }

    fn rows<'a>(drill: &'a Value, kind: &str) -> &'a [Value] {
        drill["rolled"]
            .as_array()
            .and_then(|groups| groups.iter().find(|group| group["kind"] == json!(kind)))
            .and_then(|group| group["rows"].as_array())
            .unwrap_or_else(|| panic!("no {kind} rows: {}", drill["rolled"]))
    }

    /// Every roll the events told is in the rows at its share, and the rows expect what the odds say.
    fn assert_rows(drill: &Value, kind: &str, counted: &Counted) {
        let rolls: i64 = counted.values().sum();
        assert!(rolls > 0, "{kind}: the games rolled nothing");
        let rows = rows(drill, kind);
        for (key, times) in counted {
            let row = rows
                .iter()
                .find(|row| row["key"] == json!(key))
                .unwrap_or_else(|| panic!("no {key} row: {rows:?}"));
            let share = *times as f64 / rolls as f64;
            assert!((row["share"].as_f64().expect("a share") - share).abs() < 1e-3, "{key} {share}: {row}");
            assert!(row["games"].as_i64().is_some_and(|games| games > 0), "{row}");
        }
        for field in ["share", "expected"] {
            let sum: f64 = rows.iter().filter_map(|row| row[field].as_f64()).sum();
            assert!((sum - 1.0).abs() < 1e-2, "{kind} {field} sums to {sum}: {rows:?}");
        }
    }

    #[tokio::test]
    async fn r8850000_r8850001_every_kind_of_outcome_reads_back_as_the_games_rolled_it() {
        for (deck_card, card, kind, expected) in [
            (GARY, GARY, "coin", Some(("core-004:3/6", 20.0 / 64.0))),
            (DOOM, DOOM, "die", None),
            (ALEX, ALEX, "crit", None),
            // R8856000: a range its own script rolls.
            (FLESH, FLESH, "chance", None),
            // Mid Loser is never played: League of Losers summons it (R8850001).
            (LEAGUE, MID_LOSER, "coin", Some(("classicplus-019-3:1/1", 0.5))),
        ] {
            let app = test_app().await;
            let (records, counted) = games(deck_card, card);
            insert_records(&app, records).await;
            let drill = drill(&app, card).await;
            assert_rows(&drill, kind, &counted);
            if let Some((key, share)) = expected {
                let row = rows(&drill, kind)
                    .iter()
                    .find(|row| row["key"] == json!(key))
                    .unwrap_or_else(|| panic!("{key}"));
                assert!((row["expected"].as_f64().expect("a share") - share).abs() < 1e-3, "{row}");
            }
            assert_eq!(drill["rollsOutcomes"], json!(true), "{card}");
        }
    }

    #[tokio::test]
    async fn r8850001_a_call_to_chaos_reads_back_its_own_entries_each_at_one_in_ten() {
        let app = test_app().await;
        let (records, counted) = games(CHAOS, CHAOS);
        insert_records(&app, records).await;
        let drill = drill(&app, CHAOS).await;
        let table = jackioh_engine::subsystems::chaos_table_of(CHAOS).expect("its table");
        let own: Vec<&Value> =
            rows(&drill, "effect").iter().filter(|row| row["relevant"] == json!(true)).collect();
        assert!(!own.is_empty() && own.len() <= table.len());
        for row in &own {
            let key = row["key"].as_str().expect("a key");
            assert!(counted.contains_key(key), "{key} never rolled");
            let place: usize = key.trim_start_matches("core-095:").parse().expect("a place");
            assert_eq!(row["label"], json!(table[place].label), "{key}");
            assert!(row["group"].is_string(), "{row}");
        }
        assert!(drill["rolled"].as_array().is_some_and(|groups| groups.len() == 1), "effects alone");
    }

    #[tokio::test]
    async fn a_choose_one_reads_back_its_options_and_no_share_passes_a_whole() {
        let app = test_app().await;
        let (records, _) = games(PLAGUE, PLAGUE);
        insert_records(&app, records).await;
        let drill = drill(&app, PLAGUE).await;
        let groups = drill["variants"].as_array().expect("variants");
        assert_eq!(groups.len(), 1, "{groups:?}");
        assert_eq!(groups[0]["kind"], json!("mode"));
        let options = groups[0]["rows"].as_array().expect("rows");
        assert_eq!(options.len(), 2, "{options:?}");
        for option in options {
            assert!(option["share"].as_f64().is_some_and(|share| share > 0.0 && share <= 1.0), "{option}");
        }
        assert_eq!(drill["rolled"], json!([]));
        assert_eq!(drill["rollsOutcomes"], json!(false));
    }
}
