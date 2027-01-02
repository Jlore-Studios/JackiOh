//! B33, B34, B41, B42 (#936, .fullsend/SPEC.md S6): Duos co-op rooms over HTTP (B1, B2).
//! Covers room lifecycle: creation, joining, capacity (409), deletion, live matches, and replays.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};

use jackioh_engine::pick_portrait_from_seed;
use jackioh_engine::wire::{DuosActionBody, DuosSeat};
use jackioh_server::api::queue::{e2e_seat_count, e2e_seed_count, try_pair};
use jackioh_server::api::rematch::STAKE_NORMAL;
use jackioh_server::app::{App, now_ms};
use jackioh_server::config::{
    BOT_FALLBACK_MAX_SECONDS, CODE_ALPHABET, DUOS_ROOM_TTL_MS, JLORE_COOP_LOSS, MATCH_ACTION_RETENTION_DAYS,
    MATCH_CEILING_MS, MAX_OPEN_ROOMS_PER_HOST, MAX_SAVED_DECKS, REPLAY_REQUESTS_PER_MINUTE, ROOM_CODE_LENGTH,
};
use jackioh_server::db::store::{BotDeck, CollectionEntry, NewBot};
use jackioh_server::duos::registry;
use jackioh_server::duos::store::{DuosActionRow, DuosMatch, DuosRoom};
use jackioh_server::economy::store::JloreReason;

use crate::support::common::{api, api_expect, code_is, millis, seeded};
use crate::support::deps::{TestAppOptions, call, empty_test_app, test_app_with};
use crate::support::engine::playable;
use crate::support::store::Account;
use crate::support::store::{advance, fake, from, store, uuid};

const AT: i64 = 1_700_000_000_000;

const DUOS_CODE_CHARS: usize = 6;

const MS_PER_SECOND: i64 = 1000;
const MS_PER_DAY: i64 = 86_400_000;

const BOT: &str = "bot-ladder";

async fn account(app: &Arc<App>, n: u32, base: &str) -> Account {
    seeded(app, n, base, "active").await
}

fn deck() -> Vec<String> {
    let size = usize::try_from(jackioh_engine::config::DECK_SIZE).expect("a deck size");
    playable()[..size].to_vec()
}

async fn with_saved_deck(app: &Arc<App>, profile_id: &str, deck_id: &str) {
    with_saved_cards(app, profile_id, deck_id, &deck()).await;
}

async fn with_saved_cards(app: &Arc<App>, profile_id: &str, deck_id: &str, cards: &[String]) {
    let rows: Vec<Value> = playable().iter().map(|id| json!({ "cardId": id, "quantity": 1 })).collect();
    let entries: Vec<CollectionEntry> = from(Value::Array(rows));
    store!(app, t => t.collection_upsert_quantities(profile_id, &entries).await.expect("collection.upsertQuantities"));
    let outcome = store!(app, t => t
        .decks_upsert(
            &from(json!({
                "id": deck_id,
                "profileId": profile_id,
                "name": "co-op deck",
                "cards": cards,
                "portrait": null,
                "catalogVersion": jackioh_cards::catalog_version(),
                "createdAt": AT,
                "updatedAt": AT,
            })),
            MAX_SAVED_DECKS as _,
        )
        .await
        .expect("decks.upsert"));
    assert_eq!(serde_json::to_value(outcome).expect("an outcome"), "created");
}

async fn create(app: &Arc<App>, host: &Account, body: Value) -> (u16, Value) {
    api(app, "POST", "/api/duos/rooms", &host.token, body).await
}

async fn room(app: &Arc<App>, host: &Account) -> String {
    let (status, body) = create(app, host, json!({ "difficulty": "easy", "random": true })).await;
    assert_eq!(status, 201, "{body}");
    body["code"].as_str().expect("a room code").to_string()
}

async fn join(app: &Arc<App>, who: &Account, code: &str) -> (u16, Value) {
    api(app, "POST", &format!("/api/duos/rooms/{code}/join"), &who.token, json!({ "random": true })).await
}

async fn get_room(app: &Arc<App>, who: &Account, code: &str) -> (u16, Value) {
    api(app, "GET", &format!("/api/duos/rooms/{code}"), &who.token, Value::Null).await
}

async fn live(app: &Arc<App>, who: &Account) -> Value {
    let body = api_expect(200, app, "GET", "/api/duos/live", &who.token, Value::Null).await;
    body["matchId"].clone()
}

async fn replay(app: &Arc<App>, who: &Account, match_id: &str) -> (u16, Value) {
    api(app, "GET", &format!("/api/duos/matches/{match_id}/replay"), &who.token, Value::Null).await
}

struct Three {
    app: Arc<App>,
    host: Account,
    guest: Account,
    third: Account,
}

async fn three() -> Three {
    jackioh_cards::register_all();
    three_on(empty_test_app().await).await
}

async fn three_on(app: Arc<App>) -> Three {
    let host = account(&app, 1, "Hana").await;
    let guest = account(&app, 2, "Gus").await;
    let third = account(&app, 3, "Tess").await;
    Three { app, host, guest, third }
}

async fn with_ladder_bot() -> Three {
    jackioh_cards::register_all();
    let app = test_app_with(TestAppOptions {
        env: vec![("LADDER_BOTS".to_string(), "on".to_string())],
        skip_fixtures: true,
        ..TestAppOptions::default()
    })
    .await;
    let bot: NewBot = from(json!({
        "profileId": BOT,
        "strength": 2,
        "speed": 1.0,
        "persona": "balanced",
        "activeFromHour": 0,
        "activeHours": 24,
        "decks": [],
        "decksCatalogVersion": null,
        "createdAt": now_ms() - 30 * MS_PER_DAY,
        "seedRating": 1000.0,
    }));
    store!(app, t => t.bots_create(&bot).await.expect("bots.create"));
    let decks =
        [BotDeck { cards: deck(), portrait: pick_portrait_from_seed("bot-deck").to_string(), slots: None }];
    store!(app, t => t
        .bots_set_decks(BOT, &decks, &app.catalog.version)
        .await
        .expect("bots.setDecks"));
    three_on(app).await
}

async fn enqueue(app: &Arc<App>, who: &Account, body: Value) -> (u16, Value) {
    api(app, "POST", "/api/queue", &who.token, body).await
}

async fn room_1v1(app: &Arc<App>, who: &Account) -> String {
    let body = api_expect(200, app, "POST", "/api/rooms", &who.token, json!({ "mode": "random" })).await;
    body["code"].as_str().expect("a room code").to_string()
}

async fn join_1v1(app: &Arc<App>, who: &Account, code: &str) -> (u16, Value) {
    api(app, "POST", &format!("/api/rooms/{code}/join"), &who.token, json!({ "mode": "random" })).await
}

async fn write_ticket(app: &Arc<App>, id: &str, profile_id: &str, mode: &str, waited_ms: i64) {
    let cards = if mode == "bo1" { json!(deck()) } else { json!([]) };
    let ticket = json!({
        "id": id,
        "profileId": profile_id,
        "rating": 1000,
        "mode": mode,
        "deck": cards,
        "trio": null,
        "catalogVersion": app.catalog.version,
        "enqueuedAt": now_ms() - waited_ms,
        "status": "open",
        "matchId": null,
    });
    store!(app, t => t.tickets_insert(&from(ticket)).await.expect("tickets.insert"));
}

async fn ticket_status(app: &Arc<App>, id: &str) -> Value {
    let ticket = store!(app, t => t.tickets_get(id).await.expect("tickets.get").expect("the ticket"));
    serde_json::to_value(&ticket).expect("a ticket")["status"].clone()
}

async fn open_ticket(app: &Arc<App>, profile_id: &str) -> bool {
    store!(app, t => t
        .tickets_open_for_profile(profile_id)
        .await
        .expect("tickets.openForProfile")
        .is_some())
}

