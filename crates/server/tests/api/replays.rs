//! Online replays on the server (SPEC §9.3, R768): `GET /api/replays` and `GET /api/replays/:matchId`.
//! R677: steps follow seat after Glitch swap; paging, cache and rate limits.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use serde_json::{Value, json};

use jackioh_engine::config::REPLAY_PAGE_STEPS;
use jackioh_engine::{
    Action, ActionBody, GameState, PLAYER_IDS, PlayerId, ReplayOpen, ReplayRefusal, Winner, legal_actions,
    reduce, reduce_watched, seat_to_act, view_for,
};
use jackioh_server::actor::clock::initial_clocks;
use jackioh_server::actor::engine::{Pinned, create_game_args, fold, fold_args, hash_state, seat_played_by};
use jackioh_server::api::replays::ReplayCache;
use jackioh_server::api::retention::purge_expired;
use jackioh_server::app::{App, now_ms};
use jackioh_server::config::{
    MATCH_ACTION_RETENTION_DAYS, REPLAY_CACHE_MATCHES, REPLAY_CACHE_TTL_SECONDS, REPLAY_FOLD_RETRY_AFTER_MS,
    REPLAY_FOLD_WAIT_MS, REPLAY_FOLDS_RUNNING_MAX, REPLAY_LIST_PAGE, REPLAY_REQUESTS_PER_MINUTE,
};
use jackioh_server::db::store::{FacePatch, MatchActionRow, MatchRow, ResultRow, Room, StoreError};
use jackioh_server::loadout::Loadout;

use crate::support::common::default_seat_loadout;
use crate::support::deps::{add_user, call, empty_test_app};
use crate::support::engine::{
    TEST_GLITCH_SWAP, begun_game, decks_that_open_on_the_mulligans, fake_deck, hand_card, install_test_cards,
    past_the_mulligans, real_pool,
};
use crate::support::store::{fake_lock, from, q, to_json};

const A: &str = "profile-a";
const B: &str = "profile-b";
const C: &str = "profile-c";
const B_NAME: &str = "Bea";
const DAY_MS: i64 = 86_400_000;
const PLAYED_ACTIONS: usize = 36;
const OLD_CATALOG: &str = "v0.0.1-old";

struct Tokens {
    a: String,
    b: String,
    c: String,
}

async fn app_with_players() -> (Arc<App>, Tokens) {
    let app = empty_test_app().await;
    let mut tokens = Vec::new();
    for (id, user, username) in [(A, "user-a", "Ada"), (B, "user-b", B_NAME), (C, "user-c", "Cy")] {
        fake_lock(&app)
            .await
            .seed_profile(json!({ "id": id, "userId": user, "status": "active", "username": username }));
        tokens.push(add_user(&app, user, &format!("{user}@example.test"), true));
    }
    let [a, b, c] = <[String; 3]>::try_from(tokens).expect("three tokens");
    (app, Tokens { a, b, c })
}

async fn get(app: &Arc<App>, path: &str, token: &str) -> (u16, Value) {
    let (status, _headers, body) = call(app, "GET", path, Some(token), Value::Null).await;
    (status, body)
}

// Games

#[derive(Clone)]
struct Played {
    seed: String,
    decks: (Vec<String>, Vec<String>),
    log: Vec<Action>,
    last: GameState,
}

impl Played {
    fn state_at(&self, k: usize) -> GameState {
        let folded = fold(
            Pinned::default(),
            &fold_args(
                create_game_args(&self.seed, &self.decks, None, None, None, None, None),
                self.log[..k].to_vec(),
            ),
        );
        assert!(folded.errors.is_empty(), "step {k}: {:?}", folded.errors);
        folded.state
    }

    fn steps(&self) -> usize {
        self.log.len() + 1
    }
}

fn act(state: &GameState, log: &mut Vec<Action>, seat: PlayerId, body: ActionBody) -> GameState {
    let action = Action::new(body, seat, format!("logged-action-{}", log.len() + 1));
    let result = reduce(state, &action);
    if let Some(error) = result.error {
        panic!("{action:?} was refused: {error}");
    }
    log.push(action);
    result.state
}

fn play_out(mut state: GameState, mut log: Vec<Action>, max: usize) -> (GameState, Vec<Action>) {
    while state.result.is_none() && log.len() < max {
        let seat = seat_to_act(&state).expect("a seat to act");
        let legal = legal_actions(&state, seat);
        let body = if legal.iter().any(|body| matches!(body, ActionBody::EndTurn)) {
            ActionBody::EndTurn
        } else {
            legal.first().cloned().expect("a legal action")
        };
        state = act(&state, &mut log, seat, body);
    }
    if state.result.is_none() {
        let seat = seat_to_act(&state).expect("a seat to act");
        state = act(&state, &mut log, seat, ActionBody::Concede);
    }
    (state, log)
}

fn played_game(seed: &str, max: usize) -> Played {
    install_test_cards();
    let decks = decks_that_open_on_the_mulligans(&real_pool(), seed);
    let (last, log) = play_out(begun_game(seed, decks.clone()), Vec::new(), max);
    Played { seed: seed.to_string(), decks, log, last }
}

struct Finish<'a> {
    id: &'a str,
    players: (&'a str, &'a str),
    hash: Option<String>,
    ended_at: i64,
    row: Value,
    result: Value,
}

impl<'a> Finish<'a> {
    fn new(id: &'a str, played: &Played, ended_at: i64) -> Finish<'a> {
        Finish {
            id,
            players: (A, B),
            hash: Some(hash_state(&played.last)),
            ended_at,
            row: json!({}),
            result: json!({}),
        }
    }
}

fn spread(mut base: Value, over: &Value) -> Value {
    if let (Some(fields), Some(over)) = (base.as_object_mut(), over.as_object()) {
        for (key, value) in over {
            fields.insert(key.clone(), value.clone());
        }
    }
    base
}

fn match_row(id: &str, players: (&str, &str), played: &Played, created_at: i64, over: &Value) -> MatchRow {
    from(spread(
        json!({
            "id": id,
            "seed": played.seed,
            "players": [players.0, players.1],
            "decks": [played.decks.0, played.decks.1],
            "catalogVersion": jackioh_cards::catalog_version(),
            "status": "live",
            "createdAt": created_at,
            "finishedAt": null,
            "clocks": to_json(&initial_clocks(created_at)),
        }),
        over,
    ))
}

/// The results row the writer leaves for `played`: its players are the seats as the game ended (R677).
fn result_row(finish: &Finish<'_>, played: &Played) -> ResultRow {
    let (first, second) = finish.players;
    let players = if seat_played_by(&played.last, PlayerId::P1) == PlayerId::P1 {
        (first, second)
    } else {
        (second, first)
    };
    let ended = played.last.result.as_ref().expect("a finished game");
    let winner = match ended.winner {
        Winner::P1 => json!(players.0),
        Winner::P2 => json!(players.1),
        Winner::Draw => Value::Null,
    };
    from(spread(
        json!({
            "matchId": finish.id,
            "players": [players.0, players.1],
            "winnerProfileId": winner,
            "reason": to_json(&ended.reason),
            "turns": played.last.turn,
            "endedAt": finish.ended_at,
            "ratingBefore": [1000, 1000],
            "ratingAfter": [1000, 1000],
        }),
        &finish.result,
    ))
}

async fn seed_finished(app: &Arc<App>, finish: Finish<'_>, played: &Played) {
    let created_at = finish.ended_at - DAY_MS / 24;
    q!(app, matches_create(&match_row(finish.id, finish.players, played, created_at, &finish.row)));
    let rows: Vec<MatchActionRow> = played
        .log
        .iter()
        .enumerate()
        .map(|(n, action)| MatchActionRow {
            match_id: finish.id.to_string(),
            seq: i64::try_from(n + 1).expect("a small seq"),
            action: action.clone(),
            at: created_at,
        })
        .collect();
    q!(app, matches_append_actions(&rows));
    q!(app, results_insert(&result_row(&finish, played)));
    q!(app, matches_finish(finish.id, finish.ended_at));
    if let Some(hash) = &finish.hash {
        q!(app, matches_record_final_hash(finish.id, hash));
    }
}

async fn all_steps(app: &Arc<App>, match_id: &str, token: &str) -> Vec<Value> {
    let mut steps: Vec<Value> = Vec::new();
    loop {
        let (status, body) = get(app, &format!("/api/replays/{match_id}?from={}", steps.len()), token).await;
        assert_eq!(status, 200, "{body}");
        let keys: Vec<&String> = body.as_object().expect("an object").keys().collect();
        // R1834002, R1834003, R3976000: the seats' loadouts, the page's card picks and the seats' portraits
        // ride beside the steps.
        assert_eq!(keys, vec!["cardLoadouts", "from", "loadouts", "matchId", "portraits", "steps", "total"]);
        assert_eq!(body["matchId"], match_id);
        assert_eq!(body["from"], steps.len());
        let page = body["steps"].as_array().expect("steps").clone();
        assert!(!page.is_empty(), "an empty page at {}", steps.len());
        assert!(page.len() <= REPLAY_PAGE_STEPS);
        let total = body["total"].as_u64().expect("a total") as usize;
        steps.extend(page);
        if steps.len() >= total {
            assert_eq!(steps.len(), total);
            return steps;
        }
    }
}

/// Step `k` as `seat`'s person was shown it live, its action's trail included (R10440000).
fn step_of(played: &Played, k: usize, seat: PlayerId) -> Value {
    let state = match k.checked_sub(1) {
        None => played.state_at(0),
        Some(before) => reduce_watched(&played.state_at(before), &played.log[before], &PLAYER_IDS).state,
    };
    json!({ "step": k, "turn": state.turn, "view": to_json(&view_for(&state, seat)) })
}

fn error_code(body: &Value) -> &str {
    body["error"]["code"].as_str().unwrap_or("")
}

mod r768_the_steps {
    use super::*;

