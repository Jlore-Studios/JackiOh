//! Practice earning (SPEC §14.8): a practice game pays half rates once the server has checked it, on a seed
//! it issued.
//!
//! An honest claim pays `JLORE_PRACTICE_WIN` or `JLORE_PRACTICE_LOSS` and the practice XP; a forged, reused,
//! unfinished or sandboxed claim, or one on a lapsed or pruned seed, pays nothing and says why
//! (R1303000–R1303003). A paid game moves quests as a ladder game does (R1304001).
//!
//! The games are played for real, on the shipped catalog, on the practice session's machine with the AI at
//! `AI_BUDGET`, as the worker runs it; the fixture test plays one the browser recorded.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{Value, json};

use jackioh_ai::AI_BUDGET;
use jackioh_engine::config::DECK_SIZE;
use jackioh_engine::wire::newest_shipped_set;
use jackioh_engine::{
    Action, ActionBody, Difficulty, Format, FormatPick, GameState, LastBoardEntry, PlayerId, SandboxOp,
};
use jackioh_server::actor::engine::{self, Pinned};
use jackioh_server::api::practice::{Swept, sweep_unsettled};
use jackioh_server::api::retention::run_purge;
use jackioh_server::app::{App, now_ms, serve_until};
use jackioh_server::config::{
    API_MAX_BODY_BYTES, ECONOMY_SPENDS_RUNNING_MAX, ECONOMY_SPENDS_WAITING_MAX, JLORE_GAMES_DAILY_CAP,
    JLORE_PRACTICE_LOSS, JLORE_PRACTICE_WIN, PRACTICE_PAY_ATTEMPTS, PRACTICE_SEED_TTL_SECONDS,
    PRACTICE_SEEDS_OPEN_MAX, PRACTICE_SETTLE_GRACE_SECONDS, PRACTICE_VERIFY_CONCURRENCY,
    SET_TRACK_FIRST_LEVEL, SET_TRACK_LEVELS, SHUTDOWN_DRAIN_SECONDS, STARTER_CARDS,
};
use jackioh_server::db::fake::{CallOutcome, E2eStoreOptions, FakeCatalog, FakeTables, create_e2e_store};
use jackioh_server::db::store::{LastBoardKind, ProfileStatus, StoreError};
use jackioh_server::economy::practice::{self, ClaimBucket, ClaimedResult};
use jackioh_server::economy::quests::{QuestDef, QuestGoal, pool, quest_interval_ms};
use jackioh_server::economy::rewards::{GameMode, game_xp, is_player_action, track_level};
use jackioh_server::economy::store::{
    EconomyLedger, EconomyReason, JloreGrant, JloreReason, PracticeClaim, PracticeDeck, PracticeOutcome,
    PracticeSeed, PracticeSettled, PracticeSetup, QuestChange, QuestGrant,
};
use jackioh_shared::economy::math::{level_span_xp, xp_to_next_level};
use jackioh_shared::economy::track_rewards::reward_for_level;
use jackioh_shared::host::practice::{AiAsk, PracticeEvent, PracticeHost, PracticeOutput, ai_never_takes};

use crate::support::common::{api_expect, economy_app};
use crate::support::deps::{RecordingLogger, add_user, call, record_logs};
use crate::support::store::{fail_on, fake_ref, store};

const A: &str = "profile-a";
const USER_A: &str = "user-a";
const MOVE_CAP: usize = 4000;
const WIN_SEEDS: usize = 32;
/// Seeds of `WIN_SEEDS` the human wins, the quickest game first, which `honest_win` plays before the rest
/// (#9215). A card or AI change may lose one; when it says all are lost, put four it finds won here.
const KNOWN_WINS: [usize; 4] = [1, 6, 11, 3];
const TTL_MS: i64 = PRACTICE_SEED_TTL_SECONDS * 1000;
/// How long a claim waits unsettled before the sweep takes it (R2422000).
const GRACE_MS: i64 = PRACTICE_SETTLE_GRACE_SECONDS * 1000;

/// The economy on (§14.12, R1302006), whatever the build's `ECONOMY_LIVE` says (R1310000).
async fn test_app() -> Arc<App> {
    economy_app(true).await
}

async fn authed_with(app: Arc<App>) -> (Arc<App>, String) {
    fake_ref(&app).lock().await.reset();
    let _ =
        fake_ref(&app).lock().await.seed_profile(json!({ "id": A, "userId": USER_A, "status": "active" }));
    let token = add_user(&app, USER_A, "a@example.test", true);
    (app, token)
}

async fn authed() -> (Arc<App>, String) {
    authed_with(test_app().await).await
}

fn catalog_version() -> &'static str {
    jackioh_cards::catalog_version()
}

fn pinned() -> Pinned {
    Pinned::of(catalog_version()).expect("the build folds its own catalog")
}

fn setup(difficulty: Difficulty, last_board: Vec<LastBoardEntry>) -> PracticeSetup {
    PracticeSetup {
        difficulty,
        human_seat: PlayerId::P2,
        deck: PracticeDeck::Random { lean: None, format: FormatPick::All },
        last_board,
        catalog_version: catalog_version().to_string(),
    }
}

async fn request_seed(app: &Arc<App>, token: &str) -> (u16, Value) {
    let (status, _, body) = call(
        app,
        "POST",
        "/api/practice/seeds",
        Some(token),
        json!({
            "difficulty": "easy", "humanSeat": "p2", "deck": { "kind": "random", "lean": null },
            "catalog": catalog_version(),
        }),
    )
    .await;
    (status, body)
}

async fn issue(app: &Arc<App>, token: &str) -> (String, Value) {
    let (status, body) = request_seed(app, token).await;
    assert_eq!(status, 201, "{body}");
    let seed = body["seed"].as_str().expect("a seed").to_string();
    (seed, body)
}

async fn request_seed_on(app: &Arc<App>, token: &str, cards: &[String]) -> (u16, Value) {
    let (status, _, body) = call(
        app,
        "POST",
        "/api/practice/seeds",
        Some(token),
        json!({
            "difficulty": "easy", "humanSeat": "p2", "deck": { "kind": "cards", "cards": cards },
            "catalog": catalog_version(),
        }),
    )
    .await;
    (status, body)
}

async fn seed_rows(app: &Arc<App>) -> usize {
    fake_ref(app).lock().await.tables.economy.practice_seeds.len()
}

/// R4317000: an issue on `cards` is a 400 whose message holds `reason`; no seed stored.
async fn assert_refused_at_issue(app: &Arc<App>, token: &str, cards: &[String], reason: &str) {
    let (status, body) = request_seed_on(app, token, cards).await;
    assert_eq!(status, 400, "{body}");
    assert_eq!(body["error"]["code"], json!("bad_request"), "{body}");
    let message = body["error"]["message"].as_str().expect("a message");
    assert!(message.contains(reason), "{reason:?} not in {message:?}");
    assert_eq!(seed_rows(app).await, 0, "a refused issue writes no seed");
}

async fn release(app: &Arc<App>, token: &str, seed: &str) -> (u16, Value) {
    let (status, _, body) =
        call(app, "DELETE", &format!("/api/practice/seeds/{seed}"), Some(token), Value::Null).await;
    (status, body)
}

async fn insert(app: &Arc<App>, seed: &str, setup: &PracticeSetup, issued_at: i64) {
    store!(app, |t| t.economy_practice_seed_insert(&PracticeSeed {
        seed: seed.to_string(),
        profile_id: A.to_string(),
        setup: setup.clone(),
        issued_at,
        claimed_at: None,
        claim: None,
        settled: None,
    }));
}

async fn conceded(app: &Arc<App>, token: &str) -> (String, Vec<Action>) {
    let (seed, _) = issue(app, token).await;
    let (log, _, _) = play(&seed, &kept_setup(app, &seed).await, Human::Concede);
    (seed, log)
}

async fn kept_setup(app: &Arc<App>, seed: &str) -> PracticeSetup {
    store!(app, |t| t.economy_practice_seed_get(A, seed)).expect("the seed is held").setup
}

