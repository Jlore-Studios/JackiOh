//! The endpoints the invite gate needs; the provider half (Supabase Auth, the JWT tiers, R194's
//! liveness cache, R665's second factor) is `crate::auth`.
//!
//! SPEC §9.4 lets a pending account "log in, verify its email and see the code screen, and nothing
//! else", so `/api/auth/me`, the code screen's only read, is `AuthLevel::User`, not `Active`. The gate
//! itself is `http.rs`'s `assert_active`.
//!
//! Routes (SURFACE §11.3): `POST /api/auth/signin` (only under `E2E=1`, where the fixture provider
//! knows passwords; Supabase answers 503), `POST /api/auth/username-signin` (R1443: by username, on any
//! provider), `GET /api/profile`, `PUT /api/profile/face` (R10039001), `DELETE /api/account`, `GET /api/auth/me`. The age screen and the
//! terms (R757000, R757001) are `consent.rs`'s.

use std::future::Future;
use std::net::IpAddr;
use std::sync::Arc;

use serde_json::{Value, json};

use crate::actor::rooms::release_rooms;
use crate::api::consent::{age_check_owed, terms_owed};
use crate::api::http::{
    ApiError, ApiErrorCode, ApiResult, Caller, Req, address_key, bad_request, caller_of, json, log_info,
    now_ms, rate_limited,
};
use crate::api::sign_in_limits::SignInRefusal;
use crate::api::username::own_username;
use crate::app::App;
use crate::auth::{ACCOUNT_DELETION_UNAVAILABLE_MESSAGE, AuthError, PasswordGrantOutcome, Session};
use crate::bot_api::Via;
use crate::config::USERNAME_SIGN_IN_WINDOW_MS;
use crate::cosmetics::{CosmeticKind, PickRefusal, check_pick, check_picture_pick, registry};
use crate::db::store::{FacePatch, MeReads, Profile, ProfileStatus};
use crate::social::no_content;
use crate::username::sign_in_name;

// R160: sign-up and sign-in answer alike for every outcome that depends on whether an account exists
// ("no such account", "wrong password", "already registered"), so neither is an account-enumeration
// oracle; one error per endpoint, since the route already tells them apart.
const SIGN_IN_FAILED_MESSAGE: &str = "That email and password don't match an account.";

// R1443: the one refusal of a sign-in by username, whatever was wrong (R160), and its two answers that
// say nothing about an account: a rate limit (R192) and a provider nobody could reach. The client shows
// its own copy of the first (`USERNAME_SIGN_IN_FAILED_MESSAGE` in `net/auth.ts`).
const USERNAME_SIGN_IN_FAILED_MESSAGE: &str = "That username and password don't match an account.";
const USERNAME_SIGN_IN_RATE_LIMITED_MESSAGE: &str = "too many sign-in attempts; wait, then try again";
const USERNAME_SIGN_IN_UNAVAILABLE_MESSAGE: &str = "the sign-in service couldn't be reached";

const ACCOUNT_DELETION_IN_MATCH_MESSAGE: &str =
    "Finish or concede your match before you delete your account.";
const ACCOUNT_DELETION_IN_SERIES_MESSAGE: &str =
    "Finish your Conquest series before you delete your account.";
const ACCOUNT_DELETION_IN_DAILY_MESSAGE: &str =
    "Finish or concede your daily games before you delete your account.";
const ACCOUNT_DELETION_IN_BOT_GAME_MESSAGE: &str =
    "One of your bots is playing a game. Revoke its token and wait for its games to end, then try again.";

/// A non-empty string field, or a 400 naming it.
fn required_str(body: &Value, key: &str) -> Result<String, ApiError> {
    match body.get(key) {
        Some(Value::String(value)) if !value.is_empty() => Ok(value.clone()),
        _ => Err(ApiError::new(
            ApiErrorCode::BadRequest,
            format!("\"{key}\" must be a string"),
        )),
    }
}

/// Anything the provider rejects is a 401, not a 500: a rejected sign-in is expected, not a server
/// fault, and the provider's own wording never reaches the client (it would tell "no such account"
/// from "wrong password"). An unavailable answer the provider raised itself (the 503 of a server that
/// does not broker passwords) passes through unchanged.
async fn call_provider<T>(
    event: &'static str,
    message: &str,
    call: impl Future<Output = Result<T, AuthError>>,
) -> Result<T, ApiError> {
    match call.await {
        Ok(value) => Ok(value),
        Err(AuthError::Unavailable(text)) => Err(ApiError::new(ApiErrorCode::Unavailable, text)),
        Err(error) => {
            // Tokens and keys are never part of these arguments, so nothing secret is logged.
            tracing::warn!(event = event, reason = %error);
            Err(ApiError::new(ApiErrorCode::Unauthorized, message))
        }
    }
}