    #[tokio::test]
    async fn r768_both_seats_steps_equal_view_for_after_a_fresh_fold_of_every_prefix() {
        let (app, tokens) = app_with_players().await;
        let played = played_game("replay-route-1", PLAYED_ACTIONS);
        assert!(played.steps() > 2 * REPLAY_PAGE_STEPS, "the game spans three pages");
        seed_finished(&app, Finish::new("m-1", &played, now_ms()), &played).await;

        for (token, seat) in [(&tokens.a, PlayerId::P1), (&tokens.b, PlayerId::P2)] {
            let steps = all_steps(&app, "m-1", token).await;
            assert_eq!(steps.len(), played.steps());
            for (k, step) in steps.iter().enumerate() {
                let keys: Vec<&String> = step.as_object().expect("a step").keys().collect();
                assert_eq!(keys, vec!["step", "turn", "view"]);
                assert_eq!(step, &step_of(&played, k, seat), "{seat} step {k}");
            }
            let text = Value::Array(steps).to_string();
            assert!(!text.contains(&played.seed), "the seed left the server");
            assert!(!text.contains("logged-action-"), "the log left the server");
        }
    }

    #[tokio::test]
    async fn r768_r677_steps_follow_the_seat_the_account_played_after_a_glitch_swap() {
        let (app, tokens) = app_with_players().await;
        install_test_cards();
        let decks = (fake_deck(&[TEST_GLITCH_SWAP]), fake_deck(&[]));
        let seed = (0..5_000)
            .map(|k| format!("replay-glitch-{k}"))
            .find(|seed| {
                hand_card(
                    &past_the_mulligans(&begun_game(seed, decks.clone())),
                    PlayerId::P1,
                    TEST_GLITCH_SWAP,
                )
                .is_some()
            })
            .expect("a seed that deals the swap to p1");
        let mut state = begun_game(&seed, decks.clone());
        let mut log = Vec::new();
        for seat in [PlayerId::P1, PlayerId::P2] {
            let keep = state.players[seat].hand.iter().map(|card| card.id.clone()).collect();
            state = act(&state, &mut log, seat, ActionBody::Mulligan { keep });
        }
        let card = hand_card(&state, PlayerId::P1, TEST_GLITCH_SWAP).expect("the swap in hand");
        state = act(&state, &mut log, PlayerId::P1, from(json!({ "type": "play", "instanceId": card })));
        let (last, log) = play_out(state, log, 5);
        let played = Played { seed, decks, log, last };
        assert_eq!(seat_played_by(&played.last, PlayerId::P1), PlayerId::P2);
        seed_finished(&app, Finish::new("m-glitch", &played, now_ms()), &played).await;

        let (status, body) = get(&app, "/api/replays/m-glitch", &tokens.a).await;
        assert_eq!(status, 200, "{body}");
        let first: Vec<Value> = body["steps"].as_array().expect("steps").clone();
        assert_eq!(first.len(), 3);
        let steps = all_steps(&app, "m-glitch", &tokens.a).await;
        for (k, step) in steps.iter().enumerate() {
            let seat = if k < 3 { PlayerId::P1 } else { PlayerId::P2 };
            assert_eq!(step, &step_of(&played, k, seat), "A's step {k}");
        }
        let steps = all_steps(&app, "m-glitch", &tokens.b).await;
        for (k, step) in steps.iter().enumerate() {
            let seat = if k < 3 { PlayerId::P2 } else { PlayerId::P1 };
            assert_eq!(step, &step_of(&played, k, seat), "B's step {k}");
        }
    }

    #[tokio::test]
    async fn r768_r677_a_page_asked_for_from_the_swap_starts_in_the_new_seat() {
        let (app, tokens) = app_with_players().await;
        install_test_cards();
        // Whichever cards open, the first turn's holder has the swap.
        let seed = "replay-glitch-page".to_string();
        let decks = (fake_deck(&[TEST_GLITCH_SWAP]), fake_deck(&[TEST_GLITCH_SWAP]));
        let mut state = begun_game(&seed, decks.clone());
        let mut log = Vec::new();
        for seat in [PlayerId::P1, PlayerId::P2] {
            let keep = state.players[seat].hand.iter().map(|card| card.id.clone()).collect();
            state = act(&state, &mut log, seat, ActionBody::Mulligan { keep });
        }
        let holder = state.active;
        let card = hand_card(&state, holder, TEST_GLITCH_SWAP).expect("the swap in hand");
        state = act(&state, &mut log, holder, from(json!({ "type": "play", "instanceId": card })));
        let (last, log) = play_out(state, log, 5);
        let played = Played { seed, decks, log, last };
        seed_finished(&app, Finish::new("m-swap", &played, now_ms()), &played).await;

        for (token, home) in [(&tokens.a, PlayerId::P1), (&tokens.b, PlayerId::P2)] {
            let (status, body) = get(&app, "/api/replays/m-swap?from=2", token).await;
            assert_eq!(status, 200, "{body}");
            assert_eq!(body["steps"], json!([step_of(&played, 2, home)]), "{home}");
            let (status, body) = get(&app, "/api/replays/m-swap?from=3&count=2", token).await;
            assert_eq!(status, 200, "{body}");
            let now = home.opponent();
            assert_eq!(body["steps"], json!([step_of(&played, 3, now), step_of(&played, 4, now)]), "{home}");
        }
    }

    #[tokio::test]
    async fn r768_caps_a_page_at_replay_page_steps() {
        let (app, tokens) = app_with_players().await;
        let played = played_game("replay-route-2", PLAYED_ACTIONS);
        seed_finished(&app, Finish::new("m-cap", &played, now_ms()), &played).await;

        let (status, body) = get(&app, "/api/replays/m-cap?count=1000", &tokens.a).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["steps"].as_array().map(Vec::len), Some(REPLAY_PAGE_STEPS));
        let (status, body) = get(&app, "/api/replays/m-cap?from=3&count=2", &tokens.a).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(
            body["steps"],
            json!([step_of(&played, 3, PlayerId::P1), step_of(&played, 4, PlayerId::P1)])
        );

        let total = played.steps();
        for query in
            ["count=0".to_string(), format!("from={total}"), "from=x".to_string(), "count=-1".to_string()]
        {
            let (status, body) = get(&app, &format!("/api/replays/m-cap?{query}"), &tokens.a).await;
            assert_eq!(status, 400, "{query}: {body}");
        }
    }
}

mod r768_the_refusals {
    use super::*;

    #[tokio::test]
    async fn r768_a_non_seat_gets_the_same_not_found_as_an_unknown_match() {
        let (app, tokens) = app_with_players().await;
        let played = played_game("replay-route-3", 4);
        seed_finished(&app, Finish::new("m-seat", &played, now_ms()), &played).await;

        let (status, held) = get(&app, "/api/replays/m-seat", &tokens.c).await;
        let (unknown_status, unknown) = get(&app, "/api/replays/no-such-match", &tokens.c).await;
        assert_eq!((status, unknown_status), (404, 404));
        assert_eq!(held, unknown);
        assert_eq!(error_code(&held), "not_found");
        assert_eq!(get(&app, "/api/replays/m-seat", &tokens.a).await.0, 200);
    }