async fn claim(app: &Arc<App>, token: &str, seed: &str, result: &str, log: &[Action]) -> Value {
    let (status, _, body) = call(
        app,
        "POST",
        "/api/practice/claims",
        Some(token),
        json!({ "seed": seed, "result": result, "log": log }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    body
}

fn result_name(result: ClaimedResult) -> &'static str {
    match result {
        ClaimedResult::Win => "win",
        ClaimedResult::Loss => "loss",
        ClaimedResult::Draw => "draw",
    }
}

#[derive(Clone, Copy)]
enum Human {
    Concede,
    Ai,
}

/// A practice game from `setup` on `seed` as the worker plays it, on the machine `economy::practice::verify`
/// steps: the AI moves when it owes one, the human otherwise, each under its own nonces (R677). Returns the
/// log, the human's result and the final state; `None` once `abandoned` gives up.
fn play_unless(
    seed: &str,
    setup: &PracticeSetup,
    human: Human,
    abandoned: &dyn Fn() -> bool,
) -> Option<(Vec<Action>, ClaimedResult, GameState)> {
    let config = practice::config_of(seed, setup);
    engine::run_pinned(pinned(), || {
        let (mut host, _) =
            PracticeHost::start(&config, catalog_version(), None, 0).expect("the setup begins a game");
        let mut human_cursor = 0;
        while !host.is_over() {
            if abandoned() {
                return None;
            }
            assert!(host.log().len() < MOVE_CAP, "the game on {seed} ends within {MOVE_CAP} actions");
            let asked = host.step(PracticeEvent::AiTurn, 0);
            if let Some(ask) = asked.iter().find_map(|output| match output {
                PracticeOutput::Decide { ask } => Some(ask.clone()),
                _ => None,
            }) {
                let moved = host.decide(&ask, AI_BUDGET);
                host.step(PracticeEvent::Decided { moved }, 0);
                continue;
            }
            let seat = host.human_seat();
            let mut candidates = match human {
                Human::Concede => vec![ActionBody::Concede],
                Human::Ai => {
                    let ask = AiAsk {
                        seat,
                        rng_seed: format!("{seed}:human"),
                        rng_cursor: human_cursor,
                        clock_ms: 0,
                        difficulty: None,
                    };
                    let moved = host.decide(&ask, AI_BUDGET);
                    human_cursor = moved.rng_cursor;
                    moved.body.into_iter().filter(|body| !ai_never_takes(body)).collect::<Vec<_>>()
                }
            };
            let (end_turn, rest): (Vec<ActionBody>, Vec<ActionBody>) =
                engine::legal_actions(pinned(), host.game(), seat)
                    .into_iter()
                    .filter(|body| !ai_never_takes(body))
                    .partition(|body| matches!(body, ActionBody::EndTurn));
            candidates.extend(end_turn.into_iter().chain(rest));
            let accepted = candidates.into_iter().any(|body| {
                let outputs = host.step(PracticeEvent::Act { body }, 0);
                outputs.iter().any(|output| match output {
                    PracticeOutput::Snapshot { snapshot } => snapshot.error.is_none(),
                    _ => false,
                })
            });
            assert!(accepted, "the human owes an action whenever the AI owes none");
        }
        let result = host.game().result.as_ref().expect("the game ended");
        let human_now = host.human_seat();
        let claimed = match result.winner {
            jackioh_engine::Winner::Draw => ClaimedResult::Draw,
            winner if winner == jackioh_engine::Winner::from(human_now) => ClaimedResult::Win,
            _ => ClaimedResult::Loss,
        };
        Some((host.log().to_vec(), claimed, host.game().clone()))
    })
}

fn play(seed: &str, setup: &PracticeSetup, human: Human) -> (Vec<Action>, ClaimedResult, GameState) {
    play_unless(seed, setup, human, &|| false).expect("a game nobody abandons ends")
}

type Won = (String, PracticeSetup, Vec<Action>, GameState);

/// First won Easy game: the first seed the human wins, `KNOWN_WINS` ahead of the others, played across cores in
/// parallel. A game stops once an earlier seed of its batch has won.
fn honest_win() -> &'static Won {
    static WON: OnceLock<Won> = OnceLock::new();
    WON.get_or_init(|| {
        let setup = setup(Difficulty::Easy, Vec::new());
        let others = (0..WIN_SEEDS).filter(|n| !KNOWN_WINS.contains(n));
        let seeds: Vec<(usize, String)> =
            KNOWN_WINS.into_iter().chain(others).map(|n| (n, format!("practice-win-{n}"))).collect();
        let cores = std::thread::available_parallelism().map_or(1, |cores| cores.get());
        for batch in seeds.chunks(cores) {
            let first_win = AtomicUsize::new(usize::MAX);
            let played: Vec<_> = std::thread::scope(|scope| {
                let games: Vec<_> = batch
                    .iter()
                    .enumerate()
                    .map(|(place, (_, seed))| {
                        let (setup, first_win) = (&setup, &first_win);
                        scope.spawn(move || {
                            let beaten = || first_win.load(Ordering::Relaxed) < place;
                            let game = play_unless(seed, setup, Human::Ai, &beaten);
                            if matches!(game, Some((_, ClaimedResult::Win, _))) {
                                first_win.fetch_min(place, Ordering::Relaxed);
                            }
                            game
                        })
                    })
                    .collect();
                games
                    .into_iter()
                    .map(|game| game.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
                    .collect()
            });
            let won = batch.iter().zip(played).find_map(|((n, seed), game)| match game {
                Some((log, ClaimedResult::Win, state)) => Some((n, seed, log, state)),
                _ => None,
            });
            if let Some((n, seed, log, state)) = won {
                if !KNOWN_WINS.contains(n) {
                    eprintln!("KNOWN_WINS are all lost now, so this searched: {seed} is won");
                }
                return (seed.clone(), setup, log, state);
            }
        }
        panic!("the human wins none of {WIN_SEEDS} Easy games");
    })
}

/// The human's actions that earn XP (R1302004).
fn human_actions(log: &[Action]) -> i64 {
    log.iter().filter(|action| action.nonce.starts_with('h') && is_player_action(&action.body)).count() as i64
}

async fn ledger(app: &Arc<App>) -> EconomyLedger {
    store!(app, |t| t.economy_ledger_get(A))
}

/// A's ledger holds exactly one paid practice game on `seed`, with its Jlore and XP.
async fn assert_paid(app: &Arc<App>, seed: &str, jlore: i32, xp: i64) {
    let ledger = ledger(app).await;
    let reference = Some(format!("practice:{seed}"));
    let games: Vec<(i64, Option<String>)> = ledger
        .jlore
        .iter()
        .filter(|grant| grant.reason == JloreReason::Game)
        .map(|grant| (grant.delta, grant.reference.clone()))
        .collect();
    assert_eq!(games, vec![(i64::from(jlore), reference.clone())]);
    assert!(!ledger.tracks.is_empty(), "the game's XP lands on a track");
    for track in &ledger.tracks {
        assert_eq!((track.xp, &track.reference), (xp, &reference));
    }
}

async fn assert_unpaid(app: &Arc<App>) {
    let ledger = ledger(app).await;
    assert!(ledger.jlore.is_empty(), "{:?}", ledger.jlore);
    assert!(ledger.tracks.is_empty(), "{:?}", ledger.tracks);
}

fn refusal(reason: &str) -> Value {
    json!({ "paid": false, "reason": reason })
}

/// A paid claim's answer for A's first paid game: the newest track moved from its first level, each level
/// reached paid, no quest completed yet (R1304000).
fn first_paid(jlore: impl Into<i64>, xp: i64, capped: bool) -> Value {
    let point = |level: i64, xp: i64| {
        let next = level < i64::from(SET_TRACK_LEVELS);
        json!({
            "level": level,
            "xp": xp,
            "levelXp": next.then(|| level_span_xp(xp)),
            "xpToNext": next.then(|| xp_to_next_level(xp)),
        })
    };
    let level = track_level(xp);
    let levels: Vec<Value> = (SET_TRACK_FIRST_LEVEL..=level)
        .map(|level| json!({ "level": level, "rewards": reward_for_level(level) }))
        .collect();
    json!({
        "paid": true,
        "jlore": jlore.into(),
        "xp": xp,
        "jloreCapped": capped,
        "tracks": [{
            "setId": newest_shipped_set().as_str(),
            "before": point(SET_TRACK_FIRST_LEVEL, 0),
            "after": point(level, xp),
            "levels": levels,
        }],
        "quests": [],
    })
}

/// Every practice verification permit, so a claim that reaches its check waits for one.
async fn every_verify_permit(app: &App) -> tokio::sync::SemaphorePermit<'_> {
    app.practice_verifications
        .acquire_many(PRACTICE_VERIFY_CONCURRENCY as u32)
        .await
        .expect("the permits are open")
}

#[tokio::test]
async fn an_honest_loss_pays_practice_rates() {
    let (app, token) = authed().await;
    let (seed, issued) = issue(&app, &token).await;
    assert_eq!(issued["lastBoard"], json!([]));
    assert!(issued["expiresAt"].as_i64().expect("an expiry") > now_ms());
    let setup = kept_setup(&app, &seed).await;
    assert_eq!(setup, self::setup(Difficulty::Easy, Vec::new()));

    let (log, result, _) = play(&seed, &setup, Human::Concede);
    assert_eq!(result, ClaimedResult::Loss);
    let xp = game_xp(GameMode::Practice, human_actions(&log), false);
    assert_eq!(claim(&app, &token, &seed, "loss", &log).await, first_paid(JLORE_PRACTICE_LOSS, xp, false));
    assert_paid(&app, &seed, JLORE_PRACTICE_LOSS, xp).await;
}

#[tokio::test]
async fn an_honest_win_pays_practice_rates() {
    let (app, token) = authed().await;
    let (seed, setup, log, _) = honest_win();
    insert(&app, seed, setup, now_ms()).await;
    let xp = game_xp(GameMode::Practice, human_actions(log), true);
    assert_eq!(claim(&app, &token, seed, "win", log).await, first_paid(JLORE_PRACTICE_WIN, xp, false));
    assert_paid(&app, seed, JLORE_PRACTICE_WIN, xp).await;
}

#[test]
fn a_game_the_search_gives_up_on_stops_before_its_next_action() {
    jackioh_cards::register_all();
    let setup = setup(Difficulty::Easy, Vec::new());
    let asked = std::cell::Cell::new(0);
    let abandoned = || {
        asked.set(asked.get() + 1);
        asked.get() > 3
    };
    assert!(play_unless("practice-abandoned", &setup, Human::Ai, &abandoned).is_none());
    assert_eq!(asked.get(), 4, "asked before each action, and not again once it said yes");
}

#[tokio::test]
async fn a_game_on_a_list_of_cards_pays_too() {
    let (app, token) = authed().await;
    let cards = engine::deal_random_deck("practice-cards-deck", None);
    let body = api_expect(
        201,
        &app,
        "POST",
        "/api/practice/seeds",
        &token,
        json!({
            "difficulty": "hard", "humanSeat": "p1", "deck": { "kind": "cards", "cards": cards },
            "catalog": catalog_version(),
        }),
    )
    .await;
    let seed = body["seed"].as_str().expect("a seed").to_string();
    let setup = kept_setup(&app, &seed).await;
    assert_eq!(setup.deck, PracticeDeck::Cards { cards });
    let (log, _, _) = play(&seed, &setup, Human::Concede);
    let xp = game_xp(GameMode::Practice, human_actions(&log), false);
    assert_eq!(claim(&app, &token, &seed, "loss", &log).await, first_paid(JLORE_PRACTICE_LOSS, xp, false));
}

#[tokio::test]
async fn r10376000_a_jlards_game_pays_as_a_random_deck_does_and_keeps_no_board() {
    let (app, token) = authed().await;
    let body = api_expect(
        201,
        &app,
        "POST",
        "/api/practice/seeds",
        &token,
        json!({
            "difficulty": "hard", "humanSeat": "p2", "deck": { "kind": "jlards" }, "catalog": catalog_version(),
        }),
    )
    .await;
    assert_eq!(body["lastBoard"], json!([]));
    let seed = body["seed"].as_str().expect("a seed").to_string();
    let setup = kept_setup(&app, &seed).await;
    assert_eq!(setup.deck, PracticeDeck::Jlards { complexity: None });
    let (log, _, _) = play(&seed, &setup, Human::Concede);
    let xp = game_xp(GameMode::Practice, human_actions(&log), false);
    assert_eq!(claim(&app, &token, &seed, "loss", &log).await, first_paid(JLORE_PRACTICE_LOSS, xp, false));
    assert_eq!(store!(app, |t| t.last_boards_get(A, LastBoardKind::Practice)), None);
}

/// R10807001: the claim's log is one of a level 1 game, which folds at no other level, and pays as the whole mode's does.
#[tokio::test]
async fn r10807001_a_level_1_claim_folds_and_pays_the_same() {
    let (app, token) = authed().await;
    let asked = |complexity: Value| {
        json!({
            "difficulty": "hard", "humanSeat": "p2", "deck": { "kind": "jlards", "complexity": complexity },
            "catalog": catalog_version(),
        })
    };
    for bad in [json!(0), json!(5), json!(1.5), json!("1")] {
        api_expect(400, &app, "POST", "/api/practice/seeds", &token, asked(bad)).await;
    }
    let body = api_expect(201, &app, "POST", "/api/practice/seeds", &token, asked(json!(1))).await;
    let seed = body["seed"].as_str().expect("a seed").to_string();
    let setup = kept_setup(&app, &seed).await;
    assert_eq!(setup.deck, PracticeDeck::Jlards { complexity: Some(1) });
    let (log, _, state) = play(&seed, &setup, Human::Concede);
    assert_eq!(state.jlards.expect("a game of the mode").complexity, 1);
    let xp = game_xp(GameMode::Practice, human_actions(&log), false);
    assert_eq!(claim(&app, &token, &seed, "loss", &log).await, first_paid(JLORE_PRACTICE_LOSS, xp, false));
}

#[tokio::test]
async fn r10376000_a_server_issues_a_seed_for_the_mode_only_where_its_switch_is_on() {
    for open in [false, true] {
        let mut switched = test_app().await;
        let env = &mut Arc::get_mut(&mut switched).expect("the test app has no second handle yet").env;
        (env.e2e, env.jlards) = (false, open);
        let (app, token) = authed_with(switched).await;
        let mut ask = json!({
            "difficulty": "hard", "humanSeat": "p1", "deck": { "kind": "jlards" }, "catalog": catalog_version(),
        });
        if open {
            api_expect(201, &app, "POST", "/api/practice/seeds", &token, ask).await;
            continue;
        }
        let refused = api_expect(409, &app, "POST", "/api/practice/seeds", &token, ask.clone()).await;
        assert_eq!(refused["error"]["message"], json!("Jlore Jlards is closed right now."));
        ask["deck"] = json!({ "kind": "random", "lean": null });
        api_expect(201, &app, "POST", "/api/practice/seeds", &token, ask).await;
    }
}