async fn in_match(app: &Arc<App>, profile_id: &str) -> Option<String> {
    store!(app, t => t
        .profiles_get_by_id(profile_id)
        .await
        .expect("profiles.getById")
        .expect("the profile")
        .in_match_id)
}

fn held_by_co_op(status: u16, body: &Value, match_id: &str) {
    assert_eq!(status, 409, "{body}");
    assert!(code_is(body, "already_in_match"), "{body}");
    assert_eq!(body["error"]["details"]["duosMatchId"], json!(match_id), "{body}");
}

impl Three {
    async fn started(&self) -> (String, String) {
        let code = room(&self.app, &self.host).await;
        let (status, body) = join(&self.app, &self.guest, &code).await;
        assert_eq!(status, 200, "{body}");
        let match_id = body["matchId"].as_str().expect("a match id").to_string();
        (code, match_id)
    }

    async fn finished(&self) -> String {
        let (_, match_id) = self.started().await;
        finish(&self.app, &match_id).await;
        match_id
    }
}

/// Both people concede through the live actor, which ends the match (B11).
async fn finish(app: &Arc<App>, match_id: &str) {
    let actor = registry(app).get(match_id).expect("the live actor");
    for (seat, nonce) in [(DuosSeat::A1, "a1-concede"), (DuosSeat::A2, "a2-concede")] {
        let answer = actor.submit(seat, nonce.to_string(), DuosActionBody::Concede).await;
        let answer = serde_json::to_value(&answer).expect("an answer");
        assert_eq!(answer["type"], "ack", "{answer}");
    }
    assert!(actor.is_finished(), "the result is written");
}

async fn stored(app: &Arc<App>, match_id: &str) -> (DuosMatch, Vec<DuosActionRow>) {
    store!(app, t => {
        let row = t.duos_matches_get(match_id).await.expect("duos.matches.get").expect("the match");
        let log = t.duos_actions(match_id).await.expect("duos.actions");
        (row, log)
    })
}

/// A copy of the finished match `from` under a new id, its log's actions as `edit` leaves them: a match
/// the server never played, to fold.
async fn copied(
    app: &Arc<App>,
    from_id: &str,
    n: u32,
    edit: impl FnOnce(&mut Value, &mut Vec<Value>),
) -> String {
    let (row, log) = stored(app, from_id).await;
    let mut row = serde_json::to_value(&row).expect("a row");
    let mut actions: Vec<Value> = log.iter().map(|entry| entry.action.clone()).collect();
    edit(&mut row, &mut actions);
    let id = uuid(n);
    row["id"] = json!(id);
    let copy: DuosMatch = from(row);
    let (result, ended_at) = (
        copy.result.clone().expect("a finished match's result"),
        copy.ended_at.expect("a finished match's end"),
    );
    store!(app, t => {
        t.duos_matches_create(&copy).await.expect("duos.matches.create");
        t.duos_matches_finish(&id, &result, ended_at).await.expect("duos.matches.finish");
        for (at, action) in actions.iter().enumerate() {
            let seq = i64::try_from(at).expect("a seq") + 1;
            let row = DuosActionRow {
                match_id: id.clone(),
                seq,
                nonce: action["nonce"].as_str().expect("a nonce").to_string(),
                action: action.clone(),
                at: ended_at,
            };
            t.duos_actions_append(&row).await.expect("duos.actions.append");
        }
    });
    id
}

fn refusal_reason(body: &Value) -> &Value {
    &body["error"]["details"]["reason"]
}

/// What the engine's ceiling ends a co-op game as, and so what the sweep writes (R1047000, R1047001).
fn ceiling_draw() -> Value {
    json!({ "outcome": "draw", "winner": null, "reason": "ceiling" })
}

// B33 — a room the host holds, a join that starts the match

mod b33_rooms {
    use super::*;

    #[tokio::test]
    async fn b33_a_room_answers_201_with_a_six_character_code_from_the_room_code_alphabet() {
        let t = three().await;

        let (status, body) = create(&t.app, &t.host, json!({ "difficulty": "easy", "random": true })).await;

        assert_eq!(status, 201, "{body}");
        let code = body["code"].as_str().expect("a room code");
        assert_eq!(code.chars().count(), DUOS_CODE_CHARS, "{code}");
        assert_eq!(code.chars().count(), ROOM_CODE_LENGTH, "{code}");
        assert!(code.chars().all(|ch| CODE_ALPHABET.contains(ch)), "{code}");
    }

    #[tokio::test]
    async fn b33_the_room_names_its_host_and_difficulty_and_no_guest_or_match_until_a_join() {
        let t = three().await;
        let (status, body) = create(&t.app, &t.host, json!({ "difficulty": "hard", "random": true })).await;
        assert_eq!(status, 201, "{body}");
        let code = body["code"].as_str().expect("a room code").to_string();

        let (status, shown) = get_room(&t.app, &t.third, &code).await;

        assert_eq!(status, 200, "{shown}");
        assert_eq!(shown["code"], json!(code));
        assert_eq!(shown["difficulty"], "hard");
        assert_eq!(shown["host"]["profileId"], json!(t.host.id));
        assert_eq!(shown["host"]["username"], json!(t.host.name));
        assert!(shown["guest"].is_null(), "{shown}");
        assert!(shown["matchId"].is_null(), "{shown}");
        assert!(live(&t.app, &t.host).await.is_null());
    }

    #[tokio::test]
    async fn b33_b41_b42_a_join_starts_the_match_with_the_host_as_a1_and_the_guest_as_a2_and_both_learn_its_id()
     {
        let t = three().await;
        let code = room(&t.app, &t.host).await;

        let (status, body) = join(&t.app, &t.guest, &code).await;

        assert_eq!(status, 200, "{body}");
        let match_id = body["matchId"].as_str().expect("a match id").to_string();
        let (status, shown) = get_room(&t.app, &t.host, &code).await;
        assert_eq!(status, 200, "{shown}");
        assert_eq!(shown["guest"]["profileId"], json!(t.guest.id));
        assert_eq!(shown["guest"]["username"], json!(t.guest.name));
        assert_eq!(shown["matchId"], json!(match_id));
        assert_eq!(live(&t.app, &t.host).await, json!(match_id));
        assert_eq!(live(&t.app, &t.guest).await, json!(match_id));
        // §13.9: a live co-op game has no replay yet, for either of its people.
        for who in [&t.host, &t.guest] {
            let (status, body) = replay(&t.app, who, &match_id).await;
            assert_eq!(status, 409, "{body}");
            assert!(body["steps"].is_null(), "{body}");
        }
    }

    #[tokio::test]
    async fn b33_a_third_account_joining_a_full_room_is_409_full() {
        let t = three().await;
        let (code, match_id) = t.started().await;

        let (status, body) = join(&t.app, &t.third, &code).await;

        assert_eq!(status, 409, "{body}");
        assert!(code_is(&body, "full"), "{body}");
        assert!(live(&t.app, &t.third).await.is_null());
        assert_eq!(get_room(&t.app, &t.host, &code).await.1["guest"]["profileId"], json!(t.guest.id));
        assert_eq!(live(&t.app, &t.guest).await, json!(match_id));
    }

