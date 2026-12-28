//! §17.11: Rush battles (`src/puzzles/battles.rs`, migration 0127; issue #8359), on a paused clock: the shared
//! puzzles, the start and the settling (R8359001), a friend's challenge (R8359002), the rated queue and its
//! simulated opponent (R8359003), and the battle rating (R8359004).

use std::sync::Arc;

use jackioh_run::puzzle::Tier;
use jackioh_server::app::{App, now_ms};
use jackioh_server::bots::pool::bot_name_filter;
use jackioh_server::config::{
    CHALLENGE_TTL_MS, CHALLENGES_PER_HOUR, PRESENCE_TTL_MS, PUZZLE_VERIFY_CONCURRENCY,
    RUSH_BATTLE_COUNTDOWN_MS, RUSH_BATTLE_MAX_GAP, RUSH_BATTLE_POLL_MS, RUSH_BATTLE_STALE_MS,
    RUSH_BATTLE_START_GAP, RUSH_BATTLE_WAIT_MS, RUSH_DURATION_MS, RUSH_GRACE_MS, RUSH_STARTS_PER_HOUR,
    RUSH_STRIKES, RUSH_SWEEP_AFTER_MS,
};
use jackioh_server::puzzles::PuzzleProfile;
use jackioh_server::puzzles::battles::{
    Battle, Ghost, Rival, Tally, Winner, battle_gap, ghost_username, winner_of,
};
use jackioh_server::puzzles::rush::{RushKind, RushRun, sweep};
use jackioh_shared::puzzle::ghost::{GhostAnswer, ghost_glicko, ghost_name, rate_battle};
use serde_json::{Value, json};

use crate::support::common::{
    api, api_expect, battlegrounds_game, battlegrounds_place, block, bot_call, code_is, mint_bot,
    start_live_match,
};
use crate::support::deps::{call, empty_test_app};
use crate::support::puzzles::{line_of, seed, seed_puzzle, solved_puzzle};
use crate::support::store::{Account, account, advance, befriend, fake_lock, q};

const BATTLES: &str = "/api/puzzles/battles";
const CHALLENGES: &str = "/api/puzzles/battles/challenges";
const QUEUE: &str = "/api/puzzles/battles/queue";
const THINKING_MS: i64 = 5_000;

/// A paused clock, two friends and `count` Easy puzzles climbing as a Mixed Rush aims.
async fn arena(count: usize) -> (Arc<App>, Account, Account) {
    tokio::time::pause();
    let app = empty_test_app().await;
    let (ada, bea) = (account(&app, 1, "Ada").await, account(&app, 2, "Bea").await);
    befriend(&app, &ada, &bea).await;
    for k in 0..count {
        seed(&app, &format!("puzzle-{k:02}"), Tier::Easy, f64::from(RushKind::Mixed.aim(k))).await;
    }
    for who in [&ada, &bea] {
        beat(&app, who).await;
    }
    (app, ada, bea)
}

async fn beat(app: &Arc<App>, who: &Account) {
    api_expect(204, app, "POST", "/api/presence", &who.token, Value::Null).await;
}

async fn post(app: &Arc<App>, who: &Account, path: &str, body: Value) -> (u16, Value) {
    api(app, "POST", path, &who.token, body).await
}

async fn challenge(app: &Arc<App>, from: &Account, to: &Account) -> (u16, Value) {
    post(app, from, CHALLENGES, json!({ "friendId": to.id })).await
}

async fn challenged(app: &Arc<App>, from: &Account, to: &Account) -> String {
    let (status, body) = challenge(app, from, to).await;
    assert_eq!(status, 201, "{body}");
    body["challengeId"].as_str().expect("a challenge id").to_string()
}

async fn accept(app: &Arc<App>, who: &Account, challenge: &str) -> (u16, Value) {
    post(app, who, &format!("{CHALLENGES}/{challenge}/accept"), Value::Null).await
}

fn battle_id(body: &Value) -> String {
    body["battleId"].as_str().unwrap_or_else(|| panic!("no battle in {body}")).to_string()
}

/// `a`'s challenge accepted by `b`: the battle, `a` its side a.
async fn friends_battle(app: &Arc<App>, a: &Account, b: &Account) -> String {
    let id = challenged(app, a, b).await;
    let (status, body) = accept(app, b, &id).await;
    assert_eq!(status, 200, "{body}");
    battle_id(&body)
}

async fn queue(app: &Arc<App>, who: &Account) -> Value {
    let (status, body) = post(app, who, QUEUE, Value::Null).await;
    assert_eq!(status, 200, "{body}");
    body
}

/// Two in the queue: the rated battle, `a` its side a.
async fn rated_battle(app: &Arc<App>, a: &Account, b: &Account) -> String {
    assert_eq!(queue(app, a).await["state"], "waiting");
    battle_id(&queue(app, b).await)
}

/// `who` asks the queue every poll until it has waited for a ghost.
async fn ghost_battle(app: &Arc<App>, who: &Account) -> String {
    let start = now_ms();
    loop {
        let answer = queue(app, who).await;
        if answer["state"] == "matched" {
            assert!(now_ms() - start >= RUSH_BATTLE_WAIT_MS, "a ghost came after {} ms", now_ms() - start);
            return battle_id(&answer);
        }
        assert!(now_ms() - start < RUSH_BATTLE_WAIT_MS, "no ghost after the wait");
        advance(RUSH_BATTLE_POLL_MS).await;
    }
}

async fn read(app: &Arc<App>, who: &Account, battle: &str) -> Value {
    api_expect(200, app, "GET", &format!("{BATTLES}/{battle}"), &who.token, Value::Null).await
}

async fn run(app: &Arc<App>, who: &Account, battle: &str) -> Value {
    let run = read(app, who, battle).await["you"]["runId"].as_str().expect("a run").to_string();
    api_expect(200, app, "GET", &format!("/api/puzzles/rush/{run}"), &who.token, Value::Null).await
}

fn puzzle_of(state: &Value) -> String {
    state["puzzle"]["id"].as_str().unwrap_or_else(|| panic!("no puzzle in {state}")).to_string()
}

async fn submit(app: &Arc<App>, who: &Account, state: &Value, solve: bool) -> (u16, Value) {
    let log = if solve {
        line_of(&q!(app, puzzles_get(&puzzle_of(state))).expect("stored").puzzle)
    } else {
        Vec::new()
    };
    let path = format!("/api/puzzles/rush/{}/submit", state["id"].as_str().expect("a run id"));
    post(app, who, &path, json!({ "k": state["k"], "log": log })).await
}

/// `who` answers its next puzzle after long enough thought.
async fn answer(app: &Arc<App>, who: &Account, battle: &str, solve: bool) -> Value {
    let state = run(app, who, battle).await;
    advance(THINKING_MS).await;
    let (status, body) = submit(app, who, &state, solve).await;
    assert_eq!(status, 200, "{body}");
    body
}

async fn strike_out(app: &Arc<App>, who: &Account, battle: &str) {
    for _ in 0..RUSH_STRIKES {
        answer(app, who, battle, false).await;
    }
}

async fn stored(app: &App, id: &str) -> Battle {
    q!(app, battles_get(id, false)).expect("the battle is stored")
}

async fn runs(app: &App, id: &str) -> Vec<RushRun> {
    q!(app, battles_runs(id, false))
}

async fn profile(app: &App, who: &Account) -> PuzzleProfile {
    q!(app, puzzle_profiles_get(&who.id)).expect("the player's row")
}

async fn move_to(at: i64) {
    advance(at - now_ms()).await;
}