#[tokio::test]
async fn r4317000_a_deck_naming_a_card_the_catalog_lacks_is_refused_and_writes_nothing() {
    let (app, token) = authed().await;
    let mut cards = engine::deal_random_deck("r4317000", None);
    cards[0] = "no-such-card".to_string();
    assert_refused_at_issue(&app, &token, &cards, "is not in the catalog").await;
    let (_, body) = issue(&app, &token).await;
    assert!(body["seed"].is_string(), "{body}");
}

#[tokio::test]
async fn r4317000_a_deck_past_the_deck_size_is_refused_and_writes_nothing() {
    let (app, token) = authed().await;
    let mut cards = engine::deal_random_deck("r4317000", None);
    let extra = engine::deal_random_deck("r4317000-another", None)
        .into_iter()
        .find(|id| !cards.contains(id))
        .expect("a second deck holds a card the first lacks");
    cards.push(extra);
    assert_eq!(cards.len(), DECK_SIZE as usize + 1);
    assert_refused_at_issue(&app, &token, &cards, "exactly 25 cards").await;
}

#[tokio::test]
async fn r4317000_a_deck_breaking_the_copy_limit_is_refused_and_writes_nothing() {
    let (app, token) = authed().await;
    let mut cards = engine::deal_random_deck("r4317000", None);
    cards[1] = cards[0].clone();
    assert_refused_at_issue(&app, &token, &cards, "no duplicate card ids").await;
}

#[tokio::test]
async fn r4317000_a_deck_near_the_body_cap_is_refused_and_writes_nothing() {
    let (app, token) = authed().await;
    // DECK_SIZE ids filling about 99% of the body cap: the 400 is the deal's.
    let id = "j".repeat(API_MAX_BODY_BYTES / DECK_SIZE as usize - 64);
    let cards = vec![id; DECK_SIZE as usize];
    assert!(json!(cards).to_string().len() > API_MAX_BODY_BYTES * 9 / 10);
    assert_refused_at_issue(&app, &token, &cards, "is not in the catalog").await;
}

#[tokio::test]
async fn r4317000_the_issue_refuses_what_its_claim_would_refuse_and_nothing_else() {
    let (app, token) = authed().await;
    let bad = PracticeSetup {
        deck: PracticeDeck::Cards { cards: vec!["no-such-card".to_string()] },
        ..setup(Difficulty::Easy, Vec::new())
    };
    assert!(practice::deal_refusal(pinned(), "practice-bad-deck", &bad).is_some());
    insert(&app, "practice-bad-deck", &bad, now_ms()).await;
    let log = [Action::new(ActionBody::Concede, PlayerId::P2, "h0")];
    assert_eq!(claim(&app, &token, "practice-bad-deck", "loss", &log).await, refusal("does_not_fold"));
    let cards = engine::deal_random_deck("r4317000-parity", None);
    let listed = PracticeSetup { deck: PracticeDeck::Cards { cards }, ..setup(Difficulty::Hard, Vec::new()) };
    for good in [listed, setup(Difficulty::Hard, Vec::new())] {
        assert_eq!(practice::deal_refusal(pinned(), "practice-good-deck", &good), None);
    }
    assert_unpaid(&app).await;
}

/// R6372000: the seed's setup carries the format pick.
#[test]
fn r6372000_the_seed_setup_carries_the_format_pick_and_one_issued_before_reads_all_sets() {
    let format = FormatPick::Format(Format::Classic);
    let asked = PracticeSetup {
        deck: PracticeDeck::Random { lean: None, format },
        ..setup(Difficulty::Easy, Vec::new())
    };
    let config = practice::config_of("r6372000-seed", &asked);
    assert_eq!(config.format, format);
    assert_eq!(practice::deal_refusal(pinned(), "r6372000-seed", &asked), None);
    let wire = serde_json::to_value(&asked.deck).expect("a deck is JSON");
    assert_eq!(wire, json!({ "kind": "random", "lean": null, "format": "classic" }));
    let plain = serde_json::to_value(&setup(Difficulty::Easy, Vec::new()).deck).expect("a deck is JSON");
    assert_eq!(plain, json!({ "kind": "random", "lean": null }));
    let old: PracticeDeck = serde_json::from_value(plain).expect("an older setup reads");
    assert_eq!(old, PracticeDeck::Random { lean: None, format: FormatPick::All });
    assert_eq!(
        practice::config_of("r6372000-seed", &setup(Difficulty::Easy, Vec::new())).format,
        FormatPick::All
    );
}

/// A store carrying R111's activation grant over the real catalog, as `app::build` builds it.
async fn granting_app() -> Arc<App> {
    let app = Arc::try_unwrap(test_app().await)
        .unwrap_or_else(|_| panic!("test_app() hands back its only reference"));
    let (tokens, bans) = (app.catalog.clone(), app.catalog.clone());
    let db = create_e2e_store(E2eStoreOptions {
        catalog: FakeCatalog {
            card_ids: app.catalog.card_ids.clone(),
            is_token: Arc::new(move |card_id: &str| tokens.is_token(card_id)),
            is_banned: Arc::new(move |card_id: &str| bans.is_banned(card_id)),
        },
        now: Arc::new(now_ms),
        new_accounts: None,
    });
    Arc::new(App { db, ..app })
}

#[tokio::test]
async fn r1310004_practice_takes_cards_the_account_does_not_own() {
    let (app, token) = authed_with(granting_app().await).await;
    store!(app, |t| t.profiles_set_status(A, ProfileStatus::Pending));
    store!(app, |t| t.profiles_set_status(A, ProfileStatus::Active));
    let owned: Vec<String> = store!(app, |t| t.collection_get(A))
        .into_iter()
        .filter(|entry| entry.quantity > 0)
        .map(|entry| entry.card_id)
        .collect();
    assert!(!owned.is_empty() && owned.iter().all(|id| STARTER_CARDS.contains(&id.as_str())));
    // Cards A does not own: practice reads no collection (§14.12), so the game pays.
    let size = usize::try_from(jackioh_engine::config::DECK_SIZE).expect("a deck size");
    let cards: Vec<String> = app
        .catalog
        .card_ids
        .iter()
        .filter(|id| {
            !app.catalog.is_token(id)
                && !app.catalog.is_banned(id)
                && app.catalog.defs.get(*id).is_some_and(|def| jackioh_engine::set_ships(def.set))
                && !owned.contains(id)
        })
        .take(size)
        .cloned()
        .collect();
    assert_eq!(cards.len(), size);
    let body = api_expect(
        201,
        &app,
        "POST",
        "/api/practice/seeds",
        &token,
        json!({
            "difficulty": "easy", "humanSeat": "p1", "deck": { "kind": "cards", "cards": cards },
            "catalog": catalog_version(),
        }),
    )
    .await;
    let seed = body["seed"].as_str().expect("a seed").to_string();
    let setup = kept_setup(&app, &seed).await;
    let (log, _, _) = play(&seed, &setup, Human::Concede);
    let xp = game_xp(GameMode::Practice, human_actions(&log), false);
    assert_eq!(claim(&app, &token, &seed, "loss", &log).await, first_paid(JLORE_PRACTICE_LOSS, xp, false));
}

fn hardest(goal: &QuestGoal) -> &'static QuestDef {
    pool()
        .iter()
        .filter(|quest| quest.goal == *goal)
        .max_by_key(|quest| quest.target)
        .unwrap_or_else(|| panic!("the pool has a {goal:?} quest"))
}

#[tokio::test]
async fn r1304001_a_paid_practice_game_moves_the_quests_by_what_it_did() {
    let (app, token) = authed().await;
    let (seed, setup, log, _) = honest_win();
    insert(&app, seed, setup, now_ms()).await;
    // No quest falls due, and A holds a cards-played and an attacks quest: a summary with neither moves
    // neither.
    store!(app, |t| t.economy_quests_set_next_due(A, Some(now_ms() + 10 * quest_interval_ms())));
    let (cards, attack) = (hardest(&QuestGoal::PlayCards), hardest(&QuestGoal::AttackWithUnits));
    for def in [cards, attack] {
        assert!(store!(app, |t| t.economy_quests_change(&QuestGrant {
            profile_id: A.to_owned(),
            quest_id: def.id.clone(),
            change: QuestChange::Arrived,
            progress: 0,
            reason: EconomyReason::Dev,
            reference: None,
            dev: true,
            at: now_ms(),
        })));
    }
    let attacks = log
        .iter()
        .filter(|action| action.nonce.starts_with('h') && matches!(action.body, ActionBody::Attack { .. }))
        .count() as i64;
    assert!(attacks > 0, "the human attacks on its way to the win");
    assert_eq!(claim(&app, &token, seed, "win", log).await["paid"], json!(true));

    let reference = format!("practice:{seed}");
    let moved = |id: &str, quests: &[QuestGrant]| {
        quests
            .iter()
            .filter(|row| row.quest_id == id && row.change == QuestChange::Progressed)
            .map(|row| (row.progress, row.reference.clone()))
            .collect::<Vec<_>>()
    };
    let quests = ledger(&app).await.quests;
    assert_eq!(
        moved(&attack.id, &quests),
        vec![(attacks.min(attack.target), Some(reference.clone()))],
        "each of the human's attacks counts"
    );
    let played = moved(&cards.id, &quests);
    assert_eq!(played.len(), 1, "{quests:?}");
    assert!(
        (1..=cards.target).contains(&played[0].0) && played[0].1 == Some(reference),
        "the cards the human played count: {played:?}"
    );
}

async fn newest_track(app: &Arc<App>, token: &str) -> (Value, i64) {
    let body = api_expect(200, app, "GET", "/api/tracks", token, Value::Null).await;
    let track = body["tracks"]
        .as_array()
        .expect("the tracks")
        .iter()
        .find(|track| track["setId"] == newest_shipped_set().as_str())
        .cloned()
        .expect("the newest track");
    let point = json!({
        "level": track["level"],
        "xp": track["xp"],
        "levelXp": track["levelXp"],
        "xpToNext": track["xpToNext"],
    });
    (point, track["rewardsClaimed"].as_i64().expect("a count"))
}

#[tokio::test]
async fn a_paid_claim_answers_the_tracks_it_moved_and_the_quests_it_completed() {
    let (app, token) = authed().await;
    let (seed, setup, log, _) = honest_win();
    insert(&app, seed, setup, now_ms()).await;
    // A holds the one-win quest this game completes; none falls due meanwhile.
    store!(app, |t| t.economy_quests_set_next_due(A, Some(now_ms() + 10 * quest_interval_ms())));
    let win = pool()
        .iter()
        .filter(|quest| quest.goal == QuestGoal::WinGames)
        .min_by_key(|quest| quest.target)
        .expect("the pool has a win quest");
    assert_eq!(win.target, 1, "one win completes it");
    assert!(store!(app, |t| t.economy_quests_change(&QuestGrant {
        profile_id: A.to_owned(),
        quest_id: win.id.clone(),
        change: QuestChange::Arrived,
        progress: 0,
        reason: EconomyReason::Dev,
        reference: None,
        dev: true,
        at: now_ms(),
    })));
    let held = api_expect(200, &app, "GET", "/api/quests", &token, Value::Null).await;
    let named = &held["quests"][0];
    assert_eq!(named["questId"], json!(win.id));
    let (was, claimed) = newest_track(&app, &token).await;

    let answer = claim(&app, &token, seed, "win", log).await;
    let (now, now_claimed) = newest_track(&app, &token).await;
    let levels: Vec<Value> = (claimed + 1..=now_claimed)
        .map(|level| json!({ "level": level, "rewards": reward_for_level(level) }))
        .collect();
    assert!(!levels.is_empty(), "the game and the quest reach a level");
    assert_eq!(
        answer,
        json!({
            "paid": true,
            "jlore": JLORE_PRACTICE_WIN,
            "xp": game_xp(GameMode::Practice, human_actions(log), true),
            "jloreCapped": false,
            "tracks": [{
                "setId": newest_shipped_set().as_str(),
                "before": was,
                "after": now,
                "levels": levels,
            }],
            "quests": [{
                "questId": named["questId"],
                "title": named["title"],
                "jlore": named["jlore"],
                "xp": named["xp"],
            }],
        })
    );
}