    #[tokio::test]
    async fn r3730006_coop_create_retries_past_an_open_1v1_code() {
        use jackioh_engine::FormatPick;
        use jackioh_server::db::store::{QueueMode, Room};
        use jackioh_server::duos::rooms::script_room_codes;

        let t = three().await;
        let now = now_ms();
        let duel = Room {
            code: "AAA234".to_string(),
            host_profile_id: t.guest.id.clone(),
            mode: QueueMode::Random,
            host_deck: Vec::new(),
            host_portrait: None,
            host_deck_slots: None,
            host_trio: None,
            host_lean: None,
            host_format: FormatPick::All,
            host_complexity: None,
            catalog_version: t.app.catalog.version.clone(),
            created_at: now,
            expires_at: now + 600_000,
            guest_profile_id: None,
            match_id: None,
        };
        assert!(store!(t.app, tx => tx.rooms_create(&duel).await.expect("rooms.create")));

        let _codes = script_room_codes(&["AAA234", "BBB234"]);
        let (status, body) = create(&t.app, &t.host, json!({ "difficulty": "easy", "random": true })).await;
        assert_eq!(status, 201, "{body}");
        assert_eq!(body["code"], "BBB234");

        // Neither row moved: the 1v1 room keeps its code and the co-op room holds the next one.
        let kept = store!(t.app, tx => tx.rooms_get("AAA234").await.expect("rooms.get"));
        assert!(kept.is_some(), "the 1v1 room keeps AAA234");
        let made = store!(t.app, tx => tx.duos_rooms_get("BBB234").await.expect("duos.rooms.get"));
        assert!(made.is_some(), "the co-op room holds BBB234");
    }

    #[tokio::test]
    async fn r149_a_coop_room_with_no_free_code_is_unavailable() {
        use jackioh_server::duos::rooms::script_room_codes;

        use crate::support::deps::record_logs;

        let t = three().await;
        let code = room(&t.app, &t.host).await;
        let before = fake(&t.app).lock().await.tables.duos.rooms.len();

        // Every mint draws the held code, so the bounded mint runs out.
        let logs = record_logs();
        let _codes = script_room_codes(&[code.as_str()]);
        let (status, body) = create(&t.app, &t.guest, json!({ "difficulty": "easy", "random": true })).await;

        assert_eq!(status, 503, "{body}");
        assert_eq!(body["error"]["code"], "unavailable", "{body}");
        assert!(
            body["error"]["message"].as_str().unwrap_or_default().contains("we couldn't make a lobby code"),
            "{body}"
        );
        // Loud: an exhausted code space is an operator's problem, not a retry loop.
        let alerts = logs.named("duos.room.code.exhausted");
        assert_eq!(alerts.len(), 1, "{alerts:?}");
        assert_eq!(alerts[0].level, "alert");
        assert_eq!(fake(&t.app).lock().await.tables.duos.rooms.len(), before, "no new co-op room is stored");
    }

    #[tokio::test]
    async fn b33_the_host_joining_their_own_room_is_409_own_room() {
        let t = three().await;
        let code = room(&t.app, &t.host).await;

        let (status, body) = join(&t.app, &t.host, &code).await;

        assert_eq!(status, 409, "{body}");
        assert!(code_is(&body, "own_room"), "{body}");
        let (status, shown) = get_room(&t.app, &t.host, &code).await;
        assert_eq!(status, 200, "{shown}");
        assert!(shown["guest"].is_null(), "{shown}");
        assert!(live(&t.app, &t.host).await.is_null());
    }

    #[tokio::test]
    async fn b33_an_unknown_code_is_404_to_look_up_and_to_join() {
        let t = three().await;

        assert_eq!(get_room(&t.app, &t.third, "ZZZZZZ").await.0, 404);
        assert_eq!(join(&t.app, &t.third, "ZZZZZZ").await.0, 404);
        assert!(live(&t.app, &t.third).await.is_null());
    }

    #[tokio::test]
    async fn b33_a_room_needs_exactly_one_of_a_deck_and_random_and_a_known_difficulty() {
        let t = three().await;
        with_saved_deck(&t.app, &t.host.id, &uuid(800)).await;

        for body in [
            json!({ "difficulty": "easy" }),
            json!({ "difficulty": "easy", "deckId": uuid(800), "random": true }),
            json!({ "difficulty": "nightmare", "random": true }),
            json!({ "random": true }),
        ] {
            let (status, answer) = create(&t.app, &t.host, body.clone()).await;
            assert!((400..500).contains(&status), "{body} answered {status}: {answer}");
        }
    }

    #[tokio::test]
    async fn b33_a_saved_legal_deck_hosts_a_room() {
        let t = three().await;
        with_saved_deck(&t.app, &t.host.id, &uuid(800)).await;

        let (status, body) =
            create(&t.app, &t.host, json!({ "difficulty": "medium", "deckId": uuid(800) })).await;

        assert_eq!(status, 201, "{body}");
        let code = body["code"].as_str().expect("a room code").to_string();
        let (status, shown) = get_room(&t.app, &t.host, &code).await;
        assert_eq!(status, 200, "{shown}");
        assert_eq!(shown["difficulty"], "medium");
    }

    #[tokio::test]
    async fn b33_the_duos_routes_turn_away_a_pending_account_and_a_caller_with_no_token() {
        let t = three().await;
        let pending = seeded(&t.app, 4, "Pen", "pending").await;

        let (status, _) = create(&t.app, &pending, json!({ "difficulty": "easy", "random": true })).await;
        assert_eq!(status, 403);
        let (status, _) = api(&t.app, "GET", "/api/duos/live", &pending.token, Value::Null).await;
        assert_eq!(status, 403);
        let (status, _, _) =
            call(&t.app, "POST", "/api/duos/rooms", None, json!({ "difficulty": "easy", "random": true }))
                .await;
        assert_eq!(status, 401);
    }
}

// B34 — expiry and delete

mod b34_expiry_and_delete {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn b34_an_unjoined_room_expires_duos_room_ttl_after_it_was_made() {
        let t = three().await;
        let code = room(&t.app, &t.host).await;

        advance(millis(DUOS_ROOM_TTL_MS) - 1).await;
        assert_eq!(get_room(&t.app, &t.guest, &code).await.0, 200);

        advance(2).await;
        assert_eq!(get_room(&t.app, &t.guest, &code).await.0, 404);
        let (status, body) = join(&t.app, &t.guest, &code).await;
        assert_eq!(status, 404, "{body}");
        assert!(live(&t.app, &t.guest).await.is_null());
    }

    #[tokio::test]
    async fn b34_the_host_deletes_an_unjoined_room_and_frees_it() {
        let t = three().await;
        let code = room(&t.app, &t.host).await;

        let (status, body) =
            api(&t.app, "DELETE", &format!("/api/duos/rooms/{code}"), &t.host.token, Value::Null).await;

        assert_eq!(status, 204, "{body}");
        assert_eq!(get_room(&t.app, &t.guest, &code).await.0, 404);
        assert_eq!(join(&t.app, &t.guest, &code).await.0, 404);
        assert!(live(&t.app, &t.guest).await.is_null());
    }

    #[tokio::test(start_paused = true)]
    async fn b34_deleting_an_expired_unjoined_room_is_not_open() {
        let t = three().await;
        let lapsed = room(&t.app, &t.host).await;
        advance(millis(DUOS_ROOM_TTL_MS) + 1).await;
        let open = room(&t.app, &t.host).await;

        let delete = |code: String| {
            let t = &t;
            async move {
                api(&t.app, "DELETE", &format!("/api/duos/rooms/{code}"), &t.host.token, Value::Null).await.0
            }
        };
        assert_eq!(delete(lapsed).await, 404);
        assert_eq!(delete(open).await, 204);
        assert_eq!(delete("ZZZ999".to_string()).await, 404);
    }

    #[tokio::test]
    async fn b34_only_the_host_frees_a_room() {
        let t = three().await;
        let code = room(&t.app, &t.host).await;

        let (status, _) =
            api(&t.app, "DELETE", &format!("/api/duos/rooms/{code}"), &t.third.token, Value::Null).await;

        assert_ne!(status, 204);
        let (status, shown) = get_room(&t.app, &t.guest, &code).await;
        assert_eq!(status, 200, "{shown}");
        assert_eq!(join(&t.app, &t.guest, &code).await.0, 200);
    }

    #[tokio::test]
    async fn b34_deleting_a_joined_room_leaves_its_match_alone() {
        let t = three().await;
        let (code, match_id) = t.started().await;

        let (status, _) =
            api(&t.app, "DELETE", &format!("/api/duos/rooms/{code}"), &t.host.token, Value::Null).await;

        assert_ne!(status, 500);
        assert_eq!(live(&t.app, &t.host).await, json!(match_id));
        assert_eq!(live(&t.app, &t.guest).await, json!(match_id));
    }
}