    #[tokio::test]
    async fn r768_refuses_an_open_or_live_match() {
        let (app, tokens) = app_with_players().await;
        let played = played_game("replay-route-4", 4);
        q!(app, matches_create(&match_row("m-live", (A, B), &played, now_ms(), &json!({}))));
        let (status, body) = get(&app, "/api/replays/m-live", &tokens.a).await;
        assert_eq!(status, 409, "{body}");
        assert_eq!(error_code(&body), "conflict");

        let now = now_ms();
        let room: Room = from(json!({
            "code": "ABC234",
            "hostProfileId": A,
            "mode": "bo1",
            "hostDeck": played.decks.0,
            "hostTrio": null,
            "catalogVersion": jackioh_cards::catalog_version(),
            "createdAt": now,
            "expiresAt": now + 600_000,
            "guestProfileId": null,
            "matchId": null,
        }));
        assert!(q!(app, rooms_create(&room)));
        assert!(q!(app, rooms_claim("ABC234", B, "m-open", now)).is_some());
        for token in [&tokens.a, &tokens.b] {
            assert_eq!(get(&app, "/api/replays/m-open", token).await.0, 409);
        }
        assert_eq!(get(&app, "/api/replays/m-open", &tokens.c).await.0, 404);
    }

    #[tokio::test]
    async fn r768_a_purged_log_answers_gone_and_is_not_listed() {
        let (app, tokens) = app_with_players().await;
        let played = played_game("replay-route-5", 4);
        let long_ago = now_ms() - (MATCH_ACTION_RETENTION_DAYS + 1) * DAY_MS;
        seed_finished(&app, Finish::new("m-old", &played, long_ago), &played).await;
        let (_, before) = get(&app, "/api/replays", &tokens.a).await;
        assert_eq!(before["replays"][0]["matchId"], "m-old");

        let purged = purge_expired(&app).await.expect("the purge runs");
        assert_eq!(purged.match_actions, played.log.len() as i64);
        let (status, body) = get(&app, "/api/replays/m-old", &tokens.a).await;
        assert_eq!(status, 410, "{body}");
        assert_eq!(error_code(&body), "gone");
        assert_eq!(body["error"]["message"], "expired");
        let (status, list) = get(&app, "/api/replays", &tokens.a).await;
        assert_eq!(status, 200);
        assert_eq!(list["replays"], json!([]));
    }

    #[tokio::test]
    async fn r768_refuses_a_fold_that_misses_its_hash_or_its_result_row_with_the_reason() {
        let (app, tokens) = app_with_players().await;
        let played = played_game("replay-route-6", 8);
        let now = now_ms();
        // A winner who has since deleted their account leaves a winnerless row with their seat
        // emptied (migration 0012); B begins in the winning seat for that case.
        let winner = played.last.result.as_ref().expect("a finished game").winner;
        assert_ne!(winner, Winner::Draw, "the game is conceded");
        let (b_won, emptied) =
            if winner == Winner::P1 { ((B, A), json!(["", A])) } else { ((A, B), json!([A, ""])) };
        let cases: Vec<(Finish<'_>, Option<&str>)> = vec![
            (
                Finish { hash: Some("not-the-hash".to_string()), ..Finish::new("m-bad-hash", &played, now) },
                Some("rules_changed"),
            ),
            (
                Finish {
                    hash: None,
                    result: json!({ "turns": played.last.turn + 1 }),
                    ..Finish::new("m-bad-turns", &played, now)
                },
                Some("rules_changed"),
            ),
            (Finish { hash: None, ..Finish::new("m-legacy", &played, now) }, None),
            (
                Finish {
                    players: b_won,
                    hash: None,
                    result: json!({ "players": emptied, "winnerProfileId": null }),
                    ..Finish::new("m-legacy-deleted-winner", &played, now)
                },
                None,
            ),
            (
                Finish {
                    row: json!({ "catalogVersion": OLD_CATALOG }),
                    ..Finish::new("m-old-patch", &played, now)
                },
                Some("earlier_patch"),
            ),
        ];
        for (finish, refusal) in cases {
            let id = finish.id.to_string();
            let home = if finish.players.0 == A { PlayerId::P1 } else { PlayerId::P2 };
            seed_finished(&app, finish, &played).await;
            let (status, body) = get(&app, &format!("/api/replays/{id}"), &tokens.a).await;
            match refusal {
                Some(reason) => {
                    assert_eq!(status, 422, "{id}: {body}");
                    assert_eq!(error_code(&body), "replay_unavailable", "{id}");
                    assert_eq!(body["error"]["details"]["reason"], reason, "{id}");
                    assert!(body.get("steps").is_none(), "{id}: a refusal gives no step");
                }
                None => {
                    assert_eq!(status, 200, "{id}: {body}");
                    assert_eq!(body["steps"][0], step_of(&played, 0, home), "{id}");
                }
            }
        }
    }
}

mod r768_the_list {
    use super::*;
    use std::sync::Mutex;

    #[tokio::test]
    async fn r10378001_the_list_says_when_valor_decided_the_game() {
        let (app, tokens) = app_with_players().await;
        let played = played_game("replay-valor", 4);
        let end = now_ms();
        for (id, reason) in [("m-valor", "valor"), ("m-hero", "hero-death")] {
            let finish = Finish { result: json!({ "reason": reason }), ..Finish::new(id, &played, end) };
            seed_finished(&app, finish, &played).await;
        }
        let (status, body) = get(&app, "/api/replays", &tokens.a).await;
        assert_eq!(status, 200, "{body}");
        let rows = body["replays"].as_array().expect("rows");
        let said = |id: &str| rows.iter().find(|row| row["matchId"] == id).expect("listed").get("onValor");
        assert_eq!(said("m-valor"), Some(&json!(true)));
        assert_eq!(said("m-hero"), None, "every other row keeps its fields");
    }

    /// R6370000: the list names a format game's format, and none for a game of every set.
    #[tokio::test]
    async fn r6370000_the_replays_list_names_the_format() {
        let (app, tokens) = app_with_players().await;
        let played = played_game("replay-route-format", 6);
        let now = now_ms();
        seed_finished(&app, Finish::new("m-every-set", &played, now - 2_000), &played).await;
        seed_finished(
            &app,
            Finish {
                row: json!({ "mode": "random", "format": "classic" }),
                ..Finish::new("m-classic", &played, now - 1_000)
            },
            &played,
        )
        .await;
        let (status, body) = get(&app, "/api/replays", &tokens.a).await;
        assert_eq!(status, 200, "{body}");
        let listed = body["replays"].as_array().expect("replays");
        let of = |id: &str| listed.iter().find(|entry| entry["matchId"] == id).cloned().expect("listed");
        assert_eq!(of("m-classic")["format"], "classic");
        assert_eq!(of("m-every-set").get("format"), None);
    }

    #[tokio::test]
    async fn r8984000_a_row_marks_a_tokens_seat_and_a_row_between_people_has_no_mark() {
        let (app, tokens) = app_with_players().await;
        let played = played_game("replay-route-automated", 6);
        let now = now_ms();
        let loadouts = |first, second| {
            let seat = |automated| Loadout { automated, ..Loadout::defaults() };
            json!({ "loadouts": to_json(&(seat(first), seat(second))) })
        };
        for (id, row, ago) in [
            ("m-people", loadouts(false, false), 3_000),
            ("m-token-first", loadouts(true, false), 2_000),
            ("m-token-second", loadouts(false, true), 1_000),
        ] {
            seed_finished(&app, Finish { row, ..Finish::new(id, &played, now - ago) }, &played).await;
        }

        for token in [&tokens.a, &tokens.b] {
            let (status, body) = get(&app, "/api/replays", token).await;
            assert_eq!(status, 200, "{body}");
            let listed = body["replays"].as_array().expect("replays");
            let of = |id: &str| listed.iter().find(|entry| entry["matchId"] == id).cloned().expect("listed");
            assert_eq!(of("m-token-first")["automated"], json!({ "p1": true, "p2": false }));
            assert_eq!(of("m-token-second")["automated"], json!({ "p1": false, "p2": true }));
            let people = of("m-people");
            let keys: Vec<&String> = people.as_object().expect("a row").keys().collect();
            assert_eq!(
                keys,
                ["endedAt", "matchId", "mode", "opponent", "portraits", "result", "seat", "steps", "turns"],
                "{people}"
            );
        }
    }

