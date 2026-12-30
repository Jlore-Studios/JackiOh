//! The dev dashboard's routes (`src/api/admin.rs`, SPEC §14.10, §14.13; issue #3074): who may reach
//! them (R3074000), the hand-set rating (R3074001), the whole ladder (R3074002), news posts
//! (R3074003), the audit row every dev and admin write leaves (R3074000), what is in play now
//! (R6023000), one game opened from a seat, live or as its replay (R6024000), and finding a player and
//! their games (R6080000).

use std::sync::Arc;

use serde_json::{Value, json};

use jackioh_engine::{Action, ActionBody, PlayerId};
use jackioh_server::actor::clock::initial_clocks;
use jackioh_server::actor::ws_server::{Socket, SocketFrame};
use jackioh_server::admin::store::{
    MODERATE_BAN_ROUTE, MODERATE_REDEMPTION_ROUTE, MODERATE_REVOKE_CODE_ROUTE, MODERATE_UNBAN_ROUTE,
    NewAdminAction, NewsPost, RatingChange,
};
use jackioh_server::api::codes::{MintDeps, MintInput, mint_invite_code};
use jackioh_server::api::crypto::canonical_invite_code;
use jackioh_server::app::{self, App, now_ms};
use jackioh_server::cli::moderate::{ban_profile, revoke_code, set_redemption, unban_profile};
use jackioh_server::config::{
    ADMIN_PLAYER_MATCHES_PAGE, ADMIN_PLAYERS_NAME_MIN_LENGTH, ADMIN_PLAYERS_PAGE, DEV_JLORE_PER_REQUEST_MAX,
    DEV_RATING_MAX, DEV_RATING_MIN, DEV_XP_PER_REQUEST_MAX, LEADERBOARD_CACHE_TTL_SECONDS, MS_PER_DAY,
    MS_PER_SECOND, NEWS_TTL_DAYS, PRESENCE_TTL_MS, RANK_PLACEMENT_GAMES, RATING_START,
};
use jackioh_server::db::store::{MatchActionRow, MatchRow, NewBot, ResultRow};
use jackioh_server::env::{SERVER_ONLY_ENV_VARS, load_env};
use jackioh_server::ranked::ladder::{GrapeTier, Ladder, fresh_rank, tier_bottom};
use jackioh_server::ranked::season::season_id_of;

use crate::support::common::{api, api_expect, duos_match, start_live_match, start_token_match};
use crate::support::deps::{TestAppOptions, add_user, call, env_with, fake_auth, test_app_with};
use crate::support::store::{Account, account as person, advance, fake_lock, from, q, store, to_json};

const DEV: &str = "d0000000-0000-4000-8000-000000307400";
const OTHER: &str = "d0000000-0000-4000-8000-000000307401";

/// The tokens of one test app: the dev's and the other account's, each without and with the two-step code.
struct Tokens {
    dev: String,
    dev_aal2: String,
    other: String,
    other_aal2: String,
}

async fn admin_app(strict: bool) -> (Arc<App>, Tokens) {
    let app = test_app_with(TestAppOptions {
        skip_fixtures: true,
        env: vec![
            ("DEV_PROFILE_IDS".to_string(), DEV.to_string()),
            ("DEV_STRICT".to_string(), if strict { "on" } else { "off" }.to_string()),
        ],
        ..TestAppOptions::default()
    })
    .await;
    let dev = account(&app, DEV, 1).await;
    let other = account(&app, OTHER, 2).await;
    let auth = fake_auth(&app);
    let tokens = Tokens {
        dev,
        dev_aal2: auth.add_second_factor_token("user-1").expect("the dev's user"),
        other,
        other_aal2: auth.add_second_factor_token("user-2").expect("the other's user"),
    };
    (app, tokens)
}

async fn account(app: &Arc<App>, id: &str, n: u32) -> String {
    let user_id = format!("user-{n}");
    fake_lock(app).await.seed_profile(json!({
        "id": id,
        "userId": user_id,
        "status": "active",
        "username": format!("Admin{n}"),
        "usernamePrompted": true,
    }));
    add_user(app, &user_id, &format!("{user_id}@example.test"), true)
}

async fn expect(app: &Arc<App>, method: &str, path: &str, token: &str, body: Value, status: u16) -> Value {
    let (got, answer) = api(app, method, path, token, body).await;
    assert_eq!(got, status, "{method} {path}: {answer}");
    answer
}

fn admin_routes() -> Vec<(&'static str, String)> {
    app::ROUTES
        .iter()
        .filter(|(_, path, _, _)| path.starts_with("/api/admin/"))
        .map(|(method, path, _, _)| {
            (
                *method,
                path.replace(":postId", "post-abc")
                    .replace(":profileId", OTHER)
                    .replace(":matchId", "match-abc"),
            )
        })
        .collect()
}

fn any_body() -> Value {
    json!({ "ladder": "constructed", "rating": 1500, "title": "A post", "summary": "Plain text." })
}

async fn audit_rows(app: &App) -> Vec<jackioh_server::admin::store::AdminAction> {
    fake_lock(app).await.tables.admin.actions.clone()
}

// Who may reach the dashboard (R3074000)

#[tokio::test]
async fn r3074000_every_admin_route_answers_403_to_a_non_dev_and_401_unsigned_writing_nothing() {
    let (app, tokens) = admin_app(true).await;
    let routes = admin_routes();
    assert_eq!(
        routes,
        vec![
            ("GET", "/api/admin/me".to_string()),
            ("GET", "/api/admin/rating".to_string()),
            ("PUT", "/api/admin/rating".to_string()),
            ("POST", "/api/admin/rating/reset".to_string()),
            ("GET", "/api/admin/leaderboard".to_string()),
            ("GET", "/api/admin/news".to_string()),
            ("POST", "/api/admin/news".to_string()),
            ("DELETE", "/api/admin/news/post-abc".to_string()),
            ("GET", "/api/admin/audit".to_string()),
            ("GET", "/api/admin/live".to_string()),
            ("GET", "/api/admin/moderation".to_string()),
            ("GET", "/api/admin/players".to_string()),
            ("GET", format!("/api/admin/players/{OTHER}/matches")),
            ("GET", "/api/admin/matches/match-abc".to_string()),
            ("GET", "/api/admin/replays/match-abc".to_string()),
            ("GET", "/api/admin/duos/matches/match-abc".to_string()),
            ("GET", "/api/admin/duos/replays/match-abc".to_string()),
            ("GET", "/api/admin/stats/daily".to_string()),
            ("POST", "/api/admin/stats/daily/rebuild".to_string()),
        ]
    );
    for (method, path) in &routes {
        for token in [&tokens.other, &tokens.other_aal2] {
            let answer = expect(&app, method, path, token, any_body(), 403).await;
            assert_eq!(answer["error"]["code"], "forbidden", "{method} {path}: {answer}");
        }
        let (status, _, answer) = call(&app, method, path, None, any_body()).await;
        assert_eq!(status, 401, "{method} {path}: {answer}");
    }
    let tables = fake_lock(&app).await.tables.admin.clone();
    assert_eq!(tables, Default::default(), "a refusal writes nothing");
}

/// The two-step code is the account's choice: strict or not, a dev account without an authenticator app gets in.
#[tokio::test]
async fn r9324009_a_dev_needs_no_two_step_code_on_any_server() {
    for strict in [true, false] {
        let (app, tokens) = admin_app(strict).await;
        for (token, second_factor) in [(&tokens.dev, false), (&tokens.dev_aal2, true)] {
            let me = expect(&app, "GET", "/api/admin/me", token, Value::Null, 200).await;
            assert_eq!(
                me,
                json!({ "profileId": DEV, "username": "Admin1", "strict": strict, "secondFactor": second_factor })
            );
        }
        for token in [&tokens.other, &tokens.other_aal2] {
            expect(&app, "GET", "/api/admin/me", token, Value::Null, 403).await;
        }
        assert!(audit_rows(&app).await.is_empty());
        expect(&app, "POST", "/api/dev/jlore", &tokens.dev, json!({ "jlore": 5 }), 200).await;
    }
}

#[test]
fn r3074000_dev_strict_is_on_unless_it_says_off() {
    let base = |extra: &[(&str, &str)]| env_with(&[&[("NODE_ENV", "production")], extra].concat());
    let strict = |extra: &[(&str, &str)]| load_env(&base(extra)).map(|env| env.dev_strict);
    assert_eq!(strict(&[]), Ok(true), "unset is on");
    assert_eq!(strict(&[("DEV_STRICT", " ")]), Ok(true), "blank is on");
    assert_eq!(strict(&[("DEV_STRICT", "on")]), Ok(true));
    assert_eq!(strict(&[("DEV_STRICT", "off")]), Ok(false));
    let problems = load_env(&base(&[("DEV_STRICT", "maybe")])).expect_err("a value that is neither").problems;
    assert!(problems.iter().any(|problem| problem.starts_with("DEV_STRICT:")), "{problems:?}");
    assert!(SERVER_ONLY_ENV_VARS.contains(&"DEV_STRICT"));
}

#[tokio::test]
async fn r3074000_each_dev_grant_is_capped_by_its_constant() {
    let (app, tokens) = admin_app(false).await;
    for (path, body) in [
        ("/api/dev/jlore", json!({ "jlore": DEV_JLORE_PER_REQUEST_MAX + 1 })),
        ("/api/dev/xp", json!({ "setId": "Core", "xp": DEV_XP_PER_REQUEST_MAX + 1 })),
    ] {
        expect(&app, "POST", path, &tokens.dev, body, 400).await;
    }
    assert!(audit_rows(&app).await.is_empty(), "a refused grant writes no audit row");
    let answer = expect(
        &app,
        "POST",
        "/api/dev/jlore",
        &tokens.dev,
        json!({ "jlore": DEV_JLORE_PER_REQUEST_MAX }),
        200,
    )
    .await;
    assert_eq!(answer["jlore"], DEV_JLORE_PER_REQUEST_MAX);
}

#[tokio::test]
async fn r3074000_every_dev_and_admin_write_leaves_its_audit_row_and_a_read_none() {
    let (app, tokens) = admin_app(true).await;
    let dev = &tokens.dev_aal2;
    expect(&app, "POST", "/api/dev/jlore", dev, json!({ "jlore": 40 }), 200).await;
    expect(&app, "POST", "/api/dev/jlore", dev, json!({ "jlore": 2 }), 200).await;
    expect(&app, "POST", "/api/dev/xp", dev, json!({ "setId": "Core", "xp": 100 }), 200).await;
    expect(&app, "POST", "/api/dev/fill", dev, json!({}), 200).await;
    expect(&app, "POST", "/api/dev/cosmetics", dev, json!({}), 200).await;
    expect(&app, "POST", "/api/dev/bar/card", dev, json!({}), 200).await;
    let quest = expect(&app, "POST", "/api/dev/quests", dev, json!({}), 200).await;
    let quest_id = quest["quest"]["questId"]
        .as_str()
        .or_else(|| quest["quest"]["id"].as_str())
        .unwrap_or_else(|| panic!("a quest id in {quest}"))
        .to_string();
    expect(&app, "POST", &format!("/api/dev/quests/{quest_id}/complete"), dev, json!({}), 200).await;
    expect(&app, "POST", "/api/dev/clear/cards", dev, json!({}), 200).await;
    expect(&app, "PUT", "/api/admin/rating", dev, json!({ "ladder": "random", "rating": 1700 }), 200).await;
    expect(&app, "POST", "/api/admin/rating/reset", dev, json!({ "ladder": "random" }), 200).await;
    let posted = expect(
        &app,
        "POST",
        "/api/admin/news",
        dev,
        json!({ "title": "Hello", "summary": "A word from the team." }),
        201,
    )
    .await;
    let post_id = posted["post"]["id"].as_str().expect("an id").to_string();
    expect(&app, "DELETE", &format!("/api/admin/news/{post_id}"), dev, Value::Null, 200).await;
    let written = audit_rows(&app).await.len();
    for path in [
        "/api/admin/me",
        "/api/admin/rating",
        "/api/admin/leaderboard",
        "/api/admin/news",
        "/api/admin/audit",
    ] {
        expect(&app, "GET", path, dev, Value::Null, 200).await;
    }
    assert_eq!(audit_rows(&app).await.len(), written);

    let audit = expect(&app, "GET", "/api/admin/audit", dev, Value::Null, 200).await;
    let actions = audit["actions"].as_array().expect("actions");
    let routes: Vec<&str> = actions.iter().rev().map(|row| row["route"].as_str().unwrap_or("")).collect();
    assert_eq!(
        routes,
        vec![
            "POST /api/dev/jlore".to_string(),
            "POST /api/dev/jlore".to_string(),
            "POST /api/dev/xp".to_string(),
            "POST /api/dev/fill".to_string(),
            "POST /api/dev/cosmetics".to_string(),
            "POST /api/dev/bar/card".to_string(),
            "POST /api/dev/quests".to_string(),
            format!("POST /api/dev/quests/{quest_id}/complete"),
            "POST /api/dev/clear/cards".to_string(),
            "PUT /api/admin/rating".to_string(),
            "POST /api/admin/rating/reset".to_string(),
            "POST /api/admin/news".to_string(),
            format!("DELETE /api/admin/news/{post_id}"),
        ]
    );
    for row in actions {
        assert_eq!(row["profileId"], DEV, "{row}");
        assert_eq!(row["username"], "Admin1", "{row}");
        assert!(row["at"].as_i64().is_some_and(|at| at > 0), "{row}");
    }
    let second_jlore = &actions[actions.len() - 2];
    assert_eq!(second_jlore["request"], json!({ "jlore": 2 }));
    assert_eq!(second_jlore["before"], json!({ "jlore": 40 }));
    assert_eq!(second_jlore["after"], json!({ "jlore": 42 }));
    let set = actions.iter().find(|row| row["route"] == "PUT /api/admin/rating").expect("the rating's row");
    assert_eq!(set["request"], json!({ "ladder": "random", "rating": 1700.0 }));
    assert_eq!(set["before"]["glicko"]["rating"], json!(RATING_START));
    assert_eq!(set["after"]["glicko"]["rating"], json!(1700.0));
    assert_eq!(set["after"]["handSet"], true);
    let ids: Vec<i64> = actions.iter().filter_map(|row| row["id"].as_i64()).collect();
    assert!(ids.windows(2).all(|pair| pair[0] > pair[1]), "newest first: {ids:?}");
    assert_eq!(audit["nextBeforeId"], Value::Null, "a short page names no cursor");
}

