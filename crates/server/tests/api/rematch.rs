//! Rematch offers after finished non-series matches (SPEC §9.5, R672).
//! Rulings: R672 (double-or-nothing Glicko delta), R1372/R924000 (All Random lean),
//! R1638000 (stale catalog rejects rematch with 409), R2685000 (an offer is taken only within
//! `REMATCH_OFFER_TTL_MS` of the match's end).

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};

use jackioh_engine::{ActionBody, PerPlayer, PlayerId, newest_shipped_set};
use jackioh_server::actor::engine::deal_random_deck;
use jackioh_server::actor::ws_server::Socket;
use jackioh_server::api::ranked::rate_ranked_game;
use jackioh_server::api::rematch::{STAKE_DOUBLE, STAKE_NORMAL, rematch_offer_count, sweep_rematch_offers};
use jackioh_server::api::results::record_result;
use jackioh_server::app::{App, now_ms};
use jackioh_server::config::REMATCH_OFFER_TTL_MS;
use jackioh_server::db::fake::{CallOutcome, FakeTables};
use jackioh_server::db::store::{DailyGameRow, MatchSeat, QueueMode, StartMatchInput, StoreError};
use jackioh_shared::host::daily::{DailyBoard, DailyClock};

use crate::support::deps::{add_user, call, test_app};
use crate::support::store::{fake_lock, from, q, to_json};

/// `{ status, body }` of one request.
async fn request(app: &Arc<App>, method: &str, path: &str, token: &str, body: Option<Value>) -> (u16, Value) {
    let (status, _headers, body) = call(app, method, path, Some(token), body.unwrap_or(Value::Null)).await;
    (status, body)
}

