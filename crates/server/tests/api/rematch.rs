//! Rematch offers after finished non-series matches (SPEC §9.5, R672).
//! Rulings: R672 (double-or-nothing Glicko delta), R1372/R924000 (All Random lean),
//! R1638000 (stale catalog rejects rematch with 409), R2685000 (an offer is taken only within
//! `REMATCH_OFFER_TTL_MS` of the match's end).

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};

use jackioh_engine::{
    ActionBody, PerPlayer, PlayerId, PortraitId, newest_shipped_set, pick_portrait_from_seed,
};
use jackioh_server::actor::engine::deal_random_deck;
use jackioh_server::actor::ws_server::Socket;
use jackioh_server::api::collection::grant_entire_catalog;
use jackioh_server::api::queue::{e2e_seat_count, e2e_seed_count};
use jackioh_server::api::ranked::rate_ranked_game;
use jackioh_server::api::rematch::{STAKE_DOUBLE, STAKE_NORMAL, rematch_offer_count, sweep_rematch_offers};
use jackioh_server::api::results::record_result;
use jackioh_server::app::{App, now_ms};
use jackioh_server::config::{MAX_SAVED_DECKS, REMATCH_OFFER_TTL_MS};
use jackioh_server::db::fake::{CallOutcome, FakeTables};
use jackioh_server::db::store::{DailyGameRow, MatchSeat, QueueMode, StartMatchInput, StoreError};
use jackioh_shared::host::daily::{DailyBoard, DailyClock};

use crate::support::common::{own_portraits, real_decks, seat_loadout};
use crate::support::deps::{add_user, call, test_app};
use crate::support::store::{fake_lock, from, q, to_json, uuid};

async fn request(app: &Arc<App>, method: &str, path: &str, token: &str, body: Option<Value>) -> (u16, Value) {
    let (status, _headers, body) = call(app, method, path, Some(token), body.unwrap_or(Value::Null)).await;
    (status, body)
}

/// R10040000: writes `profile`'s favorite hero through the settings route, owned first.
async fn pick_favorite(app: &Arc<App>, profile: &str, token: &str, hero: PortraitId) {
    own_portraits(app, profile, &[hero]).await;
    let write = json!({ "groups": { "cosmetics": {
        "at": 1, "values": { "portrait": jackioh_server::cosmetics::portrait_cosmetic_id(hero) },
    } } });
    let (status, body) = request(app, "PUT", "/api/settings", token, Some(write)).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        body["settings"]["groups"]["cosmetics"]["values"]["portrait"],
        json!(format!("portrait-{hero}"))
    );
}

async fn settle() {
    for _ in 0..50 {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
}

fn names(tag: &str) -> (String, String, String) {
    (format!("{tag}-a"), format!("{tag}-b"), format!("{tag}-finished"))
}

async fn active_profile(app: &App, id: &str, rating: f64) -> String {
    let user_id = format!("user-{id}");
    fake_lock(app)
        .await
        .seed_profile(json!({ "id": id, "userId": user_id, "status": "active", "rating": rating }));
    add_user(app, &user_id, &format!("{id}@example.test"), true)
}

fn clocks(now: i64) -> Value {
    json!({
        "turnDeadline": null,
        "promptDeadline": null,
        "graceDeadline": { "p1": null, "p2": null },
        "ceilingAt": now + 3_600_000,
    })
}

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

/// A fresh app with the active, 1000-rated `a` and `b` of `names(tag)` and their finished match (its row
/// `extra` overrides): the app, the two ids, the match id, the two tokens and the row.
async fn finished_pair(tag: &str, extra: Value) -> (Arc<App>, String, String, String, String, String, Value) {
    let app = test_app().await;
    let (a, b, finished) = names(tag);
    let token_a = active_profile(&app, &a, 1000.0).await;
    let token_b = active_profile(&app, &b, 1000.0).await;
    let row = finished_match(&app, &finished, &a, &b, extra).await;
    (app, a, b, finished, token_a, token_b, row)
}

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
    request(app, "GET", &format!("/api/matches/{match_id}/rematch"), token, None).await
}

async fn in_match_of(app: &App, profile_id: &str) -> Value {
    let profile = q!(app, profiles_get_by_id(profile_id)).map(|profile| to_json(&profile));
    profile.map(|profile| profile["inMatchId"].clone()).unwrap_or(Value::Null)
}

async fn live_ids(app: &App) -> Vec<Value> {
    q!(app, matches_live()).iter().map(|row| to_json(row)["id"].clone()).collect()
}