#[tokio::test]
async fn audit_read_pages_by_cursor_and_filters() {
    let (app, tokens) = admin_app(true).await;
    let dev = &tokens.dev_aal2;
    expect(&app, "POST", "/api/dev/jlore", dev, json!({ "jlore": 40 }), 200).await;
    expect(&app, "PUT", "/api/admin/rating", dev, json!({ "ladder": "random", "rating": 1700 }), 200).await;
    expect(
        &app,
        "POST",
        "/api/admin/news",
        dev,
        json!({ "title": "Hello", "summary": "A word from the team." }),
        201,
    )
    .await;

    let first = expect(&app, "GET", "/api/admin/audit", dev, Value::Null, 200).await;
    let actions = first["actions"].as_array().expect("actions");
    assert_eq!(actions.len(), 3);
    assert_eq!(first["nextBeforeId"], Value::Null, "a short page names no cursor");
    let ids: Vec<i64> = actions.iter().filter_map(|row| row["id"].as_i64()).collect();
    assert!(ids.windows(2).all(|pair| pair[0] > pair[1]), "newest first: {ids:?}");

    let older =
        expect(&app, "GET", &format!("/api/admin/audit?before_id={}", ids[1]), dev, Value::Null, 200).await;
    let older = older["actions"].as_array().expect("actions");
    assert_eq!(older.len(), 1);
    assert_eq!(older[0]["id"], json!(ids[2]));

    let by_profile =
        expect(&app, "GET", &format!("/api/admin/audit?profile_id={DEV}"), dev, Value::Null, 200).await;
    let by_profile = by_profile["actions"].as_array().expect("actions");
    assert_eq!(by_profile.len(), 3);
    assert!(by_profile.iter().all(|row| row["profileId"] == DEV));
    let nobody =
        expect(&app, "GET", "/api/admin/audit?profile_id=no-such-account", dev, Value::Null, 200).await;
    assert!(nobody["actions"].as_array().expect("actions").is_empty());

    let by_route =
        expect(&app, "GET", "/api/admin/audit?route=PUT%20%2Fapi%2Fadmin%2Frating", dev, Value::Null, 200)
            .await;
    let by_route = by_route["actions"].as_array().expect("actions");
    assert_eq!(by_route.len(), 1);
    assert_eq!(by_route[0]["route"], "PUT /api/admin/rating");

    expect(&app, "GET", "/api/admin/audit?before_id=abc", dev, Value::Null, 400).await;
}

/// #4298: `since`/`until` narrow the audit to one inclusive epoch-millisecond window, composed with the other
/// filters and `before_id` paging; a blank bound is no bound, a bad one is 400.
#[tokio::test]
async fn audit_read_filters_by_since_and_until() {
    let (app, tokens) = admin_app(true).await;
    let dev = &tokens.dev_aal2;
    // Pinned timestamps: writes in one process share a millisecond, so rows are seeded through the store.
    let base = now_ms();
    let jlore = "POST /api/dev/jlore";
    let rating = "PUT /api/admin/rating";
    let news = "POST /api/admin/news";
    let mut tx = app.db.begin(Some(DEV)).await.expect("a transaction");
    let mut ids = Vec::new();
    for (who, route, at) in [(DEV, jlore, base), (OTHER, rating, base + 1), (DEV, news, base + 2)] {
        ids.push(
            tx.admin_actions_append(&NewAdminAction {
                profile_id: Some(who.to_string()),
                route: route.to_string(),
                request: json!({}),
                before: Value::Null,
                after: Value::Null,
                at,
            })
            .await
            .expect("an audit row"),
        );
    }
    tx.commit().await.expect("commit");

    let rows_of = |answer: Value| {
        answer["actions"]
            .as_array()
            .expect("actions")
            .iter()
            .filter_map(|row| row["id"].as_i64())
            .collect::<Vec<_>>()
    };

    let windowed = expect(
        &app,
        "GET",
        &format!("/api/admin/audit?since={base}&until={}", base + 2),
        dev,
        Value::Null,
        200,
    )
    .await;
    assert_eq!(rows_of(windowed), vec![ids[2], ids[1], ids[0]]);
    let point = expect(
        &app,
        "GET",
        &format!("/api/admin/audit?since={}&until={}", base + 1, base + 1),
        dev,
        Value::Null,
        200,
    )
    .await;
    assert_eq!(rows_of(point), vec![ids[1]]);
    let from =
        expect(&app, "GET", &format!("/api/admin/audit?since={}", base + 2), dev, Value::Null, 200).await;
    assert_eq!(rows_of(from), vec![ids[2]]);
    let to = expect(&app, "GET", &format!("/api/admin/audit?until={base}"), dev, Value::Null, 200).await;
    assert_eq!(rows_of(to), vec![ids[0]]);

    let of_dev = expect(
        &app,
        "GET",
        &format!("/api/admin/audit?since={base}&until={}&profile_id={DEV}", base + 2),
        dev,
        Value::Null,
        200,
    )
    .await;
    assert_eq!(rows_of(of_dev), vec![ids[2], ids[0]]);
    let of_rating = expect(
        &app,
        "GET",
        &format!("/api/admin/audit?since={base}&until={}&route=PUT%20%2Fapi%2Fadmin%2Frating", base + 2),
        dev,
        Value::Null,
        200,
    )
    .await;
    assert_eq!(rows_of(of_rating), vec![ids[1]]);

    let older = expect(
        &app,
        "GET",
        &format!("/api/admin/audit?since={base}&until={}&before_id={}", base + 2, ids[2]),
        dev,
        Value::Null,
        200,
    )
    .await;
    assert_eq!(rows_of(older), vec![ids[1], ids[0]]);

    let empty = expect(
        &app,
        "GET",
        &format!("/api/admin/audit?since={}&until={}", base + 10, base + 20),
        dev,
        Value::Null,
        200,
    )
    .await;
    assert!(empty["actions"].as_array().expect("actions").is_empty());
    let blank = expect(&app, "GET", "/api/admin/audit?since=%20&until=%20", dev, Value::Null, 200).await;
    let unfiltered = expect(&app, "GET", "/api/admin/audit", dev, Value::Null, 200).await;
    assert_eq!(blank["actions"], unfiltered["actions"]);

    for path in [
        "/api/admin/audit?since=abc".to_string(),
        "/api/admin/audit?until=abc".to_string(),
        format!("/api/admin/audit?since={}&until={base}", base + 2),
    ] {
        expect(&app, "GET", &path, dev, Value::Null, 400).await;
    }
}

/// #4291: a filter that is blank once trimmed is no filter, as the stats reads' `query_trimmed` takes theirs.
#[tokio::test]
async fn admin_audit_reads_a_blank_filter_as_none() {
    let (app, tokens) = admin_app(true).await;
    let dev = &tokens.dev_aal2;
    expect(&app, "POST", "/api/dev/jlore", dev, json!({ "jlore": 40 }), 200).await;
    expect(&app, "PUT", "/api/admin/rating", dev, json!({ "ladder": "random", "rating": 1700 }), 200).await;
    let unfiltered = expect(&app, "GET", "/api/admin/audit", dev, Value::Null, 200).await;
    assert_eq!(unfiltered["actions"].as_array().expect("actions").len(), 2);
    let blank = expect(&app, "GET", "/api/admin/audit?profile_id=%20&route=%20", dev, Value::Null, 200).await;
    assert_eq!(blank["actions"], unfiltered["actions"]);
}

/// #4141: the moderation levers' rows read back on the audit as they are, naming no account, and a revoked
/// code shows only as its stored hash.
#[tokio::test]
async fn the_moderation_levers_rows_read_back_on_the_audit_naming_no_account() {
    let (app, tokens) = admin_app(true).await;
    assert_eq!(ban_profile(&app.db, OTHER).await.expect("the ban lands"), format!("banned {OTHER}"));
    assert_eq!(unban_profile(&app.db, OTHER).await.expect("the unban lands"), format!("unbanned {OTHER}"));
    assert_eq!(set_redemption(&app.db, false).await.expect("the switch flips"), "redemption paused");
    let minted =
        mint_invite_code(MintDeps { db: &app.db, code_pepper: &app.env.code_pepper }, MintInput::default())
            .await
            .expect("a code is minted");
    let canonical = canonical_invite_code(&minted.formatted).expect("a minted code is canonical");
    assert_eq!(
        revoke_code(&app.db, &app.env.code_pepper, &minted.formatted).await.expect("the revoke lands"),
        format!("revoked {canonical}")
    );

    let audit = expect(&app, "GET", "/api/admin/audit", &tokens.dev_aal2, Value::Null, 200).await;
    let actions = audit["actions"].as_array().expect("actions");
    let routes: Vec<&str> = actions.iter().rev().map(|row| row["route"].as_str().unwrap_or("")).collect();
    assert_eq!(
        routes,
        vec![MODERATE_BAN_ROUTE, MODERATE_UNBAN_ROUTE, MODERATE_REDEMPTION_ROUTE, MODERATE_REVOKE_CODE_ROUTE,]
    );
    for row in actions {
        assert_eq!(row["profileId"], "", "{row}");
        assert_eq!(row["username"], "", "{row}");
    }
    assert_eq!(actions[3]["request"], json!({ "profileId": OTHER }));
    assert_eq!(actions[3]["before"], json!({ "status": "active" }));
    assert_eq!(actions[3]["after"], json!({ "status": "banned" }));
    let text = audit.to_string();
    assert!(
        !text.contains(&minted.formatted) && !text.contains(&canonical),
        "the audit holds the code: {text}"
    );
}

// The hand-set rating (R3074001)

fn ladder_row<'a>(body: &'a Value, ladder: &str) -> &'a Value {
    body["ladders"]
        .as_array()
        .expect("ladders")
        .iter()
        .find(|row| row["ladder"] == ladder)
        .unwrap_or_else(|| panic!("{ladder} in {body}"))
}

#[tokio::test]
async fn r3074001_a_hand_set_rating_keeps_the_earned_one_and_a_reset_puts_it_back() {
    let (app, tokens) = admin_app(true).await;
    let dev = &tokens.dev_aal2;
    let start = expect(&app, "GET", "/api/admin/rating", dev, Value::Null, 200).await;
    let earned = ladder_row(&start, "constructed").clone();
    assert_eq!(earned["handSet"], false);
    assert_eq!(earned["earned"], Value::Null);
    assert_eq!(earned["rating"], json!(RATING_START));
    let order: Vec<&Value> =
        start["ladders"].as_array().expect("ladders").iter().map(|row| &row["ladder"]).collect();
    assert_eq!(order, [&json!("constructed"), &json!("random")]);

    let set = expect(
        &app,
        "PUT",
        "/api/admin/rating",
        dev,
        json!({ "ladder": "constructed", "rating": 2000 }),
        200,
    )
    .await;
    let row = ladder_row(&set, "constructed");
    assert_eq!(row["rating"], json!(2000.0));
    assert_eq!(row["deviation"], earned["deviation"], "the deviation is kept");
    assert_eq!(row["handSet"], true);
    assert_eq!(row["earned"]["rating"], earned["rating"]);
    assert_eq!(ladder_row(&set, "random")["handSet"], false, "the other ladder is its own");

    let again = expect(
        &app,
        "PUT",
        "/api/admin/rating",
        dev,
        json!({ "ladder": "constructed", "rating": DEV_RATING_MIN }),
        200,
    )
    .await;
    assert_eq!(ladder_row(&again, "constructed")["rating"], json!(DEV_RATING_MIN));
    assert_eq!(ladder_row(&again, "constructed")["earned"]["rating"], earned["rating"]);
    let profile = fake_lock(&app)
        .await
        .tables
        .profiles
        .iter()
        .find(|profile| profile.id == DEV)
        .cloned()
        .expect("the dev's profile");
    assert_eq!(profile.glicko(Ladder::Constructed).rating, DEV_RATING_MIN, "the rating itself moved");

    for body in [
        json!({ "ladder": "constructed", "rating": DEV_RATING_MIN - 1.0 }),
        json!({ "ladder": "constructed", "rating": DEV_RATING_MAX + 1.0 }),
        json!({ "ladder": "constructed", "rating": "1500" }),
        json!({ "ladder": "constructed" }),
        json!({ "ladder": "Constructed", "rating": 1500 }),
        json!({ "ladder": "conquest", "rating": 1500 }),
        json!({ "rating": 1500 }),
    ] {
        expect(&app, "PUT", "/api/admin/rating", dev, body, 400).await;
    }
    let grants = q!(app, admin_rating_grants_of(DEV));
    let kinds: Vec<(RatingChange, f64, f64, bool)> = grants
        .iter()
        .map(|grant| (grant.change, grant.before.rating, grant.after.rating, grant.dev))
        .collect();
    assert_eq!(
        kinds,
        vec![
            (RatingChange::Set, RATING_START, 2000.0, true),
            (RatingChange::Set, 2000.0, DEV_RATING_MIN, true),
        ]
    );

    let reset =
        expect(&app, "POST", "/api/admin/rating/reset", dev, json!({ "ladder": "constructed" }), 200).await;
    assert_eq!(ladder_row(&reset, "constructed"), &earned, "{reset}");
    let grants = q!(app, admin_rating_grants_of(DEV));
    let last = grants.last().expect("the reset's row");
    assert_eq!(
        (last.change, last.before.rating, last.after.rating, last.dev),
        (RatingChange::Reset, DEV_RATING_MIN, RATING_START, true)
    );
    let answer =
        expect(&app, "POST", "/api/admin/rating/reset", dev, json!({ "ladder": "constructed" }), 409).await;
    assert_eq!(answer["error"]["code"], "conflict");
    assert_eq!(q!(app, admin_rating_grants_of(DEV)).len(), 3);
}