    #[tokio::test]
    async fn r10039002_the_match_history_carries_the_opponents_face() {
        let (app, tokens) = app_with_players().await;
        let played = played_game("replay-route-7", 6);
        let now = now_ms();
        seed_finished(&app, Finish::new("m-bea", &played, now - 1_000), &played).await;
        seed_finished(&app, Finish { players: (A, C), ..Finish::new("m-cy", &played, now) }, &played).await;
        let worn = FacePatch { picture: None, frame: Some(Some("frame-carved-wood".to_string())) };
        q!(app, profiles_set_face(B, &worn));

        let (status, body) = get(&app, "/api/replays", &tokens.a).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["replays"][0]["opponent"], json!({ "profileId": C, "username": "Cy" }));
        assert_eq!(
            body["replays"][1]["opponent"]["face"],
            json!({ "picture": "picture-standard", "frame": "frame-carved-wood" })
        );
    }

    #[tokio::test]
    async fn r768_lists_newest_first_with_seat_result_portraits_and_opponent() {
        let (app, tokens) = app_with_players().await;
        let played = played_game("replay-route-7", 6);
        let now = now_ms();
        seed_finished(&app, Finish::new("m-plain", &played, now - 4_000), &played).await;
        seed_finished(
            &app,
            Finish { row: json!({ "mode": "bo1" }), ..Finish::new("m-bo1", &played, now - 3_000) },
            &played,
        )
        .await;
        seed_finished(
            &app,
            Finish {
                players: (B, A),
                row: json!({ "portraits": ["gary", "timmy"] }),
                ..Finish::new("m-portraits", &played, now - 2_000)
            },
            &played,
        )
        .await;
        seed_finished(
            &app,
            Finish {
                hash: Some("not-the-hash".to_string()),
                ..Finish::new("m-bad-hash", &played, now - 1_000)
            },
            &played,
        )
        .await;
        q!(app, matches_create(&match_row("m-live", (A, B), &played, now, &json!({}))));
        seed_finished(&app, Finish { players: (B, C), ..Finish::new("m-others", &played, now) }, &played)
            .await;

        // The list folds nothing: it says `rules_changed` once an opening has found it.
        let (status, opened) = get(&app, "/api/replays/m-bad-hash", &tokens.a).await;
        assert_eq!(status, 422, "{opened}");

        let (status, body) = get(&app, "/api/replays", &tokens.a).await;
        assert_eq!(status, 200, "{body}");
        let ids: Vec<&str> = body["replays"]
            .as_array()
            .expect("replays")
            .iter()
            .map(|entry| entry["matchId"].as_str().unwrap_or(""))
            .collect();
        assert_eq!(ids, vec!["m-bad-hash", "m-portraits", "m-bo1", "m-plain"]);
        assert!(body["nextBefore"].is_null());

        let ended = played.last.result.as_ref().expect("a finished game");
        let result_for = |seat: &str| match (ended.winner, seat) {
            (Winner::Draw, _) => "draw",
            (Winner::P1, "p1") | (Winner::P2, "p2") => "win",
            _ => "loss",
        };
        let entry = |id: &str, ended_at: i64, seat: &str, mode: Value, portraits: [&str; 2]| {
            json!({
                "matchId": id,
                "mode": mode,
                "endedAt": ended_at,
                "seat": seat,
                "result": result_for(seat),
                "turns": played.last.turn,
                "steps": played.steps(),
                "portraits": { "p1": portraits[0], "p2": portraits[1] },
                "opponent": { "profileId": B, "username": B_NAME },
            })
        };
        let mut bad_hash = entry("m-bad-hash", now - 1_000, "p1", Value::Null, ["vanilla", "vanilla"]);
        bad_hash["unavailable"] = json!("rules_changed");
        assert_eq!(
            body["replays"],
            json!([
                bad_hash,
                entry("m-portraits", now - 2_000, "p2", Value::Null, ["gary", "timmy"]),
                entry("m-bo1", now - 3_000, "p1", json!("bo1"), ["vanilla", "vanilla"]),
                entry("m-plain", now - 4_000, "p1", Value::Null, ["vanilla", "vanilla"]),
            ])
        );
        let text = body.to_string();
        assert!(!text.contains(&played.seed), "the seed left the server");
        assert!(!text.contains("logged-action-"), "the log left the server");

        let (_, others) = get(&app, "/api/replays", &tokens.c).await;
        assert_eq!(others["replays"][0]["matchId"], "m-others");
        assert_eq!(others["replays"][0]["opponent"], json!({ "profileId": B, "username": B_NAME }));

        // R1436: the username is read as the list is, so a rename shows on past games too.
        {
            let mut data = fake_lock(&app).await;
            let profile = data.tables.profiles.iter_mut().find(|found| found.id == B);
            profile.expect("B's profile").username_base = "Beatrix".to_string();
        }
        let (_, renamed) = get(&app, "/api/replays", &tokens.a).await;
        assert_eq!(renamed["replays"][3]["opponent"]["username"], "Beatrix");
    }

    #[tokio::test]
    async fn r768_the_list_folds_nothing_and_says_rules_changed_once_an_opening_found_it() {
        let (app, tokens) = app_with_players().await;
        let played = played_game("replay-route-10", 6);
        let now = now_ms();
        let bad_hash = Finish {
            hash: Some("not-the-hash".to_string()),
            ..Finish::new("m-bad-hash", &played, now - 2_000)
        };
        seed_finished(&app, bad_hash, &played).await;
        let old_patch = Finish {
            row: json!({ "catalogVersion": OLD_CATALOG }),
            ..Finish::new("m-old-patch", &played, now - 1_000)
        };
        seed_finished(&app, old_patch, &played).await;
        fake_lock(&app).await.on_call = Some(Arc::new(|called: &str| {
            if called == "matches.actions" {
                Err(StoreError::Other("the list read a log".to_string()))
            } else {
                Ok(())
            }
        }));

        let (status, list) = get(&app, "/api/replays", &tokens.a).await;

        assert_eq!(status, 200, "{list}");
        assert_eq!(list["replays"][0]["matchId"], "m-old-patch");
        assert_eq!(list["replays"][0]["unavailable"], "earlier_patch");
        assert_eq!(list["replays"][1]["matchId"], "m-bad-hash");
        assert!(list["replays"][1].get("unavailable").is_none(), "{list}");
        assert_eq!(app.replays.cache.held(now_ms()), 0, "the list opened no replay");

        fake_lock(&app).await.on_call = None;
        let (status, opened) = get(&app, "/api/replays/m-bad-hash", &tokens.a).await;
        assert_eq!(status, 422, "{opened}");
        let (_, again) = get(&app, "/api/replays", &tokens.a).await;
        assert_eq!(again["replays"][1]["unavailable"], "rules_changed");
    }

    /// A deterministic match id for the paging tests: real match ids are uuids (`queue::new_uuid`),
    /// and the route refuses a cursor over anything else (#4838), so the fixtures are uuids too.
    fn page_match_id(n: u64) -> String {
        format!("0f1e2d3c-4b5a-4968-8776-{n:012}")
    }

    #[tokio::test]
    async fn r768_pages_the_list_by_cursor() {
        let (app, tokens) = app_with_players().await;
        let played = played_game("replay-route-8", 2);
        let now = now_ms();
        let count = REPLAY_LIST_PAGE + 1;
        for n in 0..count {
            let id = page_match_id(n as u64);
            seed_finished(
                &app,
                Finish {
                    row: json!({ "catalogVersion": OLD_CATALOG }),
                    ..Finish::new(&id, &played, now - n as i64)
                },
                &played,
            )
            .await;
        }
        let (status, first) = get(&app, "/api/replays", &tokens.a).await;
        assert_eq!(status, 200, "{first}");
        assert_eq!(first["replays"].as_array().map(Vec::len), Some(REPLAY_LIST_PAGE));
        assert_eq!(first["replays"][0]["matchId"], page_match_id(0));
        assert_eq!(first["replays"][0]["unavailable"], "earlier_patch");
        let next_before = first["nextBefore"].as_str().expect("a cursor").to_string();

        let (status, second) = get(&app, &format!("/api/replays?before={next_before}"), &tokens.a).await;
        assert_eq!(status, 200, "{second}");
        assert_eq!(
            second["replays"]
                .as_array()
                .map(|entries| entries.iter().map(|entry| entry["matchId"].clone()).collect::<Vec<_>>()),
            Some(vec![json!(page_match_id(REPLAY_LIST_PAGE as u64))])
        );
        assert!(second["nextBefore"].is_null());
        let (status, again) = get(&app, &format!("/api/replays?before={next_before}"), &tokens.a).await;
        assert_eq!(status, 200, "{again}");
        assert_eq!(again, second);
        // `offset` is gone, and a cursor that is not a page's `nextBefore` is refused: junk, and a
        // well-formed time over a non-uuid id (which Postgres could not cast, #4838).
        assert_eq!(get(&app, "/api/replays?offset=3", &tokens.a).await.0, 400);
        assert_eq!(get(&app, "/api/replays?before=junk", &tokens.a).await.0, 400);
        assert_eq!(get(&app, "/api/replays?before=0_junk", &tokens.a).await.0, 400);
        assert_eq!(
            get(&app, "/api/replays?before=0_zzzzzzzz-zzzz-zzzz-zzzz-zzzzzzzzzzzz", &tokens.a).await.0,
            400
        );
        // A time past the cursor's future bound is refused before Postgres's `to_timestamp` errors
        // on it (which the memory store would answer 200 for): i64's max, and any time more than a
        // day past now.
        assert_eq!(
            get(&app, &format!("/api/replays?before=9223372036854775807_{}", page_match_id(0)), &tokens.a)
                .await
                .0,
            400
        );
        assert_eq!(
            get(
                &app,
                &format!("/api/replays?before={}_{}", now_ms() + 2 * DAY_MS, page_match_id(0)),
                &tokens.a
            )
            .await
            .0,
            400
        );
    }

    /// A match finishing and another's log purged between two page reads skip and repeat no row: the
    /// second page starts at the first page's cursor, not at an offset.
    #[tokio::test]
    async fn pages_by_cursor_survive_an_insert_and_a_purge_between_reads() {
        let (app, tokens) = app_with_players().await;
        let played = played_game("replay-route-12", 2);
        let now = now_ms();
        for n in 0..REPLAY_LIST_PAGE {
            let id = page_match_id(n as u64);
            seed_finished(&app, Finish::new(&id, &played, now - n as i64), &played).await;
        }
        let long_ago = now - (MATCH_ACTION_RETENTION_DAYS + 1) * DAY_MS;
        let old_id = page_match_id(100);
        seed_finished(&app, Finish::new(&old_id, &played, long_ago), &played).await;

        let (status, first) = get(&app, "/api/replays", &tokens.a).await;
        assert_eq!(status, 200, "{first}");
        let shown: Vec<String> = first["replays"]
            .as_array()
            .expect("replays")
            .iter()
            .map(|entry| entry["matchId"].as_str().unwrap_or("").to_string())
            .collect();
        assert_eq!(shown.len(), REPLAY_LIST_PAGE);
        let next_before = first["nextBefore"].as_str().expect("a cursor").to_string();

        // One match ends above the cursor, and the old game waiting below it loses its log, before the
        // second read.
        let new_id = page_match_id(101);
        seed_finished(&app, Finish::new(&new_id, &played, now + 1_000), &played).await;
        let purged = purge_expired(&app).await.expect("the purge runs");
        assert_eq!(purged.match_actions, played.log.len() as i64);

        let (status, second) = get(&app, &format!("/api/replays?before={next_before}"), &tokens.a).await;
        assert_eq!(status, 200, "{second}");
        let rest: Vec<String> = second["replays"]
            .as_array()
            .expect("replays")
            .iter()
            .map(|entry| entry["matchId"].as_str().unwrap_or("").to_string())
            .collect();
        // The purged game is gone, and nothing below the cursor is skipped or repeated: the pages
        // concatenate exactly onto the first page (an offset would repeat its last row here).
        assert!(rest.is_empty(), "{rest:?}");
        let mut concatenated = shown.clone();
        concatenated.extend(rest);
        let mut seen = std::collections::BTreeSet::new();
        assert!(concatenated.iter().all(|id| seen.insert(id)), "{concatenated:?}");
        assert_eq!(concatenated, shown);
        let (status, again) = get(&app, &format!("/api/replays?before={next_before}"), &tokens.a).await;
        assert_eq!(status, 200, "{again}");
        assert_eq!(again, second);
        let (status, fresh) = get(&app, "/api/replays", &tokens.a).await;
        assert_eq!(status, 200, "{fresh}");
        assert_eq!(fresh["replays"][0]["matchId"], new_id);
    }

    /// The result a listing gives the caller is the one their record counts (`results_record_for`): a
    /// winnerless row is a loss when its ending always names a winner, an effect's win included (R1412),
    /// since its winner has deleted their account; a winnerless `alt-win` is a draw (R850).
    #[tokio::test]
    async fn r768_r1412_a_winnerless_result_reads_as_the_record_counts_it() {
        let (app, tokens) = app_with_players().await;
        let played = played_game("replay-route-9", 2);
        let now = now_ms();
        let cases = [
            ("m-won", json!({ "winnerProfileId": A }), "win"),
            ("m-lost", json!({ "winnerProfileId": B }), "loss"),
            (
                "m-deleted-concede",
                json!({ "players": [A, ""], "winnerProfileId": null, "reason": "concede" }),
                "loss",
            ),
            (
                "m-deleted-effect",
                json!({ "players": [A, ""], "winnerProfileId": null, "reason": "won-by-effect" }),
                "loss",
            ),
            ("m-alt-draw", json!({ "winnerProfileId": null, "reason": "alt-win" }), "draw"),
            ("m-turn-cap", json!({ "winnerProfileId": null, "reason": "turn-cap" }), "draw"),
        ];
        for (n, (id, result, _)) in cases.iter().enumerate() {
            seed_finished(
                &app,
                Finish { result: result.clone(), ..Finish::new(id, &played, now - n as i64) },
                &played,
            )
            .await;
        }
        let (status, body) = get(&app, "/api/replays", &tokens.a).await;
        assert_eq!(status, 200, "{body}");
        let listed: Vec<(&str, &str)> = body["replays"]
            .as_array()
            .expect("replays")
            .iter()
            .map(|entry| (entry["matchId"].as_str().unwrap_or(""), entry["result"].as_str().unwrap_or("")))
            .collect();
        let expected: Vec<(&str, &str)> = cases.iter().map(|(id, _, result)| (*id, *result)).collect();
        assert_eq!(listed, expected);
    }

    /// A page costs one list read plus the one batched opponent read, however many rows it holds.
    #[tokio::test]
    async fn r768_the_list_reads_a_page_in_a_constant_number_of_store_calls() {
        let (app, tokens) = app_with_players().await;
        let played = played_game("replay-route-11", 6);
        let now = now_ms();
        for id in ["m-cost-0", "m-cost-1"] {
            seed_finished(&app, Finish::new(id, &played, now), &played).await;
        }
        // R3210000: A's first signed-in request also refreshes A's presence, so the count is the page's own.
        let (status, _) = get(&app, "/api/replays", &tokens.a).await;
        assert_eq!(status, 200);
        let calls = Arc::new(Mutex::new(Vec::<String>::new()));
        let seen = calls.clone();
        fake_lock(&app).await.on_call = Some(Arc::new(move |called: &str| {
            seen.lock().expect("call log").push(called.to_string());
            Ok(())
        }));

        let (status, _) = get(&app, "/api/replays", &tokens.a).await;
        assert_eq!(status, 200);
        let mut first = calls.lock().expect("call log").clone();
        first.sort();

        for id in ["m-cost-2", "m-cost-3", "m-cost-4"] {
            seed_finished(&app, Finish::new(id, &played, now), &played).await;
        }
        calls.lock().expect("call log").clear();
        let (status, _) = get(&app, "/api/replays", &tokens.a).await;
        assert_eq!(status, 200);
        let mut second = calls.lock().expect("call log").clone();
        second.sort();

        fake_lock(&app).await.on_call = None;

        assert_eq!(first, second, "the page costs the same calls however many rows it holds");
        // `profiles.getByUserId` is the request's own sign-in, not the page.
        assert_eq!(
            first,
            vec![
                "profiles.getByUserId".to_string(),
                "profiles.getMany".to_string(),
                "replays.listWithModes".to_string(),
            ]
        );
    }

    /// #10124: a replay page open reads the match's row once, however many pages the replay turns.
    #[tokio::test]
    async fn r768_a_page_open_reads_the_match_row_once() {
        let (app, tokens) = app_with_players().await;
        let played = played_game("replay-route-12", 6);
        seed_finished(&app, Finish::new("m-once", &played, now_ms()), &played).await;
        // The first open folds the game; the presence refresh lands here too, not in the measured open.
        let (status, _) = get(&app, "/api/replays/m-once", &tokens.a).await;
        assert_eq!(status, 200);
        let calls = Arc::new(Mutex::new(Vec::<String>::new()));
        let seen = calls.clone();
        fake_lock(&app).await.on_call = Some(Arc::new(move |called: &str| {
            seen.lock().expect("call log").push(called.to_string());
            Ok(())
        }));
        // A later page of the same replay, served from the kept opening.
        let (status, body) = get(&app, "/api/replays/m-once?from=1", &tokens.a).await;
        assert_eq!(status, 200, "{body}");
        fake_lock(&app).await.on_call = None;
        let calls = calls.lock().expect("call log").clone();
        let rows: Vec<&str> = calls
            .iter()
            .map(String::as_str)
            .filter(|name| {
                matches!(*name, "matches.seats" | "replays.get" | "matches.modeOf" | "replays.pageOpen")
            })
            .collect();
        assert_eq!(rows, vec!["replays.pageOpen"], "one page open reads the match row once: {calls:?}");
    }
}