fn session_body(session: &Session) -> Value {
    json!({
        "accessToken": session.access_token,
        "refreshToken": session.refresh_token,
        "expiresAt": session.expires_at,
    })
}

/// `POST /api/auth/signin` (`AuthLevel::None`). §9.2 puts sign-in in the browser, against Supabase
/// Auth; this is the server-side equivalent BUILD M8's fixture accounts use under `E2E=1`. On Supabase
/// the provider answers 503 with where sign-in happens.
pub async fn sign_in(app: &Arc<App>, req: Req) -> ApiResult {
    let email = required_str(&req.body, "email")?;
    let password = required_str(&req.body, "password")?;
    let session = call_provider(
        "auth.signin_rejected",
        SIGN_IN_FAILED_MESSAGE,
        app.auth.sign_in(&email, &password),
    )
    .await?;
    Ok(json(
        200,
        json!({
            "userId": session.user.user_id,
            "emailVerified": session.user.email_verified,
            "session": session_body(&session),
        }),
    ))
}

fn username_refused() -> ApiError {
    ApiError::new(ApiErrorCode::Unauthorized, USERNAME_SIGN_IN_FAILED_MESSAGE)
}

/// R1443: a limit's refusal as its answer, the rate limit with its wait (R192), or the 503 of a try
/// that could not get its turn.
fn sign_in_refused(refusal: SignInRefusal) -> ApiError {
    match refusal {
        SignInRefusal::Spent { retry_after_ms } => {
            rate_limited(USERNAME_SIGN_IN_RATE_LIMITED_MESSAGE, retry_after_ms)
        }
        SignInRefusal::Busy => ApiError::new(ApiErrorCode::Unavailable, USERNAME_SIGN_IN_UNAVAILABLE_MESSAGE),
    }
}

/// `POST /api/auth/username-signin` (`AuthLevel::None`), R1443: a sign-in by username and password.
/// No player may learn another's address, so the server finds the profile holding the name (R1434's
/// key and tag) and signs in with its address, answering the session, whether the email is verified
/// and the authenticator app R665 still needs, never the address. No such name and every provider
/// refusal are one 401 (R160). Each 401 counts against the caller's address (R190), and every attempt
/// whose name reads counts against the name (R192): `api::sign_in_limits`.
pub async fn username_sign_in(app: &Arc<App>, req: Req) -> ApiResult {
    let username = required_str(&req.body, "username")?;
    let password = required_str(&req.body, "password")?;
    let slot = app
        .sign_in_limiter
        .address_slot(&address_key(&req.address))
        .await
        .map_err(sign_in_refused)?;
    let answer = sign_in_by_name(app, &username, &password, req.network.ip()).await;
    // Only a refusal judged a password, so only it counts.
    match &answer {
        Err(error) if error.code == ApiErrorCode::Unauthorized => drop(slot),
        _ => slot.give_back(),
    }
    answer
}

async fn sign_in_by_name(app: &App, username: &str, password: &str, network: Option<IpAddr>) -> ApiResult {
    let Some((key, tag)) = sign_in_name(username) else {
        return Err(username_refused());
    };
    app.sign_in_limiter
        .name_try(&format!("username:{key}#{}", tag.unwrap_or(0)))
        .map_err(sign_in_refused)?;

    let mut tx = app.db.begin(None).await?;
    let profile = tx.profiles_get_by_username(&key, tag).await?;
    tx.commit().await?;
    let Some(profile) = profile.filter(|profile| !profile.email.is_empty()) else {
        return Err(username_refused());
    };

    match app.auth.password_grant(&profile.email, password, network).await {
        PasswordGrantOutcome::Granted(grant) => Ok(json(
            200,
            json!({
                "session": {
                    "accessToken": grant.access_token,
                    "refreshToken": grant.refresh_token,
                    "expiresIn": grant.expires_in,
                },
                "emailVerified": grant.email_verified,
                "secondFactor": grant.second_factor,
            }),
        )),
        PasswordGrantOutcome::Refused => {
            // No name, address or profile id in the line: it would tie a name to its address.
            tracing::warn!(event = "auth.username_signin_rejected");
            Err(username_refused())
        }
        PasswordGrantOutcome::RateLimited => Err(rate_limited(
            USERNAME_SIGN_IN_RATE_LIMITED_MESSAGE,
            USERNAME_SIGN_IN_WINDOW_MS,
        )),
        PasswordGrantOutcome::Unavailable => Err(ApiError::new(
            ApiErrorCode::Unavailable,
            USERNAME_SIGN_IN_UNAVAILABLE_MESSAGE,
        )),
    }
}