// A forged claim pays nothing, and says why.

#[tokio::test]
async fn a_deck_the_engine_refuses_pays_nothing() {
    let (app, token) = authed().await;
    let setup = PracticeSetup {
        deck: PracticeDeck::Cards { cards: vec!["no-such-card".to_string()] },
        ..setup(Difficulty::Easy, Vec::new())
    };
    insert(&app, "practice-bad-deck", &setup, now_ms()).await;
    let log = [Action::new(ActionBody::Concede, PlayerId::P2, "h0")];
    assert_eq!(claim(&app, &token, "practice-bad-deck", "loss", &log).await, refusal("does_not_fold"));
    assert_unpaid(&app).await;
}

#[tokio::test]
async fn a_forged_result_pays_nothing() {
    let (app, token) = authed().await;
    let (seed, log) = conceded(&app, &token).await;
    assert_eq!(claim(&app, &token, &seed, "win", &log).await, refusal("result_mismatch"));
    assert_unpaid(&app).await;
}

#[tokio::test]
async fn r1303002_r2560000_an_ai_move_the_engine_refuses_pays_nothing() {
    let (app, token) = authed().await;
    let (seed, mut log) = conceded(&app, &token).await;
    // The AI's first move swapped for an answer to a draw offer nobody made, refused in every state: the log
    // no longer folds, with no AI move re-run.
    let first = log.iter_mut().find(|action| action.nonce.starts_with('a')).expect("the AI moved");
    first.body = ActionBody::AnswerDraw { accept: false };
    assert_eq!(claim(&app, &token, &seed, "loss", &log).await, refusal("does_not_fold"));
    assert_unpaid(&app).await;
}

#[tokio::test]
async fn r2560000_an_ai_move_the_ai_never_makes_still_pays() {
    let (app, token) = authed().await;
    let (seed, _) = issue(&app, &token).await;
    let setup = kept_setup(&app, &seed).await;
    // The AI concedes at once, which it never does (R188): the log folds to a win, no AI move re-run.
    let log = [Action::new(ActionBody::Concede, setup.human_seat.opponent(), "a0")];
    let xp = game_xp(GameMode::Practice, human_actions(&log), true);
    assert_eq!(claim(&app, &token, &seed, "win", &log).await, first_paid(JLORE_PRACTICE_WIN, xp, false));
    assert_paid(&app, &seed, JLORE_PRACTICE_WIN, xp).await;
}

#[tokio::test]
async fn a_log_from_another_seed_pays_nothing() {
    let (app, token) = authed().await;
    let (seed, setup, log, _) = honest_win();
    let other = format!("{seed}-other");
    insert(&app, &other, setup, now_ms()).await;
    let answer = claim(&app, &token, &other, "win", log).await;
    assert_eq!(answer["paid"], json!(false), "{answer}");
    assert!(
        ["does_not_fold", "not_finished", "result_mismatch"]
            .contains(&answer["reason"].as_str().unwrap_or("")),
        "{answer}"
    );
    assert_unpaid(&app).await;
}

#[tokio::test]
async fn an_unfinished_log_pays_nothing() {
    let (app, token) = authed().await;
    let (seed, mut log) = conceded(&app, &token).await;
    log.pop();
    assert_eq!(claim(&app, &token, &seed, "loss", &log).await, refusal("not_finished"));
    assert_unpaid(&app).await;
}

#[tokio::test]
async fn r1303000_a_sandbox_tool_in_a_claim_pays_nothing() {
    let (app, token) = authed().await;
    let (seed, log) = conceded(&app, &token).await;
    // A tool setting the AI's hero to 1 health, then the concede: every claim folds as a plain game, which
    // refuses it.
    let mut forged: Vec<Action> =
        log.iter().take_while(|action| action.nonce.starts_with('a')).cloned().collect();
    let human = PlayerId::P2;
    forged.push(Action::new(
        ActionBody::Sandbox {
            op: SandboxOp::SetHero { player: human.opponent(), health: Some(1), armor: None },
        },
        human,
        "h0",
    ));
    forged.push(Action::new(ActionBody::Concede, human, "h1"));
    assert_eq!(claim(&app, &token, &seed, "loss", &forged).await, refusal("does_not_fold"));
    assert_unpaid(&app).await;
}

// A seed's lifetime (R1303001).

#[tokio::test]
async fn r1303001_a_seed_pays_once() {
    let (app, token) = authed().await;
    let (seed, log) = conceded(&app, &token).await;
    let xp = game_xp(GameMode::Practice, human_actions(&log), false);
    let paid = first_paid(JLORE_PRACTICE_LOSS, xp, false);
    assert_eq!(claim(&app, &token, &seed, "loss", &log).await, paid);
    // R9566000: sent again, it answers the pay it made.
    assert_eq!(claim(&app, &token, &seed, "loss", &log).await, paid);
    assert_paid(&app, &seed, JLORE_PRACTICE_LOSS, xp).await;
}

#[tokio::test]
async fn r1303001_a_refused_claim_burns_its_seed() {
    let (app, token) = authed().await;
    let (seed, log) = conceded(&app, &token).await;
    assert_eq!(claim(&app, &token, &seed, "win", &log).await, refusal("result_mismatch"));
    assert_eq!(claim(&app, &token, &seed, "loss", &log).await, refusal("result_mismatch"));
    assert_unpaid(&app).await;
}

#[tokio::test]
async fn r1303001_an_expired_seed_pays_nothing() {
    let (app, token) = authed().await;
    let seed = "practice-expired";
    let setup = setup(Difficulty::Easy, Vec::new());
    insert(&app, seed, &setup, now_ms() - TTL_MS - 1).await;
    let (log, _, _) = play(seed, &setup, Human::Concede);
    assert_eq!(claim(&app, &token, seed, "loss", &log).await, refusal("expired"));
    assert_unpaid(&app).await;
}

#[tokio::test]
async fn r1303001_an_abandoned_seed_is_pruned_by_the_next_issue() {
    let (app, token) = authed().await;
    let abandoned = "practice-abandoned";
    let setup = setup(Difficulty::Easy, Vec::new());
    insert(&app, abandoned, &setup, now_ms() - TTL_MS - 1).await;
    let (fresh, _) = issue(&app, &token).await;
    assert!(store!(app, |t| t.economy_practice_seed_get(A, abandoned)).is_none());
    assert!(store!(app, |t| t.economy_practice_seed_get(A, &fresh)).is_some());
    let (log, _, _) = play(abandoned, &setup, Human::Concede);
    assert_eq!(claim(&app, &token, abandoned, "loss", &log).await, refusal("unknown_seed"));
    assert_unpaid(&app).await;
}