mod r768_bounded_cost {
    use super::*;

    #[tokio::test]
    async fn r768_the_replay_routes_answer_429_past_their_allowance() {
        let (app, tokens) = app_with_players().await;
        for n in 0..REPLAY_REQUESTS_PER_MINUTE {
            let (status, body) = get(&app, "/api/replays", &tokens.a).await;
            assert_eq!(status, 200, "request {n}: {body}");
        }
        let (status, headers, body) =
            call(&app, "GET", "/api/replays/no-such-match", Some(&tokens.a), Value::Null).await;
        assert_eq!(status, 429, "{body}");
        assert_eq!(error_code(&body), "rate_limited");
        assert!(headers.contains_key("retry-after"));
        assert_eq!(get(&app, "/api/replays", &tokens.b).await.0, 200);
    }

    fn refused() -> Arc<ReplayOpen> {
        Arc::new(ReplayOpen::Refused { reason: ReplayRefusal::EarlierPatch })
    }

    #[test]
    fn r768_the_cache_holds_at_most_replay_cache_matches_for_at_most_its_ttl() {
        let cache = ReplayCache::default();
        let extra = 3;
        for n in 0..REPLAY_CACHE_MATCHES + extra {
            cache.put(&format!("m-{n}"), refused(), 0);
            assert!(cache.held(0) <= REPLAY_CACHE_MATCHES);
        }
        assert_eq!(cache.held(0), REPLAY_CACHE_MATCHES);
        for n in 0..extra {
            assert!(cache.get(&format!("m-{n}"), 0).is_none(), "m-{n}");
        }
        let oldest = format!("m-{extra}");
        assert!(cache.get(&oldest, 0).is_some());
        cache.put("m-new", refused(), 0);
        assert!(cache.get(&oldest, 0).is_some());
        assert!(cache.get(&format!("m-{}", extra + 1), 0).is_none());
        assert_eq!(cache.held(0), REPLAY_CACHE_MATCHES);

        let ttl_ms = REPLAY_CACHE_TTL_SECONDS * 1000;
        assert!(cache.get("m-new", ttl_ms - 1).is_some());
        assert_eq!(cache.held(ttl_ms), 0);
        assert!(cache.get("m-new", ttl_ms).is_none());
    }

