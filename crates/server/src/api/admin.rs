//! The dev dashboard's routes (SPEC §14.10, §14.13; issue #3074). Its app is gone
//! and the site's Worker answers these paths 404, so nothing public reaches them (R9312000); every route here
//! checks for itself that the caller is a dev account (`api::dev::dev_caller`, R1300000), and answers anyone
//! else 403 `forbidden` before it reads the request's body. Routes: `/api/admin/me`, `/api/admin/rating`
//! and `/reset` (R3074001), `/api/admin/leaderboard` (R3074002), `/api/admin/news` and
//! `/api/admin/news/:postId` (R3074003), `/api/admin/audit` (R3074000), `/api/admin/live` (R6023000),
//! `/api/admin/matches/:matchId` and `/api/admin/replays/:matchId` (R6024000),
//! `/api/admin/duos/matches/:matchId` (R7676000) and `/api/admin/duos/replays/:matchId` (R7676001),
//! `/api/admin/stats/daily` and `/rebuild` (R6026000), `/api/admin/players` and
//! `/api/admin/players/:profileId/matches` (R6080000).
//!
//! Every write is one transaction that writes its audit row ([`audit`]) beside what it changes, as every
//! `api::dev` and quest tool does, and so are the two player lookups (R6080000). Every other read writes
//! none, but for the game opens, which open one game and write one row per dev, match, seat and hour:
//! R6024000's 1v1 pair and R7676000's and R7676001's co-op pair.

use std::sync::Arc;

use indexmap::IndexMap;
use jackioh_engine::PlayerId;
use jackioh_engine::wire::DuosSeat;
use serde_json::{Value, json};
use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;

use jackioh_shared::economy::rewards::utc_day_bounds;

use crate::actor::match_actor::{LiveSeatKind, LiveSummary};
use crate::admin::daily::{AdminDailyRow, build_day, day_of, is_final, parse_day};
use crate::admin::peaks::{games_in_memory, queue_figures};
use crate::admin::store::{
    AdminActionFilter, HandSetRating, NEWS_POST_ID_PREFIX, NewAdminAction, NewsPost, RatingChange,
    RatingGrant,
};
use crate::api::cursor::bad_before;
use crate::api::dev::dev_caller;
use crate::api::http::{
    ApiError, ApiErrorCode, ApiResult, Req, bad_request, caller_of, json, ok_of, query_number,
    query_number_or_empty, query_trimmed,
};
use crate::api::ranked::{dev_leaderboard, usernames_of};
use crate::api::replays::{
    check_rate, cursor_text, no_such_replay, opponent_of, opponent_profiles, page_query, parse_cursor,
    result_for, seat_page,
};
use crate::app::{App, now_ms};
use crate::auth::is_uuid;
use crate::config::{
    ADMIN_AUDIT_PAGE, ADMIN_DAILY_DAYS_MAX, ADMIN_GAME_AUDIT_WINDOW_MS, ADMIN_MODERATION_PAGE,
    ADMIN_PLAYER_MATCHES_PAGE, ADMIN_PLAYERS_NAME_MIN_LENGTH, ADMIN_PLAYERS_PAGE, DEV_RATING_MAX,
    DEV_RATING_MIN, MS_PER_DAY, NEWS_POSTS_PAGE, PRESENCE_TTL_MS, USERNAME_INPUT_MAX_CHARS,
};
use crate::db::store::{Profile, ProfileKind, ProfileStatus, ReplayCursor, ReplayListRow, Tx};
use crate::duos::registry::registry_if_made;
use crate::duos::replay::{DuosOpened, open_match};
use crate::economy::news::post_problems;
use crate::ranked::glicko2::Glicko;
use crate::ranked::ladder::Ladder;
use crate::username::{handle_key, is_named_by_login, parse_username, username_key};

/// Hex digits of a fresh UUID a post's id carries after its prefix (48 bits); the table's key refuses a
/// clash.
const POST_ID_HEX_DIGITS: usize = 12;

/// R3074000: the caller, when a dev account; 403 `forbidden` otherwise. Every route here asks first. The two-step
/// code is each account's own choice (R9324009): one that has an authenticator app proved it at sign-in (R665).
pub(crate) fn admin_caller(app: &App, req: &Req) -> Result<Profile, ApiError> {
    dev_caller(app, req)
}

/// R3074000: the audit row of one dev or admin action, in its transaction: who, which route (`<METHOD>
/// <path>`), the request, the values before and after, and when.
pub(crate) async fn audit(
    tx: &mut Tx<'_>,
    profile_id: &str,
    route: String,
    request: Value,
    before: Value,
    after: Value,
    at: i64,
) -> Result<(), ApiError> {
    tx.admin_actions_append(&NewAdminAction {
        profile_id: Some(profile_id.to_string()),
        route,
        request,
        before,
        after,
        at,
    })
    .await?;
    Ok(())
}

fn log_admin(profile: &Profile, action: &str) {
    tracing::info!(event = "admin.action", "profileId" = %profile.id, action = %action);
}

pub async fn get_me(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = admin_caller(app, &req)?;
    let caller = caller_of(&req)?;
    Ok(json(
        200,
        json!({
            "profileId": profile.id,
            "username": profile.username(),
            "strict": app.env.dev_strict,
            "secondFactor": caller.user.second_factor,
        }),
    ))
}