// B41, B42 — the replay route and the live route

mod b41_b42_replay_and_live {
    use super::*;

    #[tokio::test]
    async fn b41_the_replay_is_404_to_an_account_that_holds_no_seat_and_for_an_unknown_match() {
        let t = three().await;
        let (_, match_id) = t.started().await;

        let (status, body) = replay(&t.app, &t.third, &match_id).await;
        assert_eq!(status, 404, "{body}");
        assert!(body["steps"].is_null(), "no step reaches a non-player: {body}");
        let (status, body) = replay(&t.app, &t.host, &uuid(999)).await;
        assert_eq!(status, 404, "{body}");
    }

    #[tokio::test]
    async fn b42_live_is_null_for_an_account_in_no_co_op_match() {
        let t = three().await;
        assert!(live(&t.app, &t.third).await.is_null());
        let (_, match_id) = t.started().await;

        assert!(live(&t.app, &t.third).await.is_null());
        assert_eq!(live(&t.app, &t.host).await, json!(match_id));
    }
}

// B41, §13.9, R767000 — the replay of a finished game, under the catalog it was played on

mod b41_the_finished_replay {
    use super::*;

    #[tokio::test]
    async fn b41_a_finished_match_answers_each_person_their_own_seats_steps_and_a_live_one_is_409() {
        let t = three().await;
        let (_, match_id) = t.started().await;
        let (status, body) = replay(&t.app, &t.host, &match_id).await;
        assert_eq!(status, 409, "{body}");

        finish(&t.app, &match_id).await;

        let (_, log) = stored(&t.app, &match_id).await;
        for (who, seat) in [(&t.host, "a1"), (&t.guest, "a2")] {
            let (status, body) = replay(&t.app, who, &match_id).await;
            assert_eq!(status, 200, "{body}");
            assert_eq!(body["seat"], seat, "{body}");
            let steps = body["steps"].as_array().expect("steps");
            assert_eq!(steps.len(), log.len() + 1, "as it began, then a step per action");
            for step in steps {
                assert_eq!(step["seat"], seat, "{step}");
            }
            let last = steps.last().expect("the end");
            assert_eq!(last["result"], json!({ "outcome": "win", "winner": "b", "reason": "concede" }));
        }
        let (status, _) = replay(&t.app, &t.third, &match_id).await;
        assert_eq!(status, 404);
    }

    #[tokio::test]
    async fn b41_a_finished_replay_is_folded_once_and_kept_for_the_next_request() {
        let t = three().await;
        let match_id = t.finished().await;
        let held = registry(&t.app);
        assert_eq!(held.replays.held(now_ms()), 0);

        let (status, first) = replay(&t.app, &t.host, &match_id).await;
        assert_eq!(status, 200, "{first}");
        assert_eq!(held.replays.held(now_ms()), 1, "the fold is kept");
        let (status, again) = replay(&t.app, &t.host, &match_id).await;
        assert_eq!(status, 200, "{again}");
        assert_eq!(again, first);
        let (status, theirs) = replay(&t.app, &t.guest, &match_id).await;
        assert_eq!(status, 200, "{theirs}");
        assert_eq!(theirs["seat"], "a2");
        assert_eq!(held.replays.held(now_ms()), 1, "one fold serves both people");
    }

    /// R1497000: guest DELETE /api/account empties seat; finished replay remains readable.
    #[tokio::test]
    async fn r1497000_the_teammate_still_opens_the_replay_once_the_other_account_is_gone() {
        let t = three().await;
        let match_id = t.finished().await;

        api_expect(204, &t.app, "DELETE", "/api/account", &t.guest.token, Value::Null).await;

        let (row, log) = stored(&t.app, &match_id).await;
        assert_eq!((row.a1.as_str(), row.a2.as_str()), (t.host.id.as_str(), ""));
        assert!(!log.is_empty(), "the log stays with the match");
        let (status, body) = replay(&t.app, &t.host, &match_id).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["seat"], "a1", "{body}");
        let steps = body["steps"].as_array().expect("steps");
        assert_eq!(steps.len(), log.len() + 1, "as it began, then a step per action");
    }

    #[tokio::test]
    async fn r767000_a_join_pins_the_match_to_the_catalog_it_is_dealt_from() {
        let t = three().await;
        let (_, match_id) = t.started().await;

        let (row, _) = stored(&t.app, &match_id).await;

        assert_eq!(row.options.catalog_version, t.app.catalog.version);
        assert_eq!(
            serde_json::to_value(&row.options).expect("options")["catalogVersion"],
            json!(t.app.catalog.version)
        );
    }

    #[tokio::test]
    async fn r767000_a_match_played_on_a_catalog_this_build_does_not_carry_is_422_earlier_patch() {
        let t = three().await;
        let match_id = t.finished().await;
        let gone = copied(&t.app, &match_id, 901, |row, _| {
            row["options"]["catalogVersion"] = json!("v-gone");
        })
        .await;

        let (status, body) = replay(&t.app, &t.host, &gone).await;

        assert_eq!(status, 422, "{body}");
        assert_eq!(*refusal_reason(&body), json!("earlier_patch"), "{body}");
        assert!(body["steps"].is_null(), "{body}");
        assert_eq!(replay(&t.app, &t.host, &match_id).await.0, 200);
    }

    #[tokio::test]
    async fn b24_b41_a_log_that_no_longer_folds_is_refused_rules_changed_never_cut_short() {
        let t = three().await;
        let match_id = t.finished().await;
        // B1 ends a turn during the mulligans: the engine refuses it, so this log does not fold.
        let broken = copied(&t.app, &match_id, 902, |_, actions| {
            actions.insert(
                0,
                json!({ "seat": "b1", "nonce": "refused-1", "body": { "kind": "duel", "body": { "type": "endTurn" } } }),
            );
        })
        .await;

        let (status, body) = replay(&t.app, &t.host, &broken).await;

        assert_eq!(status, 422, "{body}");
        assert_eq!(*refusal_reason(&body), json!("rules_changed"), "{body}");
        assert!(body["steps"].is_null(), "no step of a fold that went wrong: {body}");
    }

    /// #4430: a finished match whose setup panics the fold opens through `off_runtime`, so the
    /// replay is a 500 `internal`, not a 422 `rules_changed`; nothing is kept and the match it was
    /// copied from still opens.
    #[tokio::test]
    async fn b41_a_replay_whose_setup_panics_is_a_500_internal_error() {
        let t = three().await;
        let match_id = t.finished().await;
        let bad = copied(&t.app, &match_id, 904, |row, _| {
            row["options"]["decks"]["a1"] = json!(["not-a-card"]);
        })
        .await;

        let (status, body) = replay(&t.app, &t.host, &bad).await;
        assert_eq!(status, 500, "{body}");
        assert!(code_is(&body, "internal"), "{body}");
        assert!(body["steps"].is_null(), "{body}");
        assert_eq!(replay(&t.app, &t.host, &match_id).await.0, 200);
    }

    #[tokio::test]
    async fn b41_a_log_that_folds_to_another_end_than_the_recorded_result_is_refused_rules_changed() {
        let t = three().await;
        let match_id = t.finished().await;
        let misrecorded = copied(&t.app, &match_id, 903, |row, _| {
            row["result"] = json!({ "outcome": "win", "winner": "a", "reason": "concede" });
        })
        .await;

        let (status, body) = replay(&t.app, &t.guest, &misrecorded).await;

        assert_eq!(status, 422, "{body}");
        assert_eq!(*refusal_reason(&body), json!("rules_changed"), "{body}");
    }

    #[tokio::test]
    async fn r768_the_co_op_replay_is_held_to_the_replay_allowance() {
        let t = three().await;
        let match_id = t.finished().await;
        for _ in 0..REPLAY_REQUESTS_PER_MINUTE {
            let (status, body) = replay(&t.app, &t.host, &match_id).await;
            assert_eq!(status, 200, "{body}");
        }

        let (status, body) = replay(&t.app, &t.host, &match_id).await;

        assert_eq!(status, 429, "{body}");
        assert_eq!(replay(&t.app, &t.guest, &match_id).await.0, 200);
    }
}