async fn begin(app: &App, id: &str) {
    move_to(stored(app, id).await.starts_at).await;
}

/// Moves to when the battle may settle whatever its sides did.
async fn time_up(app: &App, id: &str) {
    move_to(stored(app, id).await.deadline + RUSH_GRACE_MS + 1).await;
}

async fn set_rating(app: &App, who: &Account, rating: f64) {
    let mut row = q!(app, puzzle_profiles_lock(&PuzzleProfile::start(&who.id, 1)));
    row.battle.rating = rating;
    q!(app, puzzle_profiles_put(&row));
}

async fn social(app: &Arc<App>, who: &Account) -> Value {
    api_expect(200, app, "GET", "/api/social", &who.token, Value::Null).await["rush"].clone()
}

fn len(list: &Value) -> usize {
    list.as_array().map_or(0, Vec::len)
}

// R8359001

#[tokio::test]
async fn r8359001_both_runs_are_dealt_the_same_puzzles_whatever_each_attempted() {
    let (app, ada, bea) = arena(12).await;
    // Alone, each would be dealt around its own attempts; a solution Bea saw is in neither list.
    for (who, puzzle) in [(&ada, "puzzle-00"), (&bea, "puzzle-01"), (&bea, "puzzle-02")] {
        let body = json!({ "puzzleId": puzzle, "mode": "infinite", "log": [], "clientMs": 60_000 });
        assert_eq!(post(&app, who, "/api/puzzles/attempts", body).await.0, 200);
    }
    let seen = "/api/puzzles/puzzle-02/solution";
    api_expect(200, &app, "GET", seen, &bea.token, Value::Null).await;
    let id = friends_battle(&app, &ada, &bea).await;
    let battle = stored(&app, &id).await;
    assert_eq!(battle.puzzles.len(), 11);
    assert!(!battle.puzzles.contains(&"puzzle-02".to_string()));
    begin(&app, &id).await;
    for solve in [true, false, true, true] {
        assert_eq!(puzzle_of(&run(&app, &ada, &id).await), puzzle_of(&run(&app, &bea, &id).await));
        answer(&app, &ada, &id, solve).await;
        answer(&app, &bea, &id, true).await;
    }
    for run in runs(&app, &id).await {
        assert_eq!(run.puzzles, battle.puzzles[..5]);
        assert_eq!((run.started_at, run.deadline), (battle.starts_at, battle.starts_at + RUSH_DURATION_MS));
    }
}

async fn miss(app: &Arc<App>, who: &Account, puzzle: &str) {
    let body = json!({ "puzzleId": puzzle, "mode": "infinite", "log": [], "clientMs": 60_000 });
    assert_eq!(post(app, who, "/api/puzzles/attempts", body).await.0, 200);
}

async fn solution(app: &Arc<App>, who: &Account, puzzle: &str) -> (u16, Value) {
    api(app, "GET", &format!("/api/puzzles/{puzzle}/solution"), &who.token, Value::Null).await
}

#[tokio::test]
async fn r8359001_no_solution_is_shown_during_a_battle() {
    let (app, ada, bea) = arena(4).await;
    // One outside the battle's list too: its solution was seen, so the draw leaves it out.
    let all = ["puzzle-00", "puzzle-01", "puzzle-02", "puzzle-03"];
    for puzzle in all {
        miss(&app, &ada, puzzle).await;
    }
    assert_eq!(solution(&app, &ada, "puzzle-03").await.0, 200);
    let id = rated_battle(&app, &ada, &bea).await;
    assert_eq!(stored(&app, &id).await.puzzles.len(), 3);
    let refused = async || {
        let mut answers = Vec::new();
        for puzzle in all {
            let (status, body) = solution(&app, &ada, puzzle).await;
            assert_eq!(status, 409, "{puzzle}: {body}");
            answers.push(body.to_string());
        }
        // The refusal tells nothing of the list.
        answers.dedup();
        assert_eq!(answers.len(), 1, "{answers:?}");
        for puzzle in &all[..3] {
            assert!(!q!(app, puzzle_attempts_prior(&ada.id, puzzle)).solution_seen);
        }
    };
    refused().await;
    begin(&app, &id).await;
    answer(&app, &ada, &id, true).await;
    refused().await;
    move_to(stored(&app, &id).await.deadline + RUSH_GRACE_MS).await;
    refused().await;
    // Her time is up, so nothing she reads can score, settled or not.
    advance(1).await;
    assert_eq!(solution(&app, &ada, "puzzle-00").await.0, 200);
}

#[tokio::test]
async fn r8359001_a_solution_read_as_the_battle_is_made_is_refused_or_left_out() {
    // The store's lock is always wanted, so each transaction waits its turn, and the read starts a turn later
    // each time, from well before the battle's to well after: it falls between any two of the battle's.
    const BATTLE_WAITS: usize = 8;
    const READ_WAITS: usize = 32;
    async fn turns(count: usize) {
        for _ in 0..count {
            tokio::task::yield_now().await;
        }
    }
    let (mut shown, mut refused) = (0, 0);
    for steps in 0..READ_WAITS {
        let (app, ada, bea) = arena(4).await;
        miss(&app, &ada, "puzzle-00").await;
        assert_eq!(queue(&app, &ada).await["state"], "waiting");
        let late = async {
            turns(steps).await;
            solution(&app, &ada, "puzzle-00").await.0
        };
        let making = async {
            turns(BATTLE_WAITS).await;
            queue(&app, &bea).await
        };
        let wanted = async {
            loop {
                let held = fake_lock(&app).await;
                tokio::task::yield_now().await;
                drop(held);
            }
        };
        let (made, status) = tokio::select! {
            // In this order, not a random one: every run takes the same turns.
            biased;
            both = async { tokio::join!(making, late) } => both,
            () = wanted => unreachable!("it never ends"),
        };
        let listed = stored(&app, &battle_id(&made)).await.puzzles.contains(&"puzzle-00".to_string());
        match status {
            200 => shown += 1,
            409 => refused += 1,
            other => panic!("a solution answered {other}"),
        }
        assert_eq!(listed, status == 409, "after {steps} steps: {status}");
        // `arena` pauses it again.
        tokio::time::resume();
    }
    assert!(shown > 0 && refused > 0, "{shown} shown, {refused} refused");
}

#[tokio::test]
async fn r8359001_nothing_is_dealt_before_the_start() {
    let (app, ada, bea) = arena(4).await;
    let made = now_ms();
    let id = friends_battle(&app, &ada, &bea).await;
    assert_eq!(stored(&app, &id).await.starts_at, made + RUSH_BATTLE_COUNTDOWN_MS);
    advance(RUSH_BATTLE_COUNTDOWN_MS - 1).await;
    let early = run(&app, &ada, &id).await;
    assert_eq!(early["puzzle"], Value::Null, "{early}");
    let path = format!("/api/puzzles/rush/{}/submit", early["id"].as_str().expect("an id"));
    assert_eq!(post(&app, &ada, &path, json!({ "k": 0, "log": [] })).await.0, 409);
    assert!(runs(&app, &id).await.iter().all(|run| run.puzzles.is_empty() && run.strikes == 0));
    advance(1).await;
    let state = run(&app, &ada, &id).await;
    assert_eq!(puzzle_of(&state), stored(&app, &id).await.puzzles[0]);
    let dealt = runs(&app, &id).await.into_iter().find(|run| run.profile_id == ada.id).expect("Ada's");
    assert_eq!(dealt.served_at, made + RUSH_BATTLE_COUNTDOWN_MS);
}