    /// The retention purge's clear: every replay goes, however recently it was opened.
    #[test]
    fn the_cache_forgets_every_replay_when_cleared() {
        let cache = ReplayCache::default();
        cache.put("m-1", refused(), 0);
        cache.put("m-2", refused(), 0);
        cache.clear();
        assert_eq!(cache.held(0), 0);
        assert!(cache.get("m-1", 0).is_none());
    }
}

// Older shipped versions (R767000)
mod r767000_the_versions {
    use super::*;

    use indexmap::IndexMap;
    use jackioh_engine::testkit::{
        clear_overrides, register_catalog_as, register_shipped, registered_catalog, registered_win_rates,
    };
    use jackioh_engine::{CardDefs, ShippedCatalog, find_instance};

    const PLAYED_ON: &str = "v-n";

    fn played_with_plays(seed: &str, max: usize) -> Played {
        install_test_cards();
        let decks = decks_that_open_on_the_mulligans(&real_pool(), seed);
        let mut state = begun_game(seed, decks.clone());
        let mut log = Vec::new();
        while state.result.is_none() && log.len() < max {
            let seat = seat_to_act(&state).expect("a seat to act");
            let legal = legal_actions(&state, seat);
            let pick = |wanted: fn(&ActionBody) -> bool| legal.iter().find(|body| wanted(body)).cloned();
            let body = pick(|body| matches!(body, ActionBody::Play { .. }))
                .or_else(|| pick(|body| matches!(body, ActionBody::Attack { .. })))
                .or_else(|| pick(|body| matches!(body, ActionBody::EndTurn)))
                .or_else(|| legal.first().cloned())
                .expect("a legal action");
            state = act(&state, &mut log, seat, body);
        }
        if state.result.is_none() {
            let seat = seat_to_act(&state).expect("a seat to act");
            state = act(&state, &mut log, seat, ActionBody::Concede);
        }
        Played { seed: seed.to_string(), decks, log, last: state }
    }

    fn patched_unit(played: &Played, catalog: &CardDefs) -> Option<CardDefs> {
        let unit = played.log.iter().enumerate().find_map(|(k, action)| {
            let ActionBody::Play { instance_id, .. } = &action.body else {
                return None;
            };
            let def_id = find_instance(&played.state_at(k), instance_id)?.def_id.clone();
            catalog.get(&def_id)?.base.attack.map(|_| def_id)
        })?;
        let mut patched = catalog.clone();
        let def = patched.get_mut(&unit)?;
        def.base.attack = def.base.attack.map(|attack| attack + 1);
        def.radiant.attack = def.radiant.attack.map(|attack| attack + 1);
        Some(patched)
    }

    fn played_before_a_patch() -> (Played, [Vec<Value>; 2]) {
        for n in 1..=8 {
            let played = played_with_plays(&format!("replay-versions-{n}"), PLAYED_ACTIONS);
            let original = registered_catalog().clone();
            let Some(patched) = patched_unit(&played, &original) else {
                continue;
            };
            let shown = [PlayerId::P1, PlayerId::P2]
                .map(|seat| (0..played.steps()).map(|k| step_of(&played, k, seat)).collect::<Vec<_>>());
            // It shipped with the table the game was played with (R1266000).
            register_shipped(vec![
                ShippedCatalog::new(PLAYED_ON, original, IndexMap::new())
                    .with_win_rates(registered_win_rates().clone()),
            ]);
            register_catalog_as(patched, "test");
            let refolded = fold(
                Pinned::default(),
                &fold_args(
                    create_game_args(&played.seed, &played.decks, None, None, None, None, None),
                    played.log.clone(),
                ),
            );
            if hash_state(&refolded.state) != hash_state(&played.last) {
                return (played, shown);
            }
            clear_overrides();
        }
        panic!("no seed played a unit whose patch changes its game");
    }

    #[tokio::test]
    async fn r767000_a_match_on_a_shipped_version_replays_step_for_step_after_a_patch() {
        let (app, tokens) = app_with_players().await;
        let (played, shown) = played_before_a_patch();
        let finish = Finish {
            row: json!({ "catalogVersion": PLAYED_ON }),
            ..Finish::new("m-carried", &played, now_ms())
        };
        seed_finished(&app, finish, &played).await;

        assert_eq!(all_steps(&app, "m-carried", &tokens.a).await, shown[0]);
        assert_eq!(all_steps(&app, "m-carried", &tokens.b).await, shown[1]);
        let (status, list) = get(&app, "/api/replays", &tokens.a).await;
        assert_eq!(status, 200, "{list}");
        assert_eq!(list["replays"][0]["matchId"], "m-carried");
        assert!(list["replays"][0].get("unavailable").is_none(), "{list}");
        clear_overrides();
    }

    #[tokio::test]
    async fn r767000_a_match_on_a_shipped_version_whose_fold_misses_its_hash_is_rules_changed() {
        let (app, tokens) = app_with_players().await;
        let (played, _) = played_before_a_patch();
        for (id, version, hash, reason) in [
            ("m-missed", PLAYED_ON, "not-the-hash", "rules_changed"),
            ("m-uncarried", "v-gone", "not-the-hash", "earlier_patch"),
        ] {
            let finish = Finish {
                hash: Some(hash.to_string()),
                row: json!({ "catalogVersion": version }),
                ..Finish::new(id, &played, now_ms())
            };
            seed_finished(&app, finish, &played).await;
            let (status, body) = get(&app, &format!("/api/replays/{id}"), &tokens.a).await;
            assert_eq!(status, 422, "{id}: {body}");
            assert_eq!(body["error"]["details"]["reason"], reason, "{id}");
        }
        clear_overrides();
    }
}

mod off_the_runtime {
    use super::*;

    use crate::support::deps::record_logs;
    use crate::support::engine::{
        FOLD_GATE_WAIT, FoldGate, TEST_FOLD_GATE, install_gated_test_cards, keep_whole_hand,
    };

    const SEED_SEARCH: usize = 5_000;
    const GATE_ACTIONS: usize = 5;