// ---- The caller's own rating (R3074001) ----

fn glicko_view(glicko: &Glicko) -> Value {
    json!({
        "rating": glicko.rating,
        "deviation": glicko.deviation,
        "volatility": glicko.volatility,
    })
}

fn ladder_in(body: &Value) -> Result<Ladder, ApiError> {
    body.get("ladder")
        .and_then(Value::as_str)
        .and_then(Ladder::from_literal)
        .ok_or_else(|| bad_request("\"ladder\" must be \"constructed\", \"random\" or \"jlards\""))
}

async fn own_profile(tx: &mut Tx<'_>, profile_id: &str) -> Result<Profile, ApiError> {
    tx.profiles_get_by_id(profile_id)
        .await?
        .ok_or_else(|| ApiError::internal("the caller's profile is gone"))
}

/// `{ ladders }`: the caller's rating on each ladder, Constructed first, whether it is hand-set, and the
/// rating its games had earned while it is.
async fn ratings_body(tx: &mut Tx<'_>, profile_id: &str) -> Result<Value, ApiError> {
    let profile = own_profile(tx, profile_id).await?;
    let held = tx.admin_hand_set_get(profile_id).await?;
    let ladders: Vec<Value> = Ladder::ALL
        .iter()
        .map(|&ladder| {
            let glicko = profile.glicko(ladder);
            let kept = held.iter().find(|row| row.ladder == ladder);
            json!({
                "ladder": ladder,
                "rating": glicko.rating,
                "deviation": glicko.deviation,
                "volatility": glicko.volatility,
                "handSet": kept.is_some(),
                "earned": kept.map(|row| glicko_view(&row.earned)),
            })
        })
        .collect();
    Ok(json!({ "ladders": ladders }))
}

pub async fn get_rating(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = admin_caller(app, &req)?;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let body = ratings_body(&mut tx, &profile.id).await?;
    tx.commit().await?;
    Ok(json(200, body))
}

/// `PUT /api/admin/rating` with `{ ladder, rating }` (R3074001): set by hand, deviation and volatility
/// kept. The first hand-set rating keeps the one its games had earned, which a reset puts back; each change
/// writes a rating ledger row marked `dev` and an audit row.
pub async fn put_rating(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = admin_caller(app, &req)?;
    let ladder = ladder_in(&req.body)?;
    let rating = req
        .body
        .get("rating")
        .and_then(Value::as_f64)
        .filter(|rating| rating.is_finite() && (DEV_RATING_MIN..=DEV_RATING_MAX).contains(rating))
        .ok_or_else(|| {
            bad_request(format!(
                "\"rating\" must be a number from {DEV_RATING_MIN} to {DEV_RATING_MAX}"
            ))
        })?;
    let at = now_ms();
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let before = own_profile(&mut tx, &profile.id).await?.glicko(ladder);
    let after = Glicko { rating, ..before };
    let was_hand_set = !tx
        .admin_hand_set_keep(&HandSetRating {
            profile_id: profile.id.clone(),
            ladder,
            earned: before,
            set_at: at,
        })
        .await?;
    tx.profiles_set_glicko(&profile.id, ladder, &after).await?;
    tx.admin_rating_grants_append(&RatingGrant {
        profile_id: profile.id.clone(),
        ladder,
        change: RatingChange::Set,
        before,
        after,
        dev: true,
        at,
    })
    .await?;
    audit(
        &mut tx,
        &profile.id,
        "PUT /api/admin/rating".to_string(),
        json!({ "ladder": ladder, "rating": rating }),
        json!({ "ladder": ladder, "glicko": glicko_view(&before), "handSet": was_hand_set }),
        json!({ "ladder": ladder, "glicko": glicko_view(&after), "handSet": true }),
        at,
    )
    .await?;
    let body = ratings_body(&mut tx, &profile.id).await?;
    tx.commit().await?;
    log_admin(&profile, "rating.set");
    Ok(json(200, body))
}

/// `POST /api/admin/rating/reset` with `{ ladder }` (R3074001): the rating put back to the one its games
/// had earned, returning it to the public ladder; a ledger and an audit row. 409 when not hand-set.
pub async fn post_reset_rating(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = admin_caller(app, &req)?;
    let ladder = ladder_in(&req.body)?;
    let at = now_ms();
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let Some(held) = tx.admin_hand_set_clear(&profile.id, ladder).await? else {
        return Err(ApiError::new(
            ApiErrorCode::Conflict,
            "That ladder's rating is not hand-set.",
        ));
    };
    let before = own_profile(&mut tx, &profile.id).await?.glicko(ladder);
    let after = held.earned;
    tx.profiles_set_glicko(&profile.id, ladder, &after).await?;
    tx.admin_rating_grants_append(&RatingGrant {
        profile_id: profile.id.clone(),
        ladder,
        change: RatingChange::Reset,
        before,
        after,
        dev: true,
        at,
    })
    .await?;
    audit(
        &mut tx,
        &profile.id,
        "POST /api/admin/rating/reset".to_string(),
        json!({ "ladder": ladder }),
        json!({ "ladder": ladder, "glicko": glicko_view(&before), "handSet": true }),
        json!({ "ladder": ladder, "glicko": glicko_view(&after), "handSet": false }),
        at,
    )
    .await?;
    let body = ratings_body(&mut tx, &profile.id).await?;
    tx.commit().await?;
    log_admin(&profile, "rating.reset");
    Ok(json(200, body))
}