#[tokio::test]
async fn r8359001_a_retired_puzzle_is_skipped_for_both() {
    let (app, ada, bea) = arena(6).await;
    let id = friends_battle(&app, &ada, &bea).await;
    begin(&app, &id).await;
    let list = stored(&app, &id).await.puzzles;
    assert_eq!(puzzle_of(&run(&app, &ada, &id).await), list[0]);
    // Ada holds the first; the third is not dealt to either yet.
    q!(app, puzzles_retire(&list[0], now_ms(), "rules_changed"));
    q!(app, puzzles_retire(&list[2], now_ms(), "rules_changed"));
    for who in [&ada, &bea] {
        assert_eq!(puzzle_of(&run(&app, who, &id).await), list[1]);
        assert_eq!(puzzle_of(&answer(&app, who, &id, true).await), list[3]);
    }
    assert!(runs(&app, &id).await.iter().all(|run| (run.score, run.strikes) == (1, 0)));
    // The list runs out: no puzzle, and the battle goes on to its deadline.
    for _ in 3..6 {
        answer(&app, &ada, &id, true).await;
    }
    assert_eq!(run(&app, &ada, &id).await["puzzle"], Value::Null);
    assert_eq!(read(&app, &ada, &id).await["state"], "playing");
}

#[tokio::test]
async fn r8359001_a_puzzle_the_serve_check_refuses_is_skipped_for_both() {
    let (app, ada, bea) = arena(0).await;
    // Each in a rating bucket of its own, so the list is dealt in this order.
    seed(&app, "puzzle-first", Tier::Easy, 400.0).await;
    // Its stored solution no longer reaches the goal, so the serve check retires it when its turn comes.
    let mut tampered = solved_puzzle("puzzle-tampered", Tier::Easy);
    if let Some(solution) = tampered.solution.as_mut() {
        solution.log.clear();
    }
    seed_puzzle(&app, tampered, 510.0).await;
    seed(&app, "puzzle-good", Tier::Easy, 900.0).await;
    let id = friends_battle(&app, &ada, &bea).await;
    begin(&app, &id).await;
    assert_eq!(stored(&app, &id).await.puzzles, ["puzzle-first", "puzzle-tampered", "puzzle-good"]);
    for who in [&ada, &bea] {
        assert_eq!(puzzle_of(&run(&app, who, &id).await), "puzzle-first");
        assert_eq!(puzzle_of(&answer(&app, who, &id, true).await), "puzzle-good");
    }
    assert!(runs(&app, &id).await.iter().all(|run| (run.score, run.strikes) == (1, 0)));
    let retired = q!(app, puzzles_get("puzzle-tampered")).expect("stored");
    assert_eq!(retired.retired_reason.as_deref(), Some("rules_changed"));
}

#[test]
fn r8359001_most_solved_then_strikes_then_last_solve_then_a_draw() {
    let tally = |score, strikes, last_solve_at| Some(Tally { score, strikes, last_solve_at });
    for (a, b, winner) in [
        (tally(5, 2, Some(90)), tally(4, 0, Some(10)), Winner::A),
        (tally(4, 2, Some(10)), tally(4, 1, Some(90)), Winner::B),
        (tally(4, 1, Some(10)), tally(4, 1, Some(90)), Winner::A),
        (tally(4, 1, Some(50)), tally(4, 1, Some(50)), Winner::Draw),
        (tally(0, 0, None), tally(0, 3, None), Winner::A),
        (tally(0, 0, None), tally(0, 0, None), Winner::Draw),
        (tally(0, 3, None), None, Winner::A),
        (None, None, Winner::Draw),
    ] {
        assert_eq!(winner_of(a, b), winner, "{a:?} {b:?}");
        let swapped = match winner {
            Winner::A => Winner::B,
            Winner::B => Winner::A,
            Winner::Draw => Winner::Draw,
        };
        assert_eq!(winner_of(b, a), swapped, "{b:?} {a:?}");
    }
}

#[tokio::test]
async fn r8359001_a_battle_settles_when_both_have_ended_or_at_the_deadline() {
    let (app, ada, bea) = arena(8).await;
    let id = friends_battle(&app, &ada, &bea).await;
    begin(&app, &id).await;
    answer(&app, &ada, &id, true).await;
    answer(&app, &bea, &id, true).await;
    strike_out(&app, &ada, &id).await;
    let waiting = read(&app, &ada, &id).await;
    assert_eq!((&waiting["state"], &waiting["result"]), (&json!("playing"), &Value::Null));
    assert_eq!(
        (&waiting["you"]["finished"], &waiting["opponent"]["finished"]),
        (&json!(true), &json!(false))
    );
    // Bea's last strike settles it, no read needed: equal scores and strikes, Ada's solve the earlier.
    strike_out(&app, &bea, &id).await;
    assert_eq!(stored(&app, &id).await.winner, Some(Winner::A));
    let over = read(&app, &bea, &id).await;
    assert_eq!(
        (&over["state"], &over["result"], &over["rating"]),
        (&json!("over"), &json!("loss"), &Value::Null)
    );
    assert_eq!(over["opponent"], json!({ "name": "Ada#1", "score": 1, "strikes": 3, "finished": true }));
    assert_eq!(read(&app, &ada, &id).await["result"], "win");
    // R8358002: a battle's run counts as any Mixed Rush does.
    assert_eq!((profile(&app, &ada).await.rush_best.mixed, profile(&app, &ada).await.solved.easy), (1, 1));

    for who in [&ada, &bea] {
        beat(&app, who).await;
    }
    let id = friends_battle(&app, &bea, &ada).await;
    begin(&app, &id).await;
    answer(&app, &ada, &id, true).await;
    move_to(stored(&app, &id).await.deadline + RUSH_GRACE_MS).await;
    assert_eq!(read(&app, &ada, &id).await["state"], "playing");
    advance(1).await;
    assert_eq!(read(&app, &ada, &id).await["result"], "win");
    let ended = runs(&app, &id).await;
    assert!(ended.iter().all(|run| run.finished_at == Some(run.deadline)), "{ended:?}");
}

/// Drives `answer` until it is in and waits for a judge.
async fn wait_at_the_judge(answer: &mut std::pin::Pin<Box<impl Future<Output = (u16, Value)>>>) {
    for _ in 0..50 {
        assert!(tokio::time::timeout(std::time::Duration::ZERO, answer.as_mut()).await.is_err());
        tokio::task::yield_now().await;
    }
}

#[tokio::test]
async fn r8359001_an_answer_being_judged_is_not_cut_off_by_the_opponents_read() {
    let (app, ada, bea) = arena(4).await;
    let id = friends_battle(&app, &ada, &bea).await;
    begin(&app, &id).await;
    let state = run(&app, &ada, &id).await;
    move_to(stored(&app, &id).await.deadline).await;
    let judges = u32::try_from(PUZZLE_VERIFY_CONCURRENCY).expect("few");
    let busy = app.puzzles.verifications.acquire_many(judges).await.expect("the judges");
    let mut late = Box::pin(submit(&app, &ada, &state, true));
    wait_at_the_judge(&mut late).await;
    time_up(&app, &id).await;
    assert_eq!(read(&app, &bea, &id).await["state"], "playing");
    drop(busy);
    let (status, body) = late.await;
    assert_eq!((status, &body["score"]), (200, &json!(1)), "{body}");
    let over = read(&app, &bea, &id).await;
    assert_eq!((&over["result"], &over["opponent"]["score"]), (&json!("loss"), &json!(1)), "{over}");
}