async fn mythic(app: &App, id: &str, rating: f64) {
    let season = season_id_of(jackioh_cards::catalog_version());
    let mythic = GrapeTier::Mythic as i32;
    let mut rank = fresh_rank(&season, id, 0);
    rank.games = RANK_PLACEMENT_GAMES;
    rank.ladder = Some(tier_bottom(mythic));
    rank.floor = mythic;
    rank.peak_ladder = rank.ladder;
    {
        let mut data = fake_lock(app).await;
        if !data.tables.profiles.iter().any(|profile| profile.id == id) {
            data.seed_profile(json!({ "id": id, "status": "active" }));
        }
        let profile = data.tables.profiles.iter_mut().find(|profile| profile.id == id).expect("the profile");
        profile.rating = rating;
    }
    q!(app, ranked_put_rank(&rank));
}

/// The public leaderboard answers from one read of a ladder for its window (R9581000).
async fn window_passes() {
    advance(LEADERBOARD_CACHE_TTL_SECONDS * MS_PER_SECOND).await;
}

async fn public_ids(app: &Arc<App>, token: &str) -> (Vec<String>, Value) {
    let board = expect(app, "GET", "/api/leaderboard", token, Value::Null, 200).await;
    let mut ids: Vec<String> = board["jlorious"]
        .as_array()
        .expect("jlorious")
        .iter()
        .map(|row| row["profileId"].as_str().unwrap_or("").to_string())
        .collect();
    for tier in board["tiers"].as_array().expect("tiers") {
        for row in tier["players"].as_array().expect("players") {
            ids.push(row["profileId"].as_str().unwrap_or("").to_string());
        }
    }
    (ids, board)
}