// §13.9 — the retention purge takes a finished co-op game's log

mod retention {
    use super::*;

    const MS_PER_DAY: u64 = 86_400_000;

    #[tokio::test(start_paused = true)]
    async fn a_finished_co_op_matchs_log_goes_match_action_retention_days_after_it_ended_and_its_replay_is_410()
     {
        let t = three().await;
        let old = t.finished().await;
        assert_eq!(replay(&t.app, &t.host, &old).await.0, 200, "kept, and opened");
        advance(millis(MATCH_ACTION_RETENTION_DAYS) * MS_PER_DAY + 1).await;
        let recent = t.finished().await;
        let (_, live_id) = t.started().await;
        let (_, live_log) = stored(&t.app, &live_id).await;

        let purged = jackioh_server::duos::purge_expired_logs(&t.app).await.expect("the purge");

        assert!(purged > 0);
        assert!(stored(&t.app, &old).await.1.is_empty(), "the old game's log is gone");
        let (row, _) = stored(&t.app, &old).await;
        assert!(row.result.is_some(), "its row and result stay");
        assert!(!stored(&t.app, &recent).await.1.is_empty());
        assert_eq!(stored(&t.app, &live_id).await.1.len(), live_log.len());
        let (status, body) = replay(&t.app, &t.host, &old).await;
        assert_eq!(status, 410, "{body}");
        assert!(code_is(&body, "gone"), "{body}");
        assert_eq!(replay(&t.app, &t.guest, &recent).await.0, 200);
    }
}

// §13.9 — blocks, and a joined room is its two people's

mod room_privacy {
    use super::*;
    use jackioh_server::db::fake::{CallOutcome, FakeTables};
    use jackioh_server::db::store::BlockRow;

    async fn block(app: &Arc<App>, blocker: &Account, blocked: &Account) {
        store!(app, t => t.blocks_add(&blocker.id, &blocked.id, now_ms()).await.expect("blocks.add"));
    }

    async fn unblock(app: &Arc<App>, blocker: &Account, blocked: &Account) {
        store!(app, t => t.blocks_remove(&blocker.id, &blocked.id).await.expect("blocks.remove"));
    }

    #[tokio::test]
    async fn a_blocked_pair_neither_reads_nor_joins_the_others_room_and_hears_what_an_unknown_code_answers() {
        let t = three().await;
        let code = room(&t.app, &t.host).await;
        let (_, unknown_get) = get_room(&t.app, &t.guest, "ZZZZZZ").await;
        let (_, unknown_join) = join(&t.app, &t.guest, "ZZZZZZ").await;

        for (blocker, blocked) in [(&t.host, &t.guest), (&t.guest, &t.host)] {
            block(&t.app, blocker, blocked).await;
            let (status, body) = get_room(&t.app, &t.guest, &code).await;
            assert_eq!(status, 404, "{body}");
            assert_eq!(body, unknown_get);
            let (status, body) = join(&t.app, &t.guest, &code).await;
            assert_eq!(status, 404, "{body}");
            assert_eq!(body, unknown_join);
            assert!(live(&t.app, &t.guest).await.is_null());
            unblock(&t.app, blocker, blocked).await;
        }

        assert_eq!(get_room(&t.app, &t.third, &code).await.0, 200);
        let (status, body) = join(&t.app, &t.guest, &code).await;
        assert_eq!(status, 200, "{body}");
    }

    /// §13.9: a block made after the join read the room, as its claim runs, either way, refuses
    /// the join as an unknown code is refused; no match starts and the room stays open.
    #[tokio::test]
    async fn a_block_made_inside_the_join_window_refuses_the_join_as_an_unknown_code() {
        let t = three().await;
        let code = room(&t.app, &t.host).await;
        let (_, unknown_join) = join(&t.app, &t.guest, "ZZZZZZ").await;

        for (blocker, blocked) in [(&t.host, &t.guest), (&t.guest, &t.host)] {
            let (blocker_id, blocked_id) = (blocker.id.clone(), blocked.id.clone());
            let second_read = Arc::new(AtomicBool::new(false));
            let saw_second_read = second_read.clone();
            fake(&t.app).lock().await.before_call =
                Some(Arc::new(move |method: &str, tables: &mut FakeTables| {
                    if method == "duos.rooms.claim"
                        && !tables
                            .social
                            .blocks
                            .iter()
                            .any(|row| row.blocker == blocker_id && row.blocked == blocked_id)
                    {
                        tables.social.blocks.push(BlockRow {
                            blocker: blocker_id.clone(),
                            blocked: blocked_id.clone(),
                            created_at: now_ms(),
                        });
                    }
                    // A second statement can see an unblock committed after the claim. The fixed
                    // path carries the claim statement's outcome instead of making this read.
                    if method == "blocks.between"
                        && tables
                            .social
                            .blocks
                            .iter()
                            .any(|row| row.blocker == blocker_id && row.blocked == blocked_id)
                    {
                        tables
                            .social
                            .blocks
                            .retain(|row| row.blocker != blocker_id || row.blocked != blocked_id);
                        saw_second_read.store(true, Ordering::SeqCst);
                    }
                    CallOutcome::Proceed
                }));
            let (status, body) = join(&t.app, &t.guest, &code).await;
            fake(&t.app).lock().await.before_call = None;
            assert_eq!(status, 404, "{body}");
            assert_eq!(body, unknown_join);
            assert!(
                !second_read.load(Ordering::SeqCst),
                "the claim-time refusal must not be inferred from a second snapshot"
            );
            assert!(live(&t.app, &t.guest).await.is_null());
            assert!(live(&t.app, &t.host).await.is_null());
            unblock(&t.app, blocker, blocked).await;
            let (status, shown) = get_room(&t.app, &t.third, &code).await;
            assert_eq!(status, 200, "{shown}");
            assert!(shown["guest"].is_null(), "{shown}");
        }

        let (status, body) = join(&t.app, &t.guest, &code).await;
        assert_eq!(status, 200, "{body}");
    }

    #[tokio::test]
    async fn a_joined_room_answers_its_host_and_guest_alone() {
        let t = three().await;
        let (code, match_id) = t.started().await;

        for who in [&t.host, &t.guest] {
            let (status, shown) = get_room(&t.app, who, &code).await;
            assert_eq!(status, 200, "{shown}");
            assert_eq!(shown["matchId"], json!(match_id));
        }
        let (status, body) = get_room(&t.app, &t.third, &code).await;
        assert_eq!(status, 404, "{body}");
        assert!(body["matchId"].is_null(), "{body}");
        let (status, body) = join(&t.app, &t.third, &code).await;
        assert_eq!(status, 409, "{body}");
        assert!(code_is(&body, "full"), "{body}");
    }
}

// §9.4, R767000 — a host's deck frozen under another catalog

mod stale_catalog {
    use super::*;

    #[tokio::test]
    async fn a_room_whose_frozen_deck_was_checked_under_another_catalog_refuses_the_join_409_update_required()
    {
        let t = three().await;
        let now = now_ms();
        let stale: DuosRoom = from(json!({
            "code": "STALEA",
            "host": t.host.id,
            "guest": null,
            "difficulty": "easy",
            "hostChoice": {
                "kind": "deck",
                "deck": { "name": "co-op deck", "cards": deck() },
                "catalogVersion": "v-before-the-deploy",
            },
            "guestChoice": null,
            "matchId": null,
            "createdAt": now,
            "expiresAt": now + DUOS_ROOM_TTL_MS,
        }));
        assert!(store!(t.app, tx => tx.duos_rooms_create(&stale).await.expect("duos.rooms.create")));

        let (status, body) = join(&t.app, &t.guest, "STALEA").await;

        assert_eq!(status, 409, "{body}");
        assert!(code_is(&body, "update_required"), "{body}");
        assert!(live(&t.app, &t.guest).await.is_null(), "no match was started");
        let (status, shown) = get_room(&t.app, &t.host, "STALEA").await;
        assert_eq!(status, 200, "{shown}");
        assert!(shown["guest"].is_null(), "the room is left unclaimed: {shown}");
    }