// ---- The whole ladder (R3074002) ----

/// `GET /api/admin/leaderboard?ladder=` (`constructed`, the default, `random` or `jlards`): every row this
/// season, each marked person or bot.
pub async fn get_leaderboard(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = admin_caller(app, &req)?;
    let ladder = Ladder::parse(req.query.get("ladder").map(String::as_str));
    ok_of(&dev_leaderboard(app, &profile.id, ladder).await?)
}

// ---- News posts (R3074003) ----

fn post_view(post: &NewsPost, usernames: &IndexMap<String, String>) -> Value {
    json!({
        "id": post.id,
        "title": post.title,
        "summary": post.summary,
        "postedAt": post.posted_at,
        "postedBy": post
            .posted_by
            .as_ref()
            .and_then(|id| usernames.get(id))
            .cloned()
            .unwrap_or_default(),
        "takenDownAt": post.taken_down_at,
    })
}

/// `GET /api/admin/news`: `{ posts }`, the newest `NEWS_POSTS_PAGE`, taken down or not.
pub async fn get_posts(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = admin_caller(app, &req)?;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let posts = tx.admin_posts_recent(NEWS_POSTS_PAGE).await?;
    let authors = usernames_of(&mut tx, posts.iter().filter_map(|post| post.posted_by.as_deref())).await?;
    tx.commit().await?;
    let posts: Vec<Value> = posts.iter().map(|post| post_view(post, &authors)).collect();
    Ok(json(200, json!({ "posts": posts })))
}

/// `POST /api/admin/news` with `{ title, summary }` (R3074003): a post with no reward, checked as
/// `news.json`'s entries are (`economy::news::post_problems`), live for `NEWS_TTL_DAYS`. 201 `{ post }`;
/// 400 naming every problem.
pub async fn post_post(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = admin_caller(app, &req)?;
    let text = |key: &str| {
        req.body
            .get(key)
            .and_then(Value::as_str)
            .map(|value| value.trim().to_string())
            .ok_or_else(|| bad_request(format!("\"{key}\" must be a string")))
    };
    let title = text("title")?;
    let summary = text("summary")?;
    let problems = post_problems(&title, &summary);
    if !problems.is_empty() {
        return Err(bad_request(problems.join(" ")));
    }
    let at = now_ms();
    let hex = uuid::Uuid::new_v4().simple().to_string();
    let post = NewsPost {
        id: format!("{NEWS_POST_ID_PREFIX}{}", &hex[..POST_ID_HEX_DIGITS]),
        title,
        summary,
        posted_at: at,
        posted_by: Some(profile.id.clone()),
        taken_down_at: None,
    };
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    tx.admin_posts_create(&post).await?;
    let authors = usernames_of(&mut tx, [profile.id.as_str()]).await?;
    let view = post_view(&post, &authors);
    audit(
        &mut tx,
        &profile.id,
        "POST /api/admin/news".to_string(),
        json!({ "title": post.title, "summary": post.summary }),
        Value::Null,
        view.clone(),
        at,
    )
    .await?;
    tx.commit().await?;
    log_admin(&profile, "news.post");
    Ok(json(201, json!({ "post": view })))
}

/// `DELETE /api/admin/news/:postId` (R3074003): takes the post down, so `GET /api/news` no longer lists it
/// and its claim is refused; the row stays. 404 for no such post, 409 for one down already.
pub async fn delete_post(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = admin_caller(app, &req)?;
    let post_id = req.params.get("postId").cloned().unwrap_or_default();
    let at = now_ms();
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let Some(before) = tx.admin_posts_get(&post_id).await? else {
        return Err(ApiError::new(ApiErrorCode::NotFound, "No post has that id."));
    };
    let Some(after) = tx.admin_posts_take_down(&post_id, at).await? else {
        return Err(ApiError::new(
            ApiErrorCode::Conflict,
            "That post is taken down already.",
        ));
    };
    let authors = usernames_of(&mut tx, before.posted_by.as_deref()).await?;
    let view = post_view(&after, &authors);
    audit(
        &mut tx,
        &profile.id,
        format!("DELETE /api/admin/news/{post_id}"),
        json!({ "postId": post_id }),
        post_view(&before, &authors),
        view.clone(),
        at,
    )
    .await?;
    tx.commit().await?;
    log_admin(&profile, "news.take_down");
    Ok(json(200, json!({ "post": view })))
}

// ---- The audit (R3074000) ----