#[tokio::test]
async fn r4317001_the_retention_loop_purges_every_accounts_lapsed_seeds_and_keeps_the_rest() {
    let logs = record_logs();
    let (app, _token) = authed().await;
    let _ = fake_ref(&app)
        .lock()
        .await
        .seed_profile(json!({ "id": "profile-b", "userId": "user-b", "status": "active" }));
    let lapsed = now_ms() - TTL_MS - 1;
    let seed = |name: &str, profile: &str, issued_at: i64| PracticeSeed {
        seed: name.to_string(),
        profile_id: profile.to_string(),
        setup: setup(Difficulty::Easy, Vec::new()),
        issued_at,
        claimed_at: None,
        claim: None,
        settled: None,
    };
    for held in [
        seed("lapsed-a", A, lapsed),
        seed("lapsed-b", "profile-b", lapsed),
        seed("fresh-b", "profile-b", now_ms()),
        seed("claimed-b", "profile-b", lapsed),
    ] {
        store!(app, |t| t.economy_practice_seed_insert(&held));
    }
    // B's claim is inside the grace, so the sweep leaves it too.
    let claimed = PracticeClaim { result: ClaimedResult::Loss, log: Vec::new() };
    assert!(store!(app, |t| t.economy_practice_seed_claim("profile-b", "claimed-b", now_ms(), &claimed)));

    let purge = tokio::spawn(run_purge(Arc::clone(&app)));
    for _ in 0..500 {
        if !logs.named("practice.pruned").is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    purge.abort();

    assert_eq!(logs.named("practice.pruned").len(), 1);
    assert_eq!(logs.named("practice.pruned")[0].data["data"]["seeds"], json!(2));
    let held = |profile: &'static str, name: &'static str| {
        let app = app.clone();
        async move { store!(app, |t| t.economy_practice_seed_get(profile, name)).is_some() }
    };
    assert!(!held(A, "lapsed-a").await, "another account's lapsed seed is purged too");
    assert!(!held("profile-b", "lapsed-b").await);
    assert!(held("profile-b", "fresh-b").await, "a seed inside the hour stays");
    assert!(held("profile-b", "claimed-b").await, "a claim not yet settled stays");
}

#[tokio::test]
async fn r1303001_another_accounts_seed_is_unknown() {
    let (app, token) = authed().await;
    let setup = setup(Difficulty::Easy, Vec::new());
    let _ = fake_ref(&app)
        .lock()
        .await
        .seed_profile(json!({ "id": "profile-b", "userId": "user-b", "status": "active" }));
    store!(app, |t| t.economy_practice_seed_insert(&PracticeSeed {
        seed: "practice-theirs".to_string(),
        profile_id: "profile-b".to_string(),
        setup: setup.clone(),
        issued_at: now_ms(),
        claimed_at: None,
        claim: None,
        settled: None,
    }));
    let (log, _, _) = play("practice-theirs", &setup, Human::Concede);
    assert_eq!(claim(&app, &token, "practice-theirs", "loss", &log).await, refusal("unknown_seed"));
    // R9566000: nor is what a settled one answered told to anyone but its owner.
    let kept = PracticeClaim { result: ClaimedResult::Loss, log: log.clone() };
    let paid = PracticeOutcome::Paid;
    assert!(store!(app, |t| t.economy_practice_seed_claim("profile-b", "practice-theirs", now_ms(), &kept)));
    assert_eq!(claim(&app, &token, "practice-theirs", "loss", &log).await, refusal("unknown_seed"));
    assert!(store!(app, |t| t.economy_practice_seed_settle("profile-b", "practice-theirs", paid, now_ms())));
    let answer = json!({ "paid": true });
    assert!(store!(app, |t| t.economy_practice_seed_answer("profile-b", "practice-theirs", &answer)));
    assert_eq!(claim(&app, &token, "practice-theirs", "loss", &log).await, refusal("unknown_seed"));
    assert_unpaid(&app).await;
}

// The last board (R1303003).

#[tokio::test]
async fn r1303003_a_paid_game_leaves_the_board_the_next_seed_brings() {
    let (app, token) = authed().await;
    let (seed, setup, log, state) = honest_win();
    insert(&app, seed, setup, now_ms()).await;
    let (p1, p2) = engine::last_boards(state);
    let board = match engine::seat_played_by(state, setup.human_seat) {
        PlayerId::P1 => p1,
        PlayerId::P2 => p2,
    };
    assert!(!board.is_empty(), "the won game leaves the human a board");
    assert_eq!(claim(&app, &token, seed, "win", log).await["paid"], json!(true));
    assert_eq!(store!(app, |t| t.last_boards_get(A, LastBoardKind::Practice)), Some(board.clone()));

    let (next, issued) = issue(&app, &token).await;
    assert_eq!(issued["lastBoard"], json!(board));
    let kept = kept_setup(&app, &next).await;
    assert_eq!(kept.last_board, board);
    let (log, result, _) = play(&next, &kept, Human::Concede);
    assert_eq!(claim(&app, &token, &next, result_name(result), &log).await["paid"], json!(true));
}

#[tokio::test]
async fn r1303003_a_refused_claim_leaves_no_board() {
    let (app, token) = authed().await;
    let (seed, log) = conceded(&app, &token).await;
    assert_eq!(claim(&app, &token, &seed, "win", &log).await, refusal("result_mismatch"));
    assert_eq!(store!(app, |t| t.last_boards_get(A, LastBoardKind::Practice)), None);
}

// The switch, the cap, and the browser's own game.

#[tokio::test]
async fn nothing_is_issued_or_paid_while_the_economy_is_off() {
    // The economy switched off (§14.12), as production ran until launch (R1310000).
    let (app, token) = authed_with(economy_app(false).await).await;
    let (status, _, _) = call(
        &app,
        "POST",
        "/api/practice/seeds",
        Some(&token),
        json!({
            "difficulty": "easy", "humanSeat": "p2", "deck": { "kind": "random", "lean": null },
            "catalog": catalog_version(),
        }),
    )
    .await;
    assert_eq!(status, 409);
    let setup = setup(Difficulty::Easy, Vec::new());
    insert(&app, "practice-off", &setup, now_ms()).await;
    let (log, _, _) = play("practice-off", &setup, Human::Concede);
    assert_eq!(claim(&app, &token, "practice-off", "loss", &log).await, refusal("economy_off"));
    assert_unpaid(&app).await;
}

#[tokio::test]
async fn a_seed_for_a_catalog_the_server_cannot_fold_is_refused() {
    let (app, token) = authed().await;
    let (status, _, _) = call(
        &app,
        "POST",
        "/api/practice/seeds",
        Some(&token),
        json!({
            "difficulty": "easy", "humanSeat": "p2", "deck": { "kind": "random", "lean": null },
            "catalog": "no-such-catalog",
        }),
    )
    .await;
    assert_eq!(status, 409);
    assert!(fake_ref(&app).lock().await.tables.economy.practice_seeds.is_empty());
}

#[tokio::test]
async fn an_anonymous_caller_is_refused() {
    let (app, _) = authed().await;
    let (status, _, _) = call(&app, "POST", "/api/practice/seeds", None, json!({})).await;
    assert_eq!(status, 401);
    let (status, _, _) = call(&app, "POST", "/api/practice/claims", None, json!({})).await;
    assert_eq!(status, 401);
}

#[tokio::test]
async fn a_claim_over_the_cap_waits_and_still_pays() {
    let (app, token) = authed().await;
    let (seed, log) = conceded(&app, &token).await;
    // How long this claim's check takes with a permit free.
    let started = Instant::now();
    let free = practice::verify(pinned(), &seed, &kept_setup(&app, &seed).await, ClaimedResult::Loss, &log);
    assert!(free.is_ok(), "{free:?}");
    let check = started.elapsed();

    let held = every_verify_permit(&app).await;
    let mut waiting = {
        let (app, token, seed) = (app.clone(), token.clone(), seed.clone());
        tokio::spawn(async move { claim(&app, &token, &seed, "loss", &log).await })
    };
    // The claim burns its seed first, then waits for a permit.
    while store!(app, |t| t.economy_practice_seed_get(A, &seed))
        .expect("the seed is held")
        .claimed_at
        .is_none()
    {
        tokio::task::yield_now().await;
    }
    let wait = (check * 4).max(Duration::from_millis(200));
    assert!(
        tokio::time::timeout(wait, &mut waiting).await.is_err(),
        "a claim past the cap waits for a permit"
    );
    assert_unpaid(&app).await;
    drop(held);
    let answer = waiting.await.expect("the claim answers");
    assert_eq!(answer["paid"], json!(true), "{answer}");
}

#[tokio::test]
async fn a_claim_whose_caller_stops_waiting_still_pays() {
    let (app, token) = authed().await;
    let (seed, log) = conceded(&app, &token).await;
    let xp = game_xp(GameMode::Practice, human_actions(&log), false);
    let held = every_verify_permit(&app).await;
    let waiting = {
        let (app, token, seed) = (app.clone(), token.clone(), seed.clone());
        tokio::spawn(async move { claim(&app, &token, &seed, "loss", &log).await })
    };
    while store!(app, |t| t.economy_practice_seed_get(A, &seed))
        .expect("the seed is held")
        .claimed_at
        .is_none()
    {
        tokio::task::yield_now().await;
    }
    // The page gives up while the claim waits, as a closed connection drops its request.
    waiting.abort();
    assert!(waiting.await.is_err(), "the request was dropped");
    drop(held);

    let mut waited = Duration::ZERO;
    while ledger(&app).await.jlore.is_empty() {
        assert!(waited < Duration::from_secs(20), "the burned seed's claim is paid");
        tokio::time::sleep(Duration::from_millis(10)).await;
        waited += Duration::from_millis(10);
    }
    assert_paid(&app, &seed, JLORE_PRACTICE_LOSS, xp).await;
}

// The day's Jlore cap and the open seeds (R1483000).

/// A `game` Jlore row of `delta` an earlier game wrote today, as the cap counts it.
async fn earlier_game_jlore(app: &Arc<App>, delta: i64) -> JloreGrant {
    let grant = JloreGrant {
        profile_id: A.to_string(),
        delta,
        reason: JloreReason::Game,
        reference: Some("earlier-game".to_string()),
        dev: false,
        at: now_ms(),
    };
    store!(app, |t| t.economy_jlore_grant(&grant));
    grant
}

async fn game_rows(app: &Arc<App>) -> Vec<JloreGrant> {
    ledger(app).await.jlore.into_iter().filter(|grant| grant.reason == JloreReason::Game).collect()
}

#[tokio::test]
async fn r1483000_a_capped_claim_pays_xp_reports_zero_jlore_and_writes_no_game_row() {
    let (app, token) = authed().await;
    let earlier = earlier_game_jlore(&app, JLORE_GAMES_DAILY_CAP).await;
    let (seed, log) = conceded(&app, &token).await;
    let xp = game_xp(GameMode::Practice, human_actions(&log), false);
    assert!(xp > 0, "a conceded game still moved");
    assert_eq!(claim(&app, &token, &seed, "loss", &log).await, first_paid(0, xp, true));
    assert_eq!(game_rows(&app).await, vec![earlier], "the capped game wrote no Jlore row");
    let reference = Some(format!("practice:{seed}"));
    let tracks = ledger(&app).await.tracks;
    assert!(!tracks.is_empty(), "the game's XP lands on a track");
    for track in &tracks {
        assert_eq!((track.xp, &track.reference), (xp, &reference));
    }
}

#[tokio::test]
async fn r1483000_a_claim_that_crosses_the_cap_pays_the_remainder() {
    let (app, token) = authed().await;
    let left = i64::from(JLORE_PRACTICE_LOSS) - 2;
    earlier_game_jlore(&app, JLORE_GAMES_DAILY_CAP - left).await;
    let (seed, log) = conceded(&app, &token).await;
    let xp = game_xp(GameMode::Practice, human_actions(&log), false);
    assert_eq!(claim(&app, &token, &seed, "loss", &log).await, first_paid(left, xp, true));
    let paid: Vec<(i64, Option<String>)> =
        game_rows(&app).await.into_iter().skip(1).map(|grant| (grant.delta, grant.reference)).collect();
    assert_eq!(paid, vec![(left, Some(format!("practice:{seed}")))]);
    assert_eq!(game_rows(&app).await.iter().map(|grant| grant.delta).sum::<i64>(), JLORE_GAMES_DAILY_CAP);
}

#[tokio::test]
async fn r1483000_the_open_seed_limit_refuses_without_insert_and_claim_or_expiry_frees_a_place() {
    let (app, token) = authed().await;
    let held = |app: Arc<App>| async move { fake_ref(&app).lock().await.tables.economy.practice_seeds.len() };
    let mut seeds = Vec::new();
    for _ in 0..PRACTICE_SEEDS_OPEN_MAX {
        seeds.push(issue(&app, &token).await.0);
    }
    let (status, body) = request_seed(&app, &token).await;
    assert_eq!(status, 409, "{body}");
    assert_eq!(held(app.clone()).await, PRACTICE_SEEDS_OPEN_MAX as usize, "nothing was issued");

    // A claim settled, paid or refused, frees its place (R3500001).
    let setup = kept_setup(&app, &seeds[0]).await;
    let (log, _, _) = play(&seeds[0], &setup, Human::Concede);
    assert_eq!(claim(&app, &token, &seeds[0], "loss", &log).await["paid"], json!(true));
    let (after_claim, _) = issue(&app, &token).await;
    let (status, _) = request_seed(&app, &token).await;
    assert_eq!(status, 409, "the claimed seed's place is taken again");

    // A seed past its lifetime no longer counts, and the request prunes it.
    {
        let mut data = fake_ref(&app).lock().await;
        let lapsed = data
            .tables
            .economy
            .practice_seeds
            .iter_mut()
            .find(|held| held.seed == seeds[1])
            .expect("the seed is held");
        lapsed.issued_at = now_ms() - TTL_MS - 1;
    }
    let (after_expiry, _) = issue(&app, &token).await;
    assert!(store!(app, |t| t.economy_practice_seed_get(A, &seeds[1])).is_none());
    assert!(store!(app, |t| t.economy_practice_seed_get(A, &after_claim)).is_some());
    assert!(store!(app, |t| t.economy_practice_seed_get(A, &after_expiry)).is_some());
    let (status, _) = request_seed(&app, &token).await;
    assert_eq!(status, 409);
}

#[tokio::test]
async fn r1483000_another_accounts_open_seeds_do_not_count() {
    let (app, token) = authed().await;
    let _ = fake_ref(&app)
        .lock()
        .await
        .seed_profile(json!({ "id": "profile-b", "userId": "user-b", "status": "active" }));
    for n in 0..PRACTICE_SEEDS_OPEN_MAX {
        store!(app, |t| t.economy_practice_seed_insert(&PracticeSeed {
            seed: format!("practice-theirs-{n}"),
            profile_id: "profile-b".to_string(),
            setup: setup(Difficulty::Easy, Vec::new()),
            issued_at: now_ms(),
            claimed_at: None,
            claim: None,
            settled: None,
        }));
    }
    let (status, body) = request_seed(&app, &token).await;
    assert_eq!(status, 201, "{body}");
}

#[tokio::test]
async fn r1483000_concurrent_seed_requests_never_exceed_the_open_limit() {
    let (app, token) = authed().await;
    // As many at once as the account's turns hold (R2378000): an issue holds its turn while it deals
    // (R4317000), so a burst past them is a 429.
    let burst = ECONOMY_SPENDS_RUNNING_MAX + ECONOMY_SPENDS_WAITING_MAX;
    assert!(burst > PRACTICE_SEEDS_OPEN_MAX as usize);
    let requests: Vec<_> = (0..burst)
        .map(|_| {
            let (app, token) = (app.clone(), token.clone());
            tokio::spawn(async move { request_seed(&app, &token).await.0 })
        })
        .collect();
    let mut statuses = Vec::new();
    for request in requests {
        statuses.push(request.await.expect("the request answers"));
    }
    let count = |wanted: u16| statuses.iter().filter(|status| **status == wanted).count();
    assert_eq!(count(201), PRACTICE_SEEDS_OPEN_MAX as usize, "{statuses:?}");
    assert_eq!(count(409), burst - PRACTICE_SEEDS_OPEN_MAX as usize, "{statuses:?}");
    assert_eq!(
        fake_ref(&app).lock().await.tables.economy.practice_seeds.len(),
        PRACTICE_SEEDS_OPEN_MAX as usize
    );
}

#[tokio::test]
async fn r3500001_a_claim_still_being_checked_keeps_its_place_among_the_open_seeds() {
    let (app, token) = authed().await;
    let mut claims = Vec::new();
    for _ in 0..PRACTICE_SEEDS_OPEN_MAX {
        let (seed, log) = conceded(&app, &token).await;
        claims.push((seed, log));
    }
    let seeds_held =
        |app: Arc<App>| async move { fake_ref(&app).lock().await.tables.economy.practice_seeds.len() };

    // Every claim burns its seed and waits for a verification permit: none settles.
    let held = every_verify_permit(&app).await;
    let waiting: Vec<_> = claims
        .into_iter()
        .map(|(seed, log)| {
            let (app, token) = (app.clone(), token.clone());
            tokio::spawn(async move { claim(&app, &token, &seed, "loss", &log).await })
        })
        .collect();
    while *app.practice_settles.borrow() < PRACTICE_SEEDS_OPEN_MAX as usize {
        tokio::task::yield_now().await;
    }
    // Burned, none open to claim, yet a burst takes no new seed.
    let (status, body) = request_seed(&app, &token).await;
    assert_eq!(status, 409, "{body}");
    assert_eq!(seeds_held(app.clone()).await, PRACTICE_SEEDS_OPEN_MAX as usize);
    assert_unpaid(&app).await;

    drop(held);
    for waiting in waiting {
        let answer = waiting.await.expect("the claim answers");
        assert_eq!(answer["paid"], json!(true), "{answer}");
    }
    let (status, body) = request_seed(&app, &token).await;
    assert_eq!(status, 201, "{body}");
}

#[tokio::test]
async fn r3500001_the_sweep_skips_a_claim_whose_settle_is_still_running() {
    let logs = record_logs();
    let (app, token) = authed().await;
    let (seed, log) = conceded(&app, &token).await;
    let xp = game_xp(GameMode::Practice, human_actions(&log), false);
    let held = every_verify_permit(&app).await;
    let waiting = {
        let (app, token, seed) = (app.clone(), token.clone(), seed.clone());
        tokio::spawn(async move { claim(&app, &token, &seed, "loss", &log).await })
    };
    while *app.practice_settles.borrow() < 1 {
        tokio::task::yield_now().await;
    }

    // Past its grace but waiting for a permit, the claim is not lapsed.
    age_claim(&app, &seed).await;
    let swept = tokio::time::timeout(Duration::from_secs(10), sweep(&app))
        .await
        .expect("the sweep skips the claim, so it waits for no permit");
    assert_eq!(swept, Swept::default());
    assert_unpaid(&app).await;

    drop(held);
    let answer = waiting.await.expect("the claim answers");
    assert_eq!(answer["paid"], json!(true), "{answer}");
    assert_paid(&app, &seed, JLORE_PRACTICE_LOSS, xp).await;
    assert_eq!(
        logs.named("practice.claim.verified").len(),
        1,
        "the claim's own check ran, and no sweep checked it again"
    );
    assert_eq!(sweep(&app).await, Swept::default());
}

// A seed given back (R2379000).

#[tokio::test]
async fn r2379000_a_released_seed_frees_its_place_and_its_claim_is_unknown() {
    let (app, token) = authed().await;
    let mut seeds = Vec::new();
    for _ in 0..PRACTICE_SEEDS_OPEN_MAX {
        seeds.push(issue(&app, &token).await.0);
    }
    let (status, _) = request_seed(&app, &token).await;
    assert_eq!(status, 409);

    let setup = kept_setup(&app, &seeds[0]).await;
    let (status, body) = release(&app, &token, &seeds[0]).await;
    assert_eq!((status, body), (200, json!({ "released": true })));
    assert!(store!(app, |t| t.economy_practice_seed_get(A, &seeds[0])).is_none());

    let (status, _) = request_seed(&app, &token).await;
    assert_eq!(status, 201);

    let (log, _, _) = play(&seeds[0], &setup, Human::Concede);
    assert_eq!(claim(&app, &token, &seeds[0], "loss", &log).await, refusal("unknown_seed"));
    assert_unpaid(&app).await;
}

/// R5160000: a seed spelled with a NUL is the router's 404, never reaching the store, where Postgres's 500
/// would count toward `api.route.failing`.
#[tokio::test]
async fn r5160000_a_seed_holding_a_nul_is_a_404_that_never_reaches_the_store() {
    let (app, token) = authed().await;
    fail_on(&app, "economy.practiceSeeds.release", "the NUL reached the store").await;

    for seed in ["%00", "practice-%00"] {
        let (status, body) = release(&app, &token, seed).await;
        assert_eq!(status, 404, "{seed}: {body}");
        assert_eq!(body["error"]["code"], json!("not_found"), "{seed}");
    }
    assert_eq!(app.route_health.failing_routes(), 0);

    // An ordinary encoded seed still reaches the route, and the store, as before.
    let (status, body) = release(&app, &token, "practice%2Dx").await;
    assert_eq!(status, 500, "{body}");
}

#[tokio::test]
async fn r2379000_another_accounts_claimed_or_unknown_seed_is_a_404_that_changes_nothing() {
    let (app, token) = authed().await;
    let setup = setup(Difficulty::Easy, Vec::new());
    let _ = fake_ref(&app)
        .lock()
        .await
        .seed_profile(json!({ "id": "profile-b", "userId": "user-b", "status": "active" }));
    store!(app, |t| t.economy_practice_seed_insert(&PracticeSeed {
        seed: "practice-theirs".to_string(),
        profile_id: "profile-b".to_string(),
        setup: setup.clone(),
        issued_at: now_ms(),
        claimed_at: None,
        claim: None,
        settled: None,
    }));

    let (seed, log) = conceded(&app, &token).await;
    assert_eq!(claim(&app, &token, &seed, "loss", &log).await["paid"], json!(true));

    for unknown in ["practice-theirs", seed.as_str(), "practice-never-issued"] {
        let (status, body) = release(&app, &token, unknown).await;
        assert_eq!(status, 404, "{body}");
        assert_eq!(body["error"]["code"], json!("not_found"));
    }
    assert!(
        store!(app, |t| t.economy_practice_seed_get("profile-b", "practice-theirs")).is_some(),
        "the other account's seed is still held"
    );
    assert!(
        store!(app, |t| t.economy_practice_seed_get(A, &seed))
            .expect("A's seed is still held")
            .claimed_at
            .is_some(),
        "the claimed seed stays burned"
    );
}

// A pay the store fails (R1688000).

/// Counts the store's `lastBoards.put` calls from here, failing the first `failing`, which rolls that try
/// back whole (R1688000).
async fn fail_board_writes(app: &Arc<App>, failing: usize) -> Arc<AtomicUsize> {
    let writes = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&writes);
    fake_ref(app).lock().await.on_call = Some(Arc::new(move |method: &str| -> Result<(), StoreError> {
        if method == "lastBoards.put" && seen.fetch_add(1, Ordering::SeqCst) < failing {
            return Err(StoreError::Other("the store is away".to_string()));
        }
        Ok(())
    }));
    writes
}