// #8870, state 42 (RB6).
#[tokio::test]
async fn r8359001_an_answer_sent_under_another_spelling_of_its_run_is_not_cut_off() {
    let (app, ada, bea) = arena(4).await;
    let id = friends_battle(&app, &ada, &bea).await;
    begin(&app, &id).await;
    let mut state = run(&app, &ada, &id).await;
    state["id"] = json!(state["id"].as_str().expect("a run id").replace('-', ""));
    move_to(stored(&app, &id).await.deadline).await;
    let judges = u32::try_from(PUZZLE_VERIFY_CONCURRENCY).expect("few");
    let busy = app.puzzles.verifications.acquire_many(judges).await.expect("the judges");
    let mut late = Box::pin(submit(&app, &ada, &state, true));
    wait_at_the_judge(&mut late).await;
    time_up(&app, &id).await;
    assert_eq!(read(&app, &bea, &id).await["state"], "playing");
    drop(busy);
    let (status, body) = late.await;
    assert_eq!((status, &body["score"]), (200, &json!(1)), "{body}");
}

// #8870, state 42 (RB7): the answer lands, and the battle settles over it.
#[tokio::test]
async fn r8359001_the_players_own_read_does_not_cut_off_an_answer_being_judged() {
    let (app, ada, bea) = arena(4).await;
    let id = friends_battle(&app, &ada, &bea).await;
    begin(&app, &id).await;
    let state = run(&app, &ada, &id).await;
    move_to(stored(&app, &id).await.deadline).await;
    let judges = u32::try_from(PUZZLE_VERIFY_CONCURRENCY).expect("few");
    let busy = app.puzzles.verifications.acquire_many(judges).await.expect("the judges");
    let mut late = Box::pin(submit(&app, &ada, &state, true));
    wait_at_the_judge(&mut late).await;
    time_up(&app, &id).await;
    let own = format!("/api/puzzles/rush/{}", state["id"].as_str().expect("a run id"));
    let going = api_expect(200, &app, "GET", &own, &ada.token, Value::Null).await;
    assert_eq!(going["finishedAt"], Value::Null, "{going}");
    assert_eq!(read(&app, &bea, &id).await["state"], "playing");
    drop(busy);
    let (status, body) = late.await;
    assert_eq!((status, &body["score"]), (200, &json!(1)), "{body}");
    // With nothing at the judge, the same read ends the run at its deadline.
    let over = api_expect(200, &app, "GET", &own, &ada.token, Value::Null).await;
    assert_eq!((&over["finishedAt"], &over["score"]), (&over["deadline"], &json!(1)), "{over}");
    let battle = read(&app, &bea, &id).await;
    assert_eq!((&battle["result"], &battle["opponent"]["score"]), (&json!("loss"), &json!(1)), "{battle}");
}

// #8870, state 42 (RB8), unspecified: R8359001 has a read wait for an answer at the judge and the sweep not. A
// new battle ends the lapsed run it finds open, so the answer is refused.
#[tokio::test]
async fn a_new_battle_ends_the_lapsed_run_of_an_answer_still_with_the_judge() {
    let (app, ada, bea) = arena(4).await;
    let id = friends_battle(&app, &ada, &bea).await;
    begin(&app, &id).await;
    let state = run(&app, &ada, &id).await;
    move_to(stored(&app, &id).await.deadline).await;
    let judges = u32::try_from(PUZZLE_VERIFY_CONCURRENCY).expect("few");
    let busy = app.puzzles.verifications.acquire_many(judges).await.expect("the judges");
    let mut late = Box::pin(submit(&app, &ada, &state, true));
    wait_at_the_judge(&mut late).await;
    time_up(&app, &id).await;
    let next = rated_battle(&app, &bea, &ada).await;
    assert_ne!(next, id);
    drop(busy);
    let (status, body) = late.await;
    assert_eq!(status, 409, "{body}");
    assert_eq!(read(&app, &ada, &id).await["result"], "draw");
}

// #8870, state 41 (PR10): a solo Rush stays open beside a battle's run, and a new solo start ends it alone.
#[tokio::test]
async fn r8359001_a_solo_rush_stays_open_beside_a_battle() {
    let (app, ada, bea) = arena(4).await;
    let start = json!({ "rush": "easy" });
    let (status, solo) = post(&app, &ada, "/api/puzzles/rush", start.clone()).await;
    assert_eq!(status, 200, "{solo}");
    let id = friends_battle(&app, &ada, &bea).await;
    begin(&app, &id).await;
    let own = format!("/api/puzzles/rush/{}", solo["id"].as_str().expect("a run id"));
    let going = api_expect(200, &app, "GET", &own, &ada.token, Value::Null).await;
    assert_eq!(going["finishedAt"], Value::Null, "{going}");
    assert_eq!(post(&app, &ada, "/api/puzzles/rush", start).await.0, 200);
    let ended = api_expect(200, &app, "GET", &own, &ada.token, Value::Null).await;
    assert_ne!(ended["finishedAt"], Value::Null, "{ended}");
    assert!(runs(&app, &id).await.iter().all(|run| run.finished_at.is_none()), "the battle's runs go on");
}

#[tokio::test]
async fn r8359001_the_sweep_settles_an_abandoned_battle_once() {
    let (app, ada, bea) = arena(4).await;
    let id = rated_battle(&app, &ada, &bea).await;
    begin(&app, &id).await;
    answer(&app, &bea, &id, true).await;
    move_to(stored(&app, &id).await.deadline + RUSH_GRACE_MS + RUSH_SWEEP_AFTER_MS).await;
    sweep(&app).await.expect("a sweep");
    assert_eq!(stored(&app, &id).await.settled_at, None);
    advance(1).await;
    sweep(&app).await.expect("a sweep");
    let settled = stored(&app, &id).await;
    assert_eq!(settled.winner, Some(Winner::B));
    let after = profile(&app, &bea).await;
    advance(1_000).await;
    sweep(&app).await.expect("a sweep");
    read(&app, &ada, &id).await;
    assert_eq!((stored(&app, &id).await, profile(&app, &bea).await), (settled, after));
}

#[tokio::test]
async fn r8359001_a_deleted_opponent_leaves_the_battle_unrated() {
    let (app, ada, bea) = arena(4).await;
    let id = rated_battle(&app, &ada, &bea).await;
    begin(&app, &id).await;
    answer(&app, &ada, &id, true).await;
    assert!(q!(app, profiles_remove(&ada.id)));
    let going = read(&app, &bea, &id).await;
    assert_eq!((&going["state"], &going["opponent"]["name"]), (&json!("playing"), &Value::Null), "{going}");
    time_up(&app, &id).await;
    let over = read(&app, &bea, &id).await;
    assert_eq!((&over["result"], &over["rating"]), (&json!("win"), &Value::Null), "{over}");
    assert_eq!(profile(&app, &bea).await.battle_games, 0);
}

// R8359002