    #[tokio::test]
    async fn a_room_whose_frozen_deck_was_checked_under_the_running_catalog_starts_its_match() {
        let t = three().await;
        with_saved_deck(&t.app, &t.host.id, &uuid(800)).await;
        let (status, body) =
            create(&t.app, &t.host, json!({ "difficulty": "easy", "deckId": uuid(800) })).await;
        assert_eq!(status, 201, "{body}");
        let code = body["code"].as_str().expect("a room code").to_string();

        let (status, body) = join(&t.app, &t.guest, &code).await;

        assert_eq!(status, 200, "{body}");
        let match_id = body["matchId"].as_str().expect("a match id");
        let (row, _) = stored(&t.app, match_id).await;
        assert_eq!(row.options.decks.a1, deck(), "the host plays the deck they froze");
    }
}

// R1047000, R1047001 — the ceiling and the sweep's end of a match no actor can be folded back for

mod r1047000_r1047001_the_sweep {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn r1047000_a_match_rebuilt_past_its_ceiling_ends_as_a_ceiling_draw_as_it_arms() {
        let t = three().await;
        let (_, match_id) = t.started().await;
        registry(&t.app).stop(&match_id).await;
        advance(millis(MATCH_CEILING_MS)).await;

        jackioh_server::duos::sweep(&t.app).await.expect("the sweep");
        let actor = registry(&t.app).get(&match_id).expect("the rebuilt actor");
        actor.idle().await;

        assert!(actor.is_finished(), "ended as it armed");
        let (row, log) = stored(&t.app, &match_id).await;
        assert_eq!(row.result, Some(ceiling_draw()));
        assert!(row.ended_at.is_some(), "{row:?}");
        let last = log.last().expect("the ceiling is logged");
        assert_eq!(last.action["seat"], "a1", "{:?}", last.action);
        assert_eq!(
            last.action["body"],
            json!({ "kind": "duel", "body": { "type": "ceilingReached" } }),
            "{:?}",
            last.action
        );
        assert_eq!(last.nonce, format!("srv-ceiling-{}", last.seq));
        assert!(live(&t.app, &t.host).await.is_null());
        assert!(live(&t.app, &t.guest).await.is_null());
        assert_eq!(replay(&t.app, &t.host, &match_id).await.0, 200);
    }

    #[tokio::test(start_paused = true)]
    async fn r1047001_a_match_that_cannot_be_folded_back_is_retried_until_its_ceiling_then_ended_and_both_people_freed()
     {
        let t = three().await;
        let (_, match_id) = t.started().await;
        registry(&t.app).stop(&match_id).await;
        let (_, log) = stored(&t.app, &match_id).await;
        let unreadable = DuosActionRow {
            match_id: match_id.clone(),
            seq: i64::try_from(log.len()).expect("a seq") + 1,
            nonce: "unreadable".into(),
            action: json!({ "seat": "a1" }),
            at: now_ms(),
        };
        store!(&t.app, tx => tx.duos_actions_append(&unreadable).await.expect("duos.actions.append"));

        jackioh_server::duos::sweep(&t.app).await.expect("the sweep");

        assert_eq!(live(&t.app, &t.host).await, json!(match_id), "before its ceiling it is left alone");
        assert!(registry(&t.app).get(&match_id).is_none(), "no actor could be built");
        assert!(stored(&t.app, &match_id).await.0.ended_at.is_none());

        advance(millis(MATCH_CEILING_MS)).await;
        jackioh_server::duos::sweep(&t.app).await.expect("the sweep");

        let (row, _) = stored(&t.app, &match_id).await;
        assert_eq!(row.result, Some(ceiling_draw()));
        assert!(row.ended_at.is_some(), "{row:?}");
        assert!(live(&t.app, &t.host).await.is_null());
        assert!(live(&t.app, &t.guest).await.is_null());
        for who in [&t.host, &t.guest] {
            let (status, body) = create(&t.app, who, json!({ "difficulty": "easy", "random": true })).await;
            assert_eq!(status, 201, "{body}");
        }
        // R1502000: the ceiling's draw pays each person as a draw, though its log holds a row no fold reads.
        for who in [&t.host, &t.guest] {
            let ledger =
                store!(&t.app, tx => tx.economy_ledger_get(&who.id).await.expect("economy.ledger.get"));
            let paid: Vec<i64> = ledger
                .jlore
                .iter()
                .filter(|grant| grant.reason == JloreReason::Game)
                .map(|grant| grant.delta)
                .collect();
            assert_eq!(paid, vec![i64::from(JLORE_COOP_LOSS)]);
        }
    }
}

// R1047002 — a host's open co-op rooms are bounded

mod r1047002_the_room_cap {
    use super::*;

    #[tokio::test]
    async fn r1047002_a_hosts_fourth_open_co_op_room_is_409_conflict_and_a_deleted_one_frees_its_place() {
        let t = three().await;
        let mut codes = Vec::new();
        for _ in 0..MAX_OPEN_ROOMS_PER_HOST {
            codes.push(room(&t.app, &t.host).await);
        }

        let (status, body) = create(&t.app, &t.host, json!({ "difficulty": "easy", "random": true })).await;

        assert_eq!(status, 409, "{body}");
        assert!(code_is(&body, "conflict"), "{body}");
        assert_eq!(fake(&t.app).lock().await.tables.duos.rooms.len(), codes.len(), "no room was made");
        let (status, body) = create(&t.app, &t.guest, json!({ "difficulty": "easy", "random": true })).await;
        assert_eq!(status, 201, "the cap is each host's own: {body}");

        api_expect(
            204,
            &t.app,
            "DELETE",
            &format!("/api/duos/rooms/{}", codes[0]),
            &t.host.token,
            Value::Null,
        )
        .await;
        let (status, body) = create(&t.app, &t.host, json!({ "difficulty": "easy", "random": true })).await;
        assert_eq!(status, 201, "{body}");
    }
}

// R1065000 — a live co-op match holds its players out of 1v1

mod r1065000_a_live_co_op_match_holds_its_players_out_of_1v1 {
    use super::*;
    use crate::api::queue::SEED_MAP;