/// `GET /api/admin/audit`: `{ actions, nextBeforeId }`, the newest `ADMIN_AUDIT_PAGE` rows matching
/// `?before_id=<id>&profile_id=<id>&route=<METHOD path>&since=<ms>&until=<ms>`, all optional:
/// `before_id` is the cursor naming the shown page's last row (in the `(at, id)` sort key's order),
/// `since`/`until` inclusive epoch-millisecond bounds on `at`, an empty one no constraint. Newest first,
/// with each author's username (`""` once the account is gone). `nextBeforeId` is the last row's id when
/// the page is full, else `null`; reading with it as `before_id` answers the next older page.
pub async fn get_audit(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = admin_caller(app, &req)?;
    let before_id = query_number(
        &req,
        "before_id",
        i64::MIN,
        i64::MAX,
        "before_id must be a whole number",
        "before_id must be a whole number",
    )?;
    let since = query_number_or_empty(
        &req,
        "since",
        i64::MIN,
        i64::MAX,
        "since must be a whole number",
        "since must be a whole number",
    )?;
    let until = query_number_or_empty(
        &req,
        "until",
        i64::MIN,
        i64::MAX,
        "until must be a whole number",
        "until must be a whole number",
    )?;
    if let (Some(since), Some(until)) = (since, until)
        && since > until
    {
        return Err(bad_request("since must not be after until"));
    }
    let filter = AdminActionFilter {
        before_id,
        profile_id: query_trimmed(&req, "profile_id"),
        route: query_trimmed(&req, "route"),
        since,
        until,
    };
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let rows = tx.admin_actions_page(&filter, ADMIN_AUDIT_PAGE).await?;
    let names = usernames_of(
        &mut tx,
        rows.iter().filter_map(|action| action.profile_id.as_deref()),
    )
    .await?;
    tx.commit().await?;
    let next_before_id = if rows.len() as i64 == ADMIN_AUDIT_PAGE {
        rows.last().map(|action| action.id)
    } else {
        None
    };
    let actions: Vec<Value> = rows
        .iter()
        .map(|action| {
            json!({
                "id": action.id,
                "profileId": action.profile_id.clone().unwrap_or_default(),
                "username": action
                    .profile_id
                    .as_ref()
                    .and_then(|id| names.get(id))
                    .cloned()
                    .unwrap_or_default(),
                "route": action.route,
                "request": action.request,
                "before": action.before,
                "after": action.after,
                "at": action.at,
            })
        })
        .collect();
    Ok(json(
        200,
        json!({ "actions": actions, "nextBeforeId": next_before_id }),
    ))
}

// ---- What is in play now (R6023000) ----

/// The name a co-op AI team's seat reads under.
const AI_SEAT_NAME: &str = "AI";

fn live_match(game: &LiveSummary, names: &IndexMap<String, String>, now: i64) -> Value {
    let seats: Vec<Value> = game
        .seats
        .iter()
        .map(|seat| {
            let name = match seat.kind {
                LiveSeatKind::Ai => AI_SEAT_NAME.to_string(),
                LiveSeatKind::Person | LiveSeatKind::Bot => {
                    names.get(&seat.profile_id).cloned().unwrap_or_default()
                }
            };
            json!({ "name": name, "kind": seat.kind.literal() })
        })
        .collect();
    json!({
        "matchId": game.match_id,
        "mode": game.mode.literal(),
        "seats": seats,
        "turn": game.turn,
        "startedAt": game.started_at,
        "sinceLastActionMs": (now - game.last_action_at).max(0),
        "watchers": game.watchers.len(),
        "finished": game.finished,
    })
}

/// `GET /api/admin/live` (R6023000): the games in memory, oldest first, a finished one marked; the open
/// sockets by kind, and the caller's share of each; the profiles seen within `PRESENCE_TTL_MS`; each
/// queue's open tickets and its longest wait. Read from memory but for three store reads, and holding no
/// game state.
pub async fn get_live(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = admin_caller(app, &req)?;
    let games = games_in_memory(app);
    let (social, your_social) = app.social.live.open_counts(&profile.id);
    let now = now_ms();
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let tickets = tx.tickets_list_open().await?;
    let online = tx.presence_count_since(now - PRESENCE_TTL_MS).await?;
    let seated: Vec<String> = games
        .iter()
        .flat_map(|game| &game.seats)
        .map(|seat| seat.profile_id.clone())
        .collect();
    let names = usernames_of(&mut tx, seated.iter().map(String::as_str)).await?;
    tx.commit().await?;

    let mine = |id: &str| id == profile.id;
    let seat_sockets = |own: bool| {
        games
            .iter()
            .flat_map(|game| &game.seats)
            .filter(|seat| seat.socket_open && (!own || mine(&seat.profile_id)))
            .count()
    };
    let watch_sockets = |own: bool| {
        games
            .iter()
            .flat_map(|game| &game.watchers)
            .filter(|watcher| !own || mine(watcher))
            .count()
    };
    let queues: Vec<Value> = queue_figures(&tickets, now)
        .iter()
        .map(|queue| {
            json!({
                "mode": queue.mode,
                "depth": queue.depth,
                "longestWaitMs": queue.longest_wait_ms,
            })
        })
        .collect();
    let matches: Vec<Value> = games.iter().map(|game| live_match(game, &names, now)).collect();
    Ok(json(
        200,
        json!({
            "matches": matches,
            "sockets": { "social": social, "match": seat_sockets(false), "watch": watch_sockets(false) },
            "yourSockets": { "social": your_social, "match": seat_sockets(true), "watch": watch_sockets(true) },
            "online": online,
            "queues": queues,
        }),
    ))
}

// ---- One game opened: a seat's live view and a finished game's replay (R6024000) ----

const SEAT_MESSAGE: &str = "seat must be p1 or p2";
const SEATED_MESSAGE: &str = "You hold a seat in this match: open it from your own seat, not the dashboard.";
/// R6024000: co-op ids answer the 1v1-only scope.
const COOP_SCOPE_MESSAGE: &str = "The dashboard opens 1v1 games: this co-op match has no replay here.";
const NOT_HELD_MESSAGE: &str =
    "No 1v1 match with that id is held in memory now: it may have ended and been let go. Open its replay.";