#[tokio::test]
async fn r8359002_a_challenge_is_accepted_declined_canceled_and_lapses() {
    let (app, ada, bea) = arena(4).await;
    let first = challenged(&app, &ada, &bea).await;
    let (hers, his) = (social(&app, &bea).await, social(&app, &ada).await);
    assert_eq!((len(&hers["incoming"]), len(&hers["outgoing"])), (1, 0), "{hers}");
    assert_eq!((len(&his["incoming"]), len(&his["outgoing"])), (0, 1), "{his}");
    let row = &hers["incoming"][0];
    assert_eq!(row["challengeId"], json!(first));
    assert_eq!(row["from"], json!({ "profileId": ada.id, "username": "Ada#1" }));
    assert_eq!(row["to"]["profileId"], json!(bea.id));
    assert!(row["expiresAt"].is_string());
    let (status, body) = challenge(&app, &ada, &bea).await;
    assert!(status == 409 && code_is(&body, "already_challenged"), "{body}");

    // Only its friend answers it, and only its challenger cancels it.
    let path = format!("{CHALLENGES}/{first}");
    assert_eq!(accept(&app, &ada, &first).await.0, 404);
    assert_eq!(post(&app, &ada, &format!("{path}/decline"), Value::Null).await.0, 404);
    assert_eq!(api(&app, "DELETE", &path, &bea.token, Value::Null).await.0, 404);
    assert_eq!(post(&app, &bea, &format!("{path}/decline"), Value::Null).await.0, 204);
    assert_eq!(accept(&app, &bea, &first).await.0, 404, "declined");

    let second = challenged(&app, &ada, &bea).await;
    assert_eq!(api(&app, "DELETE", &format!("{CHALLENGES}/{second}"), &ada.token, Value::Null).await.0, 204);
    assert_eq!(accept(&app, &bea, &second).await.0, 404, "canceled");

    let third = challenged(&app, &ada, &bea).await;
    advance(CHALLENGE_TTL_MS).await;
    for who in [&ada, &bea] {
        beat(&app, who).await;
    }
    assert_eq!(accept(&app, &bea, &third).await.0, 404, "lapsed");
    assert_eq!(len(&social(&app, &bea).await["incoming"]), 0);
    let fourth = challenged(&app, &ada, &bea).await;
    let back = challenged(&app, &bea, &ada).await;
    let (status, body) = accept(&app, &bea, &fourth).await;
    assert_eq!(status, 200, "{body}");
    let id = battle_id(&body);
    for who in [&ada, &bea] {
        let rush = social(&app, who).await;
        assert_eq!(rush, json!({ "incoming": [], "outgoing": [], "battle": id }));
        assert_eq!(read(&app, who, &id).await["kind"], "friend");
    }
    assert_eq!(accept(&app, &ada, &back).await.0, 404, "the battle answered both");
    app.puzzles.set_open(false);
    assert_eq!(social(&app, &ada).await, json!({ "incoming": [], "outgoing": [], "battle": null }));
}

#[tokio::test]
async fn r8359002_an_offline_a_busy_and_a_non_friend_are_refused() {
    let (app, ada, bea) = arena(4).await;
    let cy = account(&app, 3, "Cy").await;
    let dee = account(&app, 4, "Dee").await;
    assert_eq!(challenge(&app, &ada, &cy).await.0, 404);
    assert_eq!(challenge(&app, &ada, &ada).await.0, 404);
    let refused = |answer: (u16, Value), code: &str| {
        assert!(answer.0 == 409 && code_is(&answer.1, code), "{code}: {answer:?}");
    };
    befriend(&app, &ada, &dee).await;
    advance(PRESENCE_TTL_MS + 1).await;
    beat(&app, &bea).await;
    refused(challenge(&app, &ada, &dee).await, "offline");

    // In a battle: neither challenged nor able to accept.
    let waiting = challenged(&app, &ada, &bea).await;
    befriend(&app, &bea, &cy).await;
    beat(&app, &cy).await;
    let id = friends_battle(&app, &cy, &bea).await;
    refused(challenge(&app, &ada, &bea).await, "busy");
    refused(accept(&app, &bea, &waiting).await, "busy");
    assert_eq!(len(&social(&app, &ada).await["outgoing"]), 1, "a refused accept leaves it open");
    begin(&app, &id).await;
    strike_out(&app, &bea, &id).await;
    assert_eq!(accept(&app, &bea, &waiting).await.0, 200, "free once her own run is over");

    // The challenger is checked again as the friend accepts.
    beat(&app, &dee).await;
    beat(&app, &cy).await;
    befriend(&app, &cy, &dee).await;
    move_to(stored(&app, &id).await.deadline + RUSH_GRACE_MS + 1).await;
    beat(&app, &dee).await;
    beat(&app, &cy).await;
    let late = challenged(&app, &dee, &cy).await;
    advance(PRESENCE_TTL_MS + 1).await;
    beat(&app, &cy).await;
    refused(accept(&app, &cy, &late).await, "offline");
    beat(&app, &dee).await;
    let other = account(&app, 5, "Eve").await;
    start_live_match(&app, "m-rush", &dee, &other, false).await;
    refused(accept(&app, &cy, &late).await, "busy");
    refused(challenge(&app, &cy, &dee).await, "busy");
}

#[tokio::test]
async fn r9256005_a_rush_challenge_to_or_accepted_by_a_battlegrounds_player_is_409_busy() {
    let (app, ada, bea) = arena(4).await;
    let waiting = challenged(&app, &ada, &bea).await;
    let mut game = battlegrounds_game(&app, &[&bea]).await;
    let busy = |answer: (u16, Value), message: &str| {
        assert!(answer.0 == 409 && code_is(&answer.1, "busy"), "{answer:?}");
        assert_eq!(answer.1["error"]["message"], message, "{answer:?}");
    };

    busy(accept(&app, &bea, &waiting).await, "You're playing a game right now.");
    assert_eq!(len(&social(&app, &ada).await["outgoing"]), 1, "a refused accept leaves it open");
    let cy = account(&app, 3, "Cy").await;
    befriend(&app, &cy, &bea).await;
    busy(challenge(&app, &cy, &bea).await, "They're playing a game right now.");

    battlegrounds_place(&app, &mut game, &bea).await;
    assert_eq!(accept(&app, &bea, &waiting).await.0, 200);
}

#[tokio::test]
async fn r8359002_challenges_share_the_live_challenges_hourly_count() {
    let (app, ada, bea) = arena(1).await;
    for _ in 0..CHALLENGES_PER_HOUR {
        assert_ne!(challenge(&app, &ada, &bea).await.0, 429);
    }
    assert_eq!(challenge(&app, &ada, &bea).await.0, 429);
    let live = json!({ "friendId": bea.id, "mode": "random" });
    assert_eq!(post(&app, &ada, "/api/challenges", live).await.0, 429);
}

#[tokio::test]
async fn r8359002_unfriending_or_blocking_closes_it() {
    let (app, ada, bea) = arena(4).await;
    let first = challenged(&app, &ada, &bea).await;
    api_expect(204, &app, "DELETE", &format!("/api/friends/{}", bea.id), &ada.token, Value::Null).await;
    assert_eq!(accept(&app, &bea, &first).await.0, 404);
    assert_eq!(len(&social(&app, &bea).await["incoming"]), 0);
    befriend(&app, &ada, &bea).await;
    let second = challenged(&app, &ada, &bea).await;
    block(&app, &bea, &ada).await;
    assert_eq!(len(&social(&app, &ada).await["outgoing"]), 0);
    assert_eq!(accept(&app, &bea, &second).await.0, 404);
}

// R8359003