#[tokio::test]
async fn r1688000_a_pay_the_store_fails_once_is_tried_again_and_pays_once() {
    let logs = record_logs();
    let (app, token) = authed().await;
    let (seed, setup, log, state) = honest_win();
    insert(&app, seed, setup, now_ms()).await;
    let (p1, p2) = engine::last_boards(state);
    let board = match engine::seat_played_by(state, setup.human_seat) {
        PlayerId::P1 => p1,
        PlayerId::P2 => p2,
    };
    let writes = fail_board_writes(&app, 1).await;
    let xp = game_xp(GameMode::Practice, human_actions(log), true);
    assert_eq!(claim(&app, &token, seed, "win", log).await, first_paid(JLORE_PRACTICE_WIN, xp, false));
    assert_eq!(writes.load(Ordering::SeqCst), 2);
    assert_eq!(logs.named("practice.claim.payFailed").len(), 1);

    fake_ref(&app).lock().await.on_call = None;
    assert_paid(&app, seed, JLORE_PRACTICE_WIN, xp).await;
    assert_eq!(store!(app, |t| t.last_boards_get(A, LastBoardKind::Practice)), Some(board));
    assert_eq!(claim(&app, &token, seed, "win", log).await, first_paid(JLORE_PRACTICE_WIN, xp, false));
    assert_paid(&app, seed, JLORE_PRACTICE_WIN, xp).await;
}

#[tokio::test]
async fn r1688000_r2422000_a_pay_the_store_never_takes_answers_an_error_and_the_sweep_pays_it_once() {
    let logs = record_logs();
    let (app, token) = authed().await;
    let (seed, log) = conceded(&app, &token).await;
    let writes = fail_board_writes(&app, usize::MAX).await;
    api_expect(
        500,
        &app,
        "POST",
        "/api/practice/claims",
        &token,
        json!({ "seed": seed, "result": "loss", "log": log }),
    )
    .await;
    assert_eq!(writes.load(Ordering::SeqCst), PRACTICE_PAY_ATTEMPTS);
    assert_eq!(logs.named("practice.claim.payFailed").len(), PRACTICE_PAY_ATTEMPTS);

    fake_ref(&app).lock().await.on_call = None;
    assert_unpaid(&app).await;
    assert_eq!(store!(app, |t| t.last_boards_get(A, LastBoardKind::Practice)), None);
    let held = store!(app, |t| t.economy_practice_seed_get(A, &seed)).expect("the seed is held");
    assert!(held.claimed_at.is_some(), "the seed stays burned");
    // R2422000: and keeps its claim, unsettled, for the sweep.
    assert_eq!(held.claim, Some(PracticeClaim { result: ClaimedResult::Loss, log: log.clone() }));
    assert_eq!(held.settled, None);

    assert_eq!(sweep(&app).await, Swept::default());
    assert_unpaid(&app).await;
    age_claim(&app, &seed).await;
    assert_eq!(sweep(&app).await, Swept { paid: 1, refused: 0 });
    let xp = game_xp(GameMode::Practice, human_actions(&log), false);
    assert_paid(&app, &seed, JLORE_PRACTICE_LOSS, xp).await;
    let held = store!(app, |t| t.economy_practice_seed_get(A, &seed)).expect("the seed is held");
    assert_eq!(held.settled.map(|settled| settled.outcome), Some(PracticeOutcome::Paid));
    assert_eq!(held.claim, None, "a settled claim's log goes");
    assert_eq!(store!(app, |t| t.last_boards_get(A, LastBoardKind::Practice)), None);
    assert_eq!(sweep(&app).await, Swept::default());
    assert_paid(&app, &seed, JLORE_PRACTICE_LOSS, xp).await;
    // R9566000: the claim sent again answers what the sweep paid.
    let paid = first_paid(JLORE_PRACTICE_LOSS, xp, false);
    assert_eq!(claim(&app, &token, &seed, "loss", &log).await, paid);
    assert_paid(&app, &seed, JLORE_PRACTICE_LOSS, xp).await;
}