/// `GET /api/profile` (`AuthLevel::Active`): the account screen, who you are signed in as and how you
/// have done. Apart from `/api/auth/me`, the gate's read every guarded route resolves through, so a
/// results history scan is not behind every page load.
pub async fn get_profile(app: &Arc<App>, req: Req) -> ApiResult {
    let caller = caller_of(&req)?;
    let profile = &caller.profile;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let record = tx.results_record_for(&profile.id).await?;
    tx.commit().await?;
    let played = record.wins as i64 + record.losses as i64 + record.draws as i64;
    Ok(json(
        200,
        json!({
            "id": profile.id,
            "email": caller.user.email,
            "status": profile.status,
            // R3733000: for the account screen's "Member since" (epoch ms).
            "createdAt": profile.created_at,
            // R10039001: the raw picks, null until one is made: the header then shows the last game's portrait.
            "face": { "picture": profile.picture, "frame": profile.frame },
            // R612: never the hidden rating. The rank it moves is `GET /api/ranked`'s.
            "record": { "wins": record.wins, "losses": record.losses, "draws": record.draws },
            // Here so the client cannot disagree with itself on a played match: a draw is played, no
            // win and no loss; null with nothing played, so the screen can say "no matches yet".
            "winRate": if played == 0 { Value::Null } else { json!(record.wins as f64 / played as f64) },
        }),
    ))
}

/// `PUT /api/profile/face` `{ picture?, frame? }` (`AuthLevel::Active`, R10039001): picks the caller's profile
/// picture, the frame around it, or both; a key left out keeps its pick. 200 `{ face: { picture, frame } }`,
/// as `GET /api/profile` answers it. An id of another kind, or one the account does not own, is a 400 and
/// nothing is written.
pub async fn put_profile_face(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = &caller_of(&req)?.profile;
    let pick = |key: &str| match req.body.get(key) {
        None => Ok(None),
        Some(Value::String(id)) => Ok(Some(id.clone())),
        Some(_) => Err(bad_request(PickRefusal::WrongKind.message(key))),
    };
    let (picture, frame) = (pick("picture")?, pick("frame")?);
    if picture.is_none() && frame.is_none() {
        return Err(bad_request("a picture or a frame is required"));
    }
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let owned = tx.economy_cosmetics_get(&profile.id).await?;
    if let Some(id) = &picture {
        check_picture_pick(registry(), &owned, id)
            .map_err(|refusal| bad_request(refusal.message("picture")))?;
    }
    if let Some(id) = &frame {
        check_pick(registry(), &owned, CosmeticKind::ProfileFrame, id, None)
            .map_err(|refusal| bad_request(refusal.message("frame")))?;
    }
    let face = json!({
        "picture": picture.as_ref().or(profile.picture.as_ref()),
        "frame": frame.as_ref().or(profile.frame.as_ref()),
    });
    let patch = FacePatch {
        picture: picture.map(Some),
        frame: frame.map(Some),
    };
    tx.profiles_set_face(&profile.id, &patch).await?;
    tx.commit().await?;
    log_info(
        "profile.face_picked",
        json!({ "profileId": profile.id, "face": face }),
    );
    Ok(json(200, json!({ "face": face })))
}

/// `DELETE /api/account` (`AuthLevel::User`, so a pending or banned account can leave too): the
/// caller's profile, everything only it owns, then its sign-in; 204. A player in a live match, a
/// Conquest series or a running daily game, or whose bot is in a running arena or qualifier match, gets
/// 409: the actor, the series rules and the daily clock own how a game ends (R3727008, R8923000). The
/// profile goes first, so a provider that fails leaves only a sign-in, which a retry removes.
pub async fn delete_account(app: &Arc<App>, req: Req) -> ApiResult {
    let caller = caller_of(&req)?;
    remove_account(app, caller).await?;
    // No id in the line: the account is gone, and so is the reason to name it.
    tracing::info!(event = "account.deleted");
    Ok(no_content())
}