#[tokio::test]
async fn r8359003_two_waiting_players_pair_and_the_gap_widens() {
    assert_eq!(battle_gap(0), RUSH_BATTLE_START_GAP);
    assert_eq!(battle_gap(RUSH_BATTLE_WAIT_MS / 2), (RUSH_BATTLE_START_GAP + RUSH_BATTLE_MAX_GAP) / 2.0);
    assert_eq!(battle_gap(10 * RUSH_BATTLE_WAIT_MS), RUSH_BATTLE_MAX_GAP);

    let (app, ada, bea) = arena(4).await;
    let cy = account(&app, 3, "Cy").await;
    set_rating(&app, &bea, 1250.0).await;
    set_rating(&app, &cy, 1500.0).await;
    assert_eq!(queue(&app, &ada).await, json!({ "state": "waiting", "battleId": null }));
    assert_eq!(queue(&app, &cy).await["state"], "waiting", "500 apart never pair");
    assert_eq!(queue(&app, &bea).await["state"], "waiting", "250 from each is past the first gap");
    advance(RUSH_BATTLE_WAIT_MS / 2 - 1).await;
    for who in [&ada, &cy, &bea] {
        assert_eq!(queue(&app, who).await["state"], "waiting");
    }
    advance(1).await;
    let id = battle_id(&queue(&app, &bea).await);
    // Ada and Cy are as near; Ada has waited as long and came first.
    let battle = stored(&app, &id).await;
    assert_eq!((battle.a.as_ref(), &battle.b), (Some(&ada.id), &Rival::Player(Some(bea.id.clone()))));
    assert_eq!(battle_id(&queue(&app, &ada).await), id, "the one waiting learns it when they next ask");
    assert_eq!(social(&app, &ada).await["battle"], json!(id));
    assert_eq!(queue(&app, &cy).await["state"], "waiting");
}

#[tokio::test]
async fn r8359003_two_asking_at_once_share_one_battle() {
    let (app, ada, bea) = arena(4).await;
    queue(&app, &ada).await;
    let (a, b) = tokio::join!(queue(&app, &ada), queue(&app, &bea));
    let made = [&a, &b].into_iter().filter(|answer| answer["state"] == "matched").count();
    assert!(made >= 1, "{a} {b}");
    assert_eq!(battle_id(&queue(&app, &ada).await), battle_id(&queue(&app, &bea).await));
    assert_eq!(fake_lock(&app).await.tables.puzzles.battles.len(), 1);
}

#[tokio::test]
async fn r8359003_one_alone_gets_an_opponent_after_the_wait() {
    let (app, ada, _) = arena(6).await;
    set_rating(&app, &ada, 1180.0).await;
    let id = ghost_battle(&app, &ada).await;
    let battle = stored(&app, &id).await;
    let Rival::Ghost(ghost) = &battle.b else { panic!("{battle:?}") };
    assert_eq!(ghost.rating, 1180.0);
    assert_eq!(ghost.name, ghost_username(&app, &battle.seed).await.expect("a name"));
    assert!(!ghost.timeline.is_empty(), "{ghost:?}");
    let tables = &fake_lock(&app).await.tables;
    assert_eq!(tables.profiles.len(), 2, "a ghost is no profile");
    assert_eq!(tables.puzzles.rushes.len(), 1);
}

#[tokio::test]
async fn r8359003_a_default_named_opponent_is_the_next_player_n() {
    let (app, _, bea) = arena(0).await;
    account(&app, 3, "Cy").await;
    for (n, profile) in (1i64..).zip(&mut fake_lock(&app).await.tables.profiles) {
        profile.username_base = "Player".to_string();
        profile.username_key = "player".to_string();
        profile.username_tag = Some(n);
    }
    let seed = (0..)
        .map(|n| format!("seed-{n}"))
        .find(|seed| ghost_name(seed, &mut |name| bot_name_filter(name)).is_none())
        .expect("a seed that keeps the default");
    assert_eq!(ghost_username(&app, &seed).await.expect("a name"), "Player#4", "nobody holds bare Player");
    assert!(q!(app, profiles_remove(&bea.id)));
    assert_eq!(ghost_username(&app, &seed).await.expect("a name"), "Player#2", "the lowest free");
}

#[tokio::test]
async fn r8359003_leaving_or_going_quiet_ends_the_wait() {
    let (app, ada, bea) = arena(4).await;
    queue(&app, &ada).await;
    api_expect(204, &app, "DELETE", QUEUE, &ada.token, Value::Null).await;
    api_expect(204, &app, "DELETE", QUEUE, &ada.token, Value::Null).await;
    assert_eq!(queue(&app, &bea).await["state"], "waiting", "Ada left");
    advance(RUSH_BATTLE_STALE_MS + 1).await;
    assert_eq!(queue(&app, &ada).await["state"], "waiting", "Bea went quiet");
    // Quiet past the wait, Bea comes back as a new arrival, with no ghost waiting.
    advance(RUSH_BATTLE_WAIT_MS).await;
    assert_eq!(queue(&app, &bea).await["state"], "waiting");
    assert!(fake_lock(&app).await.tables.puzzles.battles.is_empty());
}

#[tokio::test]
async fn r8359003_entries_are_limited_by_the_hour_and_asking_again_is_not() {
    let (app, ada, _) = arena(1).await;
    for _ in 0..RUSH_STARTS_PER_HOUR {
        queue(&app, &ada).await;
        queue(&app, &ada).await;
        api_expect(204, &app, "DELETE", QUEUE, &ada.token, Value::Null).await;
    }
    assert_eq!(post(&app, &ada, QUEUE, Value::Null).await.0, 429);
}

#[tokio::test]
async fn r8359003_an_empty_pool_is_503_and_the_player_waits_on() {
    let (app, ada, bea) = arena(0).await;
    queue(&app, &ada).await;
    assert_eq!(post(&app, &bea, QUEUE, Value::Null).await.0, 503);
    seed(&app, "puzzle-00", Tier::Easy, 400.0).await;
    let id = battle_id(&queue(&app, &ada).await);
    assert_eq!(battle_id(&queue(&app, &bea).await), id);
}

#[tokio::test]
async fn r8361001_a_friend_battle_names_the_friend_and_a_rated_one_nobody() {
    let (app, ada, bea) = arena(8).await;
    let id = friends_battle(&app, &ada, &bea).await;
    assert_eq!(read(&app, &ada, &id).await["friendId"], json!(bea.id));
    assert_eq!(read(&app, &bea, &id).await["friendId"], json!(ada.id));
    let (cy, dee) = (account(&app, 3, "Cy").await, account(&app, 4, "Dee").await);
    let id = rated_battle(&app, &cy, &dee).await;
    for who in [&cy, &dee] {
        assert_eq!(read(&app, who, &id).await["friendId"], Value::Null);
    }
}

fn keys(value: &Value) -> Vec<String> {
    let mut keys = Vec::new();
    if let Value::Object(fields) = value {
        for (key, inner) in fields {
            keys.push(key.clone());
            keys.extend(self::keys(inner).into_iter().map(|inner| format!("{key}.{inner}")));
        }
    }
    keys.sort();
    keys
}

#[tokio::test]
async fn r8359003_the_answer_never_marks_a_simulated_opponent() {
    let (app, ada, bea) = arena(8).await;
    let human = rated_battle(&app, &ada, &bea).await;
    let cy = account(&app, 3, "Cy").await;
    let id = ghost_battle(&app, &cy).await;
    let at = |ms, solved| GhostAnswer { ms, solved };
    let ghost = Ghost {
        name: "Ghosty".to_string(),
        rating: 1000.0,
        timeline: vec![at(10_000, true), at(20_000, false), at(30_000, false), at(40_000, false)],
    };
    fake_lock(&app).await.tables.puzzles.battles.iter_mut().find(|row| row.id == id).expect("stored").b =
        Rival::Ghost(ghost);
    let shown = read(&app, &cy, &id).await;
    assert_eq!(keys(&shown), keys(&read(&app, &ada, &human).await), "the same shape as a person's");
    assert_eq!(shown["kind"], "rated");
    let start = stored(&app, &id).await.starts_at;
    for (ms, score, strikes, finished) in [
        (0, 0, 0, false),
        (9_999, 0, 0, false),
        (10_000, 1, 0, false),
        (20_000, 1, 1, false),
        (39_999, 1, 2, false),
        (40_000, 1, 3, true),
    ] {
        move_to(start + ms).await;
        let opponent = read(&app, &cy, &id).await["opponent"].clone();
        let expected = json!({ "name": "Ghosty", "score": score, "strikes": strikes, "finished": finished });
        assert_eq!(opponent, expected, "at {ms}");
    }
    let raw = read(&app, &cy, &id).await.to_string();
    for secret in ["ghost\"", "timeline", "seed", "profileId"] {
        assert!(!raw.contains(secret), "{secret} in {raw}");
    }
}