#[tokio::test]
async fn r1688000_a_refused_claim_is_not_tried_again() {
    let logs = record_logs();
    let (app, token) = authed().await;
    let (seed, log) = conceded(&app, &token).await;
    let writes = fail_board_writes(&app, usize::MAX).await;
    assert_eq!(claim(&app, &token, &seed, "win", &log).await, refusal("result_mismatch"));
    assert_eq!(writes.load(Ordering::SeqCst), 0, "no pay began");
    assert_eq!(logs.named("practice.claim.verified").len(), 1, "the check ran once");
    assert!(logs.named("practice.claim.payFailed").is_empty());

    fake_ref(&app).lock().await.on_call = None;
    assert_eq!(claim(&app, &token, &seed, "loss", &log).await, refusal("result_mismatch"));
    assert_eq!(logs.named("practice.claim.verified").len(), 1, "nor checked again");
    assert_unpaid(&app).await;
}

// A claim settled once, after a restart or a failed pay (R2422000).

async fn sweep(app: &Arc<App>) -> Swept {
    sweep_unsettled(app).await.expect("the sweep runs")
}

async fn age_claim(app: &Arc<App>, seed: &str) {
    let mut data = fake_ref(app).lock().await;
    let held = data
        .tables
        .economy
        .practice_seeds
        .iter_mut()
        .find(|held| held.seed == seed)
        .expect("the seed is held");
    held.claimed_at = Some(now_ms() - GRACE_MS - 1);
}

#[tokio::test]
async fn r2422000_a_refused_claim_is_marked_refused_and_never_swept() {
    let logs = record_logs();
    let (app, token) = authed().await;
    let (seed, log) = conceded(&app, &token).await;
    assert_eq!(claim(&app, &token, &seed, "win", &log).await, refusal("result_mismatch"));
    let held = store!(app, |t| t.economy_practice_seed_get(A, &seed)).expect("the seed is held");
    assert_eq!(held.settled.map(|settled| settled.outcome), Some(PracticeOutcome::Refused));
    assert_eq!(held.claim, None);

    age_claim(&app, &seed).await;
    assert_eq!(sweep(&app).await, Swept::default());
    assert_unpaid(&app).await;
    assert_eq!(
        logs.named("practice.claim.verified").len(),
        1,
        "the claim's own check ran, and no sweep checked it again"
    );
}

#[tokio::test]
async fn r2422000_a_claim_a_crash_left_unsettled_is_paid_once_by_the_sweep() {
    let (app, token) = authed().await;
    let (seed, log) = conceded(&app, &token).await;
    // The burn committed and the server died before its settle ran.
    let kept = PracticeClaim { result: ClaimedResult::Loss, log: log.clone() };
    assert!(store!(app, |t| t.economy_practice_seed_claim(A, &seed, now_ms() - GRACE_MS - 1, &kept)));

    assert_eq!(sweep(&app).await, Swept { paid: 1, refused: 0 });
    let xp = game_xp(GameMode::Practice, human_actions(&log), false);
    assert_paid(&app, &seed, JLORE_PRACTICE_LOSS, xp).await;
    assert_eq!(store!(app, |t| t.last_boards_get(A, LastBoardKind::Practice)), None);
    assert_eq!(sweep(&app).await, Swept::default());
    assert_paid(&app, &seed, JLORE_PRACTICE_LOSS, xp).await;
}

#[tokio::test]
async fn r2422000_the_sweep_pays_nothing_while_the_economy_is_off() {
    let (app, _) = authed_with(economy_app(false).await).await;
    let seed = "practice-off-swept";
    let setup = setup(Difficulty::Easy, Vec::new());
    insert(&app, seed, &setup, now_ms()).await;
    let (log, _, _) = play(seed, &setup, Human::Concede);
    let kept = PracticeClaim { result: ClaimedResult::Loss, log };
    assert!(store!(app, |t| t.economy_practice_seed_claim(A, seed, now_ms() - GRACE_MS - 1, &kept)));

    assert_eq!(sweep(&app).await, Swept::default());
    assert_unpaid(&app).await;
    let held = store!(app, |t| t.economy_practice_seed_get(A, seed)).expect("the seed is held");
    assert_eq!((held.claim, held.settled), (Some(kept), None), "the claim waits for the economy");
}

#[tokio::test]
async fn r2422000_a_shutdown_waits_for_the_pay_of_a_claim_whose_caller_has_gone() {
    let (app, token) = authed().await;
    let (seed, log) = conceded(&app, &token).await;
    let xp = game_xp(GameMode::Practice, human_actions(&log), false);
    let held = every_verify_permit(&app).await;
    let waiting = {
        let (app, token, seed) = (app.clone(), token.clone(), seed.clone());
        tokio::spawn(async move { claim(&app, &token, &seed, "loss", &log).await })
    };
    while store!(app, |t| t.economy_practice_seed_get(A, &seed))
        .expect("the seed is held")
        .claimed_at
        .is_none()
    {
        tokio::task::yield_now().await;
    }
    // The page gives up while the claim waits, as a closed connection drops its request.
    waiting.abort();
    assert!(waiting.await.is_err(), "the request was dropped");

    // A deploy stops the server while the claim still waits for its check.
    let drain = Duration::from_secs(u64::try_from(SHUTDOWN_DRAIN_SECONDS).expect("a drain"));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("a free port");
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(serve_until(
        Arc::clone(&app),
        listener,
        async move {
            let _ = stopped.await;
        },
        drain,
    ));
    stop.send(()).expect("the server waits for its stop");
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(!server.is_finished(), "the drain waits for the claim, so the store stays open under its pay");
    assert_unpaid(&app).await;

    drop(held);
    tokio::time::timeout(drain, server)
        .await
        .expect("serve_until ends inside the drain")
        .expect("serve_until's task ends")
        .expect("serve_until answers Ok");
    assert_paid(&app, &seed, JLORE_PRACTICE_LOSS, xp).await;
}

// A claim sent again (R9566000).

/// A seed of A's settled before migration 0135, which kept no answer.
async fn settled_without_an_answer(app: &Arc<App>, seed: &str) {
    insert(app, seed, &setup(Difficulty::Easy, Vec::new()), now_ms()).await;
    let kept = PracticeClaim { result: ClaimedResult::Loss, log: Vec::new() };
    assert!(store!(app, |t| t.economy_practice_seed_claim(A, seed, now_ms(), &kept)));
    assert!(store!(app, |t| t.economy_practice_seed_settle(A, seed, PracticeOutcome::Paid, now_ms())));
}

#[tokio::test]
async fn r9566000_a_resend_after_a_paid_claim_answers_the_same_pay_and_pays_once() {
    let logs = record_logs();
    let (app, token) = authed().await;
    let (seed, setup, log, _) = honest_win();
    insert(&app, seed, setup, now_ms()).await;
    store!(app, |t| t.economy_quests_set_next_due(A, Some(now_ms() + 10 * quest_interval_ms())));
    let win = pool()
        .iter()
        .find(|quest| quest.goal == QuestGoal::WinGames && quest.target == 1)
        .expect("the pool has a one-win quest");
    assert!(store!(app, |t| t.economy_quests_change(&QuestGrant {
        profile_id: A.to_owned(),
        quest_id: win.id.clone(),
        change: QuestChange::Arrived,
        progress: 0,
        reason: EconomyReason::Dev,
        reference: None,
        dev: true,
        at: now_ms(),
    })));

    let first = claim(&app, &token, seed, "win", log).await;
    assert_eq!(first["paid"], json!(true), "{first}");
    assert_eq!(first["quests"].as_array().map(Vec::len), Some(1), "{first}");
    assert!(first["tracks"][0]["levels"].as_array().is_some_and(|levels| !levels.is_empty()), "{first}");
    let after = json!(ledger(&app).await);

    for _ in 0..2 {
        assert_eq!(claim(&app, &token, seed, "win", log).await, first);
    }
    // The seed names the claim: a body that says otherwise changes nothing.
    assert_eq!(claim(&app, &token, seed, "loss", &[]).await, first);
    assert_eq!(json!(ledger(&app).await), after, "one pay");
    assert_eq!(claim_counts(&app).await, counted(&[("paid", 1)]));
    assert_eq!(logs.named("practice.claim.verified").len(), 1, "one check");
}

#[tokio::test]
async fn r9566000_a_resend_waits_for_the_settle_still_running() {
    let logs = record_logs();
    let (app, token) = authed().await;
    let (seed, log) = conceded(&app, &token).await;
    let xp = game_xp(GameMode::Practice, human_actions(&log), false);
    let held = every_verify_permit(&app).await;
    let send = || {
        let (app, token, seed, log) = (app.clone(), token.clone(), seed.clone(), log.clone());
        tokio::spawn(async move { claim(&app, &token, &seed, "loss", &log).await })
    };
    let first = send();
    while *app.practice_settles.borrow() < 1 {
        tokio::task::yield_now().await;
    }
    first.abort();
    let again = [send(), send()];
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(again.iter().all(|resend| !resend.is_finished()), "the resends wait for the settle");
    assert_eq!(*app.practice_settles.borrow(), 1, "and start none");
    assert_unpaid(&app).await;

    drop(held);
    for resend in again {
        let answer = tokio::time::timeout(Duration::from_secs(20), resend).await;
        let answer = answer.expect("the settle's end wakes the resend").expect("the resend answers");
        assert_eq!(answer, first_paid(JLORE_PRACTICE_LOSS, xp, false));
    }
    assert_paid(&app, &seed, JLORE_PRACTICE_LOSS, xp).await;
    assert_eq!(logs.named("practice.claim.verified").len(), 1, "the claim is checked once");
}

#[tokio::test]
async fn r9566000_a_resend_after_every_pay_try_failed_pays_once_and_answers_it() {
    let (app, token) = authed().await;
    let (seed, log) = conceded(&app, &token).await;
    let _ = fail_board_writes(&app, usize::MAX).await;
    let body = json!({ "seed": seed, "result": "loss", "log": log });
    api_expect(500, &app, "POST", "/api/practice/claims", &token, body).await;
    fake_ref(&app).lock().await.on_call = None;
    assert_unpaid(&app).await;

    let xp = game_xp(GameMode::Practice, human_actions(&log), false);
    let paid = first_paid(JLORE_PRACTICE_LOSS, xp, false);
    assert_eq!(claim(&app, &token, &seed, "win", &[]).await, paid);
    assert_eq!(claim(&app, &token, &seed, "loss", &log).await, paid);
    assert_paid(&app, &seed, JLORE_PRACTICE_LOSS, xp).await;
    assert_eq!(store!(app, |t| t.last_boards_get(A, LastBoardKind::Practice)), None, "as the sweep pays");
    age_claim(&app, &seed).await;
    assert_eq!(sweep(&app).await, Swept::default());
    assert_eq!(claim_counts(&app).await, counted(&[("paid", 1)]));
}

#[tokio::test]
async fn r9566000_a_claim_another_settle_paid_first_answers_what_it_paid() {
    let (app, token) = authed().await;
    let (seed, log) = conceded(&app, &token).await;
    let (rival, theirs) = (seed.clone(), json!({ "paid": true, "jlore": 7 }));
    let answer = theirs.clone();
    // Another server's settle of the claim commits while this one checks it.
    fake_ref(&app).lock().await.before_call = Some(Arc::new(move |called: &str, tables: &mut FakeTables| {
        if called == "economy.practiceSeeds.settle"
            && let Some(held) = tables.economy.practice_seeds.iter_mut().find(|held| held.seed == rival)
        {
            let (outcome, answer) = (PracticeOutcome::Paid, Some(answer.clone()));
            held.settled = Some(PracticeSettled { outcome, at: now_ms(), answer });
            held.claim = None;
        }
        CallOutcome::Proceed
    }));
    assert_eq!(claim(&app, &token, &seed, "loss", &log).await, theirs);
    fake_ref(&app).lock().await.before_call = None;
    assert_unpaid(&app).await;
    assert_eq!(claim_counts(&app).await, BTreeMap::new());
}