async fn match_row(app: &App, match_id: &str) -> Value {
    q!(app, matches_get(match_id)).map(|row| to_json(&row)).unwrap_or(Value::Null)
}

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
                format: None,
                automated: (false, false),
                jlards_complexity: None,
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
            assert_eq!(before, rating(&doubled, "before"));
            assert!(((rating(&doubled, "after") - before) - 2.0 * single_delta).abs() < 1e-10);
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
        for (pair, id, stake) in
            [([&a, &b], "rate-game-double", STAKE_DOUBLE), ([&c, &d], "rate-game-single", STAKE_NORMAL)]
        {
            let [p1, p2] = pair;
            {
                let mut data = fake_lock(&app).await;
                data.seed_profile(json!({ "id": p1 }));
                data.seed_profile(json!({ "id": p2 }));
            }
            let extra = if stake == STAKE_DOUBLE { json!({ "stake": stake }) } else { json!({}) };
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
        assert!(((rating_of(&a) - 1000.0) - 2.0 * (rating_of(&c) - 1000.0)).abs() < 1e-8);
        assert!(((1000.0 - rating_of(&b)) - 2.0 * (1000.0 - rating_of(&d))).abs() < 1e-8);
    }

    #[tokio::test(start_paused = true)]
    async fn r672_a_double_from_an_unranked_match_is_refused() {
        let (app, _, _, finished, token_a, _, _) =
            finished_pair("double-unranked", json!({ "ranked": false })).await;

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
    use crate::api::queue::SEED_MAP;

    #[tokio::test(start_paused = true)]
    async fn upserts_one_seats_offer_and_reports_both_seats_offers_back() {
        let (app, _, _, finished, token_a, token_b, _) = finished_pair("upserts", json!({})).await;

        assert_eq!(offer(&app, &token_a, &finished, STAKE_NORMAL).await.1["matchId"], Value::Null);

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
        let (app, a, b, finished_id, token_a, token_b, finished) = finished_pair("matching", json!({})).await;
        paired_tickets(&app, &finished_id, [&a, &b], "bo1").await;

        assert_eq!(offer(&app, &token_a, &finished_id, STAKE_NORMAL).await.1["matchId"], Value::Null);
        let (_, created) = offer(&app, &token_b, &finished_id, STAKE_NORMAL).await;
        let rematch_id = created["matchId"].as_str().expect("a match id").to_string();

        let rematch = match_row(&app, &rematch_id).await;
        // R1989000: the rematch swaps the seats, the previous P2 taking P1 with their deck.
        assert_eq!(rematch["players"], json!([b, a]));
        assert_eq!(rematch["decks"], json!([finished["decks"][1].clone(), finished["decks"][0].clone()]));
        assert_eq!(rematch["ranked"], true);
        assert_eq!(rematch["mode"], "bo1");
        assert_eq!(rematch["status"], "live");
        assert!(rematch.get("stake").is_none_or(Value::is_null), "stake: {}", rematch["stake"]);
        assert_ne!(rematch["seed"], finished["seed"]);
        assert_eq!(in_match_of(&app, &a).await, json!(rematch_id));
        assert_eq!(in_match_of(&app, &b).await, json!(rematch_id));
        assert!(app.matches.has(&rematch_id));

        let (_, again) = offer(&app, &token_a, &finished_id, STAKE_NORMAL).await;
        assert_eq!(again["matchId"], json!(rematch_id));
        assert_eq!(live_ids(&app).await, vec![json!(rematch_id)]);
        assert_eq!(status(&app, &token_a, &finished_id).await.1["matchId"], json!(rematch_id));
    }

    /// A real catalog deck saved for `profile_id`, so the queue will take a ticket for it.
    async fn save_open_deck(app: &App, id: &str, profile_id: &str) {
        jackioh_cards::register_all();
        let size = usize::try_from(jackioh_engine::config::DECK_SIZE).expect("a deck size");
        let cards: Vec<String> = jackioh_cards::CATALOG
            .values()
            .filter(|def| !def.token && jackioh_engine::set_ships(def.set))
            .map(|def| def.id.clone())
            .take(size)
            .collect();
        assert_eq!(cards.len(), size, "the catalog deals a deck");
        let now = now_ms();
        let outcome = q!(
            app,
            decks_upsert(
                &from(json!({
                    "id": id,
                    "profileId": profile_id,
                    "name": "hold deck",
                    "cards": cards,
                    "portrait": null,
                    "catalogVersion": app.catalog.version,
                    "createdAt": now,
                    "updatedAt": now,
                })),
                MAX_SAVED_DECKS as _,
            )
        );
        assert_eq!(to_json(&outcome), json!("created"));
    }

    #[tokio::test(start_paused = true)]
    async fn e2e_holds_are_forgotten_when_a_rematch_start_cancels_the_ticket() {
        let _seeds = SEED_MAP.lock().await;
        let (app, a, b, finished, token_a, token_b, _) = finished_pair("holds", json!({})).await;
        paired_tickets(&app, &finished, [&a, &b], "bo1").await;
        // A stray open ticket: queued while the finished match's seats were free, still open when
        // both seats offer.
        grant_entire_catalog(&app, &a, None).await.expect("the launch grant");
        let deck_id = uuid(902);
        save_open_deck(&app, &deck_id, &a).await;
        let seeds_before = e2e_seed_count();
        let seats_before = e2e_seat_count();
        let (status, queued) = request(
            &app,
            "POST",
            "/api/queue",
            &token_a,
            Some(json!({ "mode": "bo1", "deckId": deck_id, "seed": "rematch-hold", "seat": "p1" })),
        )
        .await;
        assert_eq!(status, 200, "{queued}");
        assert_eq!(queued["status"], "open", "{queued}");
        assert_eq!(e2e_seed_count(), seeds_before + 1);
        assert_eq!(e2e_seat_count(), seats_before + 1);

        assert_eq!(offer(&app, &token_a, &finished, STAKE_NORMAL).await.1["matchId"], Value::Null);
        let (_, created) = offer(&app, &token_b, &finished, STAKE_NORMAL).await;
        created["matchId"].as_str().expect("the rematch was created");

        assert!(q!(app, tickets_open_for_profile(&a)).is_none(), "the stray ticket is canceled");
        assert_eq!(e2e_seed_count(), seeds_before);
        assert_eq!(e2e_seat_count(), seats_before);
    }

    #[tokio::test(start_paused = true)]
    async fn the_reaper_sweeps_an_offer_that_made_a_game_once_its_window_has_passed() {
        let (app, a, b, finished, token_a, token_b, _) = finished_pair("swept-made", json!({})).await;
        paired_tickets(&app, &finished, [&a, &b], "bo1").await;
        offer(&app, &token_a, &finished, STAKE_NORMAL).await;
        let (_, created) = offer(&app, &token_b, &finished, STAKE_NORMAL).await;
        let rematch = created["matchId"].clone();
        assert_ne!(rematch, Value::Null);

        assert_eq!(sweep_rematch_offers(&app, now_ms()), 0);
        assert_eq!(rematch_offer_count(&app), 1);
        assert_eq!(status(&app, &token_a, &finished).await.1["matchId"], rematch);

        assert!(!app.matches.has(&finished));
        assert_eq!(sweep_rematch_offers(&app, now_ms() + REMATCH_OFFER_TTL_MS + 1), 1);
        assert_eq!(rematch_offer_count(&app), 0);

        assert_eq!(status(&app, &token_a, &finished).await.1["matchId"], Value::Null);
        assert_eq!(in_match_of(&app, &a).await, rematch);
        assert_eq!(in_match_of(&app, &b).await, rematch);
    }

    #[tokio::test(start_paused = true)]
    async fn the_reaper_sweeps_an_unanswered_offer_nobody_looks_up_again() {
        let (app, _, _, finished, token_a, _, _) = finished_pair("swept-unanswered", json!({})).await;
        offer(&app, &token_a, &finished, STAKE_NORMAL).await;
        assert_eq!(rematch_offer_count(&app), 1);

        assert_eq!(sweep_rematch_offers(&app, now_ms()), 0);
        assert_eq!(rematch_offer_count(&app), 1);
        assert_eq!(sweep_rematch_offers(&app, now_ms() + REMATCH_OFFER_TTL_MS + 1), 1);
        assert_eq!(rematch_offer_count(&app), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn a_double_or_nothing_both_seats_want_is_ranked_with_stakes_on_its_row() {
        let (app, a, b, finished, token_a, token_b, _) = finished_pair("double-wanted", json!({})).await;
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
        let (app, _, _, finished, token_a, token_b, _) = finished_pair("mismatched", json!({})).await;

        assert_eq!(offer(&app, &token_a, &finished, STAKE_NORMAL).await.1["matchId"], Value::Null);
        assert_eq!(offer(&app, &token_b, &finished, STAKE_DOUBLE).await.1["matchId"], Value::Null);
        assert!(live_ids(&app).await.is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn an_all_random_rematch_deals_fresh_decks_from_the_new_seed() {
        let (app, a, b, finished_id, token_a, token_b, finished) =
            finished_pair("random-rematch", json!({})).await;
        paired_tickets(&app, &finished_id, [&a, &b], "random").await;

        offer(&app, &token_a, &finished_id, STAKE_NORMAL).await;
        let (_, created) = offer(&app, &token_b, &finished_id, STAKE_NORMAL).await;
        let rematch =
            match_row(&app, created["matchId"].as_str().expect("premise: the rematch was created")).await;
        assert_eq!(rematch["mode"], "random");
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
    async fn r10040000_a_best_of_1_rematch_keeps_the_heroes_worn() {
        let (app, a, _, finished, token_a, token_b, _) =
            finished_pair("hero-rematch", json!({ "portraits": ["gary", "vanilla"] })).await;
        // A favorite picked since changes nothing: the rematch replays the pair, on the seats swapped.
        pick_favorite(&app, &a, &token_a, PortraitId::Ky).await;
        offer(&app, &token_a, &finished, STAKE_NORMAL).await;
        let (_, created) = offer(&app, &token_b, &finished, STAKE_NORMAL).await;
        let rematch = match_row(&app, created["matchId"].as_str().expect("the rematch")).await;
        assert_eq!(rematch["portraits"], json!(["vanilla", "gary"]));
    }

    #[tokio::test(start_paused = true)]
    async fn r10043000_a_best_of_1_rematch_keeps_the_drawn_look() {
        let worn = |back: &str| json!({ "seat": seat_loadout("table-tavern", "field-none", back, "foil-none"), "cards": [] });
        let drawn = json!({
            "portraits": ["gary", "vanilla"],
            "loadouts": [worn("card-back-starfield"), worn("card-back-standard")],
        });
        let (app, a, _, finished, token_a, token_b, _) = finished_pair("drawn-rematch", drawn).await;
        // Two others marked since: a draw would bring one of them.
        pick_favorite(&app, &a, &token_a, PortraitId::Ky).await;
        own_portraits(&app, &a, &[PortraitId::Yile]).await;
        let picks = json!({ "groups": { "cosmetics": { "at": 2, "values": {
            "portrait": "portrait-ky", "cardBack": "card-back-lacquer",
        } } } });
        assert_eq!(request(&app, "PUT", "/api/settings", &token_a, Some(picks)).await.0, 200);
        for (kind, ids) in [
            ("portrait", ["portrait-ky", "portrait-yile"]),
            ("cardBack", ["card-back-lacquer", "card-back-standard"]),
        ] {
            let marked = json!({ "kind": kind, "ids": ids });
            let (status, body) =
                request(&app, "PUT", "/api/cosmetics/favorites", &token_a, Some(marked)).await;
            assert_eq!(status, 200, "{body}");
        }
        offer(&app, &token_a, &finished, STAKE_NORMAL).await;
        let (_, created) = offer(&app, &token_b, &finished, STAKE_NORMAL).await;
        let rematch = match_row(&app, created["matchId"].as_str().expect("the rematch")).await;
        assert_eq!(rematch["portraits"], json!(["vanilla", "gary"]));
        assert_eq!(rematch["loadouts"][0]["seat"]["cardBack"], "card-back-standard");
        assert_eq!(rematch["loadouts"][1]["seat"]["cardBack"], "card-back-starfield");
    }

    #[tokio::test(start_paused = true)]
    async fn r10040000_an_all_random_rematch_brings_the_favorite() {
        let (app, a, b, finished, token_a, token_b, _) = finished_pair("hero-random", json!({})).await;
        paired_tickets(&app, &finished, [&a, &b], "random").await;
        pick_favorite(&app, &a, &token_a, PortraitId::Ky).await;
        offer(&app, &token_a, &finished, STAKE_NORMAL).await;
        let (_, created) = offer(&app, &token_b, &finished, STAKE_NORMAL).await;
        let rematch = match_row(&app, created["matchId"].as_str().expect("the rematch")).await;
        let seed = rematch["seed"].as_str().expect("a seed");
        assert_eq!(rematch["players"], json!([b, a]));
        assert_eq!(
            rematch["portraits"],
            json!([pick_portrait_from_seed(&format!("{seed}:portrait:p1")), "ky"])
        );
    }

    #[tokio::test(start_paused = true)]
    async fn r1372_an_all_random_rematch_leans_the_deck_of_exactly_the_seat_whose_offer_asked() {
        let (app, a, b, finished_id, token_a, token_b, _) = finished_pair("lean-rematch", json!({})).await;
        paired_tickets(&app, &finished_id, [&a, &b], "random").await;
        // R1372: the death screen learns the rematch's mode, to offer the lean beside All Random only.
        assert_eq!(status(&app, &token_a, &finished_id).await.1["mode"], "random");

        lean_offer(&app, &token_a, &finished_id, true).await;
        offer(&app, &token_a, &finished_id, STAKE_NORMAL).await;
        let (_, created) = lean_offer(&app, &token_b, &finished_id, true).await;
        let rematch =
            match_row(&app, created["matchId"].as_str().expect("premise: the rematch was created")).await;
        let seed = rematch["seed"].as_str().expect("a seed").to_string();
        // The seats swap, so B's lean (newest) rides the new p1 and A's (none) the new p2.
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
        let (app, a, b, finished_id, token_a, token_b, _) = finished_pair("pick-rematch", json!({})).await;
        paired_tickets(&app, &finished_id, [&a, &b], "random").await;

        let (code, _) = pick_offer(&app, &token_a, &finished_id, "Boss").await;
        assert_eq!(code, 400);
        pick_offer(&app, &token_a, &finished_id, "Core").await;
        pick_offer(&app, &token_a, &finished_id, "Classic").await;
        let (_, created) = pick_offer(&app, &token_b, &finished_id, "Meditative").await;
        let rematch =
            match_row(&app, created["matchId"].as_str().expect("premise: the rematch was created")).await;
        let seed = rematch["seed"].as_str().expect("a seed").to_string();
        // The seats swap, so B's Meditative rides the new p1 and A's Classic the new p2.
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
        let (app, a, b, finished_id, token_a, token_b, finished) = finished_pair("lean-bo1", json!({})).await;
        paired_tickets(&app, &finished_id, [&a, &b], "bo1").await;
        assert_eq!(status(&app, &token_a, &finished_id).await.1["mode"], "bo1");

        lean_offer(&app, &token_a, &finished_id, true).await;
        let (_, created) = lean_offer(&app, &token_b, &finished_id, true).await;
        let rematch = match_row(&app, created["matchId"].as_str().expect("the rematch")).await;
        assert_eq!(rematch["decks"], json!([finished["decks"][1].clone(), finished["decks"][0].clone()]));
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

    fn ttl() -> Duration {
        Duration::from_millis(u64::try_from(REMATCH_OFFER_TTL_MS).expect("a ttl"))
    }

    #[tokio::test(start_paused = true)]
    async fn r2685000_an_offer_outside_the_matchs_window_records_nothing() {
        let (app, _, _, finished, token_a, token_b, _) = finished_pair("r2685-late", json!({})).await;

        // A offered inside the window; one millisecond past it B's offer is the first the server reads: it
        // lapses silently, so no game is made and A's offer is gone.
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

        // A finished row with no end is outside every window (R1285000): it takes no offer and keeps nothing.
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
        let (app, a, b, finished, token_a, token_b, _) = finished_pair("r2685-refresh", json!({})).await;
        paired_tickets(&app, &finished, [&a, &b], "bo1").await;
        let minutes = |count: u64| Duration::from_secs(60 * count);

        // Minute 1: A offers and leaves. Minute 9: B offers other stakes (fresh under a shared clock). Minute
        // 11: B asks A's stakes, past A's ten minutes from the match's end.
        tokio::time::advance(minutes(1)).await;
        assert_eq!(offer(&app, &token_a, &finished, STAKE_NORMAL).await.1["matchId"], Value::Null);
        tokio::time::advance(minutes(8)).await;
        assert_eq!(offer(&app, &token_b, &finished, STAKE_DOUBLE).await.1["matchId"], Value::Null);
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
        let ended = now_ms() - REMATCH_OFFER_TTL_MS + 1;
        finished_match(&app, &finished, &a, &b, json!({ "finishedAt": ended })).await;
        paired_tickets(&app, &finished, [&a, &b], "bo1").await;

        offer(&app, &token_a, &finished, STAKE_NORMAL).await;
        let (_, created) = offer(&app, &token_b, &finished, STAKE_NORMAL).await;
        let rematch = created["matchId"].clone();
        assert_ne!(rematch, Value::Null);
        let live = live_ids(&app).await;
        assert_eq!(live, vec![rematch.clone()]);

        // The window has closed: a retried offer and a poll still find the one game, and the late offer
        // neither makes a second nor changes the entry.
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

// Creation guards: the flags point at the created row, and a seat in another game is never stolen
// (`profiles_current_match_id_fkey` on Postgres)

mod rematch_creation_guards {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn flags_the_seats_only_once_the_row_exists_which_the_foreign_key_demands() {
        let (app, a, b, finished, token_a, token_b, _) = finished_pair("fk-order", json!({})).await;
        paired_tickets(&app, &finished, [&a, &b], "bo1").await;

        offer(&app, &token_a, &finished, STAKE_NORMAL).await;
        // Postgres refuses `current_match_id` pointing at no row; the fake does not, so the order of the
        // store's calls stands in for the foreign key: no flag before the row is written.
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
        assert!(created_at < flagged_at, "a seat was flagged before its match row existed: {calls:?}");
        assert_eq!(in_match_of(&app, &a).await, json!(created_id));
        assert_eq!(in_match_of(&app, &b).await, json!(created_id));
    }

    #[tokio::test(start_paused = true)]
    async fn refuses_with_409_when_a_seat_found_another_game_creating_nothing() {
        let (app, a, b, finished, token_a, token_b, _) = finished_pair("seat-taken", json!({})).await;
        q!(app, profiles_set_in_match(&a, Some("match-elsewhere")));

        offer(&app, &token_a, &finished, STAKE_NORMAL).await;
        let (code, refused) = offer(&app, &token_b, &finished, STAKE_NORMAL).await;
        assert_eq!(code, 409);
        assert_eq!(refused["error"]["code"], "already_in_match");
        assert!(live_ids(&app).await.is_empty());
        assert_eq!(in_match_of(&app, &a).await, json!("match-elsewhere"));
        assert_eq!(in_match_of(&app, &b).await, Value::Null);
    }

    #[tokio::test(start_paused = true)]
    async fn a_ranked_rematch_can_itself_spawn_a_double_while_an_unranked_rematch_stays_undoubled() {
        let (app, a, b, finished, token_a, token_b, _) = finished_pair("chained", json!({})).await;
        paired_tickets(&app, &finished, [&a, &b], "bo1").await;

        offer(&app, &token_a, &finished, STAKE_NORMAL).await;
        let (_, first) = offer(&app, &token_b, &finished, STAKE_NORMAL).await;
        let chained = first["matchId"].as_str().expect("a match id").to_string();
        q!(app, matches_finish(&chained, now_ms()));
        q!(app, profiles_set_in_match(&a, None));
        q!(app, profiles_set_in_match(&b, None));
        // R1523000: the ending written straight into the store, read as a restart would read it.
        jackioh_server::seats::hydrate(&app).await.expect("the ledger reads the store");

        offer(&app, &token_a, &chained, STAKE_DOUBLE).await;
        let (_, second) = offer(&app, &token_b, &chained, STAKE_DOUBLE).await;
        let second_id = second["matchId"].as_str().expect("a match id").to_string();
        let doubled = match_row(&app, &second_id).await;
        assert_eq!(doubled["ranked"], true);
        assert_eq!(doubled["stake"], json!(STAKE_DOUBLE));

        q!(app, profiles_set_in_match(&a, None));
        q!(app, profiles_set_in_match(&b, None));
        jackioh_server::seats::hydrate(&app).await.expect("the ledger reads the store");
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
        let (app, _, _, finished, token_a, _, _) =
            finished_pair("unfinished", json!({ "status": "live", "finishedAt": null })).await;

        let (code, refused) = offer(&app, &token_a, &finished, STAKE_NORMAL).await;
        assert_eq!(code, 422);
        assert_eq!(refused["error"]["code"], "match_not_finished");
    }

    #[tokio::test(start_paused = true)]
    async fn a_series_game_is_refused_whatever_its_status() {
        let (app, a, b, finished, token_a, _, _) = finished_pair("series-game", json!({})).await;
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

        let (code, read) = status(&app, &token_a, &finished).await;
        assert_eq!(code, 422);
        assert_eq!(read["error"]["code"], "series_game");
    }

    #[tokio::test(start_paused = true)]
    async fn a_daily_matchs_status_is_409_daily() {
        let (app, a, b, finished, token_a, _, _) = finished_pair("daily-status", json!({})).await;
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
        let refusal = json!({ "error": { "code": "daily", "message": "A daily game's rematch is a new daily challenge." } });
        assert_eq!(body, refusal);
    }

    #[tokio::test(start_paused = true)]
    async fn a_bad_stakes_value_is_a_400() {
        let (app, _, _, finished, token_a, _, _) = finished_pair("bad-stakes", json!({})).await;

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

        let gone = format!("{finished}-no-actor");
        finished_match(&app, &gone, &a, &b, json!({})).await;
        assert_eq!(status(&app, &token_a, &gone).await.1["opponentHere"], false);

        start_live(&app, &finished, &a, &b).await;
        let (p1, _p1_frames) = Socket::channel();
        let (p2, _p2_frames) = Socket::channel();
        app.matches.attach(&app, &finished, &a, p1.clone()).await.expect("A attaches");
        app.matches.attach(&app, &finished, &b, p2.clone()).await.expect("B attaches");
        q!(app, matches_finish(&finished, now_ms()));
        settle().await;
        assert_eq!(status(&app, &token_a, &finished).await.1["opponentHere"], true);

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

        assert_eq!(
            app.matches.presence_of(match_id).map(|seats| to_json(&seats)),
            Some(json!({ "p1": false, "p2": false }))
        );
        assert!(app.matches.presence_of("no-such-match").is_none());

        let (p1, _p1_frames) = Socket::channel();
        let (p2, _p2_frames) = Socket::channel();
        app.matches.attach(&app, match_id, &a, p1.clone()).await.expect("A attaches");
        app.matches.attach(&app, match_id, &b, p2.clone()).await.expect("B attaches");
        settle().await;
        assert_eq!(
            app.matches.presence_of(match_id).map(|seats| to_json(&seats)),
            Some(json!({ "p1": true, "p2": true }))
        );

        p2.transport_closed();
        settle().await;
        assert_eq!(
            app.matches.presence_of(match_id).map(|seats| to_json(&seats)),
            Some(json!({ "p1": true, "p2": false }))
        );

        app.matches.stop(match_id).await;
        assert!(app.matches.presence_of(match_id).is_none());
    }

    #[tokio::test(start_paused = true)]
    async fn the_status_reads_the_same_before_and_after_the_reaper_drops_the_finished_actor() {
        let app = test_app().await;
        let (a, b, finished) = names("presence-reaped");
        let token_a = active_profile(&app, &a, 1000.0).await;
        let token_b = active_profile(&app, &b, 1000.0).await;
        start_live(&app, &finished, &a, &b).await;
        let (p1, _p1_frames) = Socket::channel();
        let (p2, _p2_frames) = Socket::channel();
        app.matches.attach(&app, &finished, &a, p1.clone()).await.expect("A attaches");
        app.matches.attach(&app, &finished, &b, p2.clone()).await.expect("B attaches");
        settle().await;

        let actor = app.matches.actor_for(&app, &finished).await.expect("the live actor");
        let reply =
            actor.submit(PlayerId::P1, "presence-reaped-concede".to_string(), ActionBody::Concede).await;
        assert_eq!(to_json(&reply)["type"], "ack");
        actor.idle().await;
        let window_end = actor.finished_at().expect("the concede finished the match") + REMATCH_OFFER_TTL_MS;
        drop(actor);
        assert_eq!(match_row(&app, &finished).await["status"], "finished");
        offer(&app, &token_a, &finished, STAKE_NORMAL).await;

        assert!(app.matches.reap_finished(window_end).await.is_empty());
        assert_eq!(status(&app, &token_a, &finished).await.1["opponentHere"], true);

        p1.transport_closed();
        p2.transport_closed();
        settle().await;
        let before = (status(&app, &token_a, &finished).await.1, status(&app, &token_b, &finished).await.1);
        assert_eq!(before.0["opponentHere"], false);
        assert_eq!(before.1["opponentOffer"], json!(STAKE_NORMAL));

        assert_eq!(app.matches.reap_finished(window_end + 1).await, vec![finished.clone()]);
        assert!(app.matches.presence_of(&finished).is_none());
        let after = (status(&app, &token_a, &finished).await.1, status(&app, &token_b, &finished).await.1);
        assert_eq!(after, before);

        let (_, created) = offer(&app, &token_b, &finished, STAKE_NORMAL).await;
        assert_ne!(created["matchId"], Value::Null);
    }

    /// An offer past its window stays while the finished match is held, and goes with the actor, which the
    /// reaper lets go past its window even with both sockets open (R3694000).
    #[tokio::test(start_paused = true)]
    async fn an_offer_outlives_its_window_while_the_finished_match_is_held() {
        let app = test_app().await;
        let (a, b, finished) = names("swept-held");
        let token_a = active_profile(&app, &a, 1000.0).await;
        active_profile(&app, &b, 1000.0).await;
        start_live(&app, &finished, &a, &b).await;
        let (p1, _p1_frames) = Socket::channel();
        let (p2, _p2_frames) = Socket::channel();
        app.matches.attach(&app, &finished, &a, p1.clone()).await.expect("A attaches");
        app.matches.attach(&app, &finished, &b, p2.clone()).await.expect("B attaches");
        settle().await;

        let actor = app.matches.actor_for(&app, &finished).await.expect("the live actor");
        let reply = actor.submit(PlayerId::P1, "swept-held-concede".to_string(), ActionBody::Concede).await;
        assert_eq!(to_json(&reply)["type"], "ack");
        actor.idle().await;
        let window_end = actor.finished_at().expect("the concede finished the match") + REMATCH_OFFER_TTL_MS;
        drop(actor);
        offer(&app, &token_a, &finished, STAKE_NORMAL).await;
        let late = window_end + REMATCH_OFFER_TTL_MS;

        assert_eq!(sweep_rematch_offers(&app, late), 0);
        assert_eq!(status(&app, &token_a, &finished).await.1["youOffered"], json!(STAKE_NORMAL));

        assert_eq!(app.matches.reap_finished(late).await, vec![finished.clone()]);
        assert!(!p1.is_open() && !p2.is_open());
        assert_eq!(sweep_rematch_offers(&app, late), 1);
        assert_eq!(rematch_offer_count(&app), 0);
    }
}

// R1442 — the offers among the finished match's play telemetry

mod r1442_rematch_signals {
    use super::*;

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
        let (app, a, b, finished, token_a, token_b, _) = finished_pair("signals", json!({})).await;
        paired_tickets(&app, &finished, [&a, &b], "bo1").await;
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

/// R890000, the rematch half: a seat taken mid-start voids the rematch instead of seating a player twice,
/// and the taken seat keeps the game it found.
mod r890000_a_seat_taken_mid_start {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r890000_seat_taken_mid_start_voids_the_rematch() {
        let (app, a, b, finished, token_a, token_b, _) = finished_pair("seat-race", json!({})).await;
        offer(&app, &token_a, &finished, STAKE_NORMAL).await;

        // The loser finds another game between the rematch's start and its flags: the second seat claim
        // loses. The seats swap, so `b` is flagged first as the new p1 and `a` is the seat taken mid-start.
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
        assert_eq!(claims.load(Ordering::SeqCst), 2, "the winner was flagged before the race");
        assert!(live_ids(&app).await.is_empty());
        assert_eq!(in_match_of(&app, &a).await, json!("r89-elsewhere"));
        assert_eq!(in_match_of(&app, &b).await, Value::Null);
    }
}

mod a_failed_seat_flag_write {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_failed_seat_flag_write_voids_the_rematch_and_frees_the_offer() {
        let (app, a, b, finished, token_a, token_b, _) = finished_pair("flag-fails", json!({})).await;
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

    /// The catalog version the finished matches below were played on: an earlier one this build carries.
    const PLAYED_ON: &str = "v-before-the-patch";

    /// Carries `PLAYED_ON` as this build carries a shipped version (R767000), so only the refusal stops one.
    fn carry_played_on() {
        jackioh_cards::register_all();
        register_shipped(vec![ShippedCatalog::new(
            PLAYED_ON,
            jackioh_cards::CATALOG.clone(),
            IndexMap::new(),
        )]);
    }

    fn assert_cards_changed(app: &App, code: u16, body: &Value) {
        assert_eq!(code, 409, "{body}");
        assert_eq!(body["error"]["code"], "update_required", "{body}");
        assert_eq!(body["error"]["message"], "The cards changed since this game. Start a new one.", "{body}");
        assert_eq!(
            body["error"]["details"],
            json!({ "expected": app.catalog.version, "received": PLAYED_ON }),
            "{body}"
        );
    }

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
        assert!(app.env.ladder_bots, "premise: a bot offers only while LADDER_BOTS is on");
        carry_played_on();
        let (a, b, finished) = names("patched-bot");
        let token_a = active_profile(&app, &a, 1000.0).await;
        active_profile(&app, &b, 1000.0).await;
        finished_match(&app, &finished, &a, &b, json!({ "catalogVersion": PLAYED_ON })).await;
        paired_tickets(&app, &finished, [&a, &b], "bo1").await;

        let (code, body) = offer(&app, &token_a, &finished, STAKE_NORMAL).await;
        assert_cards_changed(&app, code, &body);

        let error = match offer_for_bot(&app, &finished, PlayerId::P2, STAKE_NORMAL).await {
            Err(error) => error,
            Ok(made) => panic!("a bot's offer across a patch was taken: {made:?}"),
        };
        assert_eq!(error.code, ApiErrorCode::UpdateRequired);
        assert_eq!(error.details, Some(json!({ "expected": app.catalog.version, "received": PLAYED_ON })));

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
                { "seat": seat_loadout("table-felt", "field-rain", "card-back-lacquer", "foil-rainbow"), "cards": [] },
                { "seat": seat_loadout("table-tavern", "field-none", "card-back-standard", "foil-none"), "cards": [] },
            ] }),
        )
        .await;
        paired_tickets(&app, &finished_id, [&a, &b], "bo1").await;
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
        // The deck slots are the finished seat's, carried into the swapped seat; the foil is neither the
        // finished seat's nor the account's, but the default.
        assert_eq!(
            rematch["loadouts"][0]["seat"],
            seat_loadout("table-tavern", "field-none", "card-back-standard", "foil-none")
        );
        assert_eq!(
            rematch["loadouts"][1]["seat"],
            seat_loadout("table-felt", "field-rain", "card-back-lacquer", "foil-none")
        );
    }

    #[tokio::test(start_paused = true)]
    async fn r1834002_a_rematch_of_a_match_from_before_loadouts_wears_the_accounts_picks() {
        let (app, a, b, finished_id, token_a, token_b, _) = finished_pair("plain-rematch", json!({})).await;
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
        assert_eq!(
            rematch["loadouts"][0]["seat"],
            seat_loadout("table-wood", "field-none", "card-back-standard", "foil-none")
        );
    }
}

// R1989000 — a rematch swaps the seats of the match it follows

/// R1989000, the rematch half: the new match seats the finished match's previous P2 as P1, with
/// their deck, portrait, slots and lean, at normal and at double stakes.
mod r1989000_the_rematch_swaps_the_seats {
    use super::*;

    async fn rematched(app: &Arc<App>, prefix: &str, stakes: i32) -> (Value, Value) {
        let (a, b, finished_id) = names(prefix);
        let token_a = active_profile(app, &a, 1000.0).await;
        let token_b = active_profile(app, &b, 1000.0).await;
        let finished =
            finished_match(app, &finished_id, &a, &b, json!({ "portraits": ["gary", "timmy"] })).await;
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
        assert_eq!(rematch["decks"], json!([finished["decks"][1].clone(), finished["decks"][0].clone()]));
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
        assert_eq!(rematch["players"], json!([b, a]));
        assert_eq!(rematch["decks"], json!([finished["decks"][1].clone(), finished["decks"][0].clone()]));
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
                    format: None,
                    automated: (false, false),
                    jlards_complexity: None,
                },
            )
            .await
            .expect("the match starts");
        let (p1, p2) = (create_fake_socket(), create_fake_socket());
        app.matches.attach(app, match_id, a, p1.socket()).await.expect("A attaches");
        app.matches.attach(app, match_id, b, p2.socket()).await.expect("B attaches");
        settle().await;
        q!(app, matches_finish(match_id, now_ms()));
        settle().await;
        p1.clear();
        p2.clear();
        (p1, p2)
    }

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

        let p1 = create_fake_socket();
        app.matches.attach(&app, &match_id, &a, p1.socket()).await.expect("A attaches");
        settle().await;
        assert_eq!(frames(&p1), vec![frame(json!(null), json!(null), false, json!(null))]);
        let types: Vec<Value> = p1.messages().iter().map(|message| message["type"].clone()).collect();
        let portraits = types.iter().position(|kind| kind == "portraits").expect("portraits");
        let rematch = types.iter().position(|kind| kind == "rematch").expect("rematch");
        assert!(portraits < rematch, "{types:?}");
        p1.clear();

        let p2 = create_fake_socket();
        app.matches.attach(&app, &match_id, &b, p2.socket()).await.expect("B attaches");
        settle().await;
        assert_eq!(frames(&p2), vec![frame(json!(null), json!(null), true, json!(null))]);
        assert_eq!(frames(&p1), vec![frame(json!(null), json!(null), true, json!(null))]);
    }

    #[tokio::test(start_paused = true)]
    async fn r3213000_an_offer_pushes_one_frame_to_each_seat_holding_only_its_own_view() {
        let app = test_app().await;
        let (a, b, match_id) = names("frames-offer");
        let token_a = active_profile(&app, &a, 1000.0).await;
        active_profile(&app, &b, 1000.0).await;
        let (p1, p2) = held_match(&app, &match_id, &a, &b, false).await;

        let (code, _) = lean_offer(&app, &token_a, &match_id, true).await;
        assert_eq!(code, 200);
        settle().await;
        assert_eq!(frames(&p1), vec![frame(json!(STAKE_NORMAL), json!(null), true, json!(null))]);
        assert_eq!(frames(&p2), vec![frame(json!(null), json!(STAKE_NORMAL), true, json!(null))]);
        for pushed in [&frames(&p1)[0], &frames(&p2)[0]] {
            let mut keys: Vec<&String> = pushed.as_object().expect("an object").keys().collect();
            keys.sort();
            assert_eq!(keys, ["matchId", "mode", "opponentHere", "opponentOffer", "type", "v", "youOffered"]);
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
        assert_eq!(frames(&p1), vec![frame(json!(STAKE_NORMAL), json!(STAKE_NORMAL), true, rematch.clone())]);
        assert_eq!(frames(&p2), vec![frame(json!(STAKE_NORMAL), json!(STAKE_NORMAL), true, rematch)]);
    }

    #[tokio::test(start_paused = true)]
    async fn r3213000_a_decline_at_the_other_stakes_pushes_one_frame_to_each_seat() {
        let app = test_app().await;
        let (a, b, match_id) = names("frames-decline");
        let token_a = active_profile(&app, &a, 1000.0).await;
        let token_b = active_profile(&app, &b, 1000.0).await;
        let (p1, p2) = held_match(&app, &match_id, &a, &b, true).await;

        assert_eq!(offer(&app, &token_a, &match_id, STAKE_DOUBLE).await.0, 200);
        settle().await;
        p1.clear();
        p2.clear();
        let (code, made) = offer(&app, &token_b, &match_id, STAKE_NORMAL).await;
        assert_eq!((code, made["matchId"].clone()), (200, json!(null)));
        settle().await;
        assert_eq!(frames(&p1), vec![frame(json!(STAKE_DOUBLE), json!(STAKE_NORMAL), true, json!(null))]);
        assert_eq!(frames(&p2), vec![frame(json!(STAKE_NORMAL), json!(STAKE_DOUBLE), true, json!(null))]);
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

        // At the first seat flag the game has started and neither seat is flagged: the book is read then,
        // and the finished match's actor pushes its seats a frame then.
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
                (seen[home].you_offered, seen[home].opponent_offer, seen[home].match_id.clone()),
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
        assert_eq!(frames(&p1), vec![frame(json!(STAKE_NORMAL), json!(null), false, json!(null))]);
    }
}

// R8804000 — a match with a bot token's seat offers no rematch

mod r8804000_a_token_s_seat {
    use super::*;
    use crate::support::common::{bot_app, mint_bot};
    use crate::support::socket::{FakeSocket, create_fake_socket};
    use crate::support::store::account;
    use jackioh_server::actor::ws_server::{MatchCredential, handle_match_socket};
    use jackioh_server::bot_api::people_store::{PeopleSeatKind, PeopleSeatRow};
    use jackioh_server::bot_api::store::BotStandingUpdate;
    use jackioh_shared::bot_conduct::BotStanding;

    fn marked(automated: (bool, bool)) -> Value {
        let seat = |automated: bool| {
            json!({
                "seat": seat_loadout("table-felt", "field-none", "card-back-standard", "foil-none"),
                "cards": [],
                "automated": automated,
            })
        };
        json!([seat(automated.0), seat(automated.1)])
    }

    #[tokio::test(start_paused = true)]
    async fn r8804000_a_match_with_a_token_s_seat_refuses_offers_and_the_status_with_409() {
        let app = test_app().await;
        let (a, b, _) = names("token-seat");
        let token_a = active_profile(&app, &a, 1000.0).await;
        let token_b = active_profile(&app, &b, 1000.0).await;
        let stranger = active_profile(&app, "token-seat-c", 1000.0).await;
        let mut rows = Vec::new();
        for automated in [(true, false), (false, true), (true, true)] {
            for ranked in [true, false] {
                rows.push(json!({ "ranked": ranked, "loadouts": marked(automated) }));
            }
        }
        rows.push(json!({ "catalogVersion": "0.0.1", "loadouts": marked((false, true)) }));
        for (at, extra) in rows.into_iter().enumerate() {
            let finished = format!("token-seat-{at}");
            finished_match(&app, &finished, &a, &b, extra.clone()).await;
            for stakes in [STAKE_NORMAL, STAKE_DOUBLE] {
                for token in [&token_a, &token_b] {
                    let (code, body) = offer(&app, token, &finished, stakes).await;
                    assert_eq!(code, 409, "{extra}: {body}");
                    assert_eq!(body["error"]["code"], "automated_seat", "{extra}: {body}");
                }
            }
            for token in [&token_a, &token_b] {
                let (code, body) = status(&app, token, &finished).await;
                assert_eq!(code, 409, "{extra}: {body}");
                assert_eq!(body["error"]["code"], "automated_seat", "{extra}: {body}");
            }
            assert_eq!(offer(&app, &stranger, &finished, STAKE_NORMAL).await.0, 404);
            assert_eq!(status(&app, &stranger, &finished).await.0, 404);
        }
        assert_eq!(rematch_offer_count(&app), 0);
        assert!(live_ids(&app).await.is_empty());
        assert_eq!(in_match_of(&app, &a).await, Value::Null);
        assert_eq!(in_match_of(&app, &b).await, Value::Null);

        // The premise: the same row with neither seat marked takes the offer.
        finished_match(&app, "token-seat-none", &a, &b, json!({ "loadouts": marked((false, false)) })).await;
        assert_eq!(offer(&app, &token_a, "token-seat-none", STAKE_NORMAL).await.0, 200);
        assert_eq!(rematch_offer_count(&app), 1);
    }

    async fn connect(app: &Arc<App>, match_id: &str, credential: MatchCredential) -> FakeSocket {
        let socket = create_fake_socket();
        let uri: axum::http::Uri = format!("/ws/match?matchId={match_id}").parse().expect("a uri");
        handle_match_socket(app, &socket.socket(), &uri, credential).await;
        settle().await;
        socket
    }

    /// The `rematch` frames each seat was sent over a match's greeting, arrivals, end and leaving, P1's
    /// seat a token's when `automated`.
    async fn frames_over_a_match(automated: bool) -> (usize, usize) {
        let (app, owner) = bot_app().await;
        let rival = account(&app, 2, "Rival").await;
        let token = mint_bot(&app, &owner, &["play:casual", "account:read"]).await;
        let match_id = "00000000-0000-4000-8000-000000008804";
        let (one, two) = real_decks();
        let input = from(json!({
            "matchId": match_id,
            "seed": "seed-token-frames",
            "catalogVersion": app.catalog.version,
            "ranked": false,
            "seats": [
                { "profileId": owner.id, "player": "p1", "deck": one },
                { "profileId": rival.id, "player": "p2", "deck": two },
            ],
            "automated": [automated, false],
        }));
        app.matches.start(&app, input).await.expect("the match starts");
        for profile_id in [&owner.id, &rival.id] {
            q!(app, profiles_set_in_match(profile_id, Some(match_id)));
        }
        if automated {
            // R7861000, R7862009: the seat takes only its bound token, off probation.
            let bound = q!(app, bot_tokens_list(&owner.id)).into_iter().next().expect("the minted token");
            let qualified = BotStandingUpdate {
                standing: BotStanding::Good,
                strikes: 0,
                suspended_until: None,
                standing_since: 0,
                reasons: Vec::new(),
            };
            q!(app, bot_standing_set(&bound.id, &qualified));
            q!(
                app,
                bot_people_seats_insert(&PeopleSeatRow {
                    match_id: Some(match_id.to_string()),
                    series_id: None,
                    profile_id: owner.id.clone(),
                    token_id: bound.id,
                    kind: PeopleSeatKind::Casual,
                    created_at: 0,
                })
            );
        }
        let credential = if automated {
            MatchCredential::Bot { token, address: "127.0.0.1".to_string() }
        } else {
            MatchCredential::Bearer(Some(owner.token.clone()))
        };
        let p1 = connect(&app, match_id, credential).await;
        let p2 = connect(&app, match_id, MatchCredential::Bearer(Some(rival.token.clone()))).await;
        for socket in [&p1, &p2] {
            assert!(
                !socket.of_type("portraits").is_empty(),
                "both seats were greeted: {:?}",
                socket.close_reason()
            );
        }
        p2.receive_json(json!({ "type": "action", "action": { "type": "concede", "nonce": "give-up" } }));
        settle().await;
        let actor = app.matches.get(match_id).expect("the match's actor");
        assert!(actor.engine_state().result.is_some(), "the match ended");
        actor.tell_rematch();
        settle().await;
        let of_p1 = p1.of_type("rematch").len();
        p1.drop();
        settle().await;
        (of_p1, p2.of_type("rematch").len())
    }

    #[tokio::test(start_paused = true)]
    async fn r8804000_a_match_with_a_token_s_seat_is_sent_no_rematch_frame() {
        assert_eq!(frames_over_a_match(true).await, (0, 0));
        // Between two people: a greeting and an arrival or a leaving, and the book's telling, at least.
        let (p1, p2) = frames_over_a_match(false).await;
        assert!(p1 >= 3 && p2 >= 3, "{p1} {p2}");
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

    const STUCK: Duration = Duration::from_secs(20);

    /// A and B's finished match and A's offer; B's equal offer is then cut off while its create is held at
    /// its first `method` call, which fails when `fail` once the hold lets go.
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
                release_rx.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).recv_timeout(STUCK).ok();
                if fail {
                    return Err(StoreError::Other("the database hiccuped".to_string()));
                }
            }
            Ok(())
        }));

        let (offering, token, at) = (Arc::clone(app), token_b.clone(), finished.clone());
        let request = tokio::spawn(async move { offer(&offering, &token, &at, STAKE_NORMAL).await });
        entered.recv_timeout(STUCK).expect("the create reached the store");
        request.abort();
        assert!(request.await.is_err(), "the request was not cut off");
        release.send(()).expect("the create waits on the test");
        tokio::time::timeout(STUCK, all_started(app)).await.expect("the create ran to its end");
        fake_lock(app).await.on_call = None;
        (a, b, token_a, token_b, finished)
    }

    async fn assert_made(app: &Arc<App>, a: &str, b: &str, token_a: &str, token_b: &str, finished: &str) {
        let (code, seen) = status(app, token_a, finished).await;
        assert_eq!(code, 200, "{seen}");
        let id = seen["matchId"].as_str().expect("the rematch is named").to_string();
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
        assert!(live_ids(&app).await.is_empty());
        assert!(app.matches.live().is_empty());
        for who in [&a, &b] {
            assert_eq!(in_match_of(&app, who).await, Value::Null, "{who}");
            assert_eq!(app.seats.of(who), None, "{who}");
        }
        assert_eq!(status(&app, &token_a, &finished).await.1["matchId"], Value::Null);
        let (code, created) = offer(&app, &token_b, &finished, STAKE_NORMAL).await;
        assert_eq!(code, 200, "{created}");
        assert!(created["matchId"].is_string(), "{created}");
        assert_made(&app, &a, &b, &token_a, &token_b, &finished).await;
    }
}