#[tokio::test]
async fn r8359003_a_struck_out_player_waits_for_the_opponents_clock() {
    let (app, ada, _) = arena(8).await;
    let id = ghost_battle(&app, &ada).await;
    let ghost = Ghost {
        name: "Ghosty".to_string(),
        rating: 1000.0,
        timeline: vec![GhostAnswer { ms: 200_000, solved: true }],
    };
    fake_lock(&app).await.tables.puzzles.battles[0].b = Rival::Ghost(ghost);
    begin(&app, &id).await;
    strike_out(&app, &ada, &id).await;
    let going = read(&app, &ada, &id).await;
    assert_eq!((&going["state"], &going["opponent"]["score"]), (&json!("playing"), &json!(0)), "{going}");
    assert_eq!(queue(&app, &ada).await["state"], "waiting", "free to look for another");
    time_up(&app, &id).await;
    let over = read(&app, &ada, &id).await;
    assert_eq!((&over["result"], &over["opponent"]["score"]), (&json!("loss"), &json!(1)), "{over}");
}

// #8870, state 42 (RB15): asking again answers the battle.
#[tokio::test]
async fn r8359003_a_queued_player_in_a_friends_battle_waits_no_more() {
    let (app, ada, bea) = arena(4).await;
    let cy = account(&app, 3, "Cy").await;
    assert_eq!(queue(&app, &ada).await["state"], "waiting");
    let id = friends_battle(&app, &bea, &ada).await;
    assert_eq!(queue(&app, &cy).await["state"], "waiting", "Ada waits no more");
    assert_eq!(battle_id(&queue(&app, &ada).await), id);
}

/// A leave sent once `who`'s battle is made, before they ask again: refused, and the next ask names the battle.
async fn refused_then_named(app: &Arc<App>, who: &Account, battle: &str) {
    let refusal = api_expect(409, app, "DELETE", QUEUE, &who.token, Value::Null).await;
    assert_eq!(refusal["error"]["code"], "conflict", "{refusal}");
    assert_eq!(battle_id(&queue(app, who).await), battle);
}

// #9487, state 42 (RB16).
#[tokio::test]
async fn r9487000_leaving_once_paired_is_refused_and_the_next_ask_names_the_battle() {
    let (app, ada, bea) = arena(4).await;
    let id = rated_battle(&app, &ada, &bea).await;
    refused_then_named(&app, &ada, &id).await;
}

#[tokio::test]
async fn r9487000_leaving_a_simulated_opponents_battle_is_refused() {
    let (app, ada, _) = arena(4).await;
    let id = ghost_battle(&app, &ada).await;
    refused_then_named(&app, &ada, &id).await;
}

#[tokio::test]
async fn r9487000_leaving_once_a_friends_battle_is_on_is_refused() {
    let (app, ada, bea) = arena(4).await;
    assert_eq!(queue(&app, &ada).await["state"], "waiting");
    let id = friends_battle(&app, &bea, &ada).await;
    refused_then_named(&app, &ada, &id).await;
}

#[tokio::test]
async fn r9487000_a_struck_out_player_searching_again_may_leave() {
    let (app, ada, bea) = arena(8).await;
    let id = ghost_battle(&app, &ada).await;
    let ghost = Ghost {
        name: "Ghosty".to_string(),
        rating: 1000.0,
        timeline: vec![GhostAnswer { ms: 200_000, solved: true }],
    };
    fake_lock(&app).await.tables.puzzles.battles[0].b = Rival::Ghost(ghost);
    begin(&app, &id).await;
    strike_out(&app, &ada, &id).await;
    assert_eq!(read(&app, &ada, &id).await["state"], "playing", "the battle is still on");
    assert_eq!(queue(&app, &ada).await["state"], "waiting");
    api_expect(204, &app, "DELETE", QUEUE, &ada.token, Value::Null).await;
    assert_eq!(queue(&app, &bea).await["state"], "waiting", "Ada left");
}

// #8870, state 42 (RB9), unspecified: struck out against a simulated opponent, a player is free to start a second
// rated battle, which may settle first. R8359004 rates each side "from before it" and does not say which rating
// that is then; each battle is rated from the one its player holds as it settles.
#[tokio::test]
async fn two_rated_battles_settling_out_of_order_each_rate_from_the_rating_held_then() {
    let (app, ada, _) = arena(8).await;
    let ghost = |timeline: Vec<GhostAnswer>| {
        Rival::Ghost(Ghost { name: "Ghosty".to_string(), rating: 1000.0, timeline })
    };
    let first = ghost_battle(&app, &ada).await;
    let late = vec![GhostAnswer { ms: RUSH_DURATION_MS - 1, solved: true }];
    fake_lock(&app).await.tables.puzzles.battles[0].b = ghost(late);
    begin(&app, &first).await;
    strike_out(&app, &ada, &first).await;
    let second = ghost_battle(&app, &ada).await;
    let misses = (1..=RUSH_STRIKES).map(|ms| GhostAnswer { ms, solved: false }).collect();
    let at = fake_lock(&app).await.tables.puzzles.battles.iter().position(|battle| battle.id == second);
    fake_lock(&app).await.tables.puzzles.battles[at.expect("the second battle")].b = ghost(misses);
    begin(&app, &second).await;
    strike_out(&app, &ada, &second).await;
    let settled = stored(&app, &second).await;
    let (before, after) = settled.a_move.expect("the second settles on its last strike");
    assert_eq!(before, 1000.0, "the first has not settled: {settled:?}");
    assert_eq!(stored(&app, &first).await.settled_at, None);

    time_up(&app, &first).await;
    assert_eq!(read(&app, &ada, &first).await["result"], "loss");
    let moved = stored(&app, &first).await.a_move.expect("rated");
    assert_eq!(moved.0, after, "from the rating the second left");
    assert_eq!(profile(&app, &ada).await.battle.rating, moved.1);
}

#[tokio::test]
async fn r8359003_guests_and_bot_tokens_are_refused_and_closed_is_404() {
    let (app, ada, bea) = arena(4).await;
    let cy = account(&app, 3, "Cy").await;
    let id = friends_battle(&app, &ada, &bea).await;
    assert_eq!(api(&app, "GET", &format!("{BATTLES}/{id}"), &cy.token, Value::Null).await.0, 404);
    assert_eq!(api(&app, "GET", &format!("{BATTLES}/nothing"), &ada.token, Value::Null).await.0, 404);
    let bot = mint_bot(&app, &ada, &["account:read"]).await;
    let routes = [
        ("POST", CHALLENGES.to_string()),
        ("POST", format!("{CHALLENGES}/{id}/accept")),
        ("POST", format!("{CHALLENGES}/{id}/decline")),
        ("DELETE", format!("{CHALLENGES}/{id}")),
        ("POST", QUEUE.to_string()),
        ("DELETE", QUEUE.to_string()),
        ("GET", format!("{BATTLES}/{id}")),
    ];
    for (method, path) in &routes {
        let body = if *method == "POST" { json!({ "friendId": bea.id }) } else { Value::Null };
        assert_eq!(call(&app, method, path, None, body.clone()).await.0, 401, "{method} {path}");
        let (status, _, refused) = bot_call(&app, method, path, &bot, body, None).await;
        assert!(status == 403 && code_is(&refused, "bot_forbidden"), "{method} {path}: {status} {refused}");
    }
    app.puzzles.set_open(false);
    for (method, path) in &routes {
        let body = if *method == "POST" { json!({ "friendId": bea.id }) } else { Value::Null };
        assert_eq!(api(&app, method, path, &ada.token, body).await.0, 404, "{method} {path}");
    }
}

