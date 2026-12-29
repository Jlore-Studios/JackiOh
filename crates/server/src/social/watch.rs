//! Watching a friend's live game (SPEC S7, B50, B51; #939).
//!
//! `/ws/watch` is authenticated as `/ws/match` is (R1379000, §9.4's gate) and then takes one frame, the
//! hello. It is let in when the two accounts are friends with neither blocking the other and the friend
//! holds a seat in the live 1v1 it names, or a person's seat in the live co-op game it names (R2881000),
//! in which the watcher holds none and whose other person neither blocks nor is blocked by the watcher;
//! no setting turns watching off (R2615000). A live Battlegrounds game is watched so too, by a friend with no seat in
//! it who is blocked with nobody who has one (R9939001, `battlegrounds::spectate`). The match's actor then judges room (SPECTATORS_PER_MATCH)
//! and sends the friend's seat's views, each SPECTATE_DELAY_MS after the state it shows, `legal: []`.
//!
//! Every refusal is one `forbidden` frame and a close with R148's 4403 (4401 before sign-in, 4429 past
//! the account's budget (R2478000), 1011 for a fault), all with one message, so a socket never learns
//! which check said so. A later hello is answered with the view last sent (R1103000, so R1441's wake
//! probe hears a live socket); before the hello the socket waits behind `HelloGate` (R835002).
//! R2990000: a watcher throws emotes, `{ type: "emote", emote }` as a seat sends, from its own hand
//! (R2990001, `deal_spectator_emote_hand`) under its own limit (R2990002, `SPECTATOR_EMOTE_LIMITS`);
//! the actor relays each as `spectatorEmote` to both people's seats and the other watchers, never the
//! sender, never to one either way of a block (R2990003, `send_spectator_emote`). An emote frame naming
//! no pool id is answered `malformed`; every other frame is dropped unanswered, all within R2609000's
//! limits. Being let in is no standing leave (§9.8; B46): an unfriend or a block closes the watcher's
//! socket at once, as does a block between a co-op watcher and the friend's teammate.
//!
//! S7's `Friend.watchable` is `social::presence::standings`'s, which judges these checks for every
//! friend at once (`Tx::presence_watchable`, `Tx::presence_in_duos`, `Tx::presence_duos_blocked`,
//! `Tx::battlegrounds_watchable`).

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::Value;

use jackioh_engine::{DEALT_EMOJI_EMOTE_IDS, EmoteId, EmoteLimits, Rng, emote_gate_within};