    #[tokio::test]
    async fn r1065000_the_queue_refuses_a_player_in_a_live_co_op_match_in_best_of_1_and_all_random_and_takes_them_once_it_ends()
     {
        let t = three().await;
        with_saved_deck(&t.app, &t.guest.id, &uuid(101)).await;
        with_saved_deck(&t.app, &t.host.id, &uuid(102)).await;
        let (_, match_id) = t.started().await;

        let (status, body) = enqueue(&t.app, &t.guest, json!({ "mode": "bo1", "deckId": uuid(101) })).await;
        held_by_co_op(status, &body, &match_id);
        let (status, body) = enqueue(&t.app, &t.guest, json!({ "mode": "random" })).await;
        held_by_co_op(status, &body, &match_id);
        assert!(!open_ticket(&t.app, &t.guest.id).await, "no ticket was written");

        finish(&t.app, &match_id).await;

        let (status, body) = enqueue(&t.app, &t.guest, json!({ "mode": "random" })).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["status"], "open", "{body}");
        let (status, body) = enqueue(&t.app, &t.host, json!({ "mode": "bo1", "deckId": uuid(102) })).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["status"], "open", "{body}");
    }

    #[tokio::test]
    async fn r1065000_a_player_in_a_live_co_op_match_can_neither_open_nor_join_a_1v1_room() {
        let t = three().await;
        let code = room_1v1(&t.app, &t.third).await;
        let (_, match_id) = t.started().await;

        let (status, body) =
            api(&t.app, "POST", "/api/rooms", &t.guest.token, json!({ "mode": "random" })).await;
        held_by_co_op(status, &body, &match_id);
        let (status, body) = join_1v1(&t.app, &t.guest, &code).await;
        held_by_co_op(status, &body, &match_id);
        let room = store!(t.app, tx => tx.rooms_get(&code).await.expect("rooms.get").expect("the room"));
        assert_eq!(room.guest_profile_id, None, "the room is unclaimed");

        finish(&t.app, &match_id).await;

        let (status, body) = join_1v1(&t.app, &t.guest, &code).await;
        assert_eq!(status, 200, "{body}");
    }

    #[tokio::test]
    async fn r1065000_a_join_of_a_1v1_room_whose_host_is_in_a_live_co_op_match_is_409_conflict() {
        let t = three().await;
        let code = room_1v1(&t.app, &t.host).await;
        let (_, match_id) = t.started().await;

        let (status, body) = join_1v1(&t.app, &t.third, &code).await;
        assert_eq!(status, 409, "{body}");
        assert!(code_is(&body, "conflict"), "{body}");
        let room = store!(t.app, tx => tx.rooms_get(&code).await.expect("rooms.get").expect("the room"));
        assert_eq!(room.guest_profile_id, None, "the room is unclaimed");

        finish(&t.app, &match_id).await;

        let (status, body) = join_1v1(&t.app, &t.third, &code).await;
        assert_eq!(status, 200, "{body}");
    }

    #[tokio::test]
    async fn r1065000_the_co_op_start_cancels_both_players_open_tickets() {
        let t = three().await;
        with_saved_deck(&t.app, &t.host.id, &uuid(102)).await;
        let (status, body) = enqueue(&t.app, &t.host, json!({ "mode": "bo1", "deckId": uuid(102) })).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["status"], "open", "{body}");
        let (status, body) = enqueue(&t.app, &t.guest, json!({ "mode": "random" })).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["status"], "open", "{body}");

        t.started().await;

        assert!(!open_ticket(&t.app, &t.host.id).await, "the host's ticket is canceled");
        assert!(!open_ticket(&t.app, &t.guest.id).await, "the guest's ticket is canceled");
    }

    #[tokio::test]
    async fn e2e_holds_are_forgotten_when_a_coop_start_cancels_the_ticket() {
        let _seeds = SEED_MAP.lock().await;
        let t = three().await;
        with_saved_deck(&t.app, &t.host.id, &uuid(102)).await;
        let seeds_before = e2e_seed_count();
        let seats_before = e2e_seat_count();
        let (status, body) = enqueue(
            &t.app,
            &t.host,
            json!({ "mode": "bo1", "deckId": uuid(102), "seed": "coop-hold", "seat": "p1" }),
        )
        .await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["status"], "open", "{body}");
        assert_eq!(e2e_seed_count(), seeds_before + 1);
        assert_eq!(e2e_seat_count(), seats_before + 1);
        let (status, body) =
            enqueue(&t.app, &t.guest, json!({ "mode": "random", "seed": "coop-guest-hold", "seat": "p2" }))
                .await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["status"], "open", "{body}");
        assert_eq!(e2e_seed_count(), seeds_before + 2);
        assert_eq!(e2e_seat_count(), seats_before + 2);

        t.started().await;

        assert!(!open_ticket(&t.app, &t.host.id).await, "the host's ticket is canceled");
        assert!(!open_ticket(&t.app, &t.guest.id).await, "the guest's ticket is canceled");
        assert_eq!(e2e_seed_count(), seeds_before);
        assert_eq!(e2e_seat_count(), seats_before);
    }

    #[tokio::test]
    async fn r1065000_the_sweep_pairs_no_ticket_whose_owner_is_in_a_live_co_op_match() {
        let t = three().await;
        let (_, match_id) = t.started().await;
        write_ticket(&t.app, "t-host", &t.host.id, "random", 0).await;
        write_ticket(&t.app, "t-guest", &t.guest.id, "random", 0).await;

        let report = try_pair(&t.app).await.expect("a sweep");

        assert_eq!(report.made, 0);
        assert!(report.failed.is_empty());
        assert_eq!(ticket_status(&t.app, "t-host").await, "open");
        assert_eq!(ticket_status(&t.app, "t-guest").await, "open");
        assert_eq!(in_match(&t.app, &t.host.id).await, None);
        assert_eq!(in_match(&t.app, &t.guest.id).await, None);

        finish(&t.app, &match_id).await;

        let report = try_pair(&t.app).await.expect("a sweep");
        assert_eq!(report.made, 1);
        assert_eq!(ticket_status(&t.app, "t-host").await, "matched");
        assert_eq!(ticket_status(&t.app, "t-guest").await, "matched");
    }

    #[tokio::test]
    async fn r1065000_nor_does_the_ladder_bot_fallback() {
        let t = with_ladder_bot().await;
        let (_, match_id) = t.started().await;
        let past_fallback = (BOT_FALLBACK_MAX_SECONDS + 1) * MS_PER_SECOND;
        write_ticket(&t.app, "t-guest", &t.guest.id, "bo1", past_fallback).await;

        let report = try_pair(&t.app).await.expect("a sweep");

        assert_eq!(report.made, 0);
        assert_eq!(ticket_status(&t.app, "t-guest").await, "open");
        assert_eq!(in_match(&t.app, BOT).await, None, "the bot is not seated");

        finish(&t.app, &match_id).await;

        let report = try_pair(&t.app).await.expect("a sweep");
        assert_eq!(report.made, 1);
        assert_eq!(ticket_status(&t.app, "t-guest").await, "matched");
    }

    #[tokio::test]
    async fn r1065000_a_rematch_with_a_seat_in_a_live_co_op_match_is_409_and_creates_nothing() {
        let t = three().await;
        let size = usize::try_from(jackioh_engine::config::DECK_SIZE).expect("a deck size");
        let pool = playable();
        let now = now_ms();
        let finished = json!({
            "id": "r1065000-finished",
            "seed": "seed-r1065000",
            "players": [t.third.id, t.guest.id],
            "decks": [pool[..size], pool[size..2 * size]],
            "catalogVersion": t.app.catalog.version,
            "ranked": true,
            "status": "finished",
            "createdAt": now,
            "finishedAt": now,
            "clocks": {
                "turnDeadline": null,
                "promptDeadline": null,
                "graceDeadline": { "p1": null, "p2": null },
                "ceilingAt": now + MATCH_CEILING_MS,
            },
            "portraits": ["vanilla", "vanilla"],
        });
        store!(t.app, tx => tx.matches_create(&from(finished)).await.expect("matches.create"));
        t.started().await;
        let path = "/api/matches/r1065000-finished/rematch";

        let body =
            api_expect(200, &t.app, "POST", path, &t.third.token, json!({ "stakes": STAKE_NORMAL })).await;
        assert_eq!(body["matchId"], Value::Null, "{body}");
        let body =
            api_expect(409, &t.app, "POST", path, &t.guest.token, json!({ "stakes": STAKE_NORMAL })).await;
        assert!(code_is(&body, "already_in_match"), "{body}");
        assert_eq!(fake(&t.app).lock().await.tables.matches.len(), 1, "no rematch was made");
    }

    #[tokio::test]
    async fn r1065000_co_op_still_refuses_a_player_in_a_1v1_match_or_a_series_and_a_host_in_one() {
        let t = three().await;
        let code = room(&t.app, &t.host).await;
        let body = json!({ "difficulty": "easy", "random": true });

        // A guest in a 1v1 match. R1523000: each seat written straight into the store is read as a
        // restart would read it.
        store!(t.app, tx => tx
            .profiles_set_in_match(&t.guest.id, Some("elsewhere"))
            .await
            .expect("profiles.setInMatch"));
        jackioh_server::seats::hydrate(&t.app).await.expect("the ledger reads the store");
        let (status, refused) = create(&t.app, &t.guest, body.clone()).await;
        assert_eq!(status, 409, "{refused}");
        assert!(code_is(&refused, "already_in_match"), "{refused}");
        let (status, refused) = join(&t.app, &t.guest, &code).await;
        assert_eq!(status, 409, "{refused}");
        assert!(code_is(&refused, "already_in_match"), "{refused}");
        store!(t.app, tx => tx
            .profiles_set_in_match(&t.guest.id, None)
            .await
            .expect("profiles.setInMatch"));
        jackioh_server::seats::hydrate(&t.app).await.expect("the ledger reads the store");

        store!(t.app, tx => tx
            .profiles_set_in_match(&t.host.id, Some("elsewhere"))
            .await
            .expect("profiles.setInMatch"));
        jackioh_server::seats::hydrate(&t.app).await.expect("the ledger reads the store");
        let (status, refused) = join(&t.app, &t.guest, &code).await;
        assert_eq!(status, 409, "{refused}");
        assert!(code_is(&refused, "conflict"), "{refused}");
        store!(t.app, tx => tx
            .profiles_set_in_match(&t.host.id, None)
            .await
            .expect("profiles.setInMatch"));
        jackioh_server::seats::hydrate(&t.app).await.expect("the ledger reads the store");

        let trio = json!({ "name": "t", "decks": [{ "name": "a", "cards": [] }, { "name": "b", "cards": [] }, { "name": "c", "cards": [] }] });
        let series = from(json!({
            "id": "series-1",
            "sides": [
                { "profileId": t.guest.id, "trio": trio, "wins": 0, "pick": null },
                { "profileId": "someone", "trio": trio, "wins": 0, "pick": null },
            ],
            "catalogVersion": jackioh_cards::catalog_version(),
            "ranked": false,
            "seedBase": "s",
            "status": "picking",
            "games": [],
            "nextMatchId": "reserved",
            "pickDeadline": null,
            "winner": null,
            "endReason": null,
            "ratingBefore": null,
            "ratingAfter": null,
            "createdAt": 0,
            "updatedAt": 0,
            "endedAt": null,
            "version": 1,
        }));
        store!(t.app, tx => tx.series_create(&series).await.expect("series.create"));
        jackioh_server::seats::hydrate(&t.app).await.expect("the ledger reads the store");
        let (status, refused) = create(&t.app, &t.guest, body).await;
        assert_eq!(status, 409, "{refused}");
        assert!(code_is(&refused, "already_in_match"), "{refused}");
        assert_eq!(refused["error"]["details"], json!({ "seriesId": "series-1" }), "{refused}");
    }
}