// R8359004

#[tokio::test]
async fn r8359004_rated_battles_move_the_rating_and_friend_battles_do_not() {
    let (app, ada, bea) = arena(8).await;
    set_rating(&app, &bea, 1080.0).await;
    let start = [profile(&app, &bea).await.battle, PuzzleProfile::start(&ada.id, 1).battle];
    let friendly = friends_battle(&app, &ada, &bea).await;
    begin(&app, &friendly).await;
    answer(&app, &ada, &friendly, true).await;
    time_up(&app, &friendly).await;
    assert_eq!(read(&app, &ada, &friendly).await["result"], "win");
    let now = [profile(&app, &bea).await, profile(&app, &ada).await];
    assert_eq!([now[0].battle, now[1].battle], start);
    assert_eq!([now[0].battle_games, now[1].battle_games], [0, 0]);

    let rated = rated_battle(&app, &ada, &bea).await;
    begin(&app, &rated).await;
    answer(&app, &ada, &rated, true).await;
    time_up(&app, &rated).await;
    let over = read(&app, &ada, &rated).await;
    let moved = rate_battle(&start[1], &start[0], 1.0);
    let now = [profile(&app, &bea).await, profile(&app, &ada).await];
    assert_eq!([now[0].battle, now[1].battle], [moved.b, moved.a]);
    assert_eq!([now[0].battle_games, now[1].battle_games], [1, 1]);
    assert_eq!(over["rating"], json!({ "before": 1000, "after": moved.a.rating.round() as i64 }));
    let hers = read(&app, &bea, &rated).await;
    assert_eq!(hers["rating"], json!({ "before": 1080, "after": moved.b.rating.round() as i64 }));
    assert_eq!([now[0].puzzle_rated, now[1].puzzle_rated], [0, 0], "the puzzle rating is another");
}

/// #9854: one score check of a live friend battle stays one transaction. The caller lookup
/// (`profiles.getByUserId`) and the battle, its runs and both names (`rushBattles.get`,
/// `rushBattles.runs`, `profiles.getMany`): 4 calls in 2 transactions. A second transaction for the
/// names, or a per-profile name read, fails the totals; settling first would add the settle's writes,
/// so the fixture stays live. A change that needs a genuinely new read here updates the numbers with
/// a line saying why.
const BATTLE_SCORE_CHECK_CALLS: usize = 4;
const BATTLE_SCORE_CHECK_BEGINS: usize = 2;

/// #9854: one answer on that battle stays merged the same way. The caller lookup, the run and its
/// waiting puzzle (`rush.get`, `puzzles.get`), the next puzzle off the battle's list
/// (`rushBattles.get`, `puzzles.get`) and the record (`puzzleProfiles.lock`, `rush.get`, `puzzles.get`,
/// `puzzleAttempts.prior`, `puzzles.countAttempt`, `puzzleAttempts.insert`, `rush.put`): 12 calls in
/// 4 transactions. An extra read in the answer fails the totals, as does dealing through the solo pick
/// (`rush.candidatesNear`); a change that needs a genuinely new read here updates the numbers with a
/// line saying why.
const BATTLE_ANSWER_CALLS: usize = 12;
const BATTLE_ANSWER_BEGINS: usize = 4;

#[tokio::test]
async fn pins_a_rush_battle_answer_and_score_check() {
    let (app, ada, bea) = arena(4).await;
    let id = friends_battle(&app, &ada, &bea).await;
    begin(&app, &id).await;
    let state = run(&app, &ada, &id).await;
    // The score check: the battle is live, so nothing settles and the read is one transaction.
    fake_lock(&app).await.take_counts();
    let body = read(&app, &ada, &id).await;
    assert_eq!(body["state"], "playing", "{body}");
    let (calls, begins) = fake_lock(&app).await.take_counts();
    assert_eq!(
        calls.values().sum::<usize>(),
        BATTLE_SCORE_CHECK_CALLS,
        "store calls of one Rush battle score check: {calls:?}"
    );
    assert_eq!(begins, BATTLE_SCORE_CHECK_BEGINS, "transactions of one Rush battle score check");
    assert_eq!(calls.get("rushBattles.get").copied().unwrap_or(0), 1, "the battle is read once: {calls:?}");
    assert_eq!(
        calls.get("profiles.getMany").copied().unwrap_or(0),
        1,
        "both names come from one read: {calls:?}"
    );
    // The answer: thought through, so it scores and deals the next puzzle off the battle's list.
    // The solution is read before the drain and posted directly: `submit` reads the store itself.
    let log = line_of(&q!(app, puzzles_get(&puzzle_of(&state))).expect("stored").puzzle);
    let path = format!("/api/puzzles/rush/{}/submit", state["id"].as_str().expect("a run id"));
    advance(THINKING_MS).await;
    fake_lock(&app).await.take_counts();
    let (status, answered) = post(&app, &ada, &path, json!({ "k": state["k"], "log": log })).await;
    assert_eq!(status, 200, "{answered}");
    assert_eq!(answered["score"], json!(1), "{answered}");
    assert_eq!(answered["strikes"], json!(0), "{answered}");
    let (calls, begins) = fake_lock(&app).await.take_counts();
    assert_eq!(
        calls.values().sum::<usize>(),
        BATTLE_ANSWER_CALLS,
        "store calls of one Rush battle answer: {calls:?}"
    );
    assert_eq!(begins, BATTLE_ANSWER_BEGINS, "transactions of one Rush battle answer");
    assert_eq!(
        calls.get("rushBattles.get").copied().unwrap_or(0),
        1,
        "the next puzzle comes from one battle read: {calls:?}"
    );
    assert_eq!(
        calls.get("puzzleAttempts.insert").copied().unwrap_or(0),
        1,
        "the answer is recorded once: {calls:?}"
    );
    assert_eq!(
        calls.get("rush.candidatesNear").copied().unwrap_or(0),
        0,
        "a battle answer never deals through the solo pick: {calls:?}"
    );
}

#[tokio::test]
async fn r8359004_a_simulated_opponents_rating_never_moves() {
    let (app, ada, _) = arena(4).await;
    let id = ghost_battle(&app, &ada).await;
    let before = PuzzleProfile::start(&ada.id, 1).battle;
    time_up(&app, &id).await;
    read(&app, &ada, &id).await;
    let battle = stored(&app, &id).await;
    let score = match battle.winner.expect("settled") {
        Winner::A => 1.0,
        Winner::Draw => 0.5,
        Winner::B => 0.0,
    };
    let moved = rate_battle(&before, &ghost_glicko(before.rating), score);
    assert_eq!(profile(&app, &ada).await.battle, moved.a);
    assert_eq!((battle.a_move, battle.b_move), (Some((before.rating, moved.a.rating)), None));
    assert!(matches!(&battle.b, Rival::Ghost(ghost) if ghost.rating == before.rating));
}
