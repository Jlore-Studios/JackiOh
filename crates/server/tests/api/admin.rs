//! The dev dashboard's routes (`src/api/admin.rs`, SPEC §14.10, §14.13; issue #3074): who may reach
//! them (R3074000), the hand-set rating (R3074001), the whole ladder (R3074002), news posts
//! (R3074003), the audit row every dev and admin write leaves (R3074000), what is in play now
//! (R6023000), and finding a player and their games (R6080000).

use std::sync::Arc;

use indexmap::IndexMap;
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
    DEV_RATING_MAX, DEV_RATING_MIN, DEV_XP_PER_REQUEST_MAX, MS_PER_DAY, NEWS_TTL_DAYS, PRESENCE_TTL_MS,
    RANK_PLACEMENT_GAMES, RATING_START,
};
use jackioh_server::db::store::{MatchActionRow, MatchRow, NewBot, ResultRow};
use jackioh_server::env::{SERVER_ONLY_ENV_VARS, load_env};
use jackioh_server::ranked::ladder::{GrapeTier, Ladder, fresh_rank, tier_bottom};
use jackioh_server::ranked::season::season_id_of;

use crate::support::common::{api, duos_match, start_live_match};
use crate::support::deps::{TestAppOptions, add_user, call, fake_auth, test_app_with};
use crate::support::store::{Account, account as person, fake_lock, from, q, to_json};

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
            (*method, path.replace(":postId", "post-abc").replace(":profileId", OTHER))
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
            ("GET", "/api/admin/players".to_string()),
            ("GET", format!("/api/admin/players/{OTHER}/matches")),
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

#[tokio::test]
async fn r3074000_a_strict_server_refuses_a_dev_without_the_two_step_code() {
    let (app, tokens) = admin_app(true).await;
    for (method, path) in admin_routes() {
        let answer = expect(&app, method, &path, &tokens.dev, any_body(), 403).await;
        assert_eq!(answer["error"]["code"], "forbidden", "{method} {path}: {answer}");
        assert!(
            answer["error"]["message"].as_str().is_some_and(|message| message.contains("two-step code")),
            "{method} {path}: {answer}"
        );
    }
    assert!(audit_rows(&app).await.is_empty());
    let me = expect(&app, "GET", "/api/admin/me", &tokens.dev_aal2, Value::Null, 200).await;
    assert_eq!(me, json!({ "profileId": DEV, "username": "Admin1", "strict": true, "secondFactor": true }));
    // The dev tools /account uses keep their own gate: only the list (R1300000).
    expect(&app, "POST", "/api/dev/jlore", &tokens.dev, json!({ "jlore": 5 }), 200).await;
}

#[tokio::test]
async fn r3074000_a_lax_server_lets_a_dev_in_without_the_two_step_code() {
    let (app, tokens) = admin_app(false).await;
    let me = expect(&app, "GET", "/api/admin/me", &tokens.dev, Value::Null, 200).await;
    assert_eq!(me["strict"], false, "{me}");
    assert_eq!(me["secondFactor"], false, "{me}");
    expect(&app, "GET", "/api/admin/me", &tokens.other, Value::Null, 403).await;
}

#[test]
fn r3074000_dev_strict_is_on_unless_it_says_off() {
    let base = |extra: &[(&str, &str)]| -> IndexMap<String, String> {
        [
            ("SUPABASE_URL", "https://project.supabase.test"),
            ("SUPABASE_SECRET_KEY", "sb_secret_0123456789abcdefghijklmnopqrstuv"),
            ("DATABASE_URL", "postgres://postgres:postgres@localhost:5432/jackioh"),
            ("CODE_PEPPER", "a-pepper-of-at-least-thirty-two-characters"),
            ("CATALOG_VERSION", jackioh_cards::catalog_version()),
            ("PUBLIC_ORIGINS", "https://play.jackioh.test"),
            ("NODE_ENV", "production"),
        ]
        .into_iter()
        .chain(extra.iter().copied())
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect()
    };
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

#[tokio::test]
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
    let (ids, board) = public_ids(&app, &tokens.other).await;
    assert_eq!(ids, vec![OTHER.to_string()], "off the ladder and out of Jlorious: {board}");
    assert_eq!(board["jlorious"][0]["position"], 1, "the person keeps the first place: {board}");
    let (status, _, random) =
        call(&app, "GET", "/api/leaderboard?ladder=random", Some(&tokens.other), Value::Null).await;
    assert_eq!(status, 200, "{random}");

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

    // Refused: a non-dev, a dev without the two-step code, no such account, an id that is not one, a
    // cursor no page answered, a name too short.
    expect(&app, "GET", &path, &tokens.other_aal2, Value::Null, 403).await;
    expect(&app, "GET", "/api/admin/players?name=adm", &tokens.dev, Value::Null, 403).await;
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