/// R6024000: the home seat (R677) `?seat=` names, `p1` or `p2`; 400 for anything else.
fn seat_asked(req: &Req) -> Result<PlayerId, ApiError> {
    match req.query.get("seat").map(String::as_str) {
        Some("p1") => Ok(PlayerId::P1),
        Some("p2") => Ok(PlayerId::P2),
        _ => Err(bad_request(SEAT_MESSAGE)),
    }
}

fn seated_refusal() -> ApiError {
    ApiError::new(ApiErrorCode::Forbidden, SEATED_MESSAGE)
}

/// R6024000, R7676000, R7676001: one audit row per dev, route (the match, live or replay) and
/// seat within `ADMIN_GAME_AUDIT_WINDOW_MS`, so a dashboard's poll writes one, not one a poll. Two
/// reads racing can each write one; the dashboard never overlaps its reads. The seat is the request's
/// `seat` literal (`p1`, `a1`, …), so 1v1 and co-op rows share the shape.
async fn audit_game_read(
    tx: &mut Tx<'_>,
    profile_id: &str,
    route: String,
    match_id: &str,
    seat: Value,
    at: i64,
) -> Result<(), ApiError> {
    let filter = AdminActionFilter {
        before_id: None,
        profile_id: Some(profile_id.to_string()),
        route: Some(route.clone()),
        since: Some(at - ADMIN_GAME_AUDIT_WINDOW_MS),
        until: None,
    };
    let recent = tx.admin_actions_page(&filter, ADMIN_AUDIT_PAGE).await?;
    if recent.iter().any(|row| row.request.get("seat") == Some(&seat)) {
        return Ok(());
    }
    audit(
        tx,
        profile_id,
        route,
        json!({ "matchId": match_id, "seat": seat }),
        Value::Null,
        Value::Null,
        at,
    )
    .await
}