// R1566000 — the account read names the live co-op match

mod r1566000_the_account_read_names_the_live_co_op_match {
    use super::*;

    async fn me(app: &Arc<App>, who: &Account) -> Value {
        api_expect(200, app, "GET", "/api/auth/me", &who.token, Value::Null).await
    }

    #[tokio::test]
    async fn r1566000_api_auth_me_names_the_co_op_match_to_both_its_people_while_it_lasts_and_not_after() {
        let t = three().await;
        assert!(me(&t.app, &t.host).await["currentDuosMatchId"].is_null());

        let (_, match_id) = t.started().await;

        for who in [&t.host, &t.guest] {
            let body = me(&t.app, who).await;
            assert_eq!(body["currentDuosMatchId"], json!(match_id), "{body}");
            assert!(body["currentMatchId"].is_null(), "a co-op match sets no in-match flag: {body}");
        }
        let body = me(&t.app, &t.third).await;
        assert!(body["currentDuosMatchId"].is_null(), "{body}");

        finish(&t.app, &match_id).await;

        for who in [&t.host, &t.guest] {
            let body = me(&t.app, who).await;
            assert!(body["currentDuosMatchId"].is_null(), "{body}");
        }
    }
}

mod r6244000_a_coop_start_outlives_its_request {
    //! [[R6244000]]: a co-op start runs on its own task from its seat reserve, so a request cut off
    //! mid-start still ends with the game started, both seats held, or the join undone, seats free.
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Mutex, mpsc};
    use std::time::Duration;

    use jackioh_server::api::decks::assert_free_to_play;
    use jackioh_server::app::all_started;
    use jackioh_server::db::store::StoreError;
    use jackioh_server::seats::Seat;

    use super::*;
    use crate::support::store::fake_lock;

    /// The wait on a step that is instant when the code is right.
    const STUCK: Duration = Duration::from_secs(20);

    /// Joins a fresh room, cut off while the start's claim transaction waits on the test (failed with
    /// `fail`); answers the room's code once the start runs to its end.
    async fn dropped_join(t: &Three, fail: bool) -> String {
        let code = room(&t.app, &t.host).await;
        let (entered_tx, entered) = mpsc::channel::<()>();
        let (release, release_rx) = mpsc::channel::<()>();
        let release_rx = Mutex::new(release_rx);
        let fences = AtomicUsize::new(0);
        // `freeze` on a random pick does no store I/O and the request-side reads never fence, so the
        // first fence is the start's claim on its own task.
        fake_lock(&t.app).await.on_call = Some(Arc::new(move |called: &str| -> Result<(), StoreError> {
            if called == "seats.fence" && fences.fetch_add(1, Ordering::SeqCst) == 0 {
                entered_tx.send(()).ok();
                release_rx.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).recv_timeout(STUCK).ok();
                if fail {
                    return Err(StoreError::Other("the database hiccuped".to_string()));
                }
            }
            Ok(())
        }));

        let (app, token, path) =
            (Arc::clone(&t.app), t.guest.token.clone(), format!("/api/duos/rooms/{code}/join"));
        let request =
            tokio::spawn(async move { api(&app, "POST", &path, &token, json!({ "random": true })).await });
        entered.recv_timeout(STUCK).expect("the start reached the store");
        // As a client's timeout or a closing proxy does.
        request.abort();
        assert!(request.await.is_err(), "the request was not cut off");
        release.send(()).expect("the start waits on the test");
        tokio::time::timeout(STUCK, all_started(&t.app)).await.expect("the start ran to its end");
        fake_lock(&t.app).await.on_call = None;
        code
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn r6244000_a_coop_join_whose_request_is_dropped_still_starts_its_game() {
        let t = three().await;
        dropped_join(&t, false).await;

        let match_id = live(&t.app, &t.guest).await.as_str().expect("the guest's live game").to_string();
        assert_eq!(live(&t.app, &t.host).await, json!(match_id));
        let row = store!(t.app, x => x
            .duos_matches_get(&match_id)
            .await
            .expect("duos.matches.get")
            .expect("the match row"));
        assert_eq!(row.a1, t.host.id);
        assert_eq!(row.a2, t.guest.id);
        assert!(registry(&t.app).has(&match_id), "the actor holds the game");
        for who in [&t.host, &t.guest] {
            assert_eq!(t.app.seats.of(&who.id), Some(Seat::Duos(match_id.clone())));
            assert!(assert_free_to_play(&t.app, &who.id).await.is_err());
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn r6244000_a_coop_join_whose_request_is_dropped_and_whose_start_fails_is_put_back() {
        let t = three().await;
        let code = dropped_join(&t, true).await;

        assert!(fake(&t.app).lock().await.tables.duos.matches.is_empty());
        for who in [&t.host, &t.guest] {
            assert_eq!(t.app.seats.of(&who.id), None);
            assert!(assert_free_to_play(&t.app, &who.id).await.is_ok());
            assert!(live(&t.app, who).await.is_null());
        }
        // The room is still open (unlike a 1v1 room, which a join discards): the guest re-joins.
        let (status, body) = join(&t.app, &t.guest, &code).await;
        assert_eq!(status, 200, "{body}");
        assert!(body["matchId"].as_str().is_some(), "{body}");
    }
}