/// `DELETE /api/account`'s work, shared with the age screen's refusal (R757000, `consent.rs`), which
/// deletes an underage account the same way: the live-game refusals, the profile, then the sign-in.
pub(crate) async fn remove_account(app: &Arc<App>, caller: &Caller) -> Result<(), ApiError> {
    let jlore_id = app.auth.jlore_id_of(&caller.user.user_id).await?;
    remove_player(app, &caller.user.user_id).await?;
    // R10222004: the account at the login stays, and the login forgets that it was used here.
    if let Some(jlore_id) = jlore_id {
        app.auth.tell_left(&jlore_id).await;
    }
    Ok(())
}

/// `remove_account` without a request of the player's: the login's word that they are gone (R10222002).
pub(crate) async fn remove_player(app: &Arc<App>, user_id: &str) -> Result<(), ApiError> {
    if !app.auth.can_delete_users() {
        return Err(ApiError::new(
            ApiErrorCode::Unavailable,
            ACCOUNT_DELETION_UNAVAILABLE_MESSAGE,
        ));
    }
    let mut tx = app.db.begin(Some(user_id)).await?;
    let profile = tx.profiles_get_by_user_id(user_id).await?;
    tx.commit().await?;
    // A deletion the provider did not finish left the sign-in alone.
    if let Some(profile) = &profile {
        let banned = profile.status == ProfileStatus::Banned;
        app.auth.settle_ban(user_id, banned).await?;
        remove_profile(app, profile).await?;
    }
    app.auth.delete_user(user_id).await.map_err(ApiError::from)
}

async fn remove_profile(app: &Arc<App>, profile: &Profile) -> Result<(), ApiError> {
    if profile.in_match_id.is_some() {
        return Err(ApiError::new(
            ApiErrorCode::AlreadyInMatch,
            ACCOUNT_DELETION_IN_MATCH_MESSAGE,
        ));
    }
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let series = tx.series_active_for(&profile.id).await?;
    tx.commit().await?;
    if series.is_some() {
        return Err(ApiError::new(
            ApiErrorCode::Conflict,
            ACCOUNT_DELETION_IN_SERIES_MESSAGE,
        ));
    }
    // A live co-op match is refused as a live 1v1 is; migration 0051's check refuses the delete
    // behind this should a match start in between (R1497000).
    if crate::duos::live_match_of(app, &profile.id).await?.is_some() {
        return Err(ApiError::new(
            ApiErrorCode::AlreadyInMatch,
            ACCOUNT_DELETION_IN_MATCH_MESSAGE,
        ));
    }
    // R9256005: 0132's check refuses the delete behind this.
    if crate::battlegrounds::live_game_of(app, &profile.id)
        .await?
        .is_some()
    {
        return Err(ApiError::new(
            ApiErrorCode::AlreadyInMatch,
            ACCOUNT_DELETION_IN_MATCH_MESSAGE,
        ));
    }
    // R3727008: a running daily game is refused as a live match is, once each past its deadline is
    // lost on time (R3727000); 0012's `matches_seats_filled_unless_over_check` refuses the delete behind
    // this should one start in between, as the in-memory store does.
    let running = crate::daily::games::running_after_settling(app, &profile.id, app.daily.now()).await?;
    if running > 0 {
        return Err(ApiError::new(
            ApiErrorCode::Conflict,
            ACCOUNT_DELETION_IN_DAILY_MESSAGE,
        ));
    }
    // R8923000: a bot's arena or qualifier game holds no in-match flag (R7861010), yet its match seats the
    // owner, so it is refused as a live match is, with or without the Bot API on; 0012's check refuses
    // the delete behind this.
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let playing = tx.bot_arena_playing(&profile.id).await?;
    tx.commit().await?;
    if playing {
        return Err(ApiError::new(
            ApiErrorCode::Conflict,
            ACCOUNT_DELETION_IN_BOT_GAME_MESSAGE,
        ));
    }

    let now = now_ms();
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    // R1689000: the deletion ends every friendship, so each open challenge's unjoined room is freed,
    // as an unfriend frees it, not left open to anyone with its code (#5005).
    let open = tx.challenges_open_of(&profile.id, now).await?;
    release_rooms(
        &mut tx,
        open.into_iter().map(|challenge| challenge.room_code).collect(),
    )
    .await?;
    // R3730000: the lobbies it hosts or sits in go with it (0090's cascade), so their members are told.
    let lobbies = tx.lobbies_of_member(&profile.id, now).await?;
    // R9258000: a Battlegrounds lobby loses only its seat, and goes with its last person.
    let left = crate::battlegrounds::lobby::leave_for_good(&mut tx, &profile.id).await?;
    tx.profiles_remove(&profile.id).await?;
    tx.commit().await?;
    for lobby in &lobbies {
        crate::lobby::tell(app, &[lobby], &[]);
    }
    crate::battlegrounds::lobby::tell_left(app, left.as_ref());
    // The friendships went by cascade, so this account's watch of a friend's 1v1 match or co-op game
    // (R2881000) ends at once, as an unfriend or a block ends one (`social::watch::revoke_between`).
    let watchers = crate::social::watch::revoke_watcher(app, &profile.id);
    log_info("account.watchers_revoked", json!({ "watchersRevoked": watchers }));
    Ok(())
}