    fn gate_game() -> Played {
        let decks = (fake_deck(&[TEST_FOLD_GATE]), fake_deck(&[]));
        let seed = (0..SEED_SEARCH)
            .map(|k| format!("replay-gate-{k}"))
            .find(|seed| {
                hand_card(&past_the_mulligans(&begun_game(seed, decks.clone())), PlayerId::P1, TEST_FOLD_GATE)
                    .is_some()
            })
            .expect("a seed that deals the gate to p1");
        let mut state = begun_game(&seed, decks.clone());
        let mut log = Vec::new();
        for (seat, nonce) in [(PlayerId::P1, "mulligan-p1"), (PlayerId::P2, "mulligan-p2")] {
            let keep = keep_whole_hand(&state, seat, nonce);
            state = act(&state, &mut log, seat, keep.body);
        }
        let card = hand_card(&state, PlayerId::P1, TEST_FOLD_GATE).expect("the gate in hand");
        state = act(&state, &mut log, PlayerId::P1, from(json!({ "type": "play", "instanceId": card })));
        let (last, log) = play_out(state, log, GATE_ACTIONS);
        Played { seed, decks, log, last }
    }

    #[tokio::test]
    async fn opening_a_replay_folds_off_the_runtime_so_healthz_answers_while_it_folds() {
        let (gate, release, parked) = FoldGate::new();
        let (app, tokens) = app_with_players().await;
        install_gated_test_cards(Arc::clone(&gate));
        let played = gate_game();
        seed_finished(&app, Finish::new("m-gate", &played, now_ms()), &played).await;
        gate.arm();

        let probe = async {
            tokio::time::timeout(FOLD_GATE_WAIT, parked)
                .await
                .expect("the fold parks in time")
                .expect("the fold reports it parked");
            let (status, _headers, _body) = call(&app, "GET", "/healthz", None, Value::Null).await;
            assert_eq!(status, 200);
            gate.note("healthz");
            release.send(()).expect("the fold still waits");
        };
        let ((status, body), ()) = tokio::join!(get(&app, "/api/replays/m-gate", &tokens.a), probe);

        assert_eq!(status, 200, "{body}");
        assert_eq!(
            gate.order(),
            vec!["healthz", "fold"],
            "the fold held the runtime: /healthz waited for it"
        );
        assert_eq!(body["steps"][0], step_of(&played, 0, PlayerId::P1));
    }

    #[tokio::test]
    async fn a_replay_whose_fold_panics_is_rules_changed_and_says_so() {
        let (app, tokens) = app_with_players().await;
        let logs = record_logs();
        let played = played_game("replay-panics", PLAYED_ACTIONS);
        let finish = Finish {
            row: json!({ "decks": [["not-a-card"], ["not-a-card"]] }),
            ..Finish::new("m-panics", &played, now_ms())
        };
        seed_finished(&app, finish, &played).await;

        let (status, body) = get(&app, "/api/replays/m-panics", &tokens.a).await;
        assert_eq!(status, 422, "{body}");
        assert_eq!(body["error"]["details"]["reason"], "rules_changed");
        let panicked = logs.named("replay.open.panicked");
        assert_eq!(panicked.len(), 1, "{panicked:?}");
        assert_eq!(panicked[0].data["matchId"], "m-panics");
        let (status, _headers, _body) = call(&app, "GET", "/healthz", None, Value::Null).await;
        assert_eq!(status, 200);
    }
}

/// R3500000: one account opening many uncached replays folds them one at a time, the opens of a match
/// share one fold, and an open that waits too long is a 429 stating its wait.
mod r3500000_the_fold_cap {
    use super::*;

    use jackioh_server::api::replays::REPLAY_BUSY_MESSAGE;

    static COUNTING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    static STARTED: AtomicUsize = AtomicUsize::new(0);
    static RUNNING: AtomicUsize = AtomicUsize::new(0);
    static PEAK: AtomicUsize = AtomicUsize::new(0);
    const JOB_PAUSE: Duration = Duration::from_millis(30);
    const BURST: usize = 20;

    /// The test app's `EngineThread` that also counts the jobs running at once: each job holds the fold's
    /// permit while it counts.
    fn counting_thread() -> Box<dyn FnOnce() + Send> {
        let overrides = jackioh_engine::testkit::thread_overrides();
        Box::new(move || {
            jackioh_cards::register_all();
            overrides.install();
            let running = RUNNING.fetch_add(1, Ordering::SeqCst) + 1;
            PEAK.fetch_max(running, Ordering::SeqCst);
            STARTED.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(JOB_PAUSE);
            RUNNING.fetch_sub(1, Ordering::SeqCst);
        })
    }

    fn zero_counters() {
        for counter in [&STARTED, &RUNNING, &PEAK] {
            counter.store(0, Ordering::SeqCst);
        }
    }

    async fn counting_app() -> (Arc<App>, Tokens) {
        let (mut app, tokens) = app_with_players().await;
        Arc::get_mut(&mut app).expect("the test app has no second handle yet").engine_thread =
            counting_thread;
        (app, tokens)
    }