/// Lets the actors run what the last step queued for them.
async fn settle() {
    for _ in 0..50 {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
}

/// This test's own profiles A and B and its finished match's id.
fn names(tag: &str) -> (String, String, String) {
    (format!("{tag}-a"), format!("{tag}-b"), format!("{tag}-finished"))
}

/// An active profile with a token that verifies as it (`queue.rs`'s fixture).
async fn active_profile(app: &App, id: &str, rating: f64) -> String {
    let user_id = format!("user-{id}");
    fake_lock(app)
        .await
        .seed_profile(json!({ "id": id, "userId": user_id, "status": "active", "rating": rating }));
    add_user(app, &user_id, &format!("{id}@example.test"), true)
}

/// Two legal decks of real cards, so the real registry can start a rematch on them.
fn real_decks() -> (Vec<String>, Vec<String>) {
    jackioh_cards::register_all();
    let size = usize::try_from(jackioh_engine::config::DECK_SIZE).expect("a deck size");
    let pool: Vec<String> = jackioh_cards::CATALOG
        .values()
        .filter(|def| !def.token)
        .map(|def| def.id.clone())
        .collect();
    (pool[..size].to_vec(), pool[size..size * 2].to_vec())
}

fn clocks(now: i64) -> Value {
    json!({
        "turnDeadline": null,
        "promptDeadline": null,
        "graceDeadline": { "p1": null, "p2": null },
        "ceilingAt": now + 3_600_000,
    })
}

/// A finished Best-of-1 match between the two profiles, ranked unless `extra` says otherwise.
async fn finished_match(app: &App, id: &str, p1: &str, p2: &str, extra: Value) -> Value {
    let now = now_ms();
    let (one, two) = real_decks();
    let mut row = json!({
        "id": id,
        "seed": format!("seed-{id}"),
        "players": [p1, p2],
        "decks": [one, two],
        "catalogVersion": app.catalog.version,
        "ranked": true,
        "status": "finished",
        "createdAt": now,
        "finishedAt": now,
        "clocks": clocks(now),
        "portraits": ["vanilla", "vanilla"],
    });
    if let (Some(fields), Some(extra)) = (row.as_object_mut(), extra.as_object()) {
        for (key, value) in extra {
            fields.insert(key.clone(), value.clone());
        }
    }
    q!(app, matches_create(&from(row.clone())));
    row
}

/// Queue tickets the finished match paired, so `matches_mode_of` reads its mode.
async fn paired_tickets(app: &App, match_id: &str, profiles: [&str; 2], mode: &str) {
    let now = now_ms();
    for profile_id in profiles {
        q!(
            app,
            tickets_insert(&from(json!({
                "id": format!("ticket-{match_id}-{profile_id}"),
                "profileId": profile_id,
                "rating": 1000,
                "mode": mode,
                "deck": [],
                "portrait": null,
                "trio": null,
                "catalogVersion": app.catalog.version,
                "enqueuedAt": now,
                "status": "matched",
                "matchId": match_id,
            })))
        );
    }
}

async fn offer(app: &Arc<App>, token: &str, match_id: &str, stakes: impl Serialize) -> (u16, Value) {
    request(
        app,
        "POST",
        &format!("/api/matches/{match_id}/rematch"),
        token,
        Some(json!({ "stakes": stakes })),
    )
    .await
}

/// R1372: a normal offer that asks, or does not ask, for "More cards from the newest set".
async fn lean_offer(app: &Arc<App>, token: &str, match_id: &str, lean_newest: bool) -> (u16, Value) {
    request(
        app,
        "POST",
        &format!("/api/matches/{match_id}/rematch"),
        token,
        Some(json!({ "stakes": STAKE_NORMAL, "leanNewest": lean_newest })),
    )
    .await
}

/// R924000: a normal offer whose "More cards from" picks `lean` (`"newest"` or a set's name).
async fn pick_offer(app: &Arc<App>, token: &str, match_id: &str, lean: &str) -> (u16, Value) {
    request(
        app,
        "POST",
        &format!("/api/matches/{match_id}/rematch"),
        token,
        Some(json!({ "stakes": STAKE_NORMAL, "leanSet": lean })),
    )
    .await
}

async fn status(app: &Arc<App>, token: &str, match_id: &str) -> (u16, Value) {
    request(
        app,
        "GET",
        &format!("/api/matches/{match_id}/rematch"),
        token,
        None,
    )
    .await
}

async fn in_match_of(app: &App, profile_id: &str) -> Value {
    let profile = q!(app, profiles_get_by_id(profile_id)).map(|profile| to_json(&profile));
    profile
        .map(|profile| profile["inMatchId"].clone())
        .unwrap_or(Value::Null)
}

async fn live_ids(app: &App) -> Vec<Value> {
    q!(app, matches_live())
        .iter()
        .map(|row| to_json(row)["id"].clone())
        .collect()
}

async fn match_row(app: &App, match_id: &str) -> Value {
    q!(app, matches_get(match_id))
        .map(|row| to_json(&row))
        .unwrap_or(Value::Null)
}

/// A live match on the real registry, A as p1 and B as p2.
async fn start_live(app: &Arc<App>, match_id: &str, a: &str, b: &str) {
    let (one, two) = real_decks();
    app.matches
        .start(
            app,
            StartMatchInput {
                match_id: match_id.to_string(),
                seed: format!("seed-{match_id}"),
                catalog_version: app.catalog.version.clone(),
                ranked: false,
                seats: (
                    MatchSeat {
                        profile_id: a.to_string(),
                        player: PlayerId::P1,
                        deck: one,
                        portrait: None,
                        deck_slots: None,
                    },
                    MatchSeat {
                        profile_id: b.to_string(),
                        player: PlayerId::P2,
                        deck: two,
                        portrait: None,
                        deck_slots: None,
                    },
                ),
                mode: None,
                stake: None,
                win_rates: None,
            },
        )
        .await
        .expect("the match starts");
}

// R672 — the rating move

mod r672_double_or_nothing {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r672_doubles_each_sides_rating_movement_with_deviation_and_volatility_from_the_single_update() {
        let app = test_app().await;
        let (a, b, _) = names("rate-unit");
        let (c, d) = ("rate-unit-c".to_string(), "rate-unit-d".to_string());
        {
            let mut data = fake_lock(&app).await;
            for profile_id in [&a, &b, &c, &d] {
                data.seed_profile(json!({ "id": profile_id }));
            }
        }
        let sides = |x: &str, y: &str| json!([{ "kind": "player", "profileId": x }, { "kind": "player", "profileId": y }]);
        let single = {
            let mut tx = app.db.begin(None).await.expect("begin");
            let rated = rate_ranked_game(
                &mut tx,
                &app,
                &from(json!({
                    "id": "rate-unit-single",
                    "kind": "match",
                    "catalogVersion": app.catalog.version,
                    "sides": sides(&a, &b),
                    "winnerSide": 0,
                    "reason": "hero-death",
                    "at": now_ms(),
                })),
            )
            .await
            .expect("rates");
            tx.commit().await.expect("commit");
            to_json(&rated)
        };
        let doubled = {
            let mut tx = app.db.begin(None).await.expect("begin");
            let rated = rate_ranked_game(
                &mut tx,
                &app,
                &from(json!({
                    "id": "rate-unit-doubled",
                    "kind": "match",
                    "catalogVersion": app.catalog.version,
                    "sides": sides(&c, &d),
                    "winnerSide": 0,
                    "reason": "hero-death",
                    "at": now_ms(),
                    "stake": STAKE_DOUBLE,
                })),
            )
            .await
            .expect("rates");
            tx.commit().await.expect("commit");
            to_json(&rated)
        };

        for side in [0usize, 1] {
            let rating =
                |row: &Value, when: &str| row["sides"][side][when]["rating"].as_f64().expect("a rating");
            let before = rating(&single, "before");
            let single_delta = rating(&single, "after") - before;
            // The same starting ratings, so the single update's delta is the doubled game's unit.
            assert_eq!(before, rating(&doubled, "before"));
            assert!(((rating(&doubled, "after") - before) - 2.0 * single_delta).abs() < 1e-10);
            // Confidence is not doubled: the same update's deviation and volatility.
            assert_eq!(
                doubled["sides"][side]["after"]["deviation"],
                single["sides"][side]["after"]["deviation"]
            );
            assert_eq!(
                doubled["sides"][side]["after"]["volatility"],
                single["sides"][side]["after"]["volatility"]
            );
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r672_a_finished_double_or_nothing_rematch_moves_each_sides_rating_twice_as_far() {
        let app = test_app().await;
        let (a, b, _) = names("rate-game");
        let (c, d) = ("rate-game-c".to_string(), "rate-game-d".to_string());
        for (pair, id, stake) in [
            ([&a, &b], "rate-game-double", STAKE_DOUBLE),
            ([&c, &d], "rate-game-single", STAKE_NORMAL),
        ] {
            let [p1, p2] = pair;
            {
                let mut data = fake_lock(&app).await;
                data.seed_profile(json!({ "id": p1 }));
                data.seed_profile(json!({ "id": p2 }));
            }
            let extra = if stake == STAKE_DOUBLE {
                json!({ "stake": stake })
            } else {
                json!({})
            };
            finished_match(&app, id, p1, p2, extra).await;
            record_result(
                &app,
                from(json!({
                    "matchId": id,
                    "seats": [
                        { "profileId": p1, "player": "p1", "deck": [] },
                        { "profileId": p2, "player": "p2", "deck": [] },
                    ],
                    "outcome": { "winner": "p1", "reason": "hero-death" },
                    "turns": 9,
                    "at": now_ms(),
                })),
            )
            .await
            .expect("the result is written");
        }
        let ids = vec![a.clone(), b.clone(), c.clone(), d.clone()];
        let profiles = to_json(&q!(app, profiles_get_many(&ids)));
        let rating_of = |id: &str| {
            profiles
                .as_array()
                .and_then(|rows| rows.iter().find(|row| row["id"] == id))
                .and_then(|row| row["rating"].as_f64())
                .expect("premise: all four profiles exist")
        };
        // Both pairs started at the same rating, so the doubled game's movement is twice the single's.
        assert!(((rating_of(&a) - 1000.0) - 2.0 * (rating_of(&c) - 1000.0)).abs() < 1e-8);
        assert!(((1000.0 - rating_of(&b)) - 2.0 * (1000.0 - rating_of(&d))).abs() < 1e-8);
    }

    #[tokio::test(start_paused = true)]
    async fn r672_a_double_from_an_unranked_match_is_refused() {
        let app = test_app().await;
        let (a, b, finished) = names("double-unranked");
        let token_a = active_profile(&app, &a, 1000.0).await;
        active_profile(&app, &b, 1000.0).await;
        finished_match(&app, &finished, &a, &b, json!({ "ranked": false })).await;

        let (code, body) = offer(&app, &token_a, &finished, STAKE_DOUBLE).await;
        assert_eq!(code, 422);
        assert_eq!(body["error"]["code"], "double_requires_ranked");
        let (_, seen) = status(&app, &token_a, &finished).await;
        assert_eq!(seen["youOffered"], Value::Null);
    }
}

// Offers and creation

mod rematch_offers {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn upserts_one_seats_offer_and_reports_both_seats_offers_back() {
        let app = test_app().await;
        let (a, b, finished) = names("upserts");
        let token_a = active_profile(&app, &a, 1000.0).await;
        let token_b = active_profile(&app, &b, 1000.0).await;
        finished_match(&app, &finished, &a, &b, json!({})).await;

        assert_eq!(
            offer(&app, &token_a, &finished, STAKE_NORMAL).await.1["matchId"],
            Value::Null
        );

        let (_, seen_by_a) = status(&app, &token_a, &finished).await;
        assert_eq!(seen_by_a["youOffered"], json!(STAKE_NORMAL));
        assert_eq!(seen_by_a["opponentOffer"], Value::Null);
        assert_eq!(seen_by_a["matchId"], Value::Null);
        let (_, seen_by_b) = status(&app, &token_b, &finished).await;
        assert_eq!(seen_by_b["youOffered"], Value::Null);
        assert_eq!(seen_by_b["opponentOffer"], json!(STAKE_NORMAL));
        assert_eq!(seen_by_b["matchId"], Value::Null);
    }

    #[tokio::test(start_paused = true)]
    async fn matching_offers_create_exactly_one_match_with_the_finished_decks_a_fresh_seed_and_swapped_seats()
    {
        let app = test_app().await;
        let (a, b, finished_id) = names("matching");
        let token_a = active_profile(&app, &a, 1000.0).await;
        let token_b = active_profile(&app, &b, 1000.0).await;
        let finished = finished_match(&app, &finished_id, &a, &b, json!({})).await;
        paired_tickets(&app, &finished_id, [&a, &b], "bo1").await;

        assert_eq!(
            offer(&app, &token_a, &finished_id, STAKE_NORMAL).await.1["matchId"],
            Value::Null
        );
        let (_, created) = offer(&app, &token_b, &finished_id, STAKE_NORMAL).await;
        let rematch_id = created["matchId"].as_str().expect("a match id").to_string();

        let rematch = match_row(&app, &rematch_id).await;
        // R1989000: the rematch swaps the seats — the previous P2 taking P1 with their deck.
        assert_eq!(rematch["players"], json!([b, a]));
        assert_eq!(
            rematch["decks"],
            json!([finished["decks"][1].clone(), finished["decks"][0].clone()])
        );
        assert_eq!(rematch["ranked"], true);
        assert_eq!(rematch["mode"], "bo1");
        assert_eq!(rematch["status"], "live");
        assert!(
            rematch.get("stake").is_none_or(Value::is_null),
            "stake: {}",
            rematch["stake"]
        );
        assert_ne!(rematch["seed"], finished["seed"]);
        assert_eq!(in_match_of(&app, &a).await, json!(rematch_id));
        assert_eq!(in_match_of(&app, &b).await, json!(rematch_id));
        // The registry started it, so a reconnecting socket finds a live actor's match row.
        assert!(app.matches.has(&rematch_id));

        let (_, again) = offer(&app, &token_a, &finished_id, STAKE_NORMAL).await;
        assert_eq!(again["matchId"], json!(rematch_id));
        assert_eq!(live_ids(&app).await, vec![json!(rematch_id)]);
        // A late poller still learns where to go.
        assert_eq!(
            status(&app, &token_a, &finished_id).await.1["matchId"],
            json!(rematch_id)
        );
    }

    #[tokio::test(start_paused = true)]
    async fn the_reaper_sweeps_an_offer_that_made_a_game_once_its_window_has_passed() {
        let app = test_app().await;
        let (a, b, finished) = names("swept-made");
        let token_a = active_profile(&app, &a, 1000.0).await;
        let token_b = active_profile(&app, &b, 1000.0).await;
        finished_match(&app, &finished, &a, &b, json!({})).await;
        paired_tickets(&app, &finished, [&a, &b], "bo1").await;
        offer(&app, &token_a, &finished, STAKE_NORMAL).await;
        let (_, created) = offer(&app, &token_b, &finished, STAKE_NORMAL).await;
        let rematch = created["matchId"].clone();
        assert_ne!(rematch, Value::Null);

        // Inside the window a poll finds the game, and the sweep leaves the entry.
        assert_eq!(sweep_rematch_offers(&app, now_ms()), 0);
        assert_eq!(rematch_offer_count(&app), 1);
        assert_eq!(status(&app, &token_a, &finished).await.1["matchId"], rematch);

        // Past it, with no actor holding the finished match, the entry goes.
        assert!(!app.matches.has(&finished));
        assert_eq!(sweep_rematch_offers(&app, now_ms() + REMATCH_OFFER_TTL_MS + 1), 1);
        assert_eq!(rematch_offer_count(&app), 0);

        // The game is still found: both seats are in it, and the poll no longer needs the entry.
        assert_eq!(status(&app, &token_a, &finished).await.1["matchId"], Value::Null);
        assert_eq!(in_match_of(&app, &a).await, rematch);
        assert_eq!(in_match_of(&app, &b).await, rematch);
    }

    #[tokio::test(start_paused = true)]
    async fn the_reaper_sweeps_an_unanswered_offer_nobody_looks_up_again() {
        let app = test_app().await;
        let (a, b, finished) = names("swept-unanswered");
        let token_a = active_profile(&app, &a, 1000.0).await;
        active_profile(&app, &b, 1000.0).await;
        finished_match(&app, &finished, &a, &b, json!({})).await;
        offer(&app, &token_a, &finished, STAKE_NORMAL).await;
        assert_eq!(rematch_offer_count(&app), 1);

        assert_eq!(sweep_rematch_offers(&app, now_ms()), 0);
        assert_eq!(rematch_offer_count(&app), 1);
        assert_eq!(sweep_rematch_offers(&app, now_ms() + REMATCH_OFFER_TTL_MS + 1), 1);
        assert_eq!(rematch_offer_count(&app), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn a_double_or_nothing_both_seats_want_is_ranked_with_stakes_on_its_row() {
        let app = test_app().await;
        let (a, b, finished) = names("double-wanted");
        let token_a = active_profile(&app, &a, 1000.0).await;
        let token_b = active_profile(&app, &b, 1000.0).await;
        finished_match(&app, &finished, &a, &b, json!({})).await;
        paired_tickets(&app, &finished, [&a, &b], "bo1").await;

        offer(&app, &token_a, &finished, STAKE_DOUBLE).await;
        let (_, created) = offer(&app, &token_b, &finished, STAKE_DOUBLE).await;
        let rematch = match_row(&app, created["matchId"].as_str().expect("a match id")).await;
        assert_eq!(rematch["ranked"], true);
        assert_eq!(rematch["stake"], json!(STAKE_DOUBLE));
        assert_eq!(rematch["mode"], "bo1");
    }

    #[tokio::test(start_paused = true)]
    async fn mismatched_stakes_create_nothing() {
        let app = test_app().await;
        let (a, b, finished) = names("mismatched");
        let token_a = active_profile(&app, &a, 1000.0).await;
        let token_b = active_profile(&app, &b, 1000.0).await;
        finished_match(&app, &finished, &a, &b, json!({})).await;

        assert_eq!(
            offer(&app, &token_a, &finished, STAKE_NORMAL).await.1["matchId"],
            Value::Null
        );
        assert_eq!(
            offer(&app, &token_b, &finished, STAKE_DOUBLE).await.1["matchId"],
            Value::Null
        );
        assert!(live_ids(&app).await.is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn an_all_random_rematch_deals_fresh_decks_from_the_new_seed() {
        let app = test_app().await;
        let (a, b, finished_id) = names("random-rematch");
        let token_a = active_profile(&app, &a, 1000.0).await;
        let token_b = active_profile(&app, &b, 1000.0).await;
        let finished = finished_match(&app, &finished_id, &a, &b, json!({})).await;
        paired_tickets(&app, &finished_id, [&a, &b], "random").await;

        offer(&app, &token_a, &finished_id, STAKE_NORMAL).await;
        let (_, created) = offer(&app, &token_b, &finished_id, STAKE_NORMAL).await;
        let rematch = match_row(
            &app,
            created["matchId"]
                .as_str()
                .expect("premise: the rematch was created"),
        )
        .await;
        assert_eq!(rematch["mode"], "random");
        // Fresh decks from the new seed (`queue.rs`'s suffix scheme), not the finished ones.
        let seed = rematch["seed"].as_str().expect("a seed").to_string();
        assert_eq!(
            rematch["decks"],
            json!([
                deal_random_deck(&format!("{seed}:p1-deck"), None),
                deal_random_deck(&format!("{seed}:p2-deck"), None)
            ])
        );
        assert_ne!(rematch["decks"], finished["decks"]);
    }

    #[tokio::test(start_paused = true)]
    async fn r1372_an_all_random_rematch_leans_the_deck_of_exactly_the_seat_whose_offer_asked() {
        let app = test_app().await;
        let (a, b, finished_id) = names("lean-rematch");
        let token_a = active_profile(&app, &a, 1000.0).await;
        let token_b = active_profile(&app, &b, 1000.0).await;
        finished_match(&app, &finished_id, &a, &b, json!({})).await;
        paired_tickets(&app, &finished_id, [&a, &b], "random").await;
        // R1372: the death screen learns the rematch's mode, to offer the lean beside All Random only.
        assert_eq!(status(&app, &token_a, &finished_id).await.1["mode"], "random");

        // A (p1) asks first and then changes their mind: the latest offer's lean stands. B (p2) asks.
        lean_offer(&app, &token_a, &finished_id, true).await;
        offer(&app, &token_a, &finished_id, STAKE_NORMAL).await;
        let (_, created) = lean_offer(&app, &token_b, &finished_id, true).await;
        let rematch = match_row(
            &app,
            created["matchId"]
                .as_str()
                .expect("premise: the rematch was created"),
        )
        .await;
        let seed = rematch["seed"].as_str().expect("a seed").to_string();
        // R1989000: the seats swap, so B's lean (newest) rides the new p1 and A's (none) the new p2.
        assert_eq!(
            rematch["decks"],
            json!([
                deal_random_deck(&format!("{seed}:p1-deck"), Some(newest_shipped_set())),
                deal_random_deck(&format!("{seed}:p2-deck"), None)
            ])
        );
    }

    #[tokio::test(start_paused = true)]
    async fn r924000_an_all_random_rematch_leans_each_seat_on_the_set_its_latest_offer_picked() {
        use jackioh_engine::SetName;
        let app = test_app().await;
        let (a, b, finished_id) = names("pick-rematch");
        let token_a = active_profile(&app, &a, 1000.0).await;
        let token_b = active_profile(&app, &b, 1000.0).await;
        finished_match(&app, &finished_id, &a, &b, json!({})).await;
        paired_tickets(&app, &finished_id, [&a, &b], "random").await;

        // A refuses a set that does not ship, then picks Core, then Classic: the latest stands.
        let (code, _) = pick_offer(&app, &token_a, &finished_id, "Boss").await;
        assert_eq!(code, 400);
        pick_offer(&app, &token_a, &finished_id, "Core").await;
        pick_offer(&app, &token_a, &finished_id, "Classic").await;
        let (_, created) = pick_offer(&app, &token_b, &finished_id, "Meditative").await;
        let rematch = match_row(
            &app,
            created["matchId"]
                .as_str()
                .expect("premise: the rematch was created"),
        )
        .await;
        let seed = rematch["seed"].as_str().expect("a seed").to_string();
        // R1989000: the seats swap, so B's Meditative rides the new p1 and A's Classic the new p2.
        assert_eq!(
            rematch["decks"],
            json!([
                deal_random_deck(&format!("{seed}:p1-deck"), Some(SetName::Meditative)),
                deal_random_deck(&format!("{seed}:p2-deck"), Some(SetName::Classic))
            ])
        );
    }

    #[tokio::test(start_paused = true)]
    async fn r1372_a_best_of_1_rematch_replays_its_decks_whatever_an_offer_asks() {
        let app = test_app().await;
        let (a, b, finished_id) = names("lean-bo1");
        let token_a = active_profile(&app, &a, 1000.0).await;
        let token_b = active_profile(&app, &b, 1000.0).await;
        let finished = finished_match(&app, &finished_id, &a, &b, json!({})).await;
        paired_tickets(&app, &finished_id, [&a, &b], "bo1").await;
        assert_eq!(status(&app, &token_a, &finished_id).await.1["mode"], "bo1");

        lean_offer(&app, &token_a, &finished_id, true).await;
        let (_, created) = lean_offer(&app, &token_b, &finished_id, true).await;
        let rematch = match_row(&app, created["matchId"].as_str().expect("the rematch")).await;
        // R1989000: the frozen decks travel with their profiles into the swapped seats.
        assert_eq!(
            rematch["decks"],
            json!([finished["decks"][1].clone(), finished["decks"][0].clone()])
        );
        // And a lean that is not a boolean is refused like a malformed stake.
        let (code, _) = request(
            &app,
            "POST",
            &format!("/api/matches/{finished_id}/rematch"),
            &token_a,
            Some(json!({ "stakes": STAKE_NORMAL, "leanNewest": "please" })),
        )
        .await;
        assert_eq!(code, 400);
    }

    /// `REMATCH_OFFER_TTL_MS` as a clock advance.
    fn ttl() -> Duration {
        Duration::from_millis(u64::try_from(REMATCH_OFFER_TTL_MS).expect("a ttl"))
    }

    #[tokio::test(start_paused = true)]
    async fn r2685000_an_offer_outside_the_matchs_window_records_nothing() {
        let app = test_app().await;
        let (a, b, finished) = names("r2685-late");
        let token_a = active_profile(&app, &a, 1000.0).await;
        let token_b = active_profile(&app, &b, 1000.0).await;
        finished_match(&app, &finished, &a, &b, json!({})).await;

        // A offered inside the window; one millisecond past it B's offer is the first the server
        // reads: it lapses silently, so no game is made and A's offer is gone, not B's to meet.
        offer(&app, &token_a, &finished, STAKE_NORMAL).await;
        assert_eq!(rematch_offer_count(&app), 1);
        tokio::time::advance(ttl() + Duration::from_millis(1)).await;
        let (code, answer) = offer(&app, &token_b, &finished, STAKE_NORMAL).await;
        assert_eq!((code, &answer["matchId"]), (200, &Value::Null));
        assert!(live_ids(&app).await.is_empty());
        assert_eq!(rematch_offer_count(&app), 0);
        let (_, seen_by_a) = status(&app, &token_a, &finished).await;
        assert_eq!(seen_by_a["youOffered"], Value::Null);
        assert_eq!(seen_by_a["opponentOffer"], Value::Null);
        assert_eq!(seen_by_a["matchId"], Value::Null);

        // A finished row with no end is outside every window, as for its socket (R1285000): it
        // takes no offer, even one sent at once, and keeps nothing.
        let (c, d, endless) = names("r2685-endless");
        let token_c = active_profile(&app, &c, 1000.0).await;
        active_profile(&app, &d, 1000.0).await;
        finished_match(&app, &endless, &c, &d, json!({ "finishedAt": null })).await;
        let (code, answer) = offer(&app, &token_c, &endless, STAKE_NORMAL).await;
        assert_eq!((code, &answer["matchId"]), (200, &Value::Null));
        assert_eq!(rematch_offer_count(&app), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn r2685000_mismatched_offers_cannot_extend_the_window_from_the_matchs_end() {
        let app = test_app().await;
        let (a, b, finished) = names("r2685-refresh");
        let token_a = active_profile(&app, &a, 1000.0).await;
        let token_b = active_profile(&app, &b, 1000.0).await;
        finished_match(&app, &finished, &a, &b, json!({})).await;
        paired_tickets(&app, &finished, [&a, &b], "bo1").await;
        let minutes = |count: u64| Duration::from_secs(60 * count);

        // Minute 1: A offers and leaves. Minute 9: B offers other stakes, which a shared clock
        // would count as a fresh offer. Minute 11: B asks A's stakes, past the ten minutes the
        // match's end gave A's offer.
        tokio::time::advance(minutes(1)).await;
        assert_eq!(
            offer(&app, &token_a, &finished, STAKE_NORMAL).await.1["matchId"],
            Value::Null
        );
        tokio::time::advance(minutes(8)).await;
        assert_eq!(
            offer(&app, &token_b, &finished, STAKE_DOUBLE).await.1["matchId"],
            Value::Null
        );
        tokio::time::advance(minutes(2)).await;
        let (code, answer) = offer(&app, &token_b, &finished, STAKE_NORMAL).await;
        assert_eq!((code, &answer["matchId"]), (200, &Value::Null));

        assert!(live_ids(&app).await.is_empty());
        assert_eq!(in_match_of(&app, &a).await, Value::Null);
        assert_eq!(in_match_of(&app, &b).await, Value::Null);
        assert_eq!(rematch_offer_count(&app), 0);
        let (_, seen_by_a) = status(&app, &token_a, &finished).await;
        assert_eq!(seen_by_a["youOffered"], Value::Null);
        assert_eq!(seen_by_a["opponentOffer"], Value::Null);
        assert_eq!(seen_by_a["matchId"], Value::Null);
    }

    #[tokio::test(start_paused = true)]
    async fn r2685000_a_late_offer_keeps_the_id_of_a_rematch_already_made() {
        let app = test_app().await;
        let (a, b, finished) = names("r2685-made");
        let token_a = active_profile(&app, &a, 1000.0).await;
        let token_b = active_profile(&app, &b, 1000.0).await;
        // The match ended `TTL - 1` ms ago: the equal offers below are the last the window takes.
        let ended = now_ms() - REMATCH_OFFER_TTL_MS + 1;
        finished_match(&app, &finished, &a, &b, json!({ "finishedAt": ended })).await;
        paired_tickets(&app, &finished, [&a, &b], "bo1").await;

        offer(&app, &token_a, &finished, STAKE_NORMAL).await;
        let (_, created) = offer(&app, &token_b, &finished, STAKE_NORMAL).await;
        let rematch = created["matchId"].clone();
        assert_ne!(rematch, Value::Null);
        let live = live_ids(&app).await;
        assert_eq!(live, vec![rematch.clone()]);

        // The window has closed: a retried offer and a poll still find the one game, and the late
        // offer neither makes a second nor changes the entry.
        tokio::time::advance(Duration::from_millis(2)).await;
        let (code, retried) = offer(&app, &token_a, &finished, STAKE_NORMAL).await;
        assert_eq!((code, &retried["matchId"]), (200, &rematch));
        let (_, other) = offer(&app, &token_b, &finished, STAKE_DOUBLE).await;
        assert_eq!(other["matchId"], rematch);
        let (_, seen_by_b) = status(&app, &token_b, &finished).await;
        assert_eq!(seen_by_b["matchId"], rematch);
        assert_eq!(seen_by_b["youOffered"], json!(STAKE_NORMAL));
        assert_eq!(live_ids(&app).await, live);
        assert_eq!(rematch_offer_count(&app), 1);
    }
}

// Creation guards: the flags point at the created row, and a seat in another
// game is never stolen (`profiles_current_match_id_fkey` on Postgres)

mod rematch_creation_guards {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn flags_the_seats_only_once_the_row_exists_which_the_foreign_key_demands() {
        let app = test_app().await;
        let (a, b, finished) = names("fk-order");
        let token_a = active_profile(&app, &a, 1000.0).await;
        let token_b = active_profile(&app, &b, 1000.0).await;
        finished_match(&app, &finished, &a, &b, json!({})).await;
        paired_tickets(&app, &finished, [&a, &b], "bo1").await;

        offer(&app, &token_a, &finished, STAKE_NORMAL).await;
        // Postgres refuses `current_match_id` pointing at no row; the fake does not, so the order
        // of the store's calls stands in for the foreign key: no flag before the row is written.
        let calls: Arc<StdMutex<Vec<String>>> = Arc::default();
        let seen = Arc::clone(&calls);
        fake_lock(&app).await.on_call = Some(Arc::new(move |method: &str| {
            seen.lock().expect("calls").push(method.to_string());
            Ok(())
        }));
        let (_, created) = offer(&app, &token_b, &finished, STAKE_NORMAL).await;
        fake_lock(&app).await.on_call = None;
        let created_id = created["matchId"].as_str().expect("a match id").to_string();

        let calls = calls.lock().expect("calls").clone();
        let created_at = calls.iter().position(|method| method == "matches.create");
        let flagged_at = calls.iter().position(|method| method == "profiles.setInMatch");
        assert!(created_at.is_some() && flagged_at.is_some(), "calls: {calls:?}");
        assert!(
            created_at < flagged_at,
            "a seat was flagged before its match row existed: {calls:?}"
        );
        assert_eq!(in_match_of(&app, &a).await, json!(created_id));
        assert_eq!(in_match_of(&app, &b).await, json!(created_id));
    }

    #[tokio::test(start_paused = true)]
    async fn refuses_with_409_when_a_seat_found_another_game_creating_nothing() {
        let app = test_app().await;
        let (a, b, finished) = names("seat-taken");
        let token_a = active_profile(&app, &a, 1000.0).await;
        let token_b = active_profile(&app, &b, 1000.0).await;
        finished_match(&app, &finished, &a, &b, json!({})).await;
        q!(app, profiles_set_in_match(&a, Some("match-elsewhere")));

        offer(&app, &token_a, &finished, STAKE_NORMAL).await;
        let (code, refused) = offer(&app, &token_b, &finished, STAKE_NORMAL).await;
        assert_eq!(code, 409);
        assert_eq!(refused["error"]["code"], "already_in_match");
        assert!(live_ids(&app).await.is_empty());
        // Neither seat moved: A stays where it is, B stays out.
        assert_eq!(in_match_of(&app, &a).await, json!("match-elsewhere"));
        assert_eq!(in_match_of(&app, &b).await, Value::Null);
    }

    #[tokio::test(start_paused = true)]
    async fn a_ranked_rematch_can_itself_spawn_a_double_while_an_unranked_rematch_stays_undoubled() {
        let app = test_app().await;
        let (a, b, finished) = names("chained");
        let token_a = active_profile(&app, &a, 1000.0).await;
        let token_b = active_profile(&app, &b, 1000.0).await;
        finished_match(&app, &finished, &a, &b, json!({})).await;
        paired_tickets(&app, &finished, [&a, &b], "bo1").await;

        offer(&app, &token_a, &finished, STAKE_NORMAL).await;
        let (_, first) = offer(&app, &token_b, &finished, STAKE_NORMAL).await;
        let chained = first["matchId"].as_str().expect("a match id").to_string();
        // The game ends, and the ending clears the flags (`results.rs`).
        q!(app, matches_finish(&chained, now_ms()));
        q!(app, profiles_set_in_match(&a, None));
        q!(app, profiles_set_in_match(&b, None));
        // R1523000: the ending written straight into the store, read as a restart would read it.
        jackioh_server::seats::hydrate(&app)
            .await
            .expect("the ledger reads the store");

        // The rematch is ranked exactly when the finished match was, so it can double (R672).
        offer(&app, &token_a, &chained, STAKE_DOUBLE).await;
        let (_, second) = offer(&app, &token_b, &chained, STAKE_DOUBLE).await;
        let second_id = second["matchId"].as_str().expect("a match id").to_string();
        let doubled = match_row(&app, &second_id).await;
        assert_eq!(doubled["ranked"], true);
        assert_eq!(doubled["stake"], json!(STAKE_DOUBLE));

        // An unranked rematch refuses the double like any unranked match.
        q!(app, profiles_set_in_match(&a, None));
        q!(app, profiles_set_in_match(&b, None));
        jackioh_server::seats::hydrate(&app)
            .await
            .expect("the ledger reads the store");
        let casual_id = "chained-casual";
        finished_match(&app, casual_id, &a, &b, json!({ "ranked": false })).await;
        offer(&app, &token_a, casual_id, STAKE_NORMAL).await;
        let (_, casual) = offer(&app, &token_b, casual_id, STAKE_NORMAL).await;
        let casual_rematch = casual["matchId"].as_str().expect("a match id").to_string();
        q!(app, matches_finish(&casual_rematch, now_ms()));
        q!(app, profiles_set_in_match(&a, None));
        q!(app, profiles_set_in_match(&b, None));
        offer(&app, &token_a, &casual_rematch, STAKE_DOUBLE).await;
        let (code, refused) = offer(&app, &token_b, &casual_rematch, STAKE_DOUBLE).await;
        assert_eq!(code, 422);
        assert_eq!(refused["error"]["code"], "double_requires_ranked");
    }
}

// Refusals

mod rematch_refusals {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_non_seat_gets_404_on_both_endpoints_like_for_a_missing_match() {
        let app = test_app().await;
        let (a, b, finished) = names("non-seat");
        let token_a = active_profile(&app, &a, 1000.0).await;
        active_profile(&app, &b, 1000.0).await;
        let token_c = active_profile(&app, "non-seat-c", 1000.0).await;
        finished_match(&app, &finished, &a, &b, json!({})).await;

        let (code, posted) = offer(&app, &token_c, &finished, STAKE_NORMAL).await;
        assert_eq!(code, 404);
        assert_eq!(posted["error"]["code"], "not_found");
        let (code, read) = status(&app, &token_c, &finished).await;
        assert_eq!(code, 404);
        assert_eq!(read["error"]["code"], "not_found");

        let (code, _) = offer(&app, &token_a, "no-such-match", STAKE_NORMAL).await;
        assert_eq!(code, 404);
    }

    #[tokio::test(start_paused = true)]
    async fn an_unfinished_match_gets_422() {
        let app = test_app().await;
        let (a, b, finished) = names("unfinished");
        let token_a = active_profile(&app, &a, 1000.0).await;
        active_profile(&app, &b, 1000.0).await;
        finished_match(
            &app,
            &finished,
            &a,
            &b,
            json!({ "status": "live", "finishedAt": null }),
        )
        .await;

        let (code, refused) = offer(&app, &token_a, &finished, STAKE_NORMAL).await;
        assert_eq!(code, 422);
        assert_eq!(refused["error"]["code"], "match_not_finished");
    }

    #[tokio::test(start_paused = true)]
    async fn a_series_game_is_refused_whatever_its_status() {
        let app = test_app().await;
        let (a, b, finished) = names("series-game");
        let token_a = active_profile(&app, &a, 1000.0).await;
        active_profile(&app, &b, 1000.0).await;
        finished_match(&app, &finished, &a, &b, json!({})).await;
        let trio = |name: &str| {
            json!({
                "name": name,
                "decks": [
                    { "name": "one", "cards": [] },
                    { "name": "two", "cards": [] },
                    { "name": "three", "cards": [] },
                ],
            })
        };
        let now = now_ms();
        q!(
            app,
            series_create(&from(json!({
                "id": "series-game-series",
                "sides": [
                    { "profileId": a, "trio": trio("a"), "wins": 0, "pick": null },
                    { "profileId": b, "trio": trio("b"), "wins": 0, "pick": null },
                ],
                "catalogVersion": app.catalog.version,
                "seedBase": "seed-base",
                "status": "playing",
                "games": [{ "gameNo": 1, "matchId": finished, "slots": [0, 0], "first": "p1", "winner": null, "reason": null }],
                "nextMatchId": finished,
                "pickDeadline": null,
                "winner": null,
                "endReason": null,
                "ratingBefore": null,
                "ratingAfter": null,
                "createdAt": now,
                "updatedAt": now,
                "endedAt": null,
                "version": 0,
            })))
        );

        let (code, refused) = offer(&app, &token_a, &finished, STAKE_NORMAL).await;
        assert_eq!(code, 422);
        assert_eq!(refused["error"]["code"], "series_game");

        // Reading the status is refused the same way, so the death screen never polls one into view.
        let (code, read) = status(&app, &token_a, &finished).await;
        assert_eq!(code, 422);
        assert_eq!(read["error"]["code"], "series_game");
    }

    #[tokio::test(start_paused = true)]
    async fn a_daily_matchs_status_is_409_daily() {
        let app = test_app().await;
        let (a, b, finished) = names("daily-status");
        let token_a = active_profile(&app, &a, 1000.0).await;
        active_profile(&app, &b, 1000.0).await;
        finished_match(&app, &finished, &a, &b, json!({})).await;
        let now = now_ms();
        q!(
            app,
            daily_games_create(&DailyGameRow {
                match_id: finished.clone(),
                players: (a.clone(), b.clone()),
                mode: QueueMode::Bo1,
                per_move_days: 3,
                clock: DailyClock::new(3),
                board: DailyBoard {
                    turn: 1,
                    life: PerPlayer::new(30, 30),
                    seats_swapped: false,
                    result: None,
                },
                next_deadline_at: None,
                seq: 0,
                created_at: now,
                ended_at: Some(now),
            })
        );
        let (code, body) = status(&app, &token_a, &finished).await;
        assert_eq!(code, 409, "{body}");
        assert_eq!(body["error"]["code"], "daily");
        assert_eq!(
            body["error"]["message"],
            "A daily game's rematch is a new daily challenge."
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_bad_stakes_value_is_a_400() {
        let app = test_app().await;
        let (a, b, finished) = names("bad-stakes");
        let token_a = active_profile(&app, &a, 1000.0).await;
        active_profile(&app, &b, 1000.0).await;
        finished_match(&app, &finished, &a, &b, json!({})).await;

        let (code, _) = offer(&app, &token_a, &finished, 3).await;
        assert_eq!(code, 400);
    }
}

// Presence

mod rematch_presence {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn reports_the_opponents_offer_only_while_their_socket_is_open_via_the_status() {
        let app = test_app().await;
        let (a, b, finished) = names("presence-status");
        let token_a = active_profile(&app, &a, 1000.0).await;
        let token_b = active_profile(&app, &b, 1000.0).await;

        // No live actor: nobody is here.
        let gone = format!("{finished}-no-actor");
        finished_match(&app, &gone, &a, &b, json!({})).await;
        assert_eq!(status(&app, &token_a, &gone).await.1["opponentHere"], false);

        // A live actor with both seats' sockets open, whose game is then over.
        start_live(&app, &finished, &a, &b).await;
        let (p1, _p1_frames) = Socket::channel();
        let (p2, _p2_frames) = Socket::channel();
        app.matches
            .attach(&app, &finished, &a, p1.clone())
            .await
            .expect("A attaches");
        app.matches
            .attach(&app, &finished, &b, p2.clone())
            .await
            .expect("B attaches");
        q!(app, matches_finish(&finished, now_ms()));
        settle().await;
        assert_eq!(status(&app, &token_a, &finished).await.1["opponentHere"], true);

        // Only the opponent's seat counts: mine open alone is still gone.
        p2.transport_closed();
        settle().await;
        assert_eq!(status(&app, &token_b, &finished).await.1["opponentHere"], true);
        assert_eq!(status(&app, &token_a, &finished).await.1["opponentHere"], false);
    }

    #[tokio::test(start_paused = true)]
    async fn the_registrys_presence_follows_the_live_actors_sockets_and_dies_with_it() {
        let app = test_app().await;
        let (a, b, _) = names("presence-registry");
        {
            let mut data = fake_lock(&app).await;
            data.seed_profile(json!({ "id": a }));
            data.seed_profile(json!({ "id": b }));
        }
        let match_id = "presence-registry-match";
        start_live(&app, match_id, &a, &b).await;

        // No sockets yet: neither seat is here.
        assert_eq!(
            app.matches.presence_of(match_id).map(|seats| to_json(&seats)),
            Some(json!({ "p1": false, "p2": false }))
        );
        // An id with no actor is nobody, not an empty room.
        assert!(app.matches.presence_of("no-such-match").is_none());

        let (p1, _p1_frames) = Socket::channel();
        let (p2, _p2_frames) = Socket::channel();
        app.matches
            .attach(&app, match_id, &a, p1.clone())
            .await
            .expect("A attaches");
        app.matches
            .attach(&app, match_id, &b, p2.clone())
            .await
            .expect("B attaches");
        settle().await;
        assert_eq!(
            app.matches.presence_of(match_id).map(|seats| to_json(&seats)),
            Some(json!({ "p1": true, "p2": true }))
        );

        // The opponent closes the tab: their seat reads as gone.
        p2.transport_closed();
        settle().await;
        assert_eq!(
            app.matches.presence_of(match_id).map(|seats| to_json(&seats)),
            Some(json!({ "p1": true, "p2": false }))
        );

        app.matches.stop(match_id).await;
        assert!(app.matches.presence_of(match_id).is_none());
    }

    /// Reaper drops finished actor once rematch window has passed and sockets closed.
    #[tokio::test(start_paused = true)]
    async fn the_status_reads_the_same_before_and_after_the_reaper_drops_the_finished_actor() {
        let app = test_app().await;
        let (a, b, finished) = names("presence-reaped");
        let token_a = active_profile(&app, &a, 1000.0).await;
        let token_b = active_profile(&app, &b, 1000.0).await;
        start_live(&app, &finished, &a, &b).await;
        let (p1, _p1_frames) = Socket::channel();
        let (p2, _p2_frames) = Socket::channel();
        app.matches
            .attach(&app, &finished, &a, p1.clone())
            .await
            .expect("A attaches");
        app.matches
            .attach(&app, &finished, &b, p2.clone())
            .await
            .expect("B attaches");
        settle().await;

        // The game ends through the actor, which records its result and so finishes the match's row.
        let actor = app
            .matches
            .actor_for(&app, &finished)
            .await
            .expect("the live actor");
        let reply = actor
            .submit(
                PlayerId::P1,
                "presence-reaped-concede".to_string(),
                ActionBody::Concede,
            )
            .await;
        assert_eq!(to_json(&reply)["type"], "ack");
        actor.idle().await;
        let window_end = actor.finished_at().expect("the concede finished the match") + REMATCH_OFFER_TTL_MS;
        drop(actor);
        assert_eq!(match_row(&app, &finished).await["status"], "finished");
        offer(&app, &token_a, &finished, STAKE_NORMAL).await;

        // Within the window, with both sockets open, nothing changes.
        assert!(app.matches.reap_finished(window_end).await.is_empty());
        assert_eq!(status(&app, &token_a, &finished).await.1["opponentHere"], true);

        // The sockets close, and the status already reads nobody here with A's offer standing.
        p1.transport_closed();
        p2.transport_closed();
        settle().await;
        let before = (
            status(&app, &token_a, &finished).await.1,
            status(&app, &token_b, &finished).await.1,
        );
        assert_eq!(before.0["opponentHere"], false);
        assert_eq!(before.1["opponentOffer"], json!(STAKE_NORMAL));

        // The reaper drops the actor, and the status is the one it already was.
        assert_eq!(
            app.matches.reap_finished(window_end + 1).await,
            vec![finished.clone()]
        );
        assert!(app.matches.presence_of(&finished).is_none());
        let after = (
            status(&app, &token_a, &finished).await.1,
            status(&app, &token_b, &finished).await.1,
        );
        assert_eq!(after, before);

        // The offers outlive the actor: B's matching offer still creates the rematch.
        let (_, created) = offer(&app, &token_b, &finished, STAKE_NORMAL).await;
        assert_ne!(created["matchId"], Value::Null);
    }

    /// The offers' sweep follows the actor's: an offer past its window stays while the finished match
    /// is held, and goes with the actor, which the reaper lets go past its window with both sockets
    /// still open, closing them (R3694000).
    #[tokio::test(start_paused = true)]
    async fn an_offer_outlives_its_window_while_the_finished_match_is_held() {
        let app = test_app().await;
        let (a, b, finished) = names("swept-held");
        let token_a = active_profile(&app, &a, 1000.0).await;
        active_profile(&app, &b, 1000.0).await;
        start_live(&app, &finished, &a, &b).await;
        let (p1, _p1_frames) = Socket::channel();
        let (p2, _p2_frames) = Socket::channel();
        app.matches
            .attach(&app, &finished, &a, p1.clone())
            .await
            .expect("A attaches");
        app.matches
            .attach(&app, &finished, &b, p2.clone())
            .await
            .expect("B attaches");
        settle().await;

        let actor = app
            .matches
            .actor_for(&app, &finished)
            .await
            .expect("the live actor");
        let reply = actor
            .submit(
                PlayerId::P1,
                "swept-held-concede".to_string(),
                ActionBody::Concede,
            )
            .await;
        assert_eq!(to_json(&reply)["type"], "ack");
        actor.idle().await;
        let window_end = actor.finished_at().expect("the concede finished the match") + REMATCH_OFFER_TTL_MS;
        drop(actor);
        offer(&app, &token_a, &finished, STAKE_NORMAL).await;
        let late = window_end + REMATCH_OFFER_TTL_MS;

        // While the actor is held, so is the offer past its window.
        assert_eq!(sweep_rematch_offers(&app, late), 0);
        assert_eq!(
            status(&app, &token_a, &finished).await.1["youOffered"],
            json!(STAKE_NORMAL)
        );

        // The reaper drops the actor, closing both sockets still open, and the offer goes with it.
        assert_eq!(app.matches.reap_finished(late).await, vec![finished.clone()]);
        assert!(!p1.is_open() && !p2.is_open());
        assert_eq!(sweep_rematch_offers(&app, late), 1);
        assert_eq!(rematch_offer_count(&app), 0);
    }
}

// R1442 — the offers among the finished match's play telemetry

mod r1442_rematch_signals {
    use super::*;

    /// Each seat's `(rematchOffered, rematchAccepted)`, p1 first.
    async fn marks(app: &App, match_id: &str) -> Vec<(Value, Value)> {
        let held = to_json(&q!(app, play_telemetry_of(match_id)));
        held["matchSignals"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|row| (row["rematchOffered"].clone(), row["rematchAccepted"].clone()))
            .collect()
    }

    #[tokio::test(start_paused = true)]
    async fn r1442_an_offer_marks_its_seat_offered_and_the_offer_that_makes_the_rematch_accepted() {
        let app = test_app().await;
        let (a, b, finished) = names("signals");
        let token_a = active_profile(&app, &a, 1000.0).await;
        let token_b = active_profile(&app, &b, 1000.0).await;
        finished_match(&app, &finished, &a, &b, json!({})).await;
        paired_tickets(&app, &finished, [&a, &b], "bo1").await;
        // The signals the match's result left (`actor::telemetry`), neither seat having offered.
        {
            let mut data = fake_lock(&app).await;
            for seat in ["p1", "p2"] {
                data.tables.match_signals.push(from(json!({
                    "matchId": finished,
                    "seat": seat,
                    "drawOffers": 0,
                    "drawAccepted": false,
                    "rematchOffered": false,
                    "rematchAccepted": false,
                    "timeouts": 0,
                    "pilot": "human",
                })));
            }
        }

        assert_eq!(offer(&app, &token_a, &finished, STAKE_NORMAL).await.0, 200);
        assert_eq!(
            marks(&app, &finished).await,
            vec![(json!(true), json!(false)), (json!(false), json!(false))]
        );

        let (status, created) = offer(&app, &token_b, &finished, STAKE_NORMAL).await;
        assert_eq!(status, 200);
        assert!(created["matchId"].is_string(), "{created}");
        assert_eq!(
            marks(&app, &finished).await,
            vec![(json!(true), json!(false)), (json!(true), json!(true))]
        );
    }
}

// R890000 — a match seat is claimed atomically (§9.5)

/// R890000, the rematch half: a seat taken mid-start voids the rematch instead of seating a
/// player twice, and the taken seat keeps the game it found.
mod r890000_a_seat_taken_mid_start {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r890000_seat_taken_mid_start_voids_the_rematch() {
        let app = test_app().await;
        let (a, b, finished) = names("seat-race");
        let token_a = active_profile(&app, &a, 1000.0).await;
        let token_b = active_profile(&app, &b, 1000.0).await;
        finished_match(&app, &finished, &a, &b, json!({})).await;
        offer(&app, &token_a, &finished, STAKE_NORMAL).await;

        // The loser finds another game between the rematch's start and its flags: the second
        // seat claim loses. R1989000: the rematch swaps the seats, so `b` is flagged first as the
        // new p1 and `a`, the new p2, is the seat taken mid-start.
        let a_elsewhere = a.clone();
        let claims = Arc::new(AtomicU32::new(0));
        let counted = Arc::clone(&claims);
        fake_lock(&app).await.before_call = Some(Arc::new(move |method: &str, tables: &mut FakeTables| {
            if method == "profiles.setInMatch"
                && counted.fetch_add(1, Ordering::SeqCst) == 1
                && let Some(row) = tables.profiles.iter_mut().find(|row| row.id == a_elsewhere)
            {
                row.in_match_id = Some("r89-elsewhere".to_string());
            }
            CallOutcome::Proceed
        }));

        let (status, refused) = offer(&app, &token_b, &finished, STAKE_NORMAL).await;
        fake_lock(&app).await.before_call = None;
        assert_eq!(status, 409, "{refused}");
        assert_eq!(refused["error"]["code"], "already_in_match");
        assert_eq!(
            claims.load(Ordering::SeqCst),
            2,
            "the winner was flagged before the race"
        );
        // No rematch row, the loser keeps its game, and the winner's flag went with the void.
        assert!(live_ids(&app).await.is_empty());
        assert_eq!(in_match_of(&app, &a).await, json!("r89-elsewhere"));
        assert_eq!(in_match_of(&app, &b).await, Value::Null);
    }
}

// A seat-flag write that fails (#1895)

/// Failed seat-flag write undoes rematch and releases offer claim.
mod a_failed_seat_flag_write {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_failed_seat_flag_write_voids_the_rematch_and_frees_the_offer() {
        let app = test_app().await;
        let (a, b, finished) = names("flag-fails");
        let token_a = active_profile(&app, &a, 1000.0).await;
        let token_b = active_profile(&app, &b, 1000.0).await;
        finished_match(&app, &finished, &a, &b, json!({})).await;
        offer(&app, &token_a, &finished, STAKE_NORMAL).await;

        fake_lock(&app).await.on_call = Some(Arc::new(|method: &str| {
            if method == "profiles.setInMatch" {
                return Err(StoreError::Other("the database hiccuped".to_string()));
            }
            Ok(())
        }));
        let (code, failed) = offer(&app, &token_b, &finished, STAKE_NORMAL).await;
        fake_lock(&app).await.on_call = None;

        assert_eq!(code, 500, "{failed}");
        assert_eq!(failed["error"]["code"], "internal");
        assert!(live_ids(&app).await.is_empty());
        assert!(app.matches.live().is_empty());
        assert_eq!(in_match_of(&app, &a).await, Value::Null);
        assert_eq!(in_match_of(&app, &b).await, Value::Null);
        assert_eq!(app.seats.of(&a), None);
        assert_eq!(app.seats.of(&b), None);

        // The claim is released: the status names no game, and the next equal offer makes one.
        assert_eq!(status(&app, &token_a, &finished).await.1["matchId"], Value::Null);
        let (code, created) = offer(&app, &token_b, &finished, STAKE_NORMAL).await;
        assert_eq!(code, 200, "{created}");
        let created_id = created["matchId"].as_str().expect("a match id").to_string();
        assert_eq!(live_ids(&app).await, vec![json!(created_id)]);
        assert_eq!(in_match_of(&app, &a).await, json!(created_id));
        assert_eq!(in_match_of(&app, &b).await, json!(created_id));
    }
}

// R1638000 — a rematch across a card patch (§9.4, §9.5)

/// R1638000: a match played on a catalog version other than the server's offers no rematch.
mod r1638000_a_rematch_across_a_patch {
    use indexmap::IndexMap;
    use jackioh_engine::ShippedCatalog;
    use jackioh_engine::testkit::{clear_overrides, register_shipped};
    use jackioh_server::api::http::ApiErrorCode;
    use jackioh_server::api::rematch::offer_for_bot;

    use crate::support::deps::{TestAppOptions, test_app_with};

    use super::*;

    /// The catalog version the finished matches below were played on: an earlier one this
    /// thread's build carries (`carry_played_on`), not its own.
    const PLAYED_ON: &str = "v-before-the-patch";

    /// Carries `PLAYED_ON` as this build carries a shipped version (R767000), so the registry
    /// would still start a rematch on it: only the refusal stops one.
    fn carry_played_on() {
        jackioh_cards::register_all();
        register_shipped(vec![ShippedCatalog::new(
            PLAYED_ON,
            jackioh_cards::CATALOG.clone(),
            IndexMap::new(),
        )]);
    }

    /// The refusal a person's offer gets: 409 `update_required`, the co-op join's details.
    fn assert_cards_changed(app: &App, code: u16, body: &Value) {
        assert_eq!(code, 409, "{body}");
        assert_eq!(body["error"]["code"], "update_required", "{body}");
        assert_eq!(
            body["error"]["message"], "The cards changed since this game. Start a new one.",
            "{body}"
        );
        assert_eq!(
            body["error"]["details"],
            json!({ "expected": app.catalog.version, "received": PLAYED_ON }),
            "{body}"
        );
    }

    /// Nothing is kept and nothing is made: no offer, no live match, no seat taken.
    async fn assert_nothing_made(app: &App, a: &str, b: &str) {
        assert_eq!(rematch_offer_count(app), 0);
        assert!(live_ids(app).await.is_empty());
        assert_eq!(in_match_of(app, a).await, Value::Null);
        assert_eq!(in_match_of(app, b).await, Value::Null);
    }

    #[tokio::test(start_paused = true)]
    async fn r1638000_a_ranked_rematch_of_a_match_on_an_earlier_catalog_is_409_update_required_and_creates_nothing()
     {
        let app = test_app().await;
        carry_played_on();
        let (a, b, finished) = names("patched-bo1");
        let token_a = active_profile(&app, &a, 1000.0).await;
        let token_b = active_profile(&app, &b, 1000.0).await;
        finished_match(&app, &finished, &a, &b, json!({ "catalogVersion": PLAYED_ON })).await;
        paired_tickets(&app, &finished, [&a, &b], "bo1").await;

        let (code, body) = offer(&app, &token_a, &finished, STAKE_NORMAL).await;
        assert_cards_changed(&app, code, &body);
        let (code, body) = offer(&app, &token_b, &finished, STAKE_NORMAL).await;
        assert_cards_changed(&app, code, &body);

        assert_nothing_made(&app, &a, &b).await;
        clear_overrides();
    }

    #[tokio::test(start_paused = true)]
    async fn r1638000_an_all_random_rematch_of_a_match_on_an_earlier_catalog_is_refused_too() {
        let app = test_app().await;
        carry_played_on();
        let (a, b, finished) = names("patched-random");
        let token_a = active_profile(&app, &a, 1000.0).await;
        let token_b = active_profile(&app, &b, 1000.0).await;
        finished_match(&app, &finished, &a, &b, json!({ "catalogVersion": PLAYED_ON })).await;
        paired_tickets(&app, &finished, [&a, &b], "random").await;

        let (code, body) = offer(&app, &token_a, &finished, STAKE_NORMAL).await;
        assert_cards_changed(&app, code, &body);
        let (code, body) = pick_offer(&app, &token_b, &finished, "Core").await;
        assert_cards_changed(&app, code, &body);

        assert_nothing_made(&app, &a, &b).await;
        clear_overrides();
    }

    #[tokio::test(start_paused = true)]
    async fn r1638000_a_ladder_bots_offer_on_a_match_on_an_earlier_catalog_is_refused_too() {
        let app = test_app_with(TestAppOptions {
            env: vec![("LADDER_BOTS".to_string(), "on".to_string())],
            skip_fixtures: true,
            ..TestAppOptions::default()
        })
        .await;
        assert!(
            app.env.ladder_bots,
            "premise: a bot offers only while LADDER_BOTS is on"
        );
        carry_played_on();
        let (a, b, finished) = names("patched-bot");
        let token_a = active_profile(&app, &a, 1000.0).await;
        active_profile(&app, &b, 1000.0).await;
        finished_match(&app, &finished, &a, &b, json!({ "catalogVersion": PLAYED_ON })).await;
        paired_tickets(&app, &finished, [&a, &b], "bo1").await;

        let (code, body) = offer(&app, &token_a, &finished, STAKE_NORMAL).await;
        assert_cards_changed(&app, code, &body);

        // The seat opposite offers through the bot's door.
        let error = match offer_for_bot(&app, &finished, PlayerId::P2, STAKE_NORMAL).await {
            Err(error) => error,
            Ok(made) => panic!("a bot's offer across a patch was taken: {made:?}"),
        };
        assert_eq!(error.code, ApiErrorCode::UpdateRequired);
        assert_eq!(
            error.details,
            Some(json!({ "expected": app.catalog.version, "received": PLAYED_ON }))
        );

        assert_nothing_made(&app, &a, &b).await;
        clear_overrides();
    }

    #[tokio::test(start_paused = true)]
    async fn r1638000_get_on_a_match_on_an_earlier_catalog_is_409_update_required() {
        let app = test_app().await;
        carry_played_on();
        let (a, b, finished) = names("patched-get");
        let token_a = active_profile(&app, &a, 1000.0).await;
        active_profile(&app, &b, 1000.0).await;
        finished_match(&app, &finished, &a, &b, json!({ "catalogVersion": PLAYED_ON })).await;
        let (code, body) = status(&app, &token_a, &finished).await;
        assert_cards_changed(&app, code, &body);
        clear_overrides();
    }
}

/// R1834002, R1953001: Best-of-1 rematch preserves seat deck slots and resolves card picks.
mod r1834002_a_rematch_keeps_the_slots {
    use super::*;

    fn seat(table: &str, field: &str, card_back: &str, foil: &str) -> Value {
        json!({
            "table": table,
            "field": field,
            "cardBack": card_back,
            "foil": foil,
            "finish": "finish-plain",
            "border": "border-standard",
            // R3335000: the four Starship kinds, each its default.
            "starshipHull": "starship-hull-standard",
            "starshipLivery": "starship-livery-standard",
            "starshipTrail": "starship-trail-standard",
            "starshipPieceSkin": "starship-piece-skin-standard",
        })
    }

    #[tokio::test(start_paused = true)]
    async fn r1834002_a_rematch_keeps_the_slots() {
        let app = test_app().await;
        let (a, b, finished_id) = names("dressed-rematch");
        let token_a = active_profile(&app, &a, 1000.0).await;
        let token_b = active_profile(&app, &b, 1000.0).await;
        finished_match(
            &app,
            &finished_id,
            &a,
            &b,
            json!({ "loadouts": [
                { "seat": seat("table-felt", "field-rain", "card-back-lacquer", "foil-rainbow"), "cards": [] },
                { "seat": seat("table-tavern", "field-none", "card-back-standard", "foil-none"), "cards": [] },
            ] }),
        )
        .await;
        paired_tickets(&app, &finished_id, [&a, &b], "bo1").await;
        // Since the game, A's account picked another playmat and another foil.
        let (status, body) = request(
            &app,
            "PUT",
            "/api/settings",
            &token_a,
            Some(json!({ "groups": { "cosmetics": { "at": 1, "values": {
                "table": "table-wood",
                "foil": "foil-holo-sweep",
            } } } })),
        )
        .await;
        assert_eq!(status, 200, "{body}");

        offer(&app, &token_a, &finished_id, STAKE_NORMAL).await;
        let (_, created) = offer(&app, &token_b, &finished_id, STAKE_NORMAL).await;
        let rematch_id = created["matchId"].as_str().expect("a match id").to_string();
        let rematch = match_row(&app, &rematch_id).await;
        assert_eq!(rematch["players"], json!([b, a]));
        // The deck slots are the finished seat's, carried into the swapped seat; the foil is
        // neither the finished seat's nor the account's, but the default.
        assert_eq!(
            rematch["loadouts"][0]["seat"],
            seat("table-tavern", "field-none", "card-back-standard", "foil-none")
        );
        assert_eq!(
            rematch["loadouts"][1]["seat"],
            seat("table-felt", "field-rain", "card-back-lacquer", "foil-none")
        );
    }

    #[tokio::test(start_paused = true)]
    async fn r1834002_a_rematch_of_a_match_from_before_loadouts_wears_the_accounts_picks() {
        let app = test_app().await;
        let (a, b, finished_id) = names("plain-rematch");
        let token_a = active_profile(&app, &a, 1000.0).await;
        let token_b = active_profile(&app, &b, 1000.0).await;
        finished_match(&app, &finished_id, &a, &b, json!({})).await;
        paired_tickets(&app, &finished_id, [&a, &b], "bo1").await;
        let (status, body) = request(
            &app,
            "PUT",
            "/api/settings",
            &token_b,
            Some(json!({ "groups": { "cosmetics": { "at": 1, "values": { "table": "table-wood" } } } })),
        )
        .await;
        assert_eq!(status, 200, "{body}");

        offer(&app, &token_a, &finished_id, STAKE_NORMAL).await;
        let (_, created) = offer(&app, &token_b, &finished_id, STAKE_NORMAL).await;
        let rematch_id = created["matchId"].as_str().expect("a match id").to_string();
        let rematch = match_row(&app, &rematch_id).await;
        // R1989000: B's loadout rides the new p1, index 0.
        assert_eq!(
            rematch["loadouts"][0]["seat"],
            seat("table-wood", "field-none", "card-back-standard", "foil-none")
        );
    }
}

// R1989000 — a rematch swaps the seats of the match it follows

/// R1989000, the rematch half: the new match seats the finished match's previous P2 as P1, with
/// their deck, portrait, slots and lean, at normal and at double stakes.
mod r1989000_the_rematch_swaps_the_seats {
    use super::*;

    /// A finished Best-of-1 between `a` (p1) and `b` (p2), rematched at `stakes`: the finished and
    /// the rematch rows.
    async fn rematched(app: &Arc<App>, prefix: &str, stakes: i32) -> (Value, Value) {
        let (a, b, finished_id) = names(prefix);
        let token_a = active_profile(app, &a, 1000.0).await;
        let token_b = active_profile(app, &b, 1000.0).await;
        let finished = finished_match(
            app,
            &finished_id,
            &a,
            &b,
            json!({ "portraits": ["gary", "timmy"] }),
        )
        .await;
        paired_tickets(app, &finished_id, [&a, &b], "bo1").await;
        offer(app, &token_a, &finished_id, stakes).await;
        let (_, created) = offer(app, &token_b, &finished_id, stakes).await;
        let rematch = match_row(app, created["matchId"].as_str().expect("a match id")).await;
        (finished, rematch)
    }

    #[tokio::test(start_paused = true)]
    async fn r1989000_a_rematch_seats_the_previous_p2_as_p1_with_their_deck_and_portrait() {
        let app = test_app().await;
        let (finished, rematch) = rematched(&app, "swap", STAKE_NORMAL).await;
        let a = finished["players"][0].clone();
        let b = finished["players"][1].clone();
        assert_eq!(rematch["players"], json!([b, a]));
        // Each profile's frozen deck and portrait travel with it into the swapped seat.
        assert_eq!(
            rematch["decks"],
            json!([finished["decks"][1].clone(), finished["decks"][0].clone()])
        );
        assert_eq!(rematch["portraits"], json!(["timmy", "gary"]));
        assert_eq!(rematch["ranked"], true);
        assert_eq!(rematch["mode"], "bo1");
        assert_ne!(rematch["seed"], finished["seed"]);
    }

    #[tokio::test(start_paused = true)]
    async fn r1989000_a_double_or_nothing_rematch_swaps_the_seats_and_still_doubles() {
        let app = test_app().await;
        let (finished, rematch) = rematched(&app, "swap-double", STAKE_DOUBLE).await;
        let a = finished["players"][0].clone();
        let b = finished["players"][1].clone();
        // The swap rides along: the previous P2 takes P1 even with the stakes doubled (R672).
        assert_eq!(rematch["players"], json!([b, a]));
        assert_eq!(
            rematch["decks"],
            json!([finished["decks"][1].clone(), finished["decks"][0].clone()])
        );
        assert_eq!(rematch["ranked"], true);
        assert_eq!(rematch["stake"], json!(STAKE_DOUBLE));
        assert_eq!(rematch["mode"], "bo1");
    }
}

// R3213000 — the open match socket pushes each seat its rematch status

mod r3213000_rematch_frames {
    use std::sync::atomic::AtomicBool;

    use jackioh_server::api::rematch::rematch_seen;
    use jackioh_shared::host::rematch::RematchSeen;

    use super::*;
    use crate::support::socket::{FakeSocket, create_fake_socket};

    /// A live match on the real registry, A as p1 and B as p2, both seats' sockets open, whose row is then
    /// over; every frame sent so far is forgotten.
    async fn held_match(
        app: &Arc<App>,
        match_id: &str,
        a: &str,
        b: &str,
        ranked: bool,
    ) -> (FakeSocket, FakeSocket) {
        let (one, two) = real_decks();
        app.matches
            .start(
                app,
                StartMatchInput {
                    match_id: match_id.to_string(),
                    seed: format!("seed-{match_id}"),
                    catalog_version: app.catalog.version.clone(),
                    ranked,
                    seats: (
                        MatchSeat {
                            profile_id: a.to_string(),
                            player: PlayerId::P1,
                            deck: one,
                            portrait: None,
                            deck_slots: None,
                        },
                        MatchSeat {
                            profile_id: b.to_string(),
                            player: PlayerId::P2,
                            deck: two,
                            portrait: None,
                            deck_slots: None,
                        },
                    ),
                    mode: None,
                    stake: None,
                    win_rates: None,
                },
            )
            .await
            .expect("the match starts");
        let (p1, p2) = (create_fake_socket(), create_fake_socket());
        app.matches
            .attach(app, match_id, a, p1.socket())
            .await
            .expect("A attaches");
        app.matches
            .attach(app, match_id, b, p2.socket())
            .await
            .expect("B attaches");
        settle().await;
        q!(app, matches_finish(match_id, now_ms()));
        settle().await;
        p1.clear();
        p2.clear();
        (p1, p2)
    }

    /// The `rematch` frames a seat was sent.
    fn frames(socket: &FakeSocket) -> Vec<Value> {
        socket.of_type("rematch")
    }

    fn frame(you_offered: Value, opponent_offer: Value, opponent_here: bool, match_id: Value) -> Value {
        json!({
            "type": "rematch",
            "v": 1,
            "youOffered": you_offered,
            "opponentOffer": opponent_offer,
            "opponentHere": opponent_here,
            "matchId": match_id,
            "mode": "bo1",
        })
    }

    #[tokio::test(start_paused = true)]
    async fn r3213000_a_greeting_tells_the_seat_its_status_and_an_arrival_tells_the_seat_already_there() {
        let app = test_app().await;
        let (a, b, match_id) = names("frames-greeting");
        active_profile(&app, &a, 1000.0).await;
        active_profile(&app, &b, 1000.0).await;
        start_live(&app, &match_id, &a, &b).await;

        // A arrives alone: its greeting holds its status, B not here.
        let p1 = create_fake_socket();
        app.matches
            .attach(&app, &match_id, &a, p1.socket())
            .await
            .expect("A attaches");
        settle().await;
        assert_eq!(
            frames(&p1),
            vec![frame(json!(null), json!(null), false, json!(null))]
        );
        // It rides after the portraits, the greeting's own frames.
        let types: Vec<Value> = p1
            .messages()
            .iter()
            .map(|message| message["type"].clone())
            .collect();
        let portraits = types
            .iter()
            .position(|kind| kind == "portraits")
            .expect("portraits");
        let rematch = types.iter().position(|kind| kind == "rematch").expect("rematch");
        assert!(portraits < rematch, "{types:?}");
        p1.clear();

        // B arrives: its greeting tells it A is here, and A is told B arrived, once each.
        let p2 = create_fake_socket();
        app.matches
            .attach(&app, &match_id, &b, p2.socket())
            .await
            .expect("B attaches");
        settle().await;
        assert_eq!(
            frames(&p2),
            vec![frame(json!(null), json!(null), true, json!(null))]
        );
        assert_eq!(
            frames(&p1),
            vec![frame(json!(null), json!(null), true, json!(null))]
        );
    }

    #[tokio::test(start_paused = true)]
    async fn r3213000_an_offer_pushes_one_frame_to_each_seat_holding_only_its_own_view() {
        let app = test_app().await;
        let (a, b, match_id) = names("frames-offer");
        let token_a = active_profile(&app, &a, 1000.0).await;
        active_profile(&app, &b, 1000.0).await;
        let (p1, p2) = held_match(&app, &match_id, &a, &b, false).await;

        // A's offer leans on the newest set; the frames carry stakes, presence and ids alone.
        let (code, _) = lean_offer(&app, &token_a, &match_id, true).await;
        assert_eq!(code, 200);
        settle().await;
        assert_eq!(
            frames(&p1),
            vec![frame(json!(STAKE_NORMAL), json!(null), true, json!(null))]
        );
        assert_eq!(
            frames(&p2),
            vec![frame(json!(null), json!(STAKE_NORMAL), true, json!(null))]
        );
        for pushed in [&frames(&p1)[0], &frames(&p2)[0]] {
            let mut keys: Vec<&String> = pushed.as_object().expect("an object").keys().collect();
            keys.sort();
            assert_eq!(
                keys,
                [
                    "matchId",
                    "mode",
                    "opponentHere",
                    "opponentOffer",
                    "type",
                    "v",
                    "youOffered"
                ]
            );
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r3213000_an_accept_pushes_one_frame_to_each_seat_naming_the_rematch() {
        let app = test_app().await;
        let (a, b, match_id) = names("frames-accept");
        let token_a = active_profile(&app, &a, 1000.0).await;
        let token_b = active_profile(&app, &b, 1000.0).await;
        let (p1, p2) = held_match(&app, &match_id, &a, &b, false).await;

        assert_eq!(offer(&app, &token_a, &match_id, STAKE_NORMAL).await.0, 200);
        settle().await;
        p1.clear();
        p2.clear();
        let (code, made) = offer(&app, &token_b, &match_id, STAKE_NORMAL).await;
        assert_eq!(code, 200);
        let rematch = made["matchId"].clone();
        assert!(rematch.is_string(), "{made}");
        settle().await;
        assert_eq!(
            frames(&p1),
            vec![frame(
                json!(STAKE_NORMAL),
                json!(STAKE_NORMAL),
                true,
                rematch.clone()
            )]
        );
        assert_eq!(
            frames(&p2),
            vec![frame(json!(STAKE_NORMAL), json!(STAKE_NORMAL), true, rematch)]
        );
    }

    #[tokio::test(start_paused = true)]
    async fn r3213000_a_decline_at_the_other_stakes_pushes_one_frame_to_each_seat() {
        let app = test_app().await;
        let (a, b, match_id) = names("frames-decline");
        let token_a = active_profile(&app, &a, 1000.0).await;
        let token_b = active_profile(&app, &b, 1000.0).await;
        let (p1, p2) = held_match(&app, &match_id, &a, &b, true).await;

        // A asks for a double-or-nothing; B answers with a plain rematch, which makes no game.
        assert_eq!(offer(&app, &token_a, &match_id, STAKE_DOUBLE).await.0, 200);
        settle().await;
        p1.clear();
        p2.clear();
        let (code, made) = offer(&app, &token_b, &match_id, STAKE_NORMAL).await;
        assert_eq!((code, made["matchId"].clone()), (200, json!(null)));
        settle().await;
        assert_eq!(
            frames(&p1),
            vec![frame(json!(STAKE_DOUBLE), json!(STAKE_NORMAL), true, json!(null))]
        );
        assert_eq!(
            frames(&p2),
            vec![frame(json!(STAKE_NORMAL), json!(STAKE_DOUBLE), true, json!(null))]
        );
    }

    /// R5296000: while the create is midway, its game started and neither seat flagged in it yet, the book
    /// tells neither seat its id, nor does a frame pushed then; the frame its end pushes names it.
    #[tokio::test(start_paused = true)]
    async fn r5296000_the_book_and_the_frames_name_no_game_while_the_create_is_midway() {
        let app = test_app().await;
        let (a, b, finished) = names("frames-midway");
        let token_a = active_profile(&app, &a, 1000.0).await;
        let token_b = active_profile(&app, &b, 1000.0).await;
        let (p1, p2) = held_match(&app, &finished, &a, &b, false).await;
        assert_eq!(offer(&app, &token_a, &finished, STAKE_NORMAL).await.0, 200);
        settle().await;
        p1.clear();
        p2.clear();

        // At the first seat flag the game has started and neither seat is flagged: the book is read
        // then, and the finished match's actor pushes its seats a frame then, as a presence change does.
        let weak = Arc::downgrade(&app);
        let read_midway: Arc<StdMutex<Option<PerPlayer<RematchSeen>>>> = Arc::default();
        let kept = Arc::clone(&read_midway);
        let midway = finished.clone();
        let held = AtomicBool::new(false);
        fake_lock(&app).await.on_call = Some(Arc::new(move |method: &str| -> Result<(), StoreError> {
            if method == "profiles.setInMatch"
                && !held.swap(true, Ordering::SeqCst)
                && let Some(app) = weak.upgrade()
            {
                *kept.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) =
                    Some(rematch_seen(&app, &midway, now_ms()));
                if let Some(actor) = app.matches.get(&midway) {
                    actor.tell_rematch();
                }
            }
            Ok(())
        }));
        let (code, made) = offer(&app, &token_b, &finished, STAKE_NORMAL).await;
        fake_lock(&app).await.on_call = None;
        assert_eq!(code, 200, "{made}");
        let rematch = made["matchId"].clone();
        assert!(rematch.is_string(), "{made}");

        let seen = read_midway
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
            .expect("the create flagged its seats");
        for home in [PlayerId::P1, PlayerId::P2] {
            assert_eq!(
                (
                    seen[home].you_offered,
                    seen[home].opponent_offer,
                    seen[home].match_id.clone()
                ),
                (Some(STAKE_NORMAL), Some(STAKE_NORMAL), None),
                "{home:?}"
            );
        }
        settle().await;
        let normal = json!(STAKE_NORMAL);
        for socket in [&p1, &p2] {
            assert_eq!(
                frames(socket),
                vec![
                    frame(normal.clone(), normal.clone(), true, json!(null)),
                    frame(normal.clone(), normal.clone(), true, rematch.clone()),
                ]
            );
        }
    }

    #[tokio::test(start_paused = true)]
    async fn r3213000_a_seat_that_leaves_is_pushed_gone_to_the_seat_still_there() {
        let app = test_app().await;
        let (a, b, match_id) = names("frames-leave");
        let token_a = active_profile(&app, &a, 1000.0).await;
        active_profile(&app, &b, 1000.0).await;
        let (p1, p2) = held_match(&app, &match_id, &a, &b, false).await;
        assert_eq!(offer(&app, &token_a, &match_id, STAKE_NORMAL).await.0, 200);
        settle().await;
        p1.clear();

        p2.drop();
        settle().await;
        assert_eq!(
            frames(&p1),
            vec![frame(json!(STAKE_NORMAL), json!(null), false, json!(null))]
        );
    }
}

// R5296000 — a rematch's create outlives the offer's request

/// R5296000: the create runs on its own task, so an offer request cut off after its claim still ends with
/// the rematch made, both seats flagged in it and told its id, or undone and its claim given back.
mod r5296000_a_create_outlives_its_request {
    use std::sync::atomic::AtomicBool;
    use std::sync::mpsc;

    use jackioh_server::app::all_started;
    use jackioh_server::seats::Seat;

    use super::*;

    /// How long a test waits on a step that comes at once when the code is right.
    const STUCK: Duration = Duration::from_secs(20);

    /// A and B's finished match and A's offer; B's equal offer is then cut off while its create is held at
    /// its first `method` call, which fails when `fail` once the hold lets go. Answers A, B, their tokens
    /// and the finished match, once the create has ended on its own.
    async fn dropped_at(
        app: &Arc<App>,
        tag: &str,
        method: &'static str,
        fail: bool,
    ) -> (String, String, String, String, String) {
        let (a, b, finished) = names(tag);
        let token_a = active_profile(app, &a, 1000.0).await;
        let token_b = active_profile(app, &b, 1000.0).await;
        finished_match(app, &finished, &a, &b, json!({})).await;
        assert_eq!(offer(app, &token_a, &finished, STAKE_NORMAL).await.0, 200);

        let (entered_tx, entered) = mpsc::channel::<()>();
        let (release, release_rx) = mpsc::channel::<()>();
        let release_rx = StdMutex::new(release_rx);
        let held = AtomicBool::new(false);
        fake_lock(app).await.on_call = Some(Arc::new(move |called: &str| -> Result<(), StoreError> {
            if called == method && !held.swap(true, Ordering::SeqCst) {
                entered_tx.send(()).ok();
                release_rx
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .recv_timeout(STUCK)
                    .ok();
                if fail {
                    return Err(StoreError::Other("the database hiccuped".to_string()));
                }
            }
            Ok(())
        }));

        let (offering, token, at) = (Arc::clone(app), token_b.clone(), finished.clone());
        let request = tokio::spawn(async move { offer(&offering, &token, &at, STAKE_NORMAL).await });
        entered.recv_timeout(STUCK).expect("the create reached the store");
        // The request is cut off, as a client's timeout or a proxy closing the connection does.
        request.abort();
        assert!(request.await.is_err(), "the request was not cut off");
        release.send(()).expect("the create waits on the test");
        tokio::time::timeout(STUCK, all_started(app))
            .await
            .expect("the create ran to its end");
        fake_lock(app).await.on_call = None;
        (a, b, token_a, token_b, finished)
    }

    /// The rematch is made: both seats' status names it, it is the one live match, and both seats are
    /// flagged and held in it.
    async fn assert_made(app: &Arc<App>, a: &str, b: &str, token_a: &str, token_b: &str, finished: &str) {
        let (code, seen) = status(app, token_a, finished).await;
        assert_eq!(code, 200, "{seen}");
        let id = seen["matchId"]
            .as_str()
            .expect("the rematch is named")
            .to_string();
        assert_eq!(status(app, token_b, finished).await.1["matchId"], json!(id));
        assert_eq!(live_ids(app).await, vec![json!(id)]);
        for who in [a, b] {
            assert_eq!(in_match_of(app, who).await, json!(id), "{who}");
            assert_eq!(app.seats.of(who), Some(Seat::Match(id.clone())), "{who}");
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn r5296000_an_offer_dropped_before_the_game_starts_still_makes_it() {
        let app = test_app().await;
        let (a, b, token_a, token_b, finished) =
            dropped_at(&app, "dropped-start", "matches.create", false).await;
        assert_made(&app, &a, &b, &token_a, &token_b, &finished).await;
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn r5296000_an_offer_dropped_before_the_seats_are_flagged_still_flags_both() {
        let app = test_app().await;
        let (a, b, token_a, token_b, finished) =
            dropped_at(&app, "dropped-flags", "profiles.setInMatch", false).await;
        assert_made(&app, &a, &b, &token_a, &token_b, &finished).await;
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn r5296000_an_offer_dropped_whose_create_then_fails_gives_the_claim_back() {
        let app = test_app().await;
        let (a, b, token_a, token_b, finished) =
            dropped_at(&app, "dropped-fails", "profiles.setInMatch", true).await;
        // Undone: no live match, neither seat flagged or held, and the claim names no game.
        assert!(live_ids(&app).await.is_empty());
        assert!(app.matches.live().is_empty());
        for who in [&a, &b] {
            assert_eq!(in_match_of(&app, who).await, Value::Null, "{who}");
            assert_eq!(app.seats.of(who), None, "{who}");
        }
        assert_eq!(status(&app, &token_a, &finished).await.1["matchId"], Value::Null);
        // The claim was given back: the next equal offer makes the rematch.
        let (code, created) = offer(&app, &token_b, &finished, STAKE_NORMAL).await;
        assert_eq!(code, 200, "{created}");
        assert!(created["matchId"].is_string(), "{created}");
        assert_made(&app, &a, &b, &token_a, &token_b, &finished).await;
    }
}