/// `get_me`'s route, which `http::resolve_caller` matches to read what it answers with (#9580).
pub const ME_PATH: &str = "/api/auth/me";

/// `GET /api/auth/me` (`AuthLevel::User`): §9.4's code screen's read, so a pending account can see
/// it needs a code. Every other authenticated endpoint is `active` and 403s it (BUILD M6-T1).
pub async fn get_me(app: &Arc<App>, req: Req) -> ApiResult {
    let caller = caller_of(&req)?;
    let profile = &caller.profile;
    // R259, R264: the profile's own unfinished Conquest series: between games `currentMatchId` is
    // null, and this is how a player who waited (the older ticket, or the room's host) learns there is
    // a deck to pick.
    // SPEC §11 R897000: its own open queue ticket, so a client whose ticket expired stops waiting with
    // a rejoin message. R1566000: its own live co-op match (as `GET /api/duos/live`), which sets no
    // in-match flag, so the menus' banner offers the way back (§13.8). #6128: all in one statement,
    // which #9580 runs in the caller lookup's transaction (`http::resolve_caller`).
    let Some(reads) = caller.me.as_deref().cloned() else {
        return Err(ApiError::internal(
            "the caller lookup read nothing for this route",
        ));
    };
    let MeReads {
        match_id,
        series,
        consent,
        queued,
        duos_match_id: duos,
        battlegrounds_game_id,
        battlegrounds_queued,
        bot,
    } = reads;
    // R10417000: a device account has no code to redeem.
    let device = caller.via == Via::Device;
    let needs_invite_code = !device && matches!(profile.status, crate::db::store::ProfileStatus::Pending);
    // R8982000: a game the caller's bot token plays is not one they can join (R7859004), so it is told by
    // the bot's name alone.
    let (match_id, series) = if bot.is_some() {
        (None, None)
    } else {
        (match_id, series)
    };
    let mut body = json!({
        // R612: the hidden rating is never sent, not even to its owner.
        "profile": { "id": profile.id, "status": profile.status },
        // §9.4: "Redeeming an invite code flips pending to active", so only a pending account is
        // shown the code screen. A banned account is not offered a way out of it.
        "needsInviteCode": needs_invite_code,
        "emailVerified": caller.user.email_verified,
        // §9.5: set while in a match, so a waiting player or a reloaded client finds it. Safe to
        // send: the socket still authenticates and stamps the seat from the token (§9.3).
        "currentMatchId": match_id,
        "currentSeriesId": series.map(|series| series.id),
        "currentDuosMatchId": duos,
        "queued": queued,
        // So a player can see WHICH account they are signed in as. From the auth provider's user
        // (where §9.4 step 1 reads `emailVerified`), never the token's user-editable user_metadata.
        "email": caller.user.email,
        // R1435: the caller's username, when it may next change, and whether the prompt after
        // activation is owed; the last two only for its owner (R1436).
        "username": own_username(profile, now_ms()),
        // R757000: a pending account owes the age screen; R757001: an account owes agreement to the
        // terms in force. The client shows the consent screen for either; redemption refuses until
        // both are false.
        "ageCheckOwed": age_check_owed(profile, &consent),
        "termsOwed": terms_owed(&consent),
        // R1300000: `DEV_PROFILE_IDS` lists this account (R1310004: or it is a dev e2e fixture), so
        // the client shows the Dev tools panel. Every dev route checks again itself.
        "isDev": crate::api::dev::is_dev(app, profile),
        // R9249051
        "battlegroundsOpen": crate::battlegrounds::is_open(app),
        // R9256005
        "currentBattlegroundsGameId":
            battlegrounds_game_id.filter(|_| crate::battlegrounds::is_open(app)),
        // R9257000
        "battlegroundsQueued": battlegrounds_queued && crate::battlegrounds::is_open(app),
        // R10375003
        "jlardsOpen": crate::jlards::is_open(app),
        // R10420004
        "guestPlay": app.env.guest_play,
    });
    if let Some(name) = bot {
        body["botGame"] = json!({ "name": name });
    }
    if device {
        body["deviceAccount"] = json!(true);
    }
    Ok(json(200, body))
}