#[tokio::test]
async fn r9566000_a_resend_after_a_refusal_answers_its_reason_and_counts_nothing() {
    let (app, token) = authed().await;
    let (seed, log) = conceded(&app, &token).await;
    assert_eq!(claim(&app, &token, &seed, "win", &log).await, refusal("result_mismatch"));
    assert_eq!(claim(&app, &token, &seed, "win", &log).await, refusal("result_mismatch"));
    assert_unpaid(&app).await;
    assert_eq!(claim_counts(&app).await, counted(&[("result_mismatch", 1)]));
}

#[tokio::test]
async fn r9566000_a_seed_settled_without_an_answer_is_already_claimed() {
    let (app, token) = authed().await;
    settled_without_an_answer(&app, "practice-older").await;
    assert_eq!(claim(&app, &token, "practice-older", "loss", &[]).await, refusal("already_claimed"));
    // A claim from before migration 0071 was never kept, so nothing can settle it.
    insert(&app, "practice-oldest", &setup(Difficulty::Easy, Vec::new()), now_ms()).await;
    for held in &mut fake_ref(&app).lock().await.tables.economy.practice_seeds {
        if held.seed == "practice-oldest" {
            held.claimed_at = Some(now_ms());
        }
    }
    assert_eq!(claim(&app, &token, "practice-oldest", "loss", &[]).await, refusal("already_claimed"));
    assert_unpaid(&app).await;
}

// Each claim counted by how it ended.

/// A's practice claim counts by outcome, summed over days, so a test holds across UTC midnight.
async fn claim_counts(app: &Arc<App>) -> BTreeMap<String, i64> {
    let mut counts = BTreeMap::new();
    for row in store!(app, |t| t.economy_practice_claim_counts()) {
        *counts.entry(row.outcome).or_insert(0) += row.count;
    }
    counts
}

fn counted(counts: &[(&str, i64)]) -> BTreeMap<String, i64> {
    counts.iter().map(|(outcome, count)| ((*outcome).to_string(), *count)).collect()
}

fn refused_lines(logs: &RecordingLogger) -> Vec<Value> {
    logs.named("practice.claim.refused").into_iter().map(|entry| entry.data["data"].clone()).collect()
}

#[test]
fn claim_buckets_are_paid_and_each_refusal_by_its_answer() {
    let names: Vec<&str> = ClaimBucket::ALL.iter().map(|bucket| bucket.name()).collect();
    assert_eq!(
        names,
        vec![
            "paid",
            "economy_off",
            "unknown_seed",
            "already_claimed",
            "expired",
            "does_not_fold",
            "not_finished",
            "voided",
            "result_mismatch",
        ]
    );
    // A refusal's bucket is named as the answer names it. `voided` (a Glitch's void) has no game here; the
    // store's walk covers it.
    for bucket in ClaimBucket::ALL {
        if let ClaimBucket::Refused(reason) = bucket {
            assert_eq!(json!(bucket.name()), json!(reason));
        }
    }
}

#[tokio::test]
async fn every_claim_outcome_counts_once_in_its_bucket() {
    let logs = record_logs();
    let (off, token) = authed_with(economy_app(false).await).await;
    assert_eq!(claim(&off, &token, "practice-count-off", "loss", &[]).await, refusal("economy_off"));
    assert_eq!(claim_counts(&off).await, counted(&[("economy_off", 1)]));

    let (app, token) = authed().await;
    let setup = setup(Difficulty::Easy, Vec::new());
    assert_eq!(claim(&app, &token, "practice-never-issued", "loss", &[]).await, refusal("unknown_seed"));
    insert(&app, "practice-count-expired", &setup, now_ms() - TTL_MS - 1).await;
    assert_eq!(claim(&app, &token, "practice-count-expired", "loss", &[]).await, refusal("expired"));
    insert(&app, "practice-count-forged", &setup, now_ms()).await;
    let forged = [Action::new(ActionBody::Concede, PlayerId::P2, "h1")];
    assert_eq!(claim(&app, &token, "practice-count-forged", "loss", &forged).await, refusal("does_not_fold"));
    insert(&app, "practice-count-unfinished", &setup, now_ms()).await;
    assert_eq!(claim(&app, &token, "practice-count-unfinished", "loss", &[]).await, refusal("not_finished"));
    let (mismatched, log) = conceded(&app, &token).await;
    assert_eq!(claim(&app, &token, &mismatched, "win", &log).await, refusal("result_mismatch"));
    // R9566000: sent again, it is answered and neither counted nor logged again.
    assert_eq!(claim(&app, &token, &mismatched, "win", &log).await, refusal("result_mismatch"));
    settled_without_an_answer(&app, "practice-count-older").await;
    assert_eq!(claim(&app, &token, "practice-count-older", "loss", &[]).await, refusal("already_claimed"));
    let (paid, log) = conceded(&app, &token).await;
    let xp = game_xp(GameMode::Practice, human_actions(&log), false);
    assert_eq!(claim(&app, &token, &paid, "loss", &log).await, first_paid(JLORE_PRACTICE_LOSS, xp, false));

    assert_eq!(
        claim_counts(&app).await,
        counted(&[
            ("already_claimed", 1),
            ("does_not_fold", 1),
            ("expired", 1),
            ("not_finished", 1),
            ("paid", 1),
            ("result_mismatch", 1),
            ("unknown_seed", 1),
        ])
    );
    // One line per refusal, its seed and reason and nothing of the account.
    assert_eq!(
        refused_lines(&logs),
        vec![
            json!({ "seed": "practice-count-off", "reason": "economy_off" }),
            json!({ "seed": "practice-never-issued", "reason": "unknown_seed" }),
            json!({ "seed": "practice-count-expired", "reason": "expired" }),
            json!({ "seed": "practice-count-forged", "reason": "does_not_fold" }),
            json!({ "seed": "practice-count-unfinished", "reason": "not_finished" }),
            json!({ "seed": mismatched, "reason": "result_mismatch" }),
            json!({ "seed": "practice-count-older", "reason": "already_claimed" }),
        ]
    );
}

/// A refusal before the burn counts best effort: a failing count is logged.
#[tokio::test]
async fn a_refusal_whose_count_fails_answers_as_before() {
    let logs = record_logs();
    let (app, token) = authed().await;
    fake_ref(&app).lock().await.on_call = Some(Arc::new(|method: &str| -> Result<(), StoreError> {
        if method == "economy.practiceClaimCounts.count" {
            return Err(StoreError::Other("the store is away".to_string()));
        }
        Ok(())
    }));
    assert_eq!(claim(&app, &token, "practice-never-issued", "loss", &[]).await, refusal("unknown_seed"));
    fake_ref(&app).lock().await.on_call = None;
    assert_eq!(claim_counts(&app).await, BTreeMap::new());
    assert_eq!(logs.named("practice.claim.countFailed").len(), 1);
    assert_eq!(
        refused_lines(&logs),
        vec![json!({ "seed": "practice-never-issued", "reason": "unknown_seed" })]
    );
}

/// [[R2422000]]: a pay finding the seed marked by another settle answers `already_claimed` and counts
/// nothing; the rival's mark is made without its count.
#[tokio::test]
async fn a_claim_another_settle_marked_first_counts_nothing_more() {
    let logs = record_logs();
    let (app, token) = authed().await;
    let (seed, log) = conceded(&app, &token).await;
    let rival = seed.clone();
    fake_ref(&app).lock().await.before_call = Some(Arc::new(move |called: &str, tables: &mut FakeTables| {
        if called == "economy.practiceSeeds.settle"
            && let Some(held) = tables.economy.practice_seeds.iter_mut().find(|held| held.seed == rival)
        {
            held.settled =
                Some(PracticeSettled { outcome: PracticeOutcome::Paid, at: now_ms(), answer: None });
            held.claim = None;
        }
        CallOutcome::Proceed
    }));
    assert_eq!(claim(&app, &token, &seed, "loss", &log).await, refusal("already_claimed"));
    fake_ref(&app).lock().await.before_call = None;

    assert_unpaid(&app).await;
    assert_eq!(claim_counts(&app).await, BTreeMap::new());
    assert_eq!(refused_lines(&logs), vec![json!({ "seed": seed, "reason": "already_claimed" })]);
}

#[tokio::test]
async fn the_sweep_counts_each_claim_it_settles_once() {
    let (app, token) = authed().await;
    let (seed, log) = conceded(&app, &token).await;
    let unfinished = "practice-count-swept-unfinished";
    insert(&app, unfinished, &setup(Difficulty::Easy, Vec::new()), now_ms()).await;
    // Both burns committed and the server died before their settles ran.
    let claimed_at = now_ms() - GRACE_MS - 1;
    for (seed, log) in [(seed.as_str(), log), (unfinished, Vec::new())] {
        let kept = PracticeClaim { result: ClaimedResult::Loss, log };
        assert!(store!(app, |t| t.economy_practice_seed_claim(A, seed, claimed_at, &kept)));
    }

    assert_eq!(sweep(&app).await, Swept { paid: 1, refused: 1 });
    let counts = counted(&[("not_finished", 1), ("paid", 1)]);
    assert_eq!(claim_counts(&app).await, counts);
    assert_eq!(sweep(&app).await, Swept::default());
    assert_eq!(claim_counts(&app).await, counts);
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Fixture {
    seed: String,
    difficulty: Difficulty,
    human_seat: PlayerId,
    deck: PracticeDeck,
    result: ClaimedResult,
    log: Vec<Action>,
}

#[tokio::test]
async fn r1303002_r2560000_the_game_the_worker_played_folds_and_pays() {
    // A recorded game, dealt from the pools as they are (`practice-claim.json`), so it folds only unrotated;
    // `claim.test.ts` re-records it when a pool grows. The hold reaches the claim's blocking jobs.
    let _unshifted = jackioh_engine::testkit::hold_pool_shift(0);
    let fixture: Fixture = serde_json::from_str(include_str!("../fixtures/practice-claim.json"))
        .expect("the fixture is a practice claim");
    let setup = PracticeSetup {
        difficulty: fixture.difficulty,
        human_seat: fixture.human_seat,
        deck: fixture.deck,
        last_board: Vec::new(),
        catalog_version: catalog_version().to_string(),
    };
    let rerecord = "the worker's game no longer folds here: after a card or engine change, record \
                    it again with `JACKIOH_RECORD_PRACTICE_CLAIM=1 pnpm --dir apps/web exec vitest run \
                    src/practice/claim.test.ts`";

    let started = Instant::now();
    let verified = practice::verify(pinned(), &fixture.seed, &setup, fixture.result, &fixture.log);
    let ms = started.elapsed().as_millis();
    let verified = verified.unwrap_or_else(|reason| panic!("{reason:?}: {rerecord}"));
    eprintln!(
        "practice claim verified in {ms} ms: {} logged actions, {} of them the AI's",
        fixture.log.len(),
        verified.ai_moves
    );

    let (app, token) = authed().await;
    insert(&app, &fixture.seed, &setup, now_ms()).await;
    let won = fixture.result.won();
    let xp = game_xp(GameMode::Practice, human_actions(&fixture.log), won == Some(true));
    let jlore = jackioh_server::economy::rewards::game_jlore(GameMode::Practice, won);
    assert_eq!(
        claim(&app, &token, &fixture.seed, result_name(fixture.result), &fixture.log).await,
        first_paid(jlore, xp, false),
        "{rerecord}"
    );
    assert_paid(&app, &fixture.seed, jlore, xp).await;
}