use crate::actor::contracts::one_tx;
use crate::actor::guard::HelloGate;
use crate::actor::match_actor::WATCH_NOT_ALLOWED as NOT_ALLOWED;
use crate::actor::protocol::{ClientMessage, SocketErrorCode, encode, error_message, parse_client_message};
use crate::actor::registry::AttachError;
use crate::actor::ws_server::{Socket, UpgradeFailure, WATCH_PATH, WS_CLOSE, authenticate_upgrade};
use crate::api::http::SOCKET_METHOD;
use crate::app::App;
use crate::battlegrounds;
use crate::config::{
    SPECTATOR_EMOTE_COOLDOWN_MS, SPECTATOR_EMOTE_HAND_SIZE, SPECTATOR_EMOTE_WINDOW_MAX,
    SPECTATOR_EMOTE_WINDOW_MS,
};
use crate::db::store::{MatchPhase, MatchStatus, StoreError, Tx};
use crate::duos::registry::{registry, registry_if_made};
use crate::social::friends::are_friends;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Watched {
    Match,
    Duos,
    Battlegrounds,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WatchHello {
    pub match_id: String,
    pub friend_id: String,
}

/// Total, never panics: a JSON object whose `type` is `"hello"`, with non-empty string `matchId` and
/// `friendId`; the error is the reason a `malformed` frame gives.
pub fn parse_watch_hello(text: &str) -> Result<WatchHello, String> {
    let Ok(parsed) = serde_json::from_str::<Value>(text) else {
        return Err("every frame must be JSON".to_string());
    };
    let Some(frame) = parsed.as_object() else {
        return Err("every frame must be a JSON object".to_string());
    };
    if frame.get("type").and_then(Value::as_str) != Some("hello") {
        return Err(r#"a watch socket's first frame is "hello""#.to_string());
    }
    let text_of = |key: &str| {
        frame
            .get(key)
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
    };
    match (text_of("matchId"), text_of("friendId")) {
        (Some(match_id), Some(friend_id)) => Ok(WatchHello {
            match_id: match_id.to_ascii_lowercase(),
            friend_id: friend_id.to_ascii_lowercase(),
        }),
        _ => Err(r#""hello" needs "matchId" and "friendId""#.to_string()),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WatchFrame {
    Hello,
    Emote(EmoteId),
    /// An emote frame naming no pool id: answered `malformed` (R643), counted against R2609000's budget.
    Malformed(String),
    /// Anything else: counted against the malformed budget, unanswered (R2609000).
    Junk,
}

/// Total, never panics: what a watcher's frame is. Only a frame whose `type` is `"emote"` is ever
/// answered, so every other frame stays as unanswered as it was before R2990000.
pub fn parse_watch_frame(text: &str) -> WatchFrame {
    if parse_watch_hello(text).is_ok() {
        return WatchFrame::Hello;
    }
    match parse_client_message(text) {
        Ok(ClientMessage::Emote(message)) => WatchFrame::Emote(message.emote),
        Ok(_) => WatchFrame::Junk,
        Err(malformed) => {
            let typed_emote = serde_json::from_str::<Value>(text)
                .ok()
                .is_some_and(|frame| frame.get("type").and_then(Value::as_str) == Some("emote"));
            if typed_emote {
                WatchFrame::Malformed(malformed.reason)
            } else {
                WatchFrame::Junk
            }
        }
    }
}

/// R2990002: a watcher's emote limit, stricter than a seat's (`SEAT_EMOTE_LIMITS`), as `serverConfig.ts`.
pub const SPECTATOR_EMOTE_LIMITS: EmoteLimits = EmoteLimits {
    cooldown_ms: SPECTATOR_EMOTE_COOLDOWN_MS,
    window_ms: SPECTATOR_EMOTE_WINDOW_MS,
    window_max: SPECTATOR_EMOTE_WINDOW_MAX,
};

/// R2990002: whether the watching account `profile_id` may send an emote at `now`; one let through is
/// kept by account, one past the limit spends nothing.
pub fn spectator_emote_allowed(sent_at: &mut BTreeMap<String, Vec<i64>>, profile_id: &str, now: i64) -> bool {
    let history = sent_at.get(profile_id).map_or(&[][..], Vec::as_slice);
    let gate = emote_gate_within(history, now, SPECTATOR_EMOTE_LIMITS);
    if !gate.ok {
        return false;
    }
    let mut kept = gate.sent_at;
    kept.push(now);
    sent_at.insert(profile_id.to_string(), kept);
    true
}

/// R2990001: a watcher's own emote stream, so the deal never moves the match rng or any replay hash.
pub fn spectator_emote_stream(seed: &str, profile_id: &str) -> String {
    format!("{seed}:spectator-emotes:{profile_id}")
}

/// R2990001: the hand the watcher `profile_id` is dealt in the match seeded `seed`:
/// `SPECTATOR_EMOTE_HAND_SIZE` emoji, no voice line, in the pool's order as a seat's hand is (R1341).
/// Pure, so a reconnecting watcher or a rebuilt actor holds the same hand.
pub fn deal_spectator_emote_hand(seed: &str, profile_id: &str) -> Vec<EmoteId> {
    let mut rng = Rng::new(&spectator_emote_stream(seed, profile_id), 0);
    let dealt: Vec<EmoteId> = rng
        .shuffle(DEALT_EMOJI_EMOTE_IDS)
        .into_iter()
        .take(SPECTATOR_EMOTE_HAND_SIZE)
        .collect();
    DEALT_EMOJI_EMOTE_IDS
        .iter()
        .copied()
        .filter(|id| dealt.contains(id))
        .collect()
}

/// R2990000, R2990003: sends a watcher's emote `frame` to each of `recipients` that neither blocks the
/// watcher `sender_id` nor is blocked by it, in one store read. An actor calls it off its lock, once its
/// hand and limit let the emote through. A failed read sends it to no one: an emote is worth less than a
/// block.
pub async fn send_spectator_emote(
    app: Arc<App>,
    sender_id: String,
    recipients: Vec<(String, Socket)>,
    frame: String,
) {
    let ids: Vec<String> = recipients.iter().map(|(id, _)| id.clone()).collect();
    let blocked = one_tx!(app.db, Some(&sender_id), |t| t
        .blocks_with(&sender_id, &ids)
        .await?);
    match blocked {
        Ok(blocked) => {
            for (recipient_id, socket) in &recipients {
                if !blocked.contains(recipient_id) && socket.is_open() {
                    socket.send(frame.as_str());
                }
            }
        }
        Err(error) => {
            tracing::warn!(event = "watch.spectator_emote.blocks_failed", message = %error);
        }
    }
}

pub type WatchListener = HelloGate<WatchHello>;

/// Puts the watch's frame handlers on `socket` before its pump starts: the first hello is kept, later
/// frames dropped unread (B50). The handlers hold the gate weakly, so a refused socket frees itself.
pub fn listen(socket: &Socket) -> WatchListener {
    HelloGate::install(socket, parse_watch_hello)
}

enum WatchFailure {
    Refused {
        code: u16,
        message: String,
    },
    Threw(String),
    /// The socket went first; there is no one to answer.
    Gone,
}

fn refused(code: u16, message: &str) -> WatchFailure {
    WatchFailure::Refused {
        code,
        message: message.to_string(),
    }
}

impl From<StoreError> for WatchFailure {
    fn from(error: StoreError) -> WatchFailure {
        WatchFailure::Threw(error.to_string())
    }
}

impl From<UpgradeFailure> for WatchFailure {
    fn from(failure: UpgradeFailure) -> WatchFailure {
        match failure {
            UpgradeFailure::Refused { code, message } => WatchFailure::Refused { code, message },
            UpgradeFailure::Threw(message) => WatchFailure::Threw(message),
        }
    }
}

pub async fn serve(app: &Arc<App>, socket: &Socket, token: Option<String>, listener: WatchListener) {
    if !socket.is_open() {
        return;
    }
    let refuse = |code: u16, message: &str| {
        socket.send(encode(&error_message(SocketErrorCode::Forbidden, message, None)));
        socket.close(Some(code), Some(message));
    };
    match admit(app, socket, token, listener).await {
        Ok(()) => app.route_health.answered(SOCKET_METHOD, WATCH_PATH),
        Err(WatchFailure::Gone) => {}
        Err(WatchFailure::Refused { code, message }) => {
            app.route_health.answered(SOCKET_METHOD, WATCH_PATH);
            refuse(code, &message);
        }
        Err(WatchFailure::Threw(message)) => {
            tracing::error!(event = "ws.watch.threw", message = %message);
            app.route_health.threw(SOCKET_METHOD, WATCH_PATH, &message);
            refuse(WS_CLOSE.internal, "something went wrong");
        }
    }
}

async fn admit(
    app: &Arc<App>,
    socket: &Socket,
    token: Option<String>,
    listener: WatchListener,
) -> Result<(), WatchFailure> {
    // The account behind the upgrade, read as `/ws/match` reads it: the token (R1379000), its
    // profile, §9.4's gate.
    let watcher = authenticate_upgrade(app, socket, token, WATCH_PATH).await?;
    let Some(hello) = listener.wait().await else {
        // R835002: still open means no hello came in `WS_IDLE_TIMEOUT_SECONDS`; else no one to answer.
        return Err(if socket.is_open() {
            refused(WS_CLOSE.forbidden, NOT_ALLOWED)
        } else {
            WatchFailure::Gone
        });
    };
    let Some(watched) = may_watch(app, &watcher.id, &hello).await? else {
        tracing::info!(event = "watch.refused", matchId = %hello.match_id);
        return Err(refused(WS_CLOSE.forbidden, NOT_ALLOWED));
    };
    let (match_id, friend_id) = (&hello.match_id, &hello.friend_id);
    // R2990000: the name the watcher's emotes are shown under, the username its friends already see.
    let name = watcher.username();
    let attached = match watched {
        Watched::Match => {
            app.matches
                .attach_watcher(app, match_id, friend_id, &watcher.id, &name, socket.clone())
                .await
        }
        Watched::Duos => {
            registry(app)
                .attach_watcher(app, match_id, friend_id, &watcher.id, &name, socket.clone())
                .await
        }
        Watched::Battlegrounds => {
            battlegrounds::registry::registry(app)
                .attach_watcher(app, match_id, friend_id, &watcher.id, socket.clone())
                .await
        }
    };
    match attached {
        Ok(()) => {
            // An unfriend or block committed after the checks above, whose revoke ran before this socket
            // was in, is read now; from here on such a change revokes the socket itself.
            if may_watch(app, &watcher.id, &hello).await? != Some(watched) {
                tracing::info!(event = "watch.revoked_at_hello", matchId = %hello.match_id);
                let this_one = |watcher_id: &str, friend_id: &str| {
                    watcher_id == watcher.id && friend_id == hello.friend_id
                };
                revoke(
                    app,
                    this_one,
                    |watcher_id, friend_id, _| this_one(watcher_id, friend_id),
                    |watcher_id, friend_id, _| this_one(watcher_id, friend_id),
                );
            }
            Ok(())
        }
        Err(AttachError::Api(error)) => {
            tracing::info!(event = "watch.refused", matchId = %hello.match_id, reason = %error.message);
            Err(refused(WS_CLOSE.forbidden, NOT_ALLOWED))
        }
        Err(AttachError::Internal(message)) => Err(WatchFailure::Threw(message)),
    }
}

/// B50, as the store answers it: `watcher_id` may watch `hello`'s friend in `hello`'s match, 1v1,
/// co-op (R2881000) or Battlegrounds (R9939001), or none. Room is the actor's to judge, under its own lock.
pub async fn may_watch(
    app: &App,
    watcher_id: &str,
    hello: &WatchHello,
) -> Result<Option<Watched>, StoreError> {
    let mut tx = app.db.begin(Some(watcher_id)).await?;
    let mut allowed = watchable_in(&mut tx, watcher_id, &hello.friend_id, &hello.match_id).await?;
    if allowed == Some(Watched::Battlegrounds) && !battlegrounds::is_open(app) {
        allowed = None;
    }
    tx.commit().await?;
    Ok(allowed)
}

pub fn watcher_count(app: &App, match_id: &str) -> usize {
    app.matches.watcher_count(match_id)
        + registry_if_made(app).map_or(0, |duos| duos.watcher_count(match_id))
        + battlegrounds::registry::registry_if_made(app).map_or(0, |games| games.watcher_count(match_id))
}

/// B50, B45: `x` and `y` are no longer friends: a socket of either watching the other's seat is let go.
pub fn revoke_between(app: &App, x: &str, y: &str) -> usize {
    let between = |a: &str, b: &str| (a == x && b == y) || (a == y && b == x);
    revoke(
        app,
        between,
        |watcher, friend, _| between(watcher, friend),
        |watcher, friend, _| between(watcher, friend),
    )
}

/// B50, B46: one of `x` and `y` blocked the other: as `revoke_between`, and a socket of either watching
/// a co-op seat whose teammate is the other goes too (§13.6, R2881000), or a Battlegrounds game the other was
/// dealt a seat in (R9939001).
pub fn revoke_blocked(app: &App, x: &str, y: &str) -> usize {
    let between = |a: &str, b: &str| (a == x && b == y) || (a == y && b == x);
    revoke(
        app,
        between,
        |watcher, friend, teammate| between(watcher, friend) || between(watcher, teammate),
        |watcher, _, everyone| everyone.iter().any(|seated| between(watcher, seated)),
    )
}

/// B50: every watch by `profile_id` is let go (its account is deleted), and every watch of it, which only a
/// Battlegrounds game can still have, once they are out of it (R9939001).
pub fn revoke_watcher(app: &App, profile_id: &str) -> usize {
    revoke(
        app,
        |watcher, _| watcher == profile_id,
        |watcher, _, _| watcher == profile_id,
        |watcher, friend, _| watcher == profile_id || friend == profile_id,
    )
}

/// Lets go every watcher of a 1v1 match for which `in_match(watcher's, friend's)` holds, and of a
/// co-op game (R2881000) for which `in_duos(watcher's, friend's, friend's teammate's)` does, and of a
/// Battlegrounds game for which `in_battlegrounds(watcher's, friend's, everyone's in it)` does (R9939001).
fn revoke(
    app: &App,
    in_match: impl Fn(&str, &str) -> bool,
    in_duos: impl Fn(&str, &str, &str) -> bool,
    in_battlegrounds: impl Fn(&str, &str, &[&str]) -> bool,
) -> usize {
    app.matches.revoke_watchers(in_match)
        + registry_if_made(app).map_or(0, |duos| duos.revoke_watchers(in_duos))
        + battlegrounds::registry::registry_if_made(app)
            .map_or(0, |games| games.revoke_watchers(in_battlegrounds))
}

/// B50's store checks, in one transaction: `viewer_id` and `friend_id` are friends with neither
/// blocking the other; `match_id` is live, seats `friend_id` and not `viewer_id`. The match is a row
/// of `matches` or else of `duos_matches`, and neither blocks the friend's teammate either (§13.6,
/// R2881000).
async fn watchable_in(
    tx: &mut Tx<'_>,
    viewer_id: &str,
    friend_id: &str,
    match_id: &str,
) -> Result<Option<Watched>, StoreError> {
    if !are_friends(tx, viewer_id, friend_id).await? {
        return Ok(None);
    }
    // `matches_seats` first: it reads any id, where `matches_get` is handed match ids only.
    let Some(seats) = tx.matches_seats(match_id).await? else {
        // R2881000: no 1v1 match; a co-op game, perhaps.
        let Some(row) = tx.duos_matches_get(match_id).await? else {
            return battlegrounds_watchable_in(tx, viewer_id, friend_id, match_id).await;
        };
        // R3731002: a 2v2's team B people may be watched as team A's are.
        let Some(seat) = row.seat_of(friend_id) else {
            return Ok(None);
        };
        if row.ended_at.is_some() || row.seat_of(viewer_id).is_some() {
            return Ok(None);
        }
        let teammate = row.profile_at(seat.teammate());
        let blocked = tx.blocks_between(viewer_id, teammate).await?;
        return Ok((!blocked).then_some(Watched::Duos));
    };
    if seats.phase != MatchPhase::Live {
        return Ok(None);
    }
    let Some(row) = tx.matches_get(match_id).await? else {
        return Ok(None);
    };
    let seated = |id: &str| row.players.0 == id || row.players.1 == id;
    let live = row.status == MatchStatus::Live && seated(friend_id) && !seated(viewer_id);
    Ok(live.then_some(Watched::Match))
}

/// R9939001: for two friends, whether the game is live, the friend was dealt a seat in it and the viewer none, and no
/// block stands between the viewer and anyone who was. A friend who is out counts, so a watch that goes on after
/// their place outlives a dropped socket.
async fn battlegrounds_watchable_in(
    tx: &mut Tx<'_>,
    viewer_id: &str,
    friend_id: &str,
    game_id: &str,
) -> Result<Option<Watched>, StoreError> {
    let Some(row) = tx.battlegrounds_get(game_id).await? else {
        return Ok(None);
    };
    let owners: Vec<String> = row
        .seats
        .iter()
        .filter_map(|seat| seat.owner().map(str::to_string))
        .collect();
    let dealt = |id: &str| owners.iter().any(|owner| owner == id);
    if row.ended_at.is_some() || !dealt(friend_id) || dealt(viewer_id) {
        return Ok(None);
    }
    let blocked = tx.blocks_with(viewer_id, &owners).await?;
    Ok(blocked.is_empty().then_some(Watched::Battlegrounds))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hello_names_the_match_and_the_friend() {
        let hello = parse_watch_hello(r#"{"type":"hello","matchId":"m-1","friendId":"p-2","extra":1}"#);
        assert_eq!(
            hello,
            Ok(WatchHello {
                match_id: "m-1".to_string(),
                friend_id: "p-2".to_string(),
            })
        );
    }

    #[test]
    fn a_hello_with_uppercase_ids_is_read_lowercase() {
        let hello = parse_watch_hello(
            r#"{"type":"hello","matchId":"67E55044-10B1-426F-9247-BB680E5FE0C8","friendId":"67E55044-10B1-426F-9247-BB680E5FE0C11"}"#,
        );
        assert_eq!(
            hello,
            Ok(WatchHello {
                match_id: "67e55044-10b1-426f-9247-bb680e5fe0c8".to_string(),
                friend_id: "67e55044-10b1-426f-9247-bb680e5fe0c11".to_string(),
            })
        );
    }

    #[test]
    fn r2990001_a_watchers_hand_is_distinct_emoji_in_pool_order_dealt_from_seed_and_account() {
        use jackioh_engine::is_voice_emote;
        for n in 0..200 {
            let seed = format!("{n:032x}");
            let hand = deal_spectator_emote_hand(&seed, "watcher-a");
            assert_eq!(hand.len(), SPECTATOR_EMOTE_HAND_SIZE, "{seed}: {hand:?}");
            assert!(hand.iter().all(|id| !is_voice_emote(*id)), "{seed}: {hand:?}");
            let positions: Vec<usize> = hand
                .iter()
                .map(|id| {
                    DEALT_EMOJI_EMOTE_IDS
                        .iter()
                        .position(|pool| pool == id)
                        .unwrap_or(usize::MAX)
                })
                .collect();
            assert!(
                positions.windows(2).all(|pair| pair[0] < pair[1]),
                "distinct, in the pool's order: {seed}: {hand:?}"
            );
            assert_eq!(hand, deal_spectator_emote_hand(&seed, "watcher-a"), "{seed}");
        }
        let same_match = (0..200)
            .filter(|n| {
                let seed = format!("{n:032x}");
                deal_spectator_emote_hand(&seed, "watcher-a") == deal_spectator_emote_hand(&seed, "watcher-b")
            })
            .count();
        assert!(
            same_match <= 2,
            "two watchers held one hand in {same_match} of 200 matches"
        );
        assert_ne!(
            deal_spectator_emote_hand("seed-a", "watcher-a"),
            deal_spectator_emote_hand("seed-b", "watcher-a")
        );
        assert_eq!(
            spectator_emote_stream("match-42", "p-9"),
            "match-42:spectator-emotes:p-9"
        );
    }

    #[test]
    fn r10041002_a_watchers_deal_is_unmoved() {
        // Dealt before the pool grew, so a collected emoji moves no watcher's hand.
        use EmoteId::{Angry, Cool, Facepalm, Fire, Gasp, Shrug, Skull, Sob, WahWah, Wave};
        assert_eq!(
            deal_spectator_emote_hand("seed-a", "watcher-a"),
            [Sob, Angry, Shrug, Fire, Skull]
        );
        assert_eq!(
            deal_spectator_emote_hand("match-42", "watcher-a"),
            [WahWah, Wave, Facepalm, Cool, Gasp]
        );
    }

    #[test]
    fn r2990000_an_emote_frame_parses_and_one_outside_the_pool_is_malformed() {
        assert_eq!(
            parse_watch_frame(r#"{"type":"emote","emote":"heart"}"#),
            WatchFrame::Emote(EmoteId::Heart)
        );
        assert_eq!(
            parse_watch_frame(r#"{"type":"emote","emote":"greetings"}"#),
            WatchFrame::Emote(EmoteId::Greetings)
        );
        for outside in [
            r#"{"type":"emote","emote":"sobbing"}"#,
            r#"{"type":"emote","emote":7}"#,
            r#"{"type":"emote"}"#,
        ] {
            assert!(
                matches!(parse_watch_frame(outside), WatchFrame::Malformed(_)),
                "{outside}"
            );
        }
        assert_eq!(
            parse_watch_frame(r#"{"type":"hello","matchId":"m-1","friendId":"p-2"}"#),
            WatchFrame::Hello
        );
        for junk in [
            "not json",
            "[]",
            r#"{"type":"hello"}"#,
            r#"{"type":"action","action":{"type":"endTurn","nonce":"w-end"}}"#,
            r#"{"type":"aim","aim":null}"#,
            r#"{"type":"bogus"}"#,
        ] {
            assert_eq!(parse_watch_frame(junk), WatchFrame::Junk, "{junk}");
        }
    }

    #[test]
    fn r2990002_a_watchers_limit_is_the_server_configs_and_stricter_than_a_seats() {
        use jackioh_engine::SEAT_EMOTE_LIMITS;
        assert_eq!(SPECTATOR_EMOTE_LIMITS.cooldown_ms, SPECTATOR_EMOTE_COOLDOWN_MS);
        assert_eq!(SPECTATOR_EMOTE_LIMITS.window_ms, SPECTATOR_EMOTE_WINDOW_MS);
        assert_eq!(SPECTATOR_EMOTE_LIMITS.window_max, SPECTATOR_EMOTE_WINDOW_MAX);
        const {
            assert!(SPECTATOR_EMOTE_LIMITS.cooldown_ms > SEAT_EMOTE_LIMITS.cooldown_ms);
            assert!(SPECTATOR_EMOTE_LIMITS.window_max < SEAT_EMOTE_LIMITS.window_max);
            assert!(SPECTATOR_EMOTE_LIMITS.window_ms >= SEAT_EMOTE_LIMITS.window_ms);
        }
    }

    #[test]
    fn anything_else_is_malformed() {
        for text in [
            "not json",
            "[]",
            r#"{"type":"action","matchId":"m-1","friendId":"p-2"}"#,
            r#"{"type":"hello","matchId":"m-1"}"#,
            r#"{"type":"hello","matchId":"","friendId":"p-2"}"#,
            r#"{"type":"hello","matchId":"m-1","friendId":7}"#,
        ] {
            assert!(parse_watch_hello(text).is_err(), "{text}");
        }
    }

    #[test]
    fn r2990002_an_emote_past_the_limit_spends_nothing_and_one_let_through_is_kept_by_account() {
        let mut sent_at = BTreeMap::new();
        assert!(spectator_emote_allowed(&mut sent_at, "a", 0));
        assert!(!spectator_emote_allowed(
            &mut sent_at,
            "a",
            SPECTATOR_EMOTE_COOLDOWN_MS - 1
        ));
        assert_eq!(sent_at.get("a"), Some(&vec![0]));
        assert!(spectator_emote_allowed(&mut sent_at, "b", 1));
        assert!(spectator_emote_allowed(
            &mut sent_at,
            "a",
            SPECTATOR_EMOTE_COOLDOWN_MS
        ));
        assert_eq!(sent_at.get("a"), Some(&vec![0, SPECTATOR_EMOTE_COOLDOWN_MS]));
        assert_eq!(sent_at.get("b"), Some(&vec![1]));

        let max = i64::try_from(SPECTATOR_EMOTE_WINDOW_MAX).expect("a small count");
        assert!(max * SPECTATOR_EMOTE_COOLDOWN_MS < SPECTATOR_EMOTE_WINDOW_MS);
        let mut counted = BTreeMap::new();
        let sends: Vec<i64> = (0..max).map(|k| k * SPECTATOR_EMOTE_COOLDOWN_MS).collect();
        for at in &sends {
            assert!(spectator_emote_allowed(&mut counted, "a", *at), "{at}");
        }
        assert!(!spectator_emote_allowed(
            &mut counted,
            "a",
            max * SPECTATOR_EMOTE_COOLDOWN_MS
        ));
        assert_eq!(counted.get("a"), Some(&sends));
    }
}