#[tokio::test(start_paused = true)]
async fn r3074001_a_strict_server_keeps_a_hand_set_rating_off_the_public_ladder_until_reset() {
    let (app, tokens) = admin_app(true).await;
    mythic(&app, DEV, 1000.0).await;
    mythic(&app, OTHER, 1000.0).await;
    let (ids, _) = public_ids(&app, &tokens.other).await;
    assert!(ids.contains(&DEV.to_string()) && ids.contains(&OTHER.to_string()), "{ids:?}");

    expect(
        &app,
        "PUT",
        "/api/admin/rating",
        &tokens.dev_aal2,
        json!({ "ladder": "constructed", "rating": DEV_RATING_MAX }),
        200,
    )
    .await;
    window_passes().await;
    let (ids, board) = public_ids(&app, &tokens.other).await;
    assert_eq!(ids, vec![OTHER.to_string()], "off the ladder and out of Jlorious: {board}");
    assert_eq!(board["jlorious"][0]["position"], 1, "the person keeps the first place: {board}");
    api_expect(200, &app, "GET", "/api/leaderboard?ladder=random", &tokens.other, Value::Null).await;

    let whole = expect(&app, "GET", "/api/admin/leaderboard", &tokens.dev_aal2, Value::Null, 200).await;
    let dev_row = whole["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .find(|row| row["profileId"] == DEV)
        .expect("the dev's row");
    assert_eq!(dev_row["handSet"], true);
    assert_eq!(dev_row["you"], true);
    assert_eq!(dev_row["rating"], json!(DEV_RATING_MAX));
    assert_ne!(dev_row["rank"]["tier"], "jlorious", "out of Jlorious: {dev_row}");

    expect(
        &app,
        "POST",
        "/api/admin/rating/reset",
        &tokens.dev_aal2,
        json!({ "ladder": "constructed" }),
        200,
    )
    .await;
    window_passes().await;
    let (ids, _) = public_ids(&app, &tokens.other).await;
    let mut sorted = ids.clone();
    sorted.sort();
    let mut both = vec![DEV.to_string(), OTHER.to_string()];
    both.sort();
    assert_eq!(sorted, both, "back on the ladder once reset");
}

#[tokio::test]
async fn r3074001_a_lax_server_leaves_a_hand_set_rating_on_the_ladder() {
    let (app, tokens) = admin_app(false).await;
    mythic(&app, DEV, 1000.0).await;
    mythic(&app, OTHER, 1000.0).await;
    expect(
        &app,
        "PUT",
        "/api/admin/rating",
        &tokens.dev,
        json!({ "ladder": "constructed", "rating": DEV_RATING_MAX }),
        200,
    )
    .await;
    let (ids, _) = public_ids(&app, &tokens.other).await;
    assert!(ids.contains(&DEV.to_string()), "{ids:?}");
}

// The whole ladder (R3074002)

async fn bot(app: &App, id: &str, rating: f64) -> String {
    let new: NewBot = from(json!({
        "profileId": id,
        "strength": 3,
        "speed": 1.0,
        "persona": "polite",
        "activeFromHour": 0,
        "activeHours": 24,
        "decks": [],
        "decksCatalogVersion": null,
        "createdAt": now_ms(),
        "seedRating": rating,
    }));
    q!(app, bots_create(&new));
    let season = season_id_of(jackioh_cards::catalog_version());
    let mut rank = fresh_rank(&season, id, 0);
    rank.games = RANK_PLACEMENT_GAMES;
    rank.ladder = Some(tier_bottom(GrapeTier::Golden as i32));
    q!(app, ranked_put_rank(&rank));
    id.to_string()
}

#[tokio::test]
async fn r3074002_the_whole_ladder_marks_each_row_person_or_bot_for_a_dev_alone() {
    let (app, tokens) = admin_app(false).await;
    mythic(&app, OTHER, 1200.0).await;
    let bot_id = bot(&app, "bot-3074", 1500.0).await;
    let season = season_id_of(jackioh_cards::catalog_version());
    fake_lock(&app).await.seed_profile(json!({ "id": "person-placing", "status": "active", "rating": 900 }));
    q!(app, ranked_put_rank(&fresh_rank(&season, "person-placing", 0)));

    let whole = expect(&app, "GET", "/api/admin/leaderboard", &tokens.dev, Value::Null, 200).await;
    assert_eq!(whole["ladder"], "constructed");
    assert_eq!(whole["season"], json!(season));
    let rows = whole["rows"].as_array().expect("rows");
    let summary: Vec<(&str, &str, f64)> = rows
        .iter()
        .map(|row| {
            (
                row["profileId"].as_str().unwrap_or(""),
                row["kind"].as_str().unwrap_or(""),
                row["rating"].as_f64().unwrap_or(f64::NAN),
            )
        })
        .collect();
    assert_eq!(
        summary,
        vec![
            (bot_id.as_str(), "bot", 1500.0),
            (OTHER, "person", 1200.0),
            ("person-placing", "person", 900.0),
        ],
        "highest rating first: {whole}"
    );
    assert_eq!(rows[0]["bot"], json!({ "strength": 3, "persona": "polite", "retired": false }));
    assert_eq!(rows[1]["bot"], Value::Null);
    assert_eq!(rows[1]["username"], "Admin2");
    assert_eq!(rows[1]["rank"]["tier"], "jlorious", "the person's own place: {whole}");
    assert_eq!(rows[0]["rank"]["tier"], "golden", "{whole}");
    assert_eq!(rows[2]["rank"]["tier"], "raisin", "{whole}");
    assert_eq!(rows[1]["games"], json!(RANK_PLACEMENT_GAMES));

    let random =
        expect(&app, "GET", "/api/admin/leaderboard?ladder=random", &tokens.dev, Value::Null, 200).await;
    assert_eq!(random["rows"], json!([]));

    expect(&app, "GET", "/api/admin/leaderboard", &tokens.other, Value::Null, 403).await;
}

#[tokio::test]
async fn r3074002_r1452_public_routes_carry_no_kind_and_no_rating_even_for_a_dev() {
    let (app, tokens) = admin_app(false).await;
    mythic(&app, OTHER, 1200.0).await;
    mythic(&app, DEV, 1100.0).await;
    bot(&app, "bot-3074", 1500.0).await;
    expect(
        &app,
        "PUT",
        "/api/admin/rating",
        &tokens.dev,
        json!({ "ladder": "constructed", "rating": 1300 }),
        200,
    )
    .await;
    for token in [&tokens.dev, &tokens.other] {
        for path in [
            "/api/leaderboard",
            "/api/leaderboard?ladder=random",
            "/api/ranked",
            "/api/ranked?ladder=random",
            "/api/auth/me",
        ] {
            let body = expect(&app, "GET", path, token, Value::Null, 200).await;
            let text = body.to_string();
            for tell in [
                "\"kind\"",
                "\"bot\"",
                "\"handSet\"",
                "\"rating\"",
                "\"deviation\"",
                "\"persona\"",
                "\"strength\"",
            ] {
                assert!(!text.contains(tell), "{tell} in {path}: {text}");
            }
        }
    }
}

// News posts (R3074003)

#[tokio::test]
async fn r3074003_a_post_stands_on_the_news_with_no_reward_and_its_claim_pays_nothing() {
    let (app, tokens) = admin_app(false).await;
    let posted = expect(
        &app,
        "POST",
        "/api/admin/news",
        &tokens.dev,
        json!({ "title": "  Maintenance tonight ", "summary": "The server restarts at midnight UTC." }),
        201,
    )
    .await;
    let post = &posted["post"];
    let id = post["id"].as_str().expect("an id").to_string();
    assert!(id.starts_with("post-"), "{post}");
    assert_eq!(post["title"], "Maintenance tonight", "trimmed: {post}");
    assert_eq!(post["postedBy"], "Admin1");
    assert_eq!(post["takenDownAt"], Value::Null);

    let news = expect(&app, "GET", "/api/news", &tokens.other, Value::Null, 200).await;
    let entry = news["news"]
        .as_array()
        .expect("news")
        .iter()
        .find(|entry| entry["id"] == id.as_str())
        .unwrap_or_else(|| panic!("the post in {news}"))
        .clone();
    assert_eq!(entry["kind"], "alert");
    assert_eq!(entry["reward"], Value::Null);
    assert_eq!(entry["claimed"], false);
    assert_eq!(entry["title"], "Maintenance tonight");

    let ledger_before = {
        let mut tx = app.db.begin(Some(OTHER)).await.expect("begin");
        let ledger = tx.economy_ledger_get(OTHER).await.expect("the ledger");
        tx.commit().await.expect("commit");
        ledger
    };
    let claimed = expect(&app, "POST", &format!("/api/news/{id}/claim"), &tokens.other, json!({}), 200).await;
    let row = claimed["news"]
        .as_array()
        .expect("news")
        .iter()
        .find(|entry| entry["id"] == id.as_str())
        .expect("the post")
        .clone();
    assert_eq!(row["claimed"], true);
    let ledger_after = {
        let mut tx = app.db.begin(Some(OTHER)).await.expect("begin");
        let ledger = tx.economy_ledger_get(OTHER).await.expect("the ledger");
        tx.commit().await.expect("commit");
        ledger
    };
    assert_eq!(ledger_after, ledger_before, "a post pays nothing");
    expect(&app, "POST", &format!("/api/news/{id}/claim"), &tokens.other, json!({}), 409).await;

    let down = expect(&app, "DELETE", &format!("/api/admin/news/{id}"), &tokens.dev, Value::Null, 200).await;
    assert!(down["post"]["takenDownAt"].as_i64().is_some(), "{down}");
    let news = expect(&app, "GET", "/api/news", &tokens.dev, Value::Null, 200).await;
    assert!(!news.to_string().contains(&id), "a post taken down is gone: {news}");
    expect(&app, "POST", &format!("/api/news/{id}/claim"), &tokens.dev, json!({}), 404).await;
    expect(&app, "DELETE", &format!("/api/admin/news/{id}"), &tokens.dev, Value::Null, 409).await;
    expect(&app, "DELETE", "/api/admin/news/post-nothing", &tokens.dev, Value::Null, 404).await;

    let listed = expect(&app, "GET", "/api/admin/news", &tokens.dev, Value::Null, 200).await;
    assert_eq!(listed["posts"][0]["id"], id.as_str());
    assert!(listed["posts"][0]["takenDownAt"].as_i64().is_some());
}

#[tokio::test]
async fn r3074003_a_post_is_checked_as_news_json_is_and_a_refusal_writes_nothing() {
    let (app, tokens) = admin_app(false).await;
    for body in [
        json!({ "title": "", "summary": "Fine." }),
        json!({ "title": "   ", "summary": "Fine." }),
        json!({ "title": "T", "summary": "No end" }),
        json!({ "title": "T", "summary": "One. Two. Three." }),
        json!({ "title": "T", "summary": "Line one.\nLine two." }),
        json!({ "title": "T" }),
        json!({ "summary": "Fine." }),
        json!({ "title": 5, "summary": "Fine." }),
    ] {
        let answer = expect(&app, "POST", "/api/admin/news", &tokens.dev, body.clone(), 400).await;
        assert_eq!(answer["error"]["code"], "bad_request", "{body}: {answer}");
    }
    let tables = fake_lock(&app).await.tables.admin.clone();
    assert!(tables.posts.is_empty() && tables.actions.is_empty(), "{tables:?}");
}

#[tokio::test]
async fn r3074003_a_post_expires_with_the_news_days() {
    let (app, tokens) = admin_app(false).await;
    let old = NewsPost {
        id: "post-old".to_string(),
        title: "Old".to_string(),
        summary: "Long ago.".to_string(),
        posted_at: now_ms() - NEWS_TTL_DAYS * MS_PER_DAY - 1,
        posted_by: Some(DEV.to_string()),
        taken_down_at: None,
    };
    q!(app, admin_posts_create(&old));
    let news = expect(&app, "GET", "/api/news", &tokens.other, Value::Null, 200).await;
    assert!(!news.to_string().contains("post-old"), "{news}");
    let answer = expect(&app, "POST", "/api/news/post-old/claim", &tokens.other, json!({}), 409).await;
    assert_eq!(answer["error"]["message"], "That news has expired.");
}

// Finding a player and their games (R6080000)

/// The `n`th seeded account's or match's id: a uuid, as both routes ask.
fn seeded_id(lead: &str, n: i64) -> String {
    format!("{lead}0000000-0000-4000-8000-{n:012}")
}

fn seed_person(app_data: &mut jackioh_server::db::fake::FakeData, id: &str, username: &str, extra: Value) {
    let mut input = json!({ "id": id, "status": "active", "username": username, "usernamePrompted": true });
    if let (Some(input), Value::Object(extra)) = (input.as_object_mut(), extra) {
        input.extend(extra);
    }
    app_data.seed_profile(input);
}

async fn players(app: &Arc<App>, token: &str, name: &str) -> Value {
    expect(app, "GET", &format!("/api/admin/players?name={name}"), token, Value::Null, 200).await
}

fn ids_of(list: &Value, key: &str, field: &str) -> Vec<String> {
    list[key]
        .as_array()
        .unwrap_or_else(|| panic!("a {key} list in {list}"))
        .iter()
        .map(|row| row[field].as_str().unwrap_or("").to_string())
        .collect()
}

#[tokio::test]
async fn r6080000_a_prefix_finds_people_whatever_its_case_and_the_answer_holds_no_email() {
    let (app, tokens) = admin_app(false).await;
    let banned = seeded_id("e", 1);
    let strasse = seeded_id("e", 2);
    {
        let mut data = fake_lock(&app).await;
        seed_person(&mut data, &banned, "Admin3", json!({ "status": "banned", "createdAt": 77 }));
        seed_person(&mut data, &seeded_id("b", 1), "AdminBot", json!({ "kind": "bot" }));
        seed_person(&mut data, &strasse, "Straße", json!({}));
    }
    q!(app, presence_touch(OTHER, 1_234));

    let found = players(&app, &tokens.dev, "aDM").await;
    assert_eq!(
        ids_of(&found, "players", "profileId"),
        vec![DEV.to_string(), OTHER.to_string(), banned.clone()]
    );
    assert_eq!(found["more"], false);
    let text = found.to_string();
    assert!(!text.contains("email") && !text.contains("@example.test"), "{found}");
    let other = &found["players"][1];
    // Every field, and no other (the object's keys in order).
    assert_eq!(
        other.as_object().map(|fields| fields.keys().cloned().collect::<Vec<_>>()),
        Some(
            ["banned", "createdAt", "lastSeenAt", "profileId", "rating", "username"]
                .map(str::to_string)
                .to_vec()
        ),
        "{other}"
    );
    assert_eq!(other["username"], "Admin2");
    assert_eq!(other["lastSeenAt"], 1_234);
    assert_eq!(other["banned"], false);
    assert_eq!(other["rating"]["constructed"]["rating"], json!(RATING_START));
    assert_eq!(other["rating"]["random"]["rating"], json!(RATING_START));
    let third = &found["players"][2];
    assert_eq!((third["banned"].clone(), third["createdAt"].clone()), (json!(true), json!(77)));
    assert_eq!(third["lastSeenAt"], Value::Null, "never seen");

    // R1434's fold: `STRAS` is a prefix of `Straße`'s key, `strasse`.
    let found = players(&app, &tokens.dev, "STRAS").await;
    assert_eq!(ids_of(&found, "players", "profileId"), vec![strasse]);
    assert!(ids_of(&players(&app, &tokens.dev, "adminb").await, "players", "profileId").is_empty());

    {
        let mut data = fake_lock(&app).await;
        for n in 0..=ADMIN_PLAYERS_PAGE {
            seed_person(&mut data, &seeded_id("f", n), &format!("Many{n}"), json!({}));
        }
    }
    let many = players(&app, &tokens.dev, "many").await;
    assert_eq!(many["players"].as_array().map(Vec::len), usize::try_from(ADMIN_PLAYERS_PAGE).ok());
    assert_eq!(many["more"], true);
}

#[tokio::test]
async fn r10222006_a_search_by_name_finds_handles_too() {
    let (app, tokens) = admin_app(false).await;
    {
        let mut data = fake_lock(&app).await;
        seed_person(&mut data, &seeded_id("d", 1), "Zed", json!({}));
        seed_person(&mut data, &seeded_id("d", 2), "Somebody @zed_2", json!({}));
    }
    for (typed, found) in [("zed", vec!["Somebody @zed_2", "Zed"]), ("@zed", vec!["Somebody @zed_2"])] {
        let answer = players(&app, &tokens.dev, typed).await;
        let names: Vec<&str> = answer["players"]
            .as_array()
            .expect("players")
            .iter()
            .filter_map(|player| player["username"].as_str())
            .collect();
        assert_eq!(names, found, "{typed}");
    }
}

#[tokio::test]
async fn r6080000_a_name_under_the_minimum_or_a_bare_tag_is_refused_writing_nothing() {
    let (app, tokens) = admin_app(false).await;
    let short = "A".repeat(ADMIN_PLAYERS_NAME_MIN_LENGTH - 1);
    for path in [
        "/api/admin/players".to_string(),
        "/api/admin/players?name=".to_string(),
        format!("/api/admin/players?name=%20{short}%20"),
        "/api/admin/players?name=Max%23".to_string(),
        "/api/admin/players?name=Max%23x".to_string(),
        "/api/admin/players?name=Max%230".to_string(),
        format!("/api/admin/players?name={short}%231"),
        format!("/api/admin/players?name={}", "a".repeat(300)),
    ] {
        let answer = expect(&app, "GET", &path, &tokens.dev, Value::Null, 400).await;
        assert_eq!(answer["error"]["code"], "bad_request", "{path}: {answer}");
    }
    let answer = expect(&app, "GET", "/api/admin/players?name=A", &tokens.dev, Value::Null, 400).await;
    assert!(
        answer["error"]["message"]
            .as_str()
            .is_some_and(|message| message.contains(&ADMIN_PLAYERS_NAME_MIN_LENGTH.to_string())),
        "{answer}"
    );
    // The floor is a username's: a two-character name is found.
    players(&app, &tokens.dev, "ad").await;
    assert_eq!(audit_rows(&app).await.len(), 1, "only the search that answered wrote a row");
}

#[tokio::test]
async fn r6080000_a_username_with_its_tag_finds_that_account_alone() {
    let (app, tokens) = admin_app(false).await;
    let (bare, tagged, default) = (seeded_id("e", 1), seeded_id("e", 2), seeded_id("e", 3));
    let default_name = {
        let mut data = fake_lock(&app).await;
        seed_person(&mut data, &bare, "Max", json!({}));
        seed_person(&mut data, &tagged, "Max", json!({}));
        data.seed_profile(json!({ "id": default, "status": "active" })).username()
    };
    assert!(default_name.starts_with("Player#"), "{default_name}");
    let found = players(&app, &tokens.dev, "max").await;
    assert_eq!(ids_of(&found, "players", "profileId"), vec![bare.clone(), tagged.clone()]);
    assert_eq!(found["players"][1]["username"], "Max#1");
    let found = players(&app, &tokens.dev, "MAX%231").await;
    assert_eq!(ids_of(&found, "players", "profileId"), vec![tagged]);
    let found = players(&app, &tokens.dev, &default_name.replace('#', "%23")).await;
    assert_eq!(ids_of(&found, "players", "profileId"), vec![default]);
    assert!(ids_of(&players(&app, &tokens.dev, "Max%239").await, "players", "profileId").is_empty());
}

/// When the first seeded match ended, epoch ms; each later one a minute after.
const FIRST_ENDED_AT: i64 = 1_760_000_000_000;
const MINUTE_MS: i64 = 60_000;

/// A finished 1v1 match the first seat won, its action log purged when `purged`.
async fn finished(app: &Arc<App>, id: &str, (p1, p2): (&str, &str), ended_at: i64, purged: bool) {
    let created_at = ended_at - MINUTE_MS / 2;
    let row: MatchRow = from(json!({
        "id": id,
        "seed": format!("seed-{id}"),
        "players": [p1, p2],
        "decks": [[], []],
        "catalogVersion": jackioh_cards::catalog_version(),
        "status": "live",
        "createdAt": created_at,
        "finishedAt": null,
        "clocks": to_json(&initial_clocks(created_at)),
    }));
    q!(app, matches_create(&row));
    if !purged {
        q!(
            app,
            matches_append_actions(&[MatchActionRow {
                match_id: id.to_string(),
                seq: 1,
                action: Action::new(ActionBody::Concede, PlayerId::P1, format!("nonce-{id}")),
                at: created_at,
            }])
        );
    }
    let result: ResultRow = from(json!({
        "matchId": id,
        "players": [p1, p2],
        "winnerProfileId": p1,
        "reason": "concede",
        "turns": 7,
        "endedAt": ended_at,
        "ratingBefore": [1000, 1000],
        "ratingAfter": [1000, 1000],
    }));
    q!(app, results_insert(&result));
    q!(app, matches_finish(id, ended_at));
}

#[tokio::test]
async fn r6080000_an_accounts_matches_are_its_own_newest_first_and_page_by_before() {
    let (app, tokens) = admin_app(false).await;
    let bot = seeded_id("b", 1);
    let third = seeded_id("e", 1);
    {
        let mut data = fake_lock(&app).await;
        seed_person(&mut data, &bot, "Botty", json!({ "kind": "bot" }));
        seed_person(&mut data, &third, "Third", json!({}));
    }
    let total = ADMIN_PLAYER_MATCHES_PAGE + 2;
    let mut own = Vec::new();
    for n in 0..total {
        let id = seeded_id("c", n);
        let seats = if n == total - 1 {
            (OTHER, bot.as_str())
        } else if n % 2 == 0 {
            (OTHER, DEV)
        } else {
            (DEV, OTHER)
        };
        finished(&app, &id, seats, FIRST_ENDED_AT + n * MINUTE_MS, n == total - 2).await;
        own.push(id);
    }
    finished(&app, &seeded_id("c", 900), (DEV, &third), FIRST_ENDED_AT + total * MINUTE_MS, false).await;
    own.reverse();

    let path = format!("/api/admin/players/{OTHER}/matches");
    let first = expect(&app, "GET", &path, &tokens.dev, Value::Null, 200).await;
    let page = usize::try_from(ADMIN_PLAYER_MATCHES_PAGE).expect("a page size");
    assert_eq!(ids_of(&first, "matches", "matchId"), own[..page].to_vec());
    let newest = &first["matches"][0];
    assert_eq!(
        newest,
        &json!({
            "matchId": own[0],
            "mode": null,
            "opponent": { "profileId": bot, "username": "Botty", "kind": "bot" },
            "result": "win",
            "endedAt": FIRST_ENDED_AT + (total - 1) * MINUTE_MS,
            "turns": 7,
            "logKept": true,
        })
    );
    let purged = &first["matches"][1];
    assert_eq!(purged["logKept"], false, "{purged}");
    assert_eq!(purged["result"], "loss", "{purged}");
    assert_eq!(purged["opponent"], json!({ "profileId": DEV, "username": "Admin1", "kind": "person" }));
    let next = first["nextBefore"].as_str().expect("a full page names its cursor").to_string();

    let second = expect(&app, "GET", &format!("{path}?before={next}"), &tokens.dev, Value::Null, 200).await;
    assert_eq!(ids_of(&second, "matches", "matchId"), own[page..].to_vec());
    assert_eq!(second["nextBefore"], Value::Null, "the last page names none");

    expect(&app, "GET", &format!("{path}?before=yesterday"), &tokens.dev, Value::Null, 400).await;
    let none =
        expect(&app, "GET", &format!("/api/admin/players/{third}/matches"), &tokens.dev, Value::Null, 200)
            .await;
    assert_eq!(ids_of(&none, "matches", "matchId"), vec![seeded_id("c", 900)]);
}

#[tokio::test]
async fn r6080000_each_lookup_writes_one_audit_row_and_a_refusal_none() {
    let (app, tokens) = admin_app(true).await;
    let dev = &tokens.dev_aal2;
    let id = seeded_id("c", 1);
    finished(&app, &id, (OTHER, DEV), FIRST_ENDED_AT, false).await;

    players(&app, dev, "%20Adm%20").await;
    let path = format!("/api/admin/players/{OTHER}/matches");
    expect(&app, "GET", &path, dev, Value::Null, 200).await;
    assert_eq!(audit_rows(&app).await.len(), 2);

    // Refused: a non-dev, no such account, an id that is not one, a
    // cursor no page answered, a name too short.
    expect(&app, "GET", &path, &tokens.other_aal2, Value::Null, 403).await;
    expect(&app, "GET", &format!("/api/admin/players/{}/matches", seeded_id("e", 9)), dev, Value::Null, 404)
        .await;
    expect(&app, "GET", "/api/admin/players/not-an-id/matches", dev, Value::Null, 404).await;
    expect(&app, "GET", &format!("{path}?before=1_2"), dev, Value::Null, 400).await;
    expect(&app, "GET", "/api/admin/players?name=a", dev, Value::Null, 400).await;

    let rows = audit_rows(&app).await;
    assert_eq!(rows.len(), 2, "{rows:?}");
    let (search, listed) = (&rows[0], &rows[1]);
    assert_eq!(search.profile_id.as_deref(), Some(DEV));
    assert_eq!(search.route, "GET /api/admin/players");
    assert_eq!(search.request, json!({ "name": "Adm" }));
    assert_eq!(search.before, Value::Null);
    assert_eq!(search.after, json!({ "answered": [DEV, OTHER] }));
    assert_eq!(listed.route, format!("GET /api/admin/players/{OTHER}/matches"));
    assert_eq!(listed.request, json!({ "profileId": OTHER, "before": null }));
    assert_eq!(listed.after, json!({ "answered": [id] }));
}

// What is in play now (R6023000)

const LIVE: &str = "/api/admin/live";

/// The dev's own account, as a seat or a watcher takes one.
fn dev_account(tokens: &Tokens) -> Account {
    Account { id: DEV.to_string(), name: "Admin1".to_string(), token: tokens.dev.clone() }
}

async fn live(app: &Arc<App>, tokens: &Tokens) -> Value {
    expect(app, "GET", LIVE, &tokens.dev, Value::Null, 200).await
}

fn entry<'a>(body: &'a Value, match_id: &str) -> &'a Value {
    body["matches"]
        .as_array()
        .and_then(|matches| matches.iter().find(|entry| entry["matchId"] == match_id))
        .unwrap_or_else(|| panic!("{match_id} is not listed: {body}"))
}