// R6370000 — a rematch plays the finished match's format

mod r6370000_a_rematch_s_format {
    use super::*;
    use jackioh_engine::FormatPick;
    use jackioh_server::actor::engine::deal_random_deck_in;
    use jackioh_shared::formats::resolve_format;

    #[tokio::test(start_paused = true)]
    async fn r6370000_a_rematch_plays_the_format_the_finished_match_played() {
        // The finished match paired two `random` tickets, so it played the format its seed drew.
        let (_, _, finished_id) = names("format-rematch");
        let drawn =
            match resolve_format(FormatPick::Random, FormatPick::Random, &format!("seed-{finished_id}")) {
                Some(FormatPick::Format(format)) => format,
                other => panic!("two randoms play a format, not {other:?}"),
            };
        let (app, a, b, finished_id, token_a, token_b, _) =
            finished_pair("format-rematch", json!({ "format": drawn })).await;
        paired_tickets(&app, &finished_id, [&a, &b], "random").await;
        {
            let mut data = fake_lock(&app).await;
            for ticket in data.tables.tickets.iter_mut() {
                ticket.format = FormatPick::Random;
            }
        }

        offer(&app, &token_a, &finished_id, STAKE_NORMAL).await;
        let (_, created) = offer(&app, &token_b, &finished_id, STAKE_NORMAL).await;
        let rematch_id = created["matchId"].as_str().expect("premise: the rematch was created").to_string();
        let rematch = match_row(&app, &rematch_id).await;
        assert_eq!(rematch["mode"], "random");
        assert_eq!(rematch["format"], json!(drawn), "the finished match's format, not one drawn again");
        let seed = rematch["seed"].as_str().expect("a seed").to_string();
        assert_eq!(
            rematch["decks"],
            json!([
                deal_random_deck_in(&format!("{seed}:p1-deck"), None, Some(drawn)),
                deal_random_deck_in(&format!("{seed}:p2-deck"), None, Some(drawn)),
            ])
        );
        for deck in rematch["decks"].as_array().expect("two decks") {
            for id in deck.as_array().expect("a deck") {
                let set = jackioh_cards::CATALOG.get(id.as_str().expect("an id")).expect("a card").set;
                assert!(drawn.holds(set), "{id} is of {set}, outside {drawn}");
            }
        }
    }
}