    #[tokio::test]
    async fn r3500000_twenty_concurrent_opens_of_uncached_replays_fold_at_most_the_cap_at_once() {
        let _turn = COUNTING.lock().await;
        zero_counters();
        let (app, tokens) = counting_app().await;
        let played = played_game("replay-folds-1", PLAYED_ACTIONS);
        for n in 0..BURST {
            seed_finished(&app, Finish::new(&format!("m-fold-{n}"), &played, now_ms()), &played).await;
        }

        let opens: Vec<_> = (0..BURST)
            .map(|n| {
                let (app, token) = (Arc::clone(&app), tokens.a.clone());
                tokio::spawn(async move {
                    call(&app, "GET", &format!("/api/replays/m-fold-{n}"), Some(&token), Value::Null).await
                })
            })
            .collect();
        let mut opened = 0;
        for open in opens {
            let (status, headers, body) = open.await.expect("the request ran");
            match status {
                200 => opened += 1,
                429 => {
                    assert_eq!(error_code(&body), "rate_limited", "{body}");
                    assert_eq!(body["error"]["message"], REPLAY_BUSY_MESSAGE);
                    assert!(body["error"]["details"]["retryAfterMs"].is_number(), "{body}");
                    assert!(headers.contains_key("retry-after"));
                }
                other => panic!("an open answered {other}: {body}"),
            }
        }

        assert!(opened >= 2, "{opened} of {BURST} opens were answered");
        assert_eq!(STARTED.load(Ordering::SeqCst), opened);
        let peak = PEAK.load(Ordering::SeqCst);
        assert!((1..=REPLAY_FOLDS_RUNNING_MAX).contains(&peak), "{peak} folds ran at once");
        assert_eq!(RUNNING.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn r3500000_two_concurrent_opens_of_one_uncached_match_fold_it_once() {
        let _turn = COUNTING.lock().await;
        zero_counters();
        let (app, tokens) = counting_app().await;
        let played = played_game("replay-folds-2", PLAYED_ACTIONS);
        seed_finished(&app, Finish::new("m-fold-one", &played, now_ms()), &played).await;

        let ((first, first_body), (second, second_body)) = tokio::join!(
            get(&app, "/api/replays/m-fold-one", &tokens.a),
            get(&app, "/api/replays/m-fold-one", &tokens.a),
        );
        assert_eq!((first, second), (200, 200), "{first_body} {second_body}");
        assert_eq!(first_body, second_body);
        assert_eq!(STARTED.load(Ordering::SeqCst), 1);
        assert_eq!(get(&app, "/api/replays/m-fold-one", &tokens.a).await.0, 200);
        assert_eq!(STARTED.load(Ordering::SeqCst), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn r3500000_an_open_past_the_wait_answers_429_with_retry_after_ms() {
        let _turn = COUNTING.lock().await;
        zero_counters();
        let (app, tokens) = counting_app().await;
        let played = played_game("replay-folds-3", PLAYED_ACTIONS);
        seed_finished(&app, Finish::new("m-fold-wait", &played, now_ms()), &played).await;
        let taken = Arc::clone(&app.replays.folds)
            .acquire_many_owned(u32::try_from(REPLAY_FOLDS_RUNNING_MAX).expect("a small cap"))
            .await
            .expect("the permits are free");

        let started = tokio::time::Instant::now();
        let (status, headers, body) =
            call(&app, "GET", "/api/replays/m-fold-wait", Some(&tokens.a), Value::Null).await;
        assert_eq!(status, 429, "{body}");
        assert_eq!(error_code(&body), "rate_limited");
        assert_eq!(body["error"]["message"], REPLAY_BUSY_MESSAGE);
        assert_eq!(body["error"]["details"]["retryAfterMs"], REPLAY_FOLD_RETRY_AFTER_MS);
        assert!(headers.contains_key("retry-after"));
        assert!(started.elapsed() >= Duration::from_millis(REPLAY_FOLD_WAIT_MS));
        assert_eq!(STARTED.load(Ordering::SeqCst), 0);

        drop(taken);
        assert_eq!(get(&app, "/api/replays/m-fold-wait", &tokens.a).await.0, 200);
        assert_eq!(STARTED.load(Ordering::SeqCst), 1);
    }
}

/// Replay pages carry frozen seat loadouts and revealed card picks without leaking hidden cards.
mod r1834003_a_replays_pages_carry_the_loadouts {
    use super::*;
    use crate::support::store::named_cards;
    use std::collections::BTreeSet;

    use jackioh_server::actor::engine::dealt_cards;

    fn entries(deck: &[String], key: &str, id: &str) -> Vec<Value> {
        deck.iter()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .map(|card| json!({ "cardId": card, key: id }))
            .collect()
    }

    #[tokio::test]
    async fn r1834003_a_page_carries_its_steps_picks() {
        let (app, tokens) = app_with_players().await;
        let played = played_game("replay-loadouts", PLAYED_ACTIONS);
        let mut seat_a = default_seat_loadout();
        seat_a["table"] = json!("table-felt");
        seat_a["foil"] = json!("foil-holo-sweep");
        let loadouts = json!([
            { "seat": seat_a, "cards": entries(&played.decks.0, "border", "border-bone") },
            { "seat": default_seat_loadout(), "cards": entries(&played.decks.1, "foil", "foil-rainbow") },
        ]);
        let mut finish = Finish::new("replay-dressed", &played, now_ms());
        finish.row = json!({ "loadouts": loadouts });
        seed_finished(&app, finish, &played).await;
        let dealt = dealt_cards(&played.state_at(0));
        let frozen = |seat: &str, card: &str| -> Value {
            let at = usize::from(seat == "p2");
            loadouts[at]["cards"]
                .as_array()
                .and_then(|cards| cards.iter().find(|entry| entry["cardId"] == card))
                .cloned()
                .unwrap_or(Value::Null)
        };

        for token in [&tokens.a, &tokens.b] {
            let mut from = 0;
            let mut sent: Vec<(String, String)> = Vec::new();
            loop {
                let (status, body) =
                    get(&app, &format!("/api/replays/replay-dressed?from={from}"), token).await;
                assert_eq!(status, 200, "{body}");
                assert_eq!(body["loadouts"], json!({ "p1": seat_a, "p2": default_seat_loadout() }));
                let steps = body["steps"].as_array().cloned().unwrap_or_default();
                let shown: BTreeSet<(String, String)> = steps
                    .iter()
                    .flat_map(|step| named_cards(&step["view"]))
                    .filter_map(|(instance, def)| {
                        let (owner, dealt_as) = dealt.get(&instance)?;
                        (*dealt_as == def).then(|| (owner.as_str().to_string(), def))
                    })
                    .collect();
                for group in body["cardLoadouts"].as_array().into_iter().flatten() {
                    let seat = group["seat"].as_str().unwrap_or_default().to_string();
                    for entry in group["cards"].as_array().into_iter().flatten() {
                        let card = entry["cardId"].as_str().unwrap_or_default().to_string();
                        assert!(shown.contains(&(seat.clone(), card.clone())), "{seat}'s {card}");
                        assert_eq!(*entry, frozen(&seat, &card));
                        assert!(!sent.contains(&(seat.clone(), card.clone())) || from > 0);
                        sent.push((seat.clone(), card));
                    }
                }
                for step in &steps {
                    for card in step["view"]["you"]["hand"].as_array().into_iter().flatten() {
                        let instance = card["instanceId"].as_str().unwrap_or_default();
                        let def = card["defId"].as_str().unwrap_or_default();
                        if let Some((owner, dealt_as)) = dealt.get(instance)
                            && dealt_as == def
                        {
                            assert!(
                                sent.contains(&(owner.as_str().to_string(), def.to_string())),
                                "{def} shows in a hand and its picks are not on the page"
                            );
                        }
                    }
                }
                from += steps.len();
                if steps.is_empty() || from >= body["total"].as_u64().unwrap_or(0) as usize {
                    break;
                }
            }
            assert!(!sent.is_empty());
        }

        let old = played_game("replay-loadouts-old", PLAYED_ACTIONS);
        seed_finished(&app, Finish::new("replay-plain", &old, now_ms()), &old).await;
        let (status, body) = get(&app, "/api/replays/replay-plain?from=0", &tokens.a).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["loadouts"], json!({ "p1": default_seat_loadout(), "p2": default_seat_loadout() }));
        assert_eq!(body["cardLoadouts"], json!([]));
    }

    /// Whatever its players mark later, a replay reads what the match's row froze.
    #[tokio::test]
    async fn r10043000_a_replay_page_shows_the_drawn_look() {
        let (app, tokens) = app_with_players().await;
        let played = played_game("replay-drawn", PLAYED_ACTIONS);
        let mut drawn = default_seat_loadout();
        drawn["cardBack"] = json!("card-back-starfield");
        let mut finish = Finish::new("replay-drawn", &played, now_ms());
        finish.row = json!({
            "portraits": ["gary", "vanilla"],
            "loadouts": [
                { "seat": drawn, "cards": [] },
                { "seat": default_seat_loadout(), "cards": [] },
            ],
        });
        seed_finished(&app, finish, &played).await;
        let marked = json!({ "kind": "cardBack", "ids": ["card-back-lacquer", "card-back-standard"] });
        let (status, _, body) = call(&app, "PUT", "/api/cosmetics/favorites", Some(&tokens.a), marked).await;
        assert_eq!(status, 200, "{body}");
        for token in [&tokens.a, &tokens.b] {
            for _ in 0..2 {
                let (status, body) = get(&app, "/api/replays/replay-drawn?from=0", token).await;
                assert_eq!(status, 200, "{body}");
                assert_eq!(body["loadouts"], json!({ "p1": drawn, "p2": default_seat_loadout() }));
                assert_eq!(body["portraits"], json!({ "p1": "gary", "p2": "vanilla" }));
            }
        }
    }
}

/// R10041000: a hand of emotes is its own seat's alone (R1342), so no page of a replay carries one.
#[tokio::test]
async fn r10041000_a_replay_page_never_carries_a_hand() {
    let (app, tokens) = app_with_players().await;
    let played = played_game("replay-hands", PLAYED_ACTIONS);
    let mut finish = Finish::new("replay-with-hand", &played, now_ms());
    let picked = ["greetings", "oops", "threaten", "laugh", "sob", "fire", "popcorn", "void-stare"];
    finish.row = json!({ "loadouts": [
        { "seat": default_seat_loadout(), "cards": [], "emotes": picked },
        { "seat": default_seat_loadout(), "cards": [] },
    ] });
    seed_finished(&app, finish, &played).await;
    for token in [&tokens.a, &tokens.b] {
        let (status, body) = get(&app, "/api/replays/replay-with-hand?from=0", token).await;
        assert_eq!(status, 200, "{body}");
        let page = body.to_string();
        assert!(!page.contains("popcorn") && !page.contains("void-stare"), "{page}");
    }
}

/// R3976000: every page of a replay carries both seats' portraits, whoever of its seats reads it,
/// and `vanilla` for a match from before portraits.
mod r3976000_a_replays_pages_carry_the_portraits {
    use super::*;

    #[tokio::test]
    async fn r3976000_every_page_carries_both_seats_portraits_and_vanilla_before_them() {
        let (app, tokens) = app_with_players().await;
        let played = played_game("replay-portraits", PLAYED_ACTIONS);
        let mut finish = Finish::new("replay-portrayed", &played, now_ms());
        finish.row = json!({ "portraits": ["gary", "shredder"] });
        seed_finished(&app, finish, &played).await;

        for token in [&tokens.a, &tokens.b] {
            let mut from = 0;
            let mut pages = 0;
            loop {
                let (status, body) =
                    get(&app, &format!("/api/replays/replay-portrayed?from={from}"), token).await;
                assert_eq!(status, 200, "{body}");
                assert_eq!(body["portraits"], json!({ "p1": "gary", "p2": "shredder" }));
                pages += 1;
                let steps = body["steps"].as_array().map_or(0, Vec::len);
                from += steps;
                if steps == 0 || from >= body["total"].as_u64().unwrap_or(0) as usize {
                    break;
                }
            }
            assert!(pages > 1, "the replay spans more than one page");
        }

        seed_finished(&app, Finish::new("replay-unportrayed", &played, now_ms()), &played).await;
        let (status, body) = get(&app, "/api/replays/replay-unportrayed?from=0", &tokens.a).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(body["portraits"], json!({ "p1": "vanilla", "p2": "vanilla" }));
    }
}