/// `GET /api/admin/matches/:matchId?seat=p1|p2` (R6024000): `{ matchId, seat, finished, behindMs, view }`,
/// a 1v1 match held in memory as a watcher of the seat that began in `seat` is shown it: the newest view at
/// least `SPECTATE_DELAY_MS` old, `legal: []`, that seat's hand and nothing of the other's; `view` and
/// `behindMs` (how long ago its state was reached) are `null` before one is that old. 404 for a match not
/// held (a co-op one included), 403 to a dev seated in it. It adds no watcher and shows the players nothing.
pub async fn get_match(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = admin_caller(app, &req)?;
    let match_id = req.params.get("matchId").cloned().unwrap_or_default();
    let seat = seat_asked(&req)?;
    let Some(actor) = app.matches.get(&match_id) else {
        return Err(ApiError::new(ApiErrorCode::NotFound, NOT_HELD_MESSAGE));
    };
    if actor.seat_of(&profile.id).is_some() {
        return Err(seated_refusal());
    }
    let now = now_ms();
    let Some(look) = actor.dev_look(seat, now) else {
        return Err(ApiError::new(ApiErrorCode::NotFound, NOT_HELD_MESSAGE));
    };
    let (behind_ms, view) = match look.shown {
        Some((shown_at, view)) => (Some(now - shown_at), Some(view)),
        None => (None, None),
    };
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    audit_game_read(
        &mut tx,
        &profile.id,
        format!("GET /api/admin/matches/{match_id}"),
        &match_id,
        json!(seat),
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(json(
        200,
        json!({
            "matchId": match_id,
            "seat": seat,
            "finished": look.finished,
            "behindMs": behind_ms,
            "view": view,
        }),
    ))
}

/// `GET /api/admin/replays/:matchId?seat=p1|p2&from=&count=` (R6024000): the page a seat holder of a
/// finished 1v1 match reads from its own seat (`api::replays::seat_page`, R768), for any match whose log is
/// kept, from the seat that began in `seat`. 404 for an unknown id, 404 naming the 1v1-only scope for a
/// co-op id, 409 while it is live, 410 `expired`, `replay_unavailable`, and 403 to a dev seated in it.
pub async fn get_replay(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = admin_caller(app, &req)?;
    check_rate(app, &profile.id)?;
    let match_id = req.params.get("matchId").cloned().unwrap_or_default();
    let seat = seat_asked(&req)?;
    let (from, count) = page_query(&req)?;
    let mut tx = app.db.begin(None).await?;
    let Some(open) = tx.replays_page_open(&match_id).await? else {
        if tx.duos_matches_get(&match_id).await?.is_some() {
            return Err(ApiError::new(ApiErrorCode::NotFound, COOP_SCOPE_MESSAGE));
        }
        return Err(no_such_replay());
    };
    if open.seats.players.contains(&profile.id) {
        return Err(seated_refusal());
    }
    let page = seat_page(app, tx, &open, &match_id, from, count, |_| seat).await?;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    audit_game_read(
        &mut tx,
        &profile.id,
        format!("GET /api/admin/replays/{match_id}"),
        &match_id,
        json!(seat),
        now_ms(),
    )
    .await?;
    tx.commit().await?;
    ok_of(&page)
}

// ---- One co-op game opened: a seat's live delayed view and a finished game's replay ----
// (R7676000, R7676001)

const DUOS_SEAT_MESSAGE: &str = "seat must be a1, a2, b1 or b2";
const NOT_HELD_DUOS_MESSAGE: &str =
    "No co-op match with that id is held in memory now: it may have ended and been let go. Open its replay.";

/// R7676000, R7676001: the person's seat `?seat=` names; 400 for anything but `a1`..`b2`.
fn duos_seat_asked(req: &Req) -> Result<DuosSeat, ApiError> {
    req.query
        .get("seat")
        .and_then(|text| text.parse::<DuosSeat>().ok())
        .ok_or_else(|| bad_request(DUOS_SEAT_MESSAGE))
}

/// `GET /api/admin/duos/matches/:matchId?seat=` (R7676000): `{ matchId, seat, finished, behindMs,
/// view }`, a co-op game held in memory as a watcher of the person's seat `seat` is shown it
/// (§13.6, R2881000). 404 for a match not held, even with a store row, and for an AI-team seat; 403
/// to a dev seated in it. It adds no watcher and shows the players nothing.
pub async fn get_duos_match(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = admin_caller(app, &req)?;
    let match_id = req.params.get("matchId").cloned().unwrap_or_default();
    let seat = duos_seat_asked(&req)?;
    let Some(actor) = registry_if_made(app).and_then(|duos| duos.get(&match_id)) else {
        return Err(ApiError::new(ApiErrorCode::NotFound, NOT_HELD_DUOS_MESSAGE));
    };
    if actor.seat_of(&profile.id).is_some() {
        return Err(seated_refusal());
    }
    let now = now_ms();
    let Some(look) = actor.dev_look(seat, now) else {
        return Err(ApiError::new(ApiErrorCode::NotFound, NOT_HELD_DUOS_MESSAGE));
    };
    let (behind_ms, view) = match look.shown {
        Some((shown_at, view)) => (Some(now - shown_at), Some(view)),
        None => (None, None),
    };
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    audit_game_read(
        &mut tx,
        &profile.id,
        format!("GET /api/admin/duos/matches/{match_id}"),
        &match_id,
        json!(seat),
        now,
    )
    .await?;
    tx.commit().await?;
    Ok(json(
        200,
        json!({
            "matchId": match_id,
            "seat": seat,
            "finished": look.finished,
            "behindMs": behind_ms,
            "view": view,
        }),
    ))
}

/// `GET /api/admin/duos/replays/:matchId?seat=&from=` (R7676001): the page of a finished co-op
/// match's replay from the person's seat `seat`, folded as the players read it: `{ matchId, seat,
/// seats, from, steps, total }`, `seats` the seats people held. 404 unknown, 409
/// live, 410 `expired`, `replay_unavailable`, 403 seated.
pub async fn get_duos_replay(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = admin_caller(app, &req)?;
    check_rate(app, &profile.id)?;
    let match_id = req.params.get("matchId").cloned().unwrap_or_default();
    let seat = duos_seat_asked(&req)?;
    let (from, count) = page_query(&req)?;
    let mut tx = app.db.begin(None).await?;
    let Some(row) = tx.duos_matches_get(&match_id).await? else {
        return Err(ApiError::new(ApiErrorCode::NotFound, "no such co-op match"));
    };
    if row.seat_of(&profile.id).is_some() {
        return Err(seated_refusal());
    }
    if row.ended_at.is_none() {
        return Err(ApiError::new(
            ApiErrorCode::Conflict,
            "this co-op match hasn't finished",
        ));
    }
    tx.commit().await?;
    let opened = open_match(app, &row).await?;
    let views = match opened.as_ref() {
        DuosOpened::Ready(steps) => steps,
        DuosOpened::Refused(reason) => {
            return Err(ApiError::with_details(
                ApiErrorCode::ReplayUnavailable,
                format!("this replay cannot be shown: {reason}"),
                json!({ "reason": reason }),
            ));
        }
    }
    .of(seat);
    let total = views.len();
    if from >= total {
        return Err(bad_request(format!("no step {from}: this replay has {total}")));
    }
    let seats: Vec<DuosSeat> = row.people().into_iter().map(|(seat, _)| seat).collect();
    let end = from.saturating_add(count).min(total);
    let page: Vec<Value> = views[from..end]
        .iter()
        .enumerate()
        .map(|(offset, view)| {
            json!({
                "step": from + offset,
                "turn": view.round,
                "view": view,
            })
        })
        .collect();
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    audit_game_read(
        &mut tx,
        &profile.id,
        format!("GET /api/admin/duos/replays/{match_id}"),
        &match_id,
        json!(seat),
        now_ms(),
    )
    .await?;
    tx.commit().await?;
    Ok(json(
        200,
        json!({
            "matchId": match_id,
            "seat": seat,
            "seats": seats,
            "from": from,
            "steps": page,
            "total": total,
        }),
    ))
}

// ---- The figures by day (R6026000) ----

const REBUILD_ROUTE: &str = "POST /api/admin/stats/daily/rebuild";

fn daily_view(row: &AdminDailyRow, now: i64) -> Value {
    json!({
        "day": row.day,
        "figures": row.figures,
        "builtAt": row.built_at,
        "final": parse_day(&row.day).is_some_and(|start| is_final(start, now)),
    })
}

/// `GET /api/admin/stats/daily?days=` (1 to `ADMIN_DAILY_DAYS_MAX`, the default): `{ rows }`, the stored
/// rows of the last `days` UTC days, today included, oldest first; a day never built has none.
pub async fn get_daily(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = admin_caller(app, &req)?;
    let days_message = format!("days must be a whole number from 1 to {ADMIN_DAILY_DAYS_MAX}");
    let days = query_number(
        &req,
        "days",
        1,
        ADMIN_DAILY_DAYS_MAX,
        &days_message,
        &days_message,
    )?
    .unwrap_or(ADMIN_DAILY_DAYS_MAX);
    let now = now_ms();
    let today = utc_day_bounds(now).0;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let rows = tx
        .admin_daily_range(&day_of(today - (days - 1) * MS_PER_DAY), &day_of(today))
        .await?;
    tx.commit().await?;
    let rows: Vec<Value> = rows.iter().map(|row| daily_view(row, now)).collect();
    Ok(json(200, json!({ "rows": rows })))
}

/// `POST /api/admin/stats/daily/rebuild` with `{ day }` (`YYYY-MM-DD`, from today back
/// `ADMIN_DAILY_DAYS_MAX - 1` days): builds the day again, a final one too, and answers `{ row }`; its audit
/// row holds the figures before (`null` for a day never built) and after.
pub async fn post_rebuild_daily(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = admin_caller(app, &req)?;
    let now = now_ms();
    let today = utc_day_bounds(now).0;
    let earliest = today - (ADMIN_DAILY_DAYS_MAX - 1) * MS_PER_DAY;
    let text = req
        .body
        .get("day")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let start = parse_day(&text)
        .filter(|start| (earliest..=today).contains(start))
        .ok_or_else(|| {
            bad_request(format!(
                "\"day\" must be a day from {} to {}, written YYYY-MM-DD",
                day_of(earliest),
                day_of(today)
            ))
        })?;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let (before, after) = build_day(&mut tx, start, now).await?;
    audit(
        &mut tx,
        &profile.id,
        REBUILD_ROUTE.to_string(),
        json!({ "day": text }),
        before.map_or(Value::Null, |row| row.figures),
        after.figures.clone(),
        now,
    )
    .await?;
    tx.commit().await?;
    log_admin(&profile, "stats.daily.rebuild");
    Ok(json(200, json!({ "row": daily_view(&after, now) })))
}

// ---- Finding a player and their games (R6080000) ----

/// A prefix of username keys, or the one account a full username names.
#[derive(Debug, PartialEq, Eq)]
enum NameSearch {
    Prefix(String),
    Exact(String, i64),
}

/// R6080000: read as a sign-in reads a username; a bare base is a prefix of the keys, `base#n` one account.
fn name_search(text: &str) -> Result<NameSearch, ApiError> {
    if text.chars().count() > USERNAME_INPUT_MAX_CHARS {
        return Err(bad_request(format!(
            "Search with at most {USERNAME_INPUT_MAX_CHARS} characters."
        )));
    }
    let read: String = text.nfkc().collect();
    let (base, tag) = parse_username(&read)
        .ok_or_else(|| bad_request("After # comes the tag, a whole number from 1: Max#2."))?;
    if base.graphemes(true).count() < ADMIN_PLAYERS_NAME_MIN_LENGTH {
        return Err(bad_request(format!(
            "Type at least {ADMIN_PLAYERS_NAME_MIN_LENGTH} characters of the username."
        )));
    }
    let key = username_key(base);
    Ok(match tag {
        None => NameSearch::Prefix(key),
        Some(tag) => NameSearch::Exact(key, tag),
    })
}

/// Field by field: `Profile` carries the email, so it is never serialized whole.
fn player_view(profile: &Profile, last_seen_at: Option<i64>) -> Value {
    json!({
        "profileId": profile.id,
        "username": profile.username(),
        "createdAt": profile.created_at,
        "lastSeenAt": last_seen_at,
        "rating": {
            "constructed": glicko_view(&profile.glicko(Ladder::Constructed)),
            "random": glicko_view(&profile.glicko(Ladder::Random)),
            "jlards": glicko_view(&profile.glicko(Ladder::Jlards)),
        },
        "banned": profile.status == ProfileStatus::Banned,
    })
}

/// `GET /api/admin/players?name=` (R6080000): `{ players, more }`, people only, never paged.
pub async fn get_players(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = admin_caller(app, &req)?;
    let name = query_trimmed(&req, "name").unwrap_or_default();
    let search = name_search(&name)?;
    let at = now_ms();
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let mut found: Vec<Profile> = match &search {
        // R10222006: the players of the Jlore Studios login first, by handle.
        NameSearch::Prefix(key) => {
            let mut found = tx
                .profiles_search_username(&handle_key(key), ADMIN_PLAYERS_PAGE + 1)
                .await?;
            if !is_named_by_login(key) {
                found.extend(tx.profiles_search_username(key, ADMIN_PLAYERS_PAGE + 1).await?);
            }
            found
        }
        NameSearch::Exact(key, tag) => tx
            .profiles_get_by_username(key, Some(*tag))
            .await?
            .into_iter()
            .filter(|found| found.kind == ProfileKind::Human)
            .collect(),
    };
    let more = found.len() as i64 > ADMIN_PLAYERS_PAGE;
    found.truncate(usize::try_from(ADMIN_PLAYERS_PAGE).unwrap_or(0));
    let ids: Vec<String> = found.iter().map(|found| found.id.clone()).collect();
    let seen = tx.presence_last_seen(&ids).await?;
    let players: Vec<Value> = found
        .iter()
        .map(|found| player_view(found, seen.get(&found.id).copied()))
        .collect();
    audit(
        &mut tx,
        &profile.id,
        "GET /api/admin/players".to_string(),
        json!({ "name": name }),
        Value::Null,
        json!({ "answered": ids }),
        at,
    )
    .await?;
    tx.commit().await?;
    log_admin(&profile, "players.search");
    Ok(json(200, json!({ "players": players, "more": more })))
}

/// `GET /api/admin/moderation` (R7860018): `{ accounts }`, the accounts whose bot tokens were disabled for
/// conduct, newest first, at most `ADMIN_MODERATION_PAGE`.
pub async fn get_moderation(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = admin_caller(app, &req)?;
    let at = now_ms();
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let accounts = crate::bot_api::conduct::moderation(&mut tx, ADMIN_MODERATION_PAGE).await?;
    let ids: Vec<&str> = accounts.iter().map(|entry| entry.token_id.as_str()).collect();
    audit(
        &mut tx,
        &profile.id,
        "GET /api/admin/moderation".to_string(),
        Value::Null,
        Value::Null,
        json!({ "answered": ids }),
        at,
    )
    .await?;
    tx.commit().await?;
    log_admin(&profile, "moderation.list");
    Ok(json(200, json!({ "accounts": accounts })))
}

/// `logKept` is read from the rows, since the purge can run late.
fn player_match_view(row: &ReplayListRow, profile_id: &str, opponents: &IndexMap<String, Profile>) -> Value {
    let opponent = opponent_of(&row.players, profile_id);
    let found = opponents.get(opponent);
    json!({
        "matchId": row.id,
        "mode": row.mode,
        "opponent": {
            "profileId": opponent,
            "username": found.map(Profile::username).unwrap_or_default(),
            "kind": found.map(|found| match found.kind {
                ProfileKind::Bot => "bot",
                ProfileKind::Human => "person",
                ProfileKind::Device => "device",
            }),
        },
        "result": result_for(&row.result, profile_id),
        "endedAt": row.result.ended_at,
        "turns": row.result.turns,
        "logKept": row.actions > 0,
    })
}

/// `GET /api/admin/players/:profileId/matches?before=` (R6080000): `{ matches, nextBefore }`.
pub async fn get_player_matches(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = admin_caller(app, &req)?;
    let profile_id = req.params.get("profileId").cloned().unwrap_or_default();
    let now = now_ms();
    let before_text = query_trimmed(&req, "before");
    let before: Option<ReplayCursor> = before_text
        .as_deref()
        .map(|text| parse_cursor(text, now).ok_or_else(bad_before))
        .transpose()?;
    let no_account = || ApiError::new(ApiErrorCode::NotFound, "No account has that id.");
    if !is_uuid(&profile_id) {
        return Err(no_account());
    }
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    if tx.profiles_get_by_id(&profile_id).await?.is_none() {
        return Err(no_account());
    }
    let page = usize::try_from(ADMIN_PLAYER_MATCHES_PAGE).unwrap_or(0);
    let mut rows = tx
        .matches_of_profile(&profile_id, ADMIN_PLAYER_MATCHES_PAGE + 1, before)
        .await?;
    let more = rows.len() > page;
    rows.truncate(page);
    let opponents = opponent_profiles(&mut tx, &rows, &profile_id).await?;
    let matches: Vec<Value> = rows
        .iter()
        .map(|row| player_match_view(row, &profile_id, &opponents))
        .collect();
    let next_before = if more {
        rows.last().map(|last| {
            cursor_text(&ReplayCursor {
                ended_at: last.result.ended_at,
                id: last.id.clone(),
            })
        })
    } else {
        None
    };
    let answered: Vec<&str> = rows.iter().map(|row| row.id.as_str()).collect();
    audit(
        &mut tx,
        &profile.id,
        format!("GET /api/admin/players/{profile_id}/matches"),
        json!({ "profileId": profile_id, "before": before_text }),
        Value::Null,
        json!({ "answered": answered }),
        now,
    )
    .await?;
    tx.commit().await?;
    log_admin(&profile, "players.matches");
    Ok(json(
        200,
        json!({ "matches": matches, "nextBefore": next_before }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r6080000_a_name_search_folds_as_a_username_and_splits_off_a_full_tag() {
        let search = |text: &str| name_search(text).ok();
        assert_eq!(search("STRAS"), Some(NameSearch::Prefix("stras".to_string())));
        assert_eq!(search("Straße"), Some(NameSearch::Prefix("strasse".to_string())));
        assert_eq!(
            search("Player#4821"),
            Some(NameSearch::Exact("player".to_string(), 4821))
        );
        // Two characters, a username's floor, even as two CJK graphemes.
        assert_eq!(search("名前"), Some(NameSearch::Prefix("名前".to_string())));
        for refused in ["M", "", "Max#", "Max#x", "Max#0", "M#2", "#12"] {
            assert!(name_search(refused).is_err(), "{refused:?}");
        }
        assert!(name_search(&"a".repeat(USERNAME_INPUT_MAX_CHARS + 1)).is_err());
    }
}