fn seats_of(entry: &Value) -> Vec<(String, String)> {
    entry["seats"]
        .as_array()
        .map(|seats| {
            seats
                .iter()
                .map(|seat| {
                    (
                        seat["name"].as_str().unwrap_or("?").to_string(),
                        seat["kind"].as_str().unwrap_or("?").to_string(),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

fn people(names: &[&Account]) -> Vec<(String, String)> {
    names.iter().map(|who| (who.name.clone(), "person".to_string())).collect()
}

/// An open socket and the frames sent it, kept so the channel stays open.
fn socket() -> (Socket, tokio::sync::mpsc::Receiver<SocketFrame>) {
    Socket::channel()
}

async fn concede(app: &Arc<App>, match_id: &str) {
    let actor = app.matches.get(match_id).expect("the match's actor");
    let reply = actor.submit(PlayerId::P1, "concede-1".to_string(), from(json!({ "type": "concede" }))).await;
    let reply = serde_json::to_value(&reply).expect("a reply");
    assert_eq!(reply["type"], "ack", "{reply}");
    for _ in 0..10 {
        actor.idle().await;
        tokio::task::yield_now().await;
    }
    assert!(actor.finished_at().is_some(), "the concession finished {match_id}");
}

#[tokio::test]
async fn r6023000_the_live_read_lists_two_live_matches_and_marks_a_finished_one() {
    let (app, tokens) = admin_app(false).await;
    let [ada, bea, cy, dee, eve, fay, wes] = [
        person(&app, 3, "Ada").await,
        person(&app, 4, "Bea").await,
        person(&app, 5, "Cy").await,
        person(&app, 6, "Dee").await,
        person(&app, 7, "Eve").await,
        person(&app, 8, "Fay").await,
        person(&app, 9, "Wes").await,
    ];
    start_live_match(&app, "m-live-1", &ada, &bea, true).await;
    start_live_match(&app, "m-live-2", &cy, &dee, false).await;
    start_live_match(&app, "m-done", &eve, &fay, false).await;
    concede(&app, "m-done").await;
    let (seat, _seat_frames) = socket();
    app.matches.attach(&app, "m-live-1", &ada.id, seat).await.expect("Ada's socket");
    let (watching, _watch_frames) = socket();
    app.matches
        .attach_watcher(&app, "m-live-1", &ada.id, &wes.id, &wes.name, watching)
        .await
        .expect("Wes watches Ada");

    let before = now_ms();
    let body = live(&app, &tokens).await;
    let matches = body["matches"].as_array().expect("matches");
    assert_eq!(matches.len(), 3, "{body}");
    let live_ids: Vec<&str> = matches
        .iter()
        .filter(|entry| entry["finished"] == false)
        .filter_map(|entry| entry["matchId"].as_str())
        .collect();
    assert_eq!(live_ids.len(), 2, "{body}");
    assert!(live_ids.contains(&"m-live-1") && live_ids.contains(&"m-live-2"), "{body}");

    let first = entry(&body, "m-live-1");
    assert_eq!(seats_of(first), people(&[&ada, &bea]));
    assert_eq!(first["mode"], "ranked");
    assert_eq!(first["watchers"], 1);
    let turn = app.matches.get("m-live-1").expect("the actor").engine_state().turn;
    assert_eq!(first["turn"], json!(turn));
    let started = first["startedAt"].as_i64().expect("startedAt");
    assert!(started <= before, "{first}");
    let since = first["sinceLastActionMs"].as_i64().expect("sinceLastActionMs");
    assert!((0..=now_ms() - started).contains(&since), "{first}");

    let second = entry(&body, "m-live-2");
    assert_eq!(seats_of(second), people(&[&cy, &dee]));
    assert_eq!(second["mode"], "casual");
    assert_eq!(second["watchers"], 0);

    let done = entry(&body, "m-done");
    assert_eq!(done["finished"], true, "{done}");
    assert_eq!(seats_of(done), people(&[&eve, &fay]));

    assert_eq!(body["sockets"], json!({ "social": 0, "match": 1, "watch": 1 }));
    assert_eq!(body["yourSockets"], json!({ "social": 0, "match": 0, "watch": 0 }));
}

#[tokio::test]
async fn r6023000_a_match_entry_holds_exactly_the_listed_fields() {
    let (app, tokens) = admin_app(false).await;
    let (ada, bea) = (person(&app, 3, "Ada").await, person(&app, 4, "Bea").await);
    start_live_match(&app, "m-fields", &ada, &bea, true).await;
    let body = live(&app, &tokens).await;
    let keys = |value: &Value| -> Vec<String> {
        let mut keys: Vec<String> = value.as_object().expect("an object").keys().cloned().collect();
        keys.sort();
        keys
    };
    assert_eq!(keys(&body), ["matches", "online", "queues", "sockets", "yourSockets"]);
    let found = entry(&body, "m-fields");
    assert_eq!(
        keys(found),
        ["finished", "matchId", "mode", "seats", "sinceLastActionMs", "startedAt", "turn", "watchers"]
    );
    for seat in found["seats"].as_array().expect("seats") {
        assert_eq!(keys(seat), ["kind", "name"]);
    }
    let text = body.to_string();
    for hidden in ["seed-m-fields", "example.test", "deck", "hand", "view", ada.id.as_str(), bea.id.as_str()]
    {
        assert!(!text.contains(hidden), "the answer carries {hidden}: {text}");
    }
}

#[tokio::test]
async fn r6023000_a_bot_seat_is_marked_and_two_bots_read_bot_vs_bot() {
    let (app, tokens) = admin_app(false).await;
    let ada = person(&app, 3, "Ada").await;
    let mut bots = Vec::new();
    for id in ["bot-6023-a", "bot-6023-b", "bot-6023-c"] {
        bot(&app, id, 1500.0).await;
        let name = q!(app, profiles_get_by_id(id)).expect("the bot's profile").username();
        bots.push(Account { id: id.to_string(), name, token: String::new() });
    }
    start_live_match(&app, "m-person-bot", &ada, &bots[0], true).await;
    start_live_match(&app, "m-bot-bot", &bots[1], &bots[2], true).await;
    let body = live(&app, &tokens).await;

    let against = entry(&body, "m-person-bot");
    assert_eq!(against["mode"], "ranked");
    assert_eq!(
        seats_of(against),
        vec![(ada.name.clone(), "person".to_string()), (bots[0].name.clone(), "bot".to_string())]
    );
    let grind = entry(&body, "m-bot-bot");
    assert_eq!(grind["mode"], "botVsBot");
    assert_eq!(
        seats_of(grind),
        vec![(bots[1].name.clone(), "bot".to_string()), (bots[2].name.clone(), "bot".to_string())]
    );
    assert_eq!(body["sockets"]["match"], 0, "a bot holds no socket: {body}");
}

#[tokio::test]
async fn r8803000_a_token_seat_reads_bot_in_the_live_list() {
    let (app, tokens) = admin_app(false).await;
    let [ada, bea, cy] =
        [person(&app, 3, "Ada").await, person(&app, 4, "Bea").await, person(&app, 5, "Cy").await];
    start_token_match(&app, "m-token", [&ada, &bea], (true, false)).await;
    start_token_match(&app, "m-tokens", [&cy, &person(&app, 6, "Dee").await], (true, true)).await;
    let body = live(&app, &tokens).await;
    let kinds =
        |id: &str| -> Vec<String> { seats_of(entry(&body, id)).into_iter().map(|seat| seat.1).collect() };
    assert_eq!(seats_of(entry(&body, "m-token"))[0].0, ada.name, "the seat keeps its owner's name");
    assert_eq!(kinds("m-token"), ["bot", "person"]);
    assert_eq!(kinds("m-tokens"), ["bot", "bot"]);
    // R6023000: `botVsBot` is two ladder bots.
    assert_eq!(entry(&body, "m-tokens")["mode"], "casual");
}

#[tokio::test]
async fn r6023000_the_callers_own_sockets_are_counted_apart() {
    let (app, tokens) = admin_app(false).await;
    let dev = dev_account(&tokens);
    let (ada, bea) = (person(&app, 3, "Ada").await, person(&app, 4, "Bea").await);
    start_live_match(&app, "m-dev", &dev, &ada, false).await;
    start_live_match(&app, "m-other", &bea, &person(&app, 5, "Cy").await, false).await;
    let (mine, _mine_frames) = socket();
    app.matches.attach(&app, "m-dev", DEV, mine).await.expect("the dev's seat");
    let (theirs, _theirs_frames) = socket();
    app.matches.attach(&app, "m-dev", &ada.id, theirs).await.expect("Ada's seat");
    let (watching, _watch_frames) = socket();
    app.matches
        .attach_watcher(&app, "m-other", &bea.id, DEV, &dev.name, watching)
        .await
        .expect("the dev watches");

    let body = live(&app, &tokens).await;
    assert_eq!(body["sockets"], json!({ "social": 0, "match": 2, "watch": 1 }));
    assert_eq!(body["yourSockets"], json!({ "social": 0, "match": 1, "watch": 1 }));
}

#[tokio::test]
async fn r6023000_queues_count_open_tickets_by_mode_and_online_counts_the_presence_window() {
    let (app, tokens) = admin_app(false).await;
    let now = now_ms();
    let ticket = |n: u32, mode: &str, status: &str, waited: i64| {
        from::<jackioh_server::db::store::Ticket>(json!({
            "id": format!("ticket-{n}"),
            "profileId": format!("profile-{n}"),
            "rating": 1500,
            "mode": mode,
            "deck": [],
            "catalogVersion": "v",
            "enqueuedAt": now - waited,
            "status": status,
        }))
    };
    {
        let mut fake = fake_lock(&app).await;
        fake.tables.tickets.extend([
            ticket(1, "bo1", "open", 4_000),
            ticket(2, "bo1", "open", 9_000),
            ticket(3, "random", "open", 2_000),
            ticket(4, "bo1", "matched", 60_000),
            ticket(5, "bo3", "cancelled", 60_000),
        ]);
    }
    q!(app, presence_touch(DEV, now));
    q!(app, presence_touch(OTHER, now - 1_000));
    q!(app, presence_touch("seen-long-ago", now - PRESENCE_TTL_MS - 60_000));

    let body = live(&app, &tokens).await;
    let after = now_ms();
    assert_eq!(body["online"], 2, "{body}");
    let queues = body["queues"].as_array().expect("queues");
    let modes: Vec<(&str, i64)> = queues
        .iter()
        .map(|queue| (queue["mode"].as_str().unwrap_or("?"), queue["depth"].as_i64().unwrap_or(-1)))
        .collect();
    assert_eq!(modes, [("bo1", 2), ("bo3", 0), ("random", 1)]);
    let longest = |index: usize| queues[index]["longestWaitMs"].as_i64().expect("a wait");
    assert!((9_000..=9_000 + after - now).contains(&longest(0)), "{body}");
    assert_eq!(queues[1]["longestWaitMs"], Value::Null);
    assert!((2_000..=2_000 + after - now).contains(&longest(2)), "{body}");
}

#[tokio::test]
async fn r6023000_a_live_duos_game_reads_as_duos() {
    let (app, tokens) = admin_app(false).await;
    let (ada, bea) = (person(&app, 3, "Ada").await, person(&app, 4, "Bea").await);
    let match_id = duos_match(&app, &ada, &bea).await;
    let body = live(&app, &tokens).await;
    let found = entry(&body, &match_id);
    assert_eq!(found["mode"], "duos");
    assert_eq!(found["finished"], false);
    assert_eq!(
        seats_of(found),
        vec![
            (ada.name.clone(), "person".to_string()),
            (bea.name.clone(), "person".to_string()),
            ("AI".to_string(), "ai".to_string()),
        ]
    );
}

// One game opened from a seat, live or as its replay (R6024000)

mod r6024000_one_game_opened {
    use std::time::Duration;

    use jackioh_server::config::{ADMIN_GAME_AUDIT_WINDOW_MS, SPECTATE_DELAY_MS};
    use jackioh_server::social::watch::{WatchHello, may_watch};

    use super::*;
    use crate::support::socket::{FakeSocket, create_fake_socket, settle};

    const SLACK: Duration = Duration::from_secs(1);

    fn ms(value: i64) -> Duration {
        Duration::from_millis(u64::try_from(value).expect("a duration fits a u64"))
    }

    fn live_path(match_id: &str, seat: &str) -> String {
        format!("/api/admin/matches/{match_id}?seat={seat}")
    }

    fn replay_path(match_id: &str, seat: &str) -> String {
        format!("/api/admin/replays/{match_id}?seat={seat}")
    }

    /// A live 1v1 match of two strangers to the dev, each seat attached on a fake socket.
    struct Game {
        app: Arc<App>,
        tokens: Tokens,
        match_id: String,
        ada: Account,
        bea: Account,
        p1: FakeSocket,
        p2: FakeSocket,
    }

    async fn game() -> Game {
        let (app, tokens) = admin_app(false).await;
        let (ada, bea) = (person(&app, 3, "Ada").await, person(&app, 4, "Bea").await);
        let match_id = "m-opened".to_string();
        start_live_match(&app, &match_id, &ada, &bea, false).await;
        let (p1, p2) = (create_fake_socket(), create_fake_socket());
        app.matches.attach(&app, &match_id, &ada.id, p1.socket()).await.expect("Ada attaches");
        app.matches.attach(&app, &match_id, &bea.id, p2.socket()).await.expect("Bea attaches");
        settle().await;
        Game { app, tokens, match_id, ada, bea, p1, p2 }
    }

    impl Game {
        async fn read(&self, seat: &str) -> Value {
            expect(&self.app, "GET", &live_path(&self.match_id, seat), &self.tokens.dev, Value::Null, 200)
                .await
        }

        async fn read_replay(&self, seat: &str) -> Value {
            expect(&self.app, "GET", &replay_path(&self.match_id, seat), &self.tokens.dev, Value::Null, 200)
                .await
        }

        async fn keep_both(&self) {
            for (socket, nonce) in [(&self.p1, "keep-p1"), (&self.p2, "keep-p2")] {
                let keep = hand_ids(&last_view_of(socket));
                socket.receive_json(json!({
                    "type": "action",
                    "action": { "type": "mulligan", "keep": keep, "nonce": nonce },
                }));
                settle().await;
            }
        }
    }

    fn last_view_of(socket: &FakeSocket) -> Value {
        socket.of_type("view").last().map(|frame| frame["view"].clone()).expect("the seat has a view")
    }

    fn hand_ids(view: &Value) -> Vec<Value> {
        view["you"]["hand"]
            .as_array()
            .map(|hand| hand.iter().map(|card| card["instanceId"].clone()).collect())
            .unwrap_or_default()
    }

    /// Every `instanceId` anywhere in `value`.
    fn instance_ids(value: &Value, into: &mut Vec<Value>) {
        match value {
            Value::Object(fields) => {
                for (key, field) in fields {
                    if key == "instanceId" {
                        into.push(field.clone());
                    }
                    instance_ids(field, into);
                }
            }
            Value::Array(items) => items.iter().for_each(|item| instance_ids(item, into)),
            _ => {}
        }
    }

    async fn game_rows(app: &App) -> Vec<(String, Value)> {
        audit_rows(app).await.into_iter().map(|row| (row.route, row.request)).collect()
    }

    #[tokio::test(start_paused = true)]
    async fn r6024000_a_dev_reads_a_strangers_live_match_from_one_seat_spectate_delay_ms_behind() {
        let g = game().await;
        let early = g.read("p1").await;
        assert_eq!(
            early,
            json!({ "matchId": g.match_id, "seat": "p1", "finished": false, "behindMs": null, "view": null }),
            "no view is SPECTATE_DELAY_MS old yet"
        );

        tokio::time::sleep(ms(SPECTATE_DELAY_MS) + SLACK).await;
        let first = g.read("p1").await;
        assert_eq!(first["view"]["viewer"], "p1", "{first}");
        assert_eq!(first["view"]["phase"], "mulligan", "{first}");
        assert_eq!(hand_ids(&first["view"]), hand_ids(&last_view_of(&g.p1)), "the seat's own hand");
        assert!(first["behindMs"].as_i64().is_some_and(|behind| behind >= SPECTATE_DELAY_MS), "{first}");
        assert!(first.get("legal").is_none(), "only the view: {first}");

        g.keep_both().await;
        assert_eq!(last_view_of(&g.p1)["phase"], "main");
        let stale = g.read("p1").await;
        assert_eq!(stale["view"]["phase"], "mulligan", "the old view stands until the delay: {stale}");

        tokio::time::sleep(ms(SPECTATE_DELAY_MS) - SLACK).await;
        let still = g.read("p1").await;
        assert_eq!(still["view"]["phase"], "mulligan", "{still}");

        tokio::time::sleep(SLACK + SLACK).await;
        let caught_up = g.read("p1").await;
        assert_eq!(caught_up["view"]["phase"], "main", "{caught_up}");
        assert_eq!(hand_ids(&caught_up["view"]), hand_ids(&last_view_of(&g.p1)));
        assert!(caught_up["behindMs"].as_i64().is_some_and(|behind| behind >= SPECTATE_DELAY_MS));
        assert_eq!(caught_up["finished"], false);
    }

    #[tokio::test(start_paused = true)]
    async fn r6024000_a_seat_view_holds_nothing_of_the_other_seats_hand() {
        let g = game().await;
        g.keep_both().await;
        tokio::time::sleep(ms(SPECTATE_DELAY_MS) + SLACK).await;
        let theirs = hand_ids(&last_view_of(&g.p2));
        assert!(!theirs.is_empty(), "Bea holds cards");
        let read = g.read("p1").await;
        let mut seen = Vec::new();
        instance_ids(&read, &mut seen);
        assert!(!seen.is_empty(), "the view shows cards: {read}");
        for card in &theirs {
            assert!(!seen.contains(card), "Bea's {card} is in the p1 read: {read}");
        }
        let other = g.read("p2").await;
        assert_eq!(other["view"]["viewer"], "p2", "{other}");
        assert_eq!(hand_ids(&other["view"]), theirs, "p2's read is Bea's own hand");
    }

    #[tokio::test(start_paused = true)]
    async fn r6024000_a_dev_seated_in_the_match_is_refused_on_both_routes() {
        let (app, tokens) = admin_app(false).await;
        let bea = person(&app, 4, "Bea").await;
        start_live_match(&app, "m-seated", &dev_account(&tokens), &bea, false).await;
        tokio::time::sleep(ms(SPECTATE_DELAY_MS) + SLACK).await;
        for seat in ["p1", "p2"] {
            let refused =
                expect(&app, "GET", &live_path("m-seated", seat), &tokens.dev, Value::Null, 403).await;
            assert_eq!(refused["error"]["code"], "forbidden", "{refused}");
            assert!(
                refused["error"]["message"].as_str().is_some_and(|text| text.contains("seat")),
                "{refused}"
            );
        }
        concede(&app, "m-seated").await;
        for seat in ["p1", "p2"] {
            let refused =
                expect(&app, "GET", &replay_path("m-seated", seat), &tokens.dev, Value::Null, 403).await;
            assert_eq!(refused["error"]["code"], "forbidden", "{refused}");
        }
        // Its own seat's replay it reads as any player does.
        expect(&app, "GET", "/api/replays/m-seated", &tokens.dev, Value::Null, 200).await;
        assert!(audit_rows(&app).await.is_empty(), "a refusal writes no row");
    }

    #[tokio::test(start_paused = true)]
    async fn r6024000_a_non_dev_gets_403_on_both_routes() {
        let g = game().await;
        tokio::time::sleep(ms(SPECTATE_DELAY_MS) + SLACK).await;
        for token in [&g.tokens.other, &g.tokens.other_aal2, &g.ada.token] {
            let answer = expect(&g.app, "GET", &live_path(&g.match_id, "p1"), token, Value::Null, 403).await;
            assert_eq!(answer["error"]["code"], "forbidden", "{answer}");
        }
        concede(&g.app, &g.match_id).await;
        for token in [&g.tokens.other, &g.tokens.other_aal2, &g.ada.token] {
            let answer =
                expect(&g.app, "GET", &replay_path(&g.match_id, "p2"), token, Value::Null, 403).await;
            assert_eq!(answer["error"]["code"], "forbidden", "{answer}");
        }
        assert!(audit_rows(&g.app).await.is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn r6024000_the_players_watch_and_replay_routes_answer_as_before() {
        let g = game().await;
        let hello = WatchHello { match_id: g.match_id.clone(), friend_id: g.ada.id.clone() };
        let allowed = may_watch(&g.app, DEV, &hello).await.expect("the store answers");
        assert!(allowed.is_none(), "a dev who is not Ada's friend may not watch her");
        g.read("p1").await;
        let allowed = may_watch(&g.app, DEV, &hello).await.expect("the store answers");
        assert!(allowed.is_none(), "nor after reading the game here");

        concede(&g.app, &g.match_id).await;
        let cy = person(&g.app, 5, "Cy").await;
        let replay = format!("/api/replays/{}", g.match_id);
        for token in [&g.tokens.dev, &cy.token] {
            let answer = expect(&g.app, "GET", &replay, token, Value::Null, 404).await;
            assert_eq!(answer["error"]["code"], "not_found", "{answer}");
        }
        let own = expect(&g.app, "GET", &replay, &g.ada.token, Value::Null, 200).await;
        assert_eq!(own["matchId"], json!(g.match_id));
        assert_eq!(own["steps"][0]["view"]["viewer"], "p1", "{own}");
    }

    #[tokio::test(start_paused = true)]
    async fn r6024000_repeated_reads_inside_the_window_write_one_audit_row_per_seat() {
        let g = game().await;
        let live_route = format!("GET /api/admin/matches/{}", g.match_id);
        let replay_route = format!("GET /api/admin/replays/{}", g.match_id);
        let request = |seat: &str| json!({ "matchId": g.match_id, "seat": seat });
        for _ in 0..3 {
            g.read("p1").await;
            tokio::time::sleep(SLACK).await;
        }
        assert_eq!(game_rows(&g.app).await, vec![(live_route.clone(), request("p1"))]);
        let row = &audit_rows(&g.app).await[0];
        assert_eq!(row.profile_id.as_deref(), Some(DEV));
        g.read("p2").await;
        g.read("p1").await;
        g.read("p2").await;
        assert_eq!(
            game_rows(&g.app).await,
            vec![(live_route.clone(), request("p1")), (live_route.clone(), request("p2"))],
            "the other seat writes its own row"
        );

        concede(&g.app, &g.match_id).await;
        g.read_replay("p1").await;
        g.read_replay("p1").await;
        let rows = game_rows(&g.app).await;
        assert_eq!(rows.len(), 3, "{rows:?}");
        assert_eq!(rows[2], (replay_route.clone(), request("p1")), "the replay writes its own row");
        let audit = expect(&g.app, "GET", "/api/admin/audit", &g.tokens.dev, Value::Null, 200).await;
        assert_eq!(audit["actions"].as_array().map(Vec::len), Some(3), "the Audit tab lists them: {audit}");

        tokio::time::sleep(ms(ADMIN_GAME_AUDIT_WINDOW_MS) + SLACK).await;
        g.read_replay("p1").await;
        g.read_replay("p1").await;
        let rows = game_rows(&g.app).await;
        assert_eq!(rows.len(), 4, "past the window, one row more: {rows:?}");
        assert_eq!(rows[3], (replay_route, request("p1")));
    }

    #[tokio::test(start_paused = true)]
    async fn r6024000_a_devs_reads_leave_the_watcher_count_and_the_players_frames_alone() {
        let g = game().await;
        let frames_before = (g.p1.of_type("watchers").len(), g.p2.of_type("watchers").len());
        tokio::time::sleep(ms(SPECTATE_DELAY_MS) + SLACK).await;
        for seat in ["p1", "p2", "p1"] {
            g.read(seat).await;
        }
        g.keep_both().await;
        tokio::time::sleep(ms(SPECTATE_DELAY_MS) + SLACK).await;
        g.read("p1").await;
        settle().await;
        let actor = g.app.matches.get(&g.match_id).expect("the actor");
        assert_eq!(actor.watcher_count(), 0);
        let body = live(&g.app, &g.tokens).await;
        assert_eq!(entry(&body, &g.match_id)["watchers"], 0, "{body}");
        assert_eq!(body["sockets"]["watch"], 0, "{body}");
        assert_eq!(
            (g.p1.of_type("watchers").len(), g.p2.of_type("watchers").len()),
            frames_before,
            "no watchers frame reaches a seat"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn r6024000_a_replay_page_from_a_seat_is_that_seats_own_page() {
        let g = game().await;
        let conflict =
            expect(&g.app, "GET", &replay_path(&g.match_id, "p2"), &g.tokens.dev, Value::Null, 409).await;
        assert_eq!(conflict["error"]["code"], "conflict", "{conflict}");
        let unknown = expect(
            &g.app,
            "GET",
            &replay_path("d0000000-0000-4000-8000-000000602400", "p1"),
            &g.tokens.dev,
            Value::Null,
            404,
        )
        .await;
        assert_eq!(unknown["error"]["code"], "not_found", "{unknown}");
        g.keep_both().await;
        concede(&g.app, &g.match_id).await;

        let devs = g.read_replay("p2").await;
        let beas =
            expect(&g.app, "GET", &format!("/api/replays/{}", g.match_id), &g.bea.token, Value::Null, 200)
                .await;
        assert_eq!(devs, beas, "the dev's p2 page is Bea's own");
        assert_eq!(devs["steps"][0]["view"]["viewer"], "p2", "{devs}");
        let adas =
            expect(&g.app, "GET", &format!("/api/replays/{}", g.match_id), &g.ada.token, Value::Null, 200)
                .await;
        assert_eq!(g.read_replay("p1").await, adas, "and p1's is Ada's");

        let total = devs["total"].as_u64().expect("a total");
        let past = format!("{}&from={total}", replay_path(&g.match_id, "p1"));
        expect(&g.app, "GET", &past, &g.tokens.dev, Value::Null, 400).await;
    }

    #[tokio::test(start_paused = true)]
    async fn r6024000_a_match_not_in_memory_and_a_duos_game_answer_404() {
        let g = game().await;
        let unknown =
            expect(&g.app, "GET", &live_path("m-nowhere", "p1"), &g.tokens.dev, Value::Null, 404).await;
        assert_eq!(unknown["error"]["code"], "not_found", "{unknown}");
        for seat in ["", "p3", "P1"] {
            let path = format!("/api/admin/matches/{}?seat={seat}", g.match_id);
            expect(&g.app, "GET", &path, &g.tokens.dev, Value::Null, 400).await;
        }
        expect(&g.app, "GET", &format!("/api/admin/matches/{}", g.match_id), &g.tokens.dev, Value::Null, 400)
            .await;

        g.app.matches.stop(&g.match_id).await;
        let gone =
            expect(&g.app, "GET", &live_path(&g.match_id, "p1"), &g.tokens.dev, Value::Null, 404).await;
        assert_eq!(gone["error"]["code"], "not_found", "a match let go is not held: {gone}");

        let duos = duos_match(&g.app, &g.ada, &g.bea).await;
        assert!(entry(&live(&g.app, &g.tokens).await, &duos)["mode"] == "duos");
        for path in [live_path(&duos, "p1"), replay_path(&duos, "p1")] {
            let answer = expect(&g.app, "GET", &path, &g.tokens.dev, Value::Null, 404).await;
            assert_eq!(answer["error"]["code"], "not_found", "{path}: {answer}");
        }
        assert!(audit_rows(&g.app).await.is_empty(), "a refusal writes no row");
    }

    #[tokio::test(start_paused = true)]
    async fn r6024000_a_finished_coop_id_at_the_admin_replay_route_answers_the_1v1_scope() {
        let (app, tokens) = admin_app(false).await;
        let (ada, bea) = (person(&app, 3, "Ada").await, person(&app, 4, "Bea").await);
        let duos = duos_match(&app, &ada, &bea).await;
        store!(app, t => t.duos_matches_finish(&duos, &json!({ "outcome": "draw" }), now_ms()).await.expect("finish"));
        let answer = expect(&app, "GET", &replay_path(&duos, "p1"), &tokens.dev, Value::Null, 404).await;
        assert_eq!(answer["error"]["code"], "not_found", "{answer}");
        assert!(
            answer["error"]["message"].as_str().is_some_and(|text| text.contains("1v1")),
            "a co-op id names the dashboard's 1v1-only scope, not a missing replay: {answer}"
        );

        let unknown = expect(
            &app,
            "GET",
            &replay_path("d0000000-0000-4000-8000-000000602401", "p1"),
            &tokens.dev,
            Value::Null,
            404,
        )
        .await;
        assert_eq!(unknown["error"]["code"], "not_found", "{unknown}");
        assert_eq!(unknown["error"]["message"], "no such replay", "{unknown}");
        assert!(audit_rows(&app).await.is_empty(), "a refusal writes no row");
    }
}

// One co-op game opened from a seat, live or as its finished replay (R7676000, R7676001)

mod duos_opens {
    use std::time::Duration;

    use jackioh_engine::wire::{DuosActionBody, DuosSeat};
    use jackioh_server::config::{ADMIN_GAME_AUDIT_WINDOW_MS, SPECTATE_DELAY_MS};
    use jackioh_server::duos::registry::registry;

    use super::*;
    use crate::support::socket::settle;

    const SLACK: Duration = Duration::from_secs(1);

    fn ms(value: i64) -> Duration {
        Duration::from_millis(u64::try_from(value).expect("a duration fits a u64"))
    }

    fn live_path(match_id: &str, seat: &str) -> String {
        format!("/api/admin/duos/matches/{match_id}?seat={seat}")
    }

    fn replay_path(match_id: &str, seat: &str) -> String {
        format!("/api/admin/duos/replays/{match_id}?seat={seat}&from=0")
    }

    const SEATS: [&str; 4] = ["a1", "a2", "b1", "b2"];

    /// A 2v2 of `lobby`'s four, started by its first: the match id, and the account at each of [`SEATS`]
    /// read from the row, since the seed's coin picks which lobby pair is team A (R3731001).
    async fn versus_match<'a>(app: &Arc<App>, lobby: [&'a Account; 4]) -> (String, [&'a Account; 4]) {
        jackioh_cards::register_all();
        let host = &lobby[0].token;
        let created = expect(app, "POST", "/api/lobbies", host, json!({ "format": "2v2" }), 201).await;
        let code = created["code"].as_str().expect("a lobby code").to_string();
        for (n, who) in lobby.iter().enumerate() {
            let enter = (n > 0).then(|| ("enter", json!({})));
            let verbs = enter
                .into_iter()
                .chain([("pick", json!({ "random": true })), ("ready", json!({ "ready": true }))]);
            for (verb, body) in verbs {
                let (status, answer) =
                    api(app, "POST", &format!("/api/lobbies/{code}/{verb}"), &who.token, body).await;
                assert!(status == 200 || status == 204, "{verb}: {status} {answer}");
            }
        }
        let start = format!("/api/lobbies/{code}/start");
        let started = expect(app, "POST", &start, host, json!({ "seed": "seed-r7676001" }), 200).await;
        let match_id = started["matchId"].as_str().expect("a match id").to_string();
        let mut tx = app.db.begin(None).await.expect("a transaction");
        let row = tx.duos_matches_get(&match_id).await.expect("the read").expect("the 2v2's row");
        tx.commit().await.expect("the commit");
        let seated = [&row.a1, &row.a2, &row.b1, &row.b2]
            .map(|id| *lobby.iter().find(|who| who.id == *id).expect("a lobby member at each seat"));
        (match_id, seated)
    }

    /// Both people concede through the live actor, which ends the match (B11).
    async fn finish_duos(app: &Arc<App>, match_id: &str) {
        let actor = registry(app).get(match_id).expect("the live actor");
        for (seat, nonce) in [(DuosSeat::A1, "a1-concede"), (DuosSeat::A2, "a2-concede")] {
            let answer = actor.submit(seat, nonce.to_string(), DuosActionBody::Concede).await;
            let answer = serde_json::to_value(&answer).expect("a reply");
            assert_eq!(answer["type"], "ack", "{answer}");
        }
        settle().await;
        assert!(actor.is_finished(), "the result is written");
    }

    async fn game_rows(app: &App) -> Vec<(String, Value)> {
        audit_rows(app).await.into_iter().map(|row| (row.route, row.request)).collect()
    }

    #[tokio::test(start_paused = true)]
    async fn r7676000_a_dev_reads_a_live_duos_seat_delayed_with_behind_ms() {
        let (app, tokens) = admin_app(false).await;
        let (ada, bea) = (person(&app, 3, "Ada").await, person(&app, 4, "Bea").await);
        let match_id = duos_match(&app, &ada, &bea).await;
        let early = expect(&app, "GET", &live_path(&match_id, "a1"), &tokens.dev, Value::Null, 200).await;
        assert_eq!(
            early,
            json!({ "matchId": match_id, "seat": "a1", "finished": false, "behindMs": null, "view": null }),
            "no view is SPECTATE_DELAY_MS old yet"
        );

        tokio::time::sleep(ms(SPECTATE_DELAY_MS) + SLACK).await;
        let first = expect(&app, "GET", &live_path(&match_id, "a1"), &tokens.dev, Value::Null, 200).await;
        assert_eq!(first["seat"], "a1", "{first}");
        assert_eq!(first["view"]["seat"], "a1", "{first}");
        assert_eq!(first["view"]["round"], 0, "the mulligans are still open: {first}");
        assert!(first["behindMs"].as_i64().is_some_and(|behind| behind >= SPECTATE_DELAY_MS), "{first}");
        assert_eq!(first["finished"], false, "{first}");
        assert!(first.get("legal").is_none(), "only the view: {first}");
        let hand = first["view"]["own"]["you"]["hand"].as_array().expect("a1's own hand");
        assert!(!hand.is_empty(), "a1's own hand: {first}");
        assert!(
            first["view"].get("teammate").is_some_and(|teammate| teammate.is_object()),
            "the teammate's duel is visible by design (§13.6): {first}"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn r7676000_a_dev_seated_in_a_duos_game_is_refused_and_unknown_ids_404() {
        let (app, tokens) = admin_app(false).await;
        let bea = person(&app, 4, "Bea").await;
        let match_id = duos_match(&app, &dev_account(&tokens), &bea).await;
        for seat in ["a1", "a2"] {
            let refused =
                expect(&app, "GET", &live_path(&match_id, seat), &tokens.dev, Value::Null, 403).await;
            assert_eq!(refused["error"]["code"], "forbidden", "{refused}");
            assert!(
                refused["error"]["message"].as_str().is_some_and(|text| text.contains("seat")),
                "{refused}"
            );
        }
        finish_duos(&app, &match_id).await;
        for seat in ["a1", "a2"] {
            let refused =
                expect(&app, "GET", &replay_path(&match_id, seat), &tokens.dev, Value::Null, 403).await;
            assert_eq!(refused["error"]["code"], "forbidden", "{refused}");
        }
        // Its own seat's finished replay it reads as any player does.
        expect(&app, "GET", &format!("/api/duos/matches/{match_id}/replay"), &tokens.dev, Value::Null, 200)
            .await;
        assert!(audit_rows(&app).await.is_empty(), "a refusal writes no row");

        let (ada, cy) = (person(&app, 3, "Ada").await, person(&app, 5, "Cy").await);
        let strangers = duos_match(&app, &ada, &cy).await;
        // An AI-team seat answers what an unknown id answers, where the dashboard never asks for one.
        for path in [
            live_path(&strangers, "b1"),
            live_path("d0000000-0000-4000-8000-000000767600", "a1"),
            replay_path("d0000000-0000-4000-8000-000000767600", "a1"),
        ] {
            let answer = expect(&app, "GET", &path, &tokens.dev, Value::Null, 404).await;
            assert_eq!(answer["error"]["code"], "not_found", "{path}: {answer}");
        }
        for seat in ["", "c1", "A1", "p1"] {
            let path = format!("/api/admin/duos/matches/{}?seat={seat}", strangers);
            expect(&app, "GET", &path, &tokens.dev, Value::Null, 400).await;
        }
        expect(&app, "GET", &format!("/api/admin/duos/matches/{strangers}"), &tokens.dev, Value::Null, 400)
            .await;

        // A match let go is not held, even with its store row: no actor is rebuilt.
        registry(&app).stop(&strangers).await;
        let gone = expect(&app, "GET", &live_path(&strangers, "a1"), &tokens.dev, Value::Null, 404).await;
        assert_eq!(gone["error"]["code"], "not_found", "a match let go is not held: {gone}");
        assert!(audit_rows(&app).await.is_empty(), "a refusal writes no row");
    }

    #[tokio::test(start_paused = true)]
    async fn r7676000_repeated_duos_reads_write_one_audit_row_per_seat() {
        let (app, tokens) = admin_app(false).await;
        let (ada, bea) = (person(&app, 3, "Ada").await, person(&app, 4, "Bea").await);
        let match_id = duos_match(&app, &ada, &bea).await;
        let live_route = format!("GET /api/admin/duos/matches/{match_id}");
        let replay_route = format!("GET /api/admin/duos/replays/{match_id}");
        let request = |seat: &str| json!({ "matchId": match_id, "seat": seat });
        for _ in 0..3 {
            expect(&app, "GET", &live_path(&match_id, "a1"), &tokens.dev, Value::Null, 200).await;
            tokio::time::sleep(SLACK).await;
        }
        assert_eq!(game_rows(&app).await, vec![(live_route.clone(), request("a1"))]);
        let row = &audit_rows(&app).await[0];
        assert_eq!(row.profile_id.as_deref(), Some(DEV));
        expect(&app, "GET", &live_path(&match_id, "a2"), &tokens.dev, Value::Null, 200).await;
        expect(&app, "GET", &live_path(&match_id, "a1"), &tokens.dev, Value::Null, 200).await;
        expect(&app, "GET", &live_path(&match_id, "a2"), &tokens.dev, Value::Null, 200).await;
        assert_eq!(
            game_rows(&app).await,
            vec![(live_route.clone(), request("a1")), (live_route.clone(), request("a2"))],
            "the other seat writes its own row"
        );

        finish_duos(&app, &match_id).await;
        expect(&app, "GET", &replay_path(&match_id, "a1"), &tokens.dev, Value::Null, 200).await;
        expect(&app, "GET", &replay_path(&match_id, "a1"), &tokens.dev, Value::Null, 200).await;
        let rows = game_rows(&app).await;
        assert_eq!(rows.len(), 3, "{rows:?}");
        assert_eq!(rows[2], (replay_route.clone(), request("a1")), "the replay writes its own row");

        tokio::time::sleep(ms(ADMIN_GAME_AUDIT_WINDOW_MS) + SLACK).await;
        expect(&app, "GET", &replay_path(&match_id, "a1"), &tokens.dev, Value::Null, 200).await;
        expect(&app, "GET", &replay_path(&match_id, "a1"), &tokens.dev, Value::Null, 200).await;
        let rows = game_rows(&app).await;
        assert_eq!(rows.len(), 4, "past the window, one row more: {rows:?}");
        assert_eq!(rows[3], (replay_route, request("a1")));
    }

    #[tokio::test(start_paused = true)]
    async fn r7676001_a_finished_duos_id_opens_paged_replay_from_the_requested_seat() {
        let (app, tokens) = admin_app(false).await;
        let (ada, bea) = (person(&app, 3, "Ada").await, person(&app, 4, "Bea").await);
        let match_id = duos_match(&app, &ada, &bea).await;
        let conflict =
            expect(&app, "GET", &replay_path(&match_id, "a1"), &tokens.dev, Value::Null, 409).await;
        assert_eq!(conflict["error"]["code"], "conflict", "{conflict}");
        finish_duos(&app, &match_id).await;

        let (status, own) =
            api(&app, "GET", &format!("/api/duos/matches/{match_id}/replay"), &ada.token, Value::Null).await;
        assert_eq!(status, 200, "{own}");
        let total = own["steps"].as_array().expect("the player's steps").len();
        assert!(total > 1, "more than the opening step: {own}");

        let devs = expect(&app, "GET", &replay_path(&match_id, "a1"), &tokens.dev, Value::Null, 200).await;
        assert_eq!(devs["matchId"], json!(match_id));
        assert_eq!(devs["seat"], "a1", "{devs}");
        assert_eq!(devs["from"], 0, "{devs}");
        assert_eq!(devs["total"], total, "{devs}");
        assert_eq!(devs["seats"], json!(["a1", "a2"]), "the AI team's seats are not offered: {devs}");
        let steps = devs["steps"].as_array().expect("the dev's steps");
        assert_eq!(steps.len(), total, "{devs}");
        for (index, step) in steps.iter().enumerate() {
            assert_eq!(step["step"], index, "{devs}");
            assert_eq!(step["view"], own["steps"][index], "step {index} is Ada's own: {devs}");
            assert_eq!(step["turn"], step["view"]["round"], "a step's turn is its round: {devs}");
        }

        let from = 1;
        let page = expect(
            &app,
            "GET",
            &format!("/api/admin/duos/replays/{match_id}?seat=a1&from={from}"),
            &tokens.dev,
            Value::Null,
            200,
        )
        .await;
        assert_eq!(page["from"], from, "{page}");
        assert_eq!(page["seats"], json!(["a1", "a2"]), "every page names them: {page}");
        assert_eq!(page["steps"][0]["view"], own["steps"][from], "{page}");

        let past = format!("/api/admin/duos/replays/{match_id}?seat=a1&from={total}");
        expect(&app, "GET", &past, &tokens.dev, Value::Null, 400).await;
    }

    #[tokio::test(start_paused = true)]
    async fn r7676001_a_finished_2v2_lists_four_seats_and_opens_each_as_its_player_saw_it() {
        let (app, tokens) = admin_app(false).await;
        let (ada, bea) = (person(&app, 3, "Ada").await, person(&app, 4, "Bea").await);
        let (cy, dee) = (person(&app, 5, "Cy").await, person(&app, 6, "Dee").await);
        let (match_id, seated) = versus_match(&app, [&ada, &bea, &cy, &dee]).await;
        finish_duos(&app, &match_id).await;

        for (seat, who) in SEATS.into_iter().zip(seated) {
            let own_path = format!("/api/duos/matches/{match_id}/replay");
            let own = expect(&app, "GET", &own_path, &who.token, Value::Null, 200).await;
            let own = own["steps"].as_array().expect("the player's steps");
            assert!(own.len() > 1, "more than the opening step: {seat}");
            let devs =
                expect(&app, "GET", &replay_path(&match_id, seat), &tokens.dev, Value::Null, 200).await;
            assert_eq!(devs["seat"], seat);
            assert_eq!(devs["seats"], json!(SEATS), "seat names, and no player's id");
            assert_eq!(devs["total"], own.len(), "{seat}");
            let steps = devs["steps"].as_array().expect("the dev's steps");
            assert_eq!(steps.len(), own.len(), "{seat}");
            for (index, step) in steps.iter().enumerate() {
                assert_eq!(step["view"]["seat"], seat, "step {index}");
                assert_eq!(step["view"], own[index], "step {index} is what {seat}'s player reads");
            }
        }
        let route = format!("GET /api/admin/duos/replays/{match_id}");
        assert_eq!(
            game_rows(&app).await,
            SEATS.map(|seat| (route.clone(), json!({ "matchId": match_id, "seat": seat }))).to_vec(),
            "one audit row a seat"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn r7676001_a_dev_seated_in_a_2v2_is_refused_every_seat() {
        let (app, tokens) = admin_app(false).await;
        let dev = dev_account(&tokens);
        let (ada, bea) = (person(&app, 3, "Ada").await, person(&app, 4, "Bea").await);
        let cy = person(&app, 5, "Cy").await;
        let (match_id, seated) = versus_match(&app, [&ada, &bea, &dev, &cy]).await;
        assert!(seated[2..].iter().any(|who| who.id == DEV), "the seed seats the dev on team B");
        finish_duos(&app, &match_id).await;
        for seat in SEATS {
            let refused =
                expect(&app, "GET", &replay_path(&match_id, seat), &tokens.dev, Value::Null, 403).await;
            assert_eq!(refused["error"]["code"], "forbidden", "{seat}: {refused}");
        }
        assert!(audit_rows(&app).await.is_empty(), "a refusal writes no row");
    }

    #[tokio::test(start_paused = true)]
    async fn r7676001_huge_count_answers_the_bounded_tail() {
        let (app, tokens) = admin_app(false).await;
        let (ada, bea) = (person(&app, 3, "Ada").await, person(&app, 4, "Bea").await);
        let match_id = duos_match(&app, &ada, &bea).await;
        finish_duos(&app, &match_id).await;

        let (status, own) =
            api(&app, "GET", &format!("/api/duos/matches/{match_id}/replay"), &ada.token, Value::Null).await;
        assert_eq!(status, 200, "{own}");
        let total = own["steps"].as_array().expect("the player's steps").len();
        assert!(total > 1, "more than the opening step: {own}");

        let huge = format!("/api/admin/duos/replays/{match_id}?seat=a1&from=1&count={}", usize::MAX);
        let tail = expect(&app, "GET", &huge, &tokens.dev, Value::Null, 200).await;
        assert_eq!(tail["from"], 1, "{tail}");
        assert_eq!(tail["total"], total, "{tail}");
        let steps = tail["steps"].as_array().expect("the bounded tail");
        assert_eq!(steps.len(), total - 1, "{tail}");
        for (offset, step) in steps.iter().enumerate() {
            assert_eq!(step["step"], offset + 1, "{tail}");
            assert_eq!(step["view"], own["steps"][offset + 1], "step {} is Ada's own: {tail}", offset + 1);
        }

        let past = format!("/api/admin/duos/replays/{match_id}?seat=a1&from={total}");
        let refused = expect(&app, "GET", &past, &tokens.dev, Value::Null, 400).await;
        let message = refused["error"]["message"].as_str().unwrap_or_default();
        assert!(
            message.contains(&format!("no step {total}")) && message.contains(&total.to_string()),
            "the refusal names the step and the total: {refused}"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn r7676001_a_purged_duos_log_answers_410_expired() {
        let (app, tokens) = admin_app(false).await;
        let (ada, bea) = (person(&app, 3, "Ada").await, person(&app, 4, "Bea").await);
        let match_id = duos_match(&app, &ada, &bea).await;
        finish_duos(&app, &match_id).await;
        {
            let mut fake = fake_lock(&app).await;
            fake.tables.duos.actions.retain(|row| row.match_id != match_id);
        }
        let gone = expect(&app, "GET", &replay_path(&match_id, "a1"), &tokens.dev, Value::Null, 410).await;
        assert_eq!(gone["error"]["code"], "gone", "{gone}");
        assert!(gone["error"]["message"].as_str().is_some_and(|text| text.contains("expired")), "{gone}");
        assert!(audit_rows(&app).await.is_empty(), "a refusal writes no row");
    }
}

// The moderation list (R7860018)

#[tokio::test]
async fn r7860018_a_disabled_token_is_listed_for_moderation() {
    use jackioh_server::bot_api::conduct::reassess;
    use jackioh_server::bot_api::store::{BotStandingUpdate, BotToken};
    use jackioh_server::bot_api::{mint_token, token_hash};
    use jackioh_server::config::{BOT_GAME_REFUSED_MAX, BOT_STRIKES_TO_REVIEW};
    use jackioh_shared::bot_api::BotScope;
    use jackioh_shared::bot_conduct::BotStanding;

    let (app, tokens) = admin_app(false).await;
    let empty = expect(&app, "GET", "/api/admin/moderation", &tokens.dev, Value::Null, 200).await;
    assert_eq!(empty, json!({ "accounts": [] }));

    let token_id = "b0000000-0000-4000-8000-000007860018";
    let token = BotToken {
        id: token_id.to_string(),
        profile_id: OTHER.to_string(),
        name: "spammer".to_string(),
        token_hash: token_hash(&mint_token()),
        scopes: vec![BotScope::PlayRanked],
        created_at: 1_000,
        expires_at: now_ms() + 86_400_000,
        revoked_at: None,
        last_used_at: None,
        last_ip_hash: None,
        standing: BotStanding::Probation.as_str().to_string(),
    };
    q!(app, bot_tokens_insert(&token));
    let update = BotStandingUpdate {
        standing: BotStanding::Good,
        strikes: BOT_STRIKES_TO_REVIEW - 1,
        suspended_until: None,
        standing_since: 0,
        reasons: Vec::new(),
    };
    q!(app, bot_standing_set(token_id, &update));
    let match_id = "c0000000-0000-4000-8000-000007860018";
    let row: MatchRow = from(json!({
        "id": match_id,
        "seed": "seed-moderation",
        "players": [OTHER, DEV],
        "decks": [[], []],
        "catalogVersion": "test",
        "status": "finished",
        "createdAt": 2_000,
        "finishedAt": 2_000,
        "clocks": initial_clocks(2_000),
    }));
    let mut game = crate::api::bot_conduct::clean(match_id, token_id, 2_000);
    game.actions_sent = 200;
    game.refused = i32::try_from(BOT_GAME_REFUSED_MAX).expect("a max") + 1;
    {
        let mut data = fake_lock(&app).await;
        data.tables.matches.push(row);
        data.tables.bot_conduct.push(game);
    }
    let disabled_at = now_ms();
    let change = reassess(&app, token_id, disabled_at).await.expect("disabled");
    assert_eq!(change.to, BotStanding::Disabled);

    let listed = expect(&app, "GET", "/api/admin/moderation", &tokens.dev, Value::Null, 200).await;
    let accounts = listed["accounts"].as_array().expect("accounts");
    assert_eq!(accounts.len(), 1, "{listed}");
    assert_eq!(accounts[0]["profileId"], OTHER);
    assert_eq!(accounts[0]["username"], "Admin2");
    assert_eq!(accounts[0]["tokenName"], "spammer");
    assert_eq!(accounts[0]["strikes"], json!(BOT_STRIKES_TO_REVIEW));
    // When it was disabled, not when its earlier standing began.
    assert_eq!(accounts[0]["disabledAt"], json!(disabled_at));
    assert!(
        accounts[0]["reasons"]
            .as_array()
            .is_some_and(|reasons| reasons.iter().any(|reading| reading["signal"] == "gameRefused")),
        "{listed}"
    );
    // The read is audited, as every admin read is.
    let audited = audit_rows(&app).await;
    assert!(audited.iter().any(|row| row.route == "GET /api/admin/moderation"), "{audited:?}");
}
