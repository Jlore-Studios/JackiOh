//! The social socket (SPEC §9.4, §9.5, R3214000): `/ws/social`, one per signed-in tab, over which the
//! server says what changed instead of the tab polling every `SOCIAL_POLL_MS` (an open chat every
//! `CHAT_POLL_MS`).
//!
//! It signs in as `/ws/match` does (`authenticate_upgrade`: the `jackioh.bearer.` subprotocol, never the
//! address (R1379000), one request against the account's R109 budget (R2478000), §9.4's gate), and an
//! account holds at most `SOCIAL_SOCKETS_PER_ACCOUNT` of them. Every refusal is one `forbidden` frame
//! and a close with R148's codes, as `/ws/watch`'s. Its session is checked again every
//! `SOCIAL_SESSION_CHECK_SECONDS`, so a session the provider ended (R194) or an account banned
//! meanwhile is cut off.
//!
//! The server sends ten frames, each only what its account may read:
//! - `{type: "social", incoming, outgoing, unread, dailyWaiting, notificationsUnread, rush}`: `GET
//!   /api/social`'s body for the socket's account (`social_snapshot`), on connect, after every change
//!   to its challenges, unread counts, daily games (#3727), notification feed (R4039000) or Rush battle
//!   (R8359002: made, its run ended, its time up), when a challenge lapses, and in answer to a hello;
//! - `{type: "chat", friendId}`: a message with that friend was sent; no body rides it;
//! - `{type: "friends"}`: its friends list changed. A friend's status is not pushed;
//! - `{type: "lobby", code}`: a private lobby it is in (or was just removed from) changed (R3730000);
//! - `{type: "lobbyInvite", code, format, from}`: a friend invites it into their lobby (R3730005), a
//!   live toast; the feed keeps it too (R4039000);
//! - `{type: "lobbyInviteGone", code}`: the lobby of an invite it holds closed or started (R5476000);
//! - `{type: "notificationGone", kind, subject}`: a friend request or daily challenge it was sent was
//!   canceled by its sender (R5535000), or a replay share taken back (R5604000); the tab drops the held
//!   toast, and a `social` frame follows;
//! - `{type: "notification", notification}`: a row of its notification feed as it is written
//!   (R4039000), as `GET /api/notifications` lists it;
//! - `{type: "battlegroundsLobby", code}`: the Battlegrounds lobby it is in (or just left) changed, started or
//!   is open again (R9258000);
//! - `{type: "battlegroundsInvite", code, from}`: a friend invites it into one (R9258000), a live toast that
//!   no feed keeps.
//!
//! The tab reads the conversation, list or lobby itself after a `chat`, `friends` or `lobby` frame. The
//! socket takes one frame, `{type: "hello"}`, answered with a `social` frame at most once a
//! `WATCH_HELLO_INTERVAL_MS` (R2609000's interval), so a woken page's probe (R1441) hears a live socket.
//! Anything else is answered `malformed` and counted against R835002's budget, past which the socket is
//! closed with 1008.
//!
//! A push is made after its handler's commit, on the success path only; a failed read is logged and
//! dropped: the tab's next hello, or its polls once the socket is gone, read it again.
//!
//! R9530000: no change waits for a `social` frame's read. [`push_social`] notes which accounts are owed
//! one and returns, and at most `SOCIAL_READS_AT_ONCE` tasks read and send them behind the caller. An
//! account waiting is not noted twice, and one noted again while it is being read is read once more, its
//! overtaken frame unsent. Every other frame is sent where it is, so before the `social` frame it precedes.

use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Duration;

use indexmap::IndexMap;
use serde_json::{Value, json};
use tokio::sync::{oneshot, watch};

use crate::actor::contracts::SocketHandlers;
use crate::actor::guard::{CLOSE_POLICY_VIOLATED, SeatGuard};
use crate::actor::protocol::{SocketErrorCode, encode, error_message};
use crate::actor::ws_server::{
    AddressSlot, SOCIAL_PATH, Socket, UpgradeFailure, WS_CLOSE, authenticate_upgrade,
};
use crate::api::http::{ApiError, SOCKET_METHOD, assert_active, lock};
use crate::app::{App, now_ms};
use crate::config::{SOCIAL_READS_AT_ONCE, SOCIAL_SESSION_CHECK_SECONDS, SOCIAL_SOCKETS_PER_ACCOUNT};
use crate::notifications::store::NotificationKind;
use crate::social::reads::social_snapshot;

pub const TOO_MANY_TABS: &str = "too many open tabs";

const ONLY_HELLO: &str = r#"a social socket takes only "hello""#;

/// The generation a social socket's hellos are answered under (`SeatGuard::hello_answer_allowed`).
const HELLO_GENERATION: u64 = 0;

/// The open social sockets of each account, one per `App` (`Social::live`). Never logged.
pub struct LiveSockets {
    by_account: Mutex<IndexMap<String, Vec<Socket>>>,
    /// The `App` these are, for the tasks that read; [`serve`] sets it before its first socket is held.
    app: OnceLock<Weak<App>>,
    pushes: Mutex<Pushes>,
    /// How many accounts are owed a frame.
    owed: watch::Sender<usize>,
}

impl Default for LiveSockets {
    fn default() -> LiveSockets {
        LiveSockets {
            by_account: Mutex::default(),
            app: OnceLock::new(),
            pushes: Mutex::default(),
            owed: watch::Sender::new(0),
        }
    }
}

/// R9530000: the `social` frames still to be sent.
#[derive(Default)]
struct Pushes {
    /// The accounts owed one, the longest waiting first.
    owed: IndexMap<String, Owed>,
    /// The tasks reading, at most `SOCIAL_READS_AT_ONCE`.
    readers: usize,
}

#[derive(Default)]
struct Owed {
    /// A task is reading it, so no other does.
    reading: bool,
    /// Noted again since that read began, which may have missed the change.
    again: bool,
    /// Dropped with the entry, which wakes [`push_social_sent`].
    waiting: Vec<oneshot::Sender<()>>,
}

impl Pushes {
    /// Owes `id` a frame. `true` when one more reader is to be started for it.
    fn owe(&mut self, id: &str, waiting: Option<oneshot::Sender<()>>) -> bool {
        let new = !self.owed.contains_key(id);
        let owed = self.owed.entry(id.to_string()).or_default();
        owed.again = owed.reading;
        owed.waiting.extend(waiting);
        let start = new && self.readers < SOCIAL_READS_AT_ONCE;
        self.readers += usize::from(start);
        start
    }

    /// The longest-waiting account nobody is reading, now being read; `None` ends the reader that asks.
    fn take(&mut self) -> Option<String> {
        let Some((id, owed)) = self.owed.iter_mut().find(|(_, owed)| !owed.reading) else {
            self.readers = self.readers.saturating_sub(1);
            return None;
        };
        owed.reading = true;
        Some(id.clone())
    }

    /// `id`'s read is over. Its entry, when nothing was noted since the read began, so the frame read is
    /// the one to send; `None` when something was, and `id` waits, last, to be read again.
    fn read(&mut self, id: &str) -> Option<Owed> {
        let mut owed = self.owed.shift_remove(id)?;
        if !owed.again {
            return Some(owed);
        }
        owed.reading = false;
        owed.again = false;
        self.owed.insert(id.to_string(), owed);
        None
    }
}

impl LiveSockets {
    fn try_add(&self, id: &str, socket: &Socket) -> bool {
        let mut by_account = lock(&self.by_account);
        let sockets = by_account.entry(id.to_string()).or_default();
        sockets.retain(Socket::is_open);
        if sockets.len() >= SOCIAL_SOCKETS_PER_ACCOUNT {
            return false;
        }
        sockets.push(socket.clone());
        true
    }

    fn remove(&self, id: &str, socket: &Socket) {
        let mut by_account = lock(&self.by_account);
        if let Some(sockets) = by_account.get_mut(id) {
            sockets.retain(|held| held != socket);
            if sockets.is_empty() {
                by_account.shift_remove(id);
            }
        }
    }

    /// R6023000: the open social sockets, and how many of them are `id`'s.
    pub fn open_counts(&self, id: &str) -> (usize, usize) {
        let by_account = lock(&self.by_account);
        let open = |account: &str| {
            by_account.get(account).map_or(0, |sockets| {
                sockets.iter().filter(|socket| socket.is_open()).count()
            })
        };
        (by_account.keys().map(|account| open(account)).sum(), open(id))
    }

    pub fn open_total(&self) -> usize {
        self.open_counts("").0
    }

    /// Resolves once no account is owed a `social` frame.
    pub async fn idle(&self) {
        let mut owed = self.owed.subscribe();
        let _ = owed.wait_for(|owed| *owed == 0).await;
    }

    /// Owes each of `ids` holding a socket a frame, and starts its readers. One with none is owed nothing:
    /// a tab that connects later reads after the change. With `wait`, what resolves as each is done.
    fn owe(&self, ids: &[&str], wait: bool) -> Vec<oneshot::Receiver<()>> {
        let mut sent = Vec::new();
        // Unset, no socket was ever held.
        let Some(app) = self.app.get() else { return sent };
        let mut pushes = lock(&self.pushes);
        for id in ids {
            if self.of(id).is_empty() {
                continue;
            }
            let waiting = wait.then(|| {
                let (waiting, done) = oneshot::channel();
                sent.push(done);
                waiting
            });
            if pushes.owe(id, waiting) {
                tokio::spawn(read_owed(app.clone()));
            }
        }
        self.owed.send_replace(pushes.owed.len());
        sent
    }

    /// The next account to read. One whose sockets all closed while it waited is owed nothing.
    fn take(&self) -> Option<String> {
        let mut pushes = lock(&self.pushes);
        loop {
            let id = pushes.take()?;
            if !self.of(&id).is_empty() {
                return Some(id);
            }
            pushes.owed.shift_remove(&id);
            self.owed.send_replace(pushes.owed.len());
        }
    }

    /// `id`'s read is over, with its frame unless it failed. Sent under the lock [`LiveSockets::owe`]
    /// takes, so a change noted after it is read anew.
    fn read(&self, id: &str, frame: Option<&str>) {
        let mut pushes = lock(&self.pushes);
        let done = pushes.read(id);
        if let (Some(_), Some(frame)) = (&done, frame) {
            for socket in self.of(id) {
                socket.send(frame);
            }
        }
        self.owed.send_replace(pushes.owed.len());
        // Whoever waits wakes here, with the frame sent.
        drop(done);
    }

    fn of(&self, id: &str) -> Vec<Socket> {
        lock(&self.by_account)
            .get(id)
            .map(|sockets| {
                sockets
                    .iter()
                    .filter(|socket| socket.is_open())
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }
}

pub struct LiveSocket {
    app: Weak<App>,
    socket: Socket,
    id: String,
    /// R835002's malformed budget and R2609000's hello interval, this socket's own.
    guard: Mutex<SeatGuard>,
}

impl Drop for LiveSocket {
    fn drop(&mut self) {
        if let Some(app) = self.app.upgrade() {
            app.social.live.remove(&self.id, &self.socket);
        }
    }
}

impl LiveSocket {
    fn receive(&self, text: &str) {
        let now = now_ms();
        if is_hello(text) {
            if !lock(&self.guard).hello_answer_allowed(HELLO_GENERATION, now) {
                return;
            }
            let Some(app) = self.app.upgrade() else { return };
            let socket = self.socket.clone();
            let id = self.id.clone();
            tokio::spawn(async move { send_social(&app, &id, &[socket]).await });
            return;
        }
        // The close calls no handler of this file back, but the lock is let go first all the same.
        let spent = lock(&self.guard).note_malformed(now);
        self.socket.send(encode(&error_message(
            SocketErrorCode::Malformed,
            ONLY_HELLO,
            None,
        )));
        if spent {
            self.socket
                .close(Some(CLOSE_POLICY_VIOLATED), Some("too many malformed frames"));
        }
    }
}

fn is_hello(text: &str) -> bool {
    serde_json::from_str::<Value>(text)
        .ok()
        .is_some_and(|frame| frame.get("type").and_then(Value::as_str) == Some("hello"))
}

fn refuse(socket: &Socket, code: u16, message: &str) {
    socket.send(encode(&error_message(SocketErrorCode::Forbidden, message, None)));
    socket.close(Some(code), Some(message));
}

/// Refuses `socket` for `failure`, and tells `app.route_health` which it was (#3826).
fn refuse_for(app: &App, socket: &Socket, failure: UpgradeFailure) {
    match failure {
        UpgradeFailure::Refused { code, message } => {
            app.route_health.answered(SOCKET_METHOD, SOCIAL_PATH);
            refuse(socket, code, &message);
        }
        UpgradeFailure::Threw(message) => {
            tracing::error!(event = "ws.social.threw", message = %message);
            app.route_health.threw(SOCKET_METHOD, SOCIAL_PATH, &message);
            refuse(socket, WS_CLOSE.internal, "something went wrong");
        }
    }
}

async fn social_frame(app: &App, id: &str) -> Result<String, ApiError> {
    let mut frame = social_snapshot(app, id).await?;
    if let Value::Object(fields) = &mut frame {
        fields.insert("type".to_string(), json!("social"));
    }
    Ok(frame.to_string())
}

async fn send_social(app: &App, id: &str, sockets: &[Socket]) {
    match social_frame(app, id).await {
        Ok(frame) => {
            for socket in sockets {
                socket.send(frame.as_str());
            }
        }
        Err(error) => {
            tracing::warn!(event = "social.live.read_failed", profileId = %id, message = %error.message);
        }
    }
}

/// R9530000: one reader. It reads and sends the frames owed, an account at a time, until none waits,
/// and holds the app only for the read in hand.
async fn read_owed(app: Weak<App>) {
    while let Some(app) = app.upgrade() {
        let Some(id) = app.social.live.take() else {
            return;
        };
        let (reading, of) = (Arc::clone(&app), id.clone());
        // Its own task: a panic ends this read alone.
        let read = tokio::spawn(async move { social_frame(&reading, &of).await }).await;
        let failed = |message: &str| {
            tracing::warn!(event = "social.live.read_failed", profileId = %id, message = %message);
        };
        let frame = match read {
            Ok(Ok(frame)) => Some(frame),
            Ok(Err(error)) => {
                failed(&error.message);
                None
            }
            Err(error) => {
                failed(&error.to_string());
                None
            }
        };
        app.social.live.read(&id, frame.as_deref());
    }
}

/// R3214000, R9530000: each of `ids` holding a social socket is sent its own `social` frame, read behind
/// the caller, who does not wait. Called after the change's commit.
pub fn push_social(app: &App, ids: &[&str]) {
    app.social.live.owe(ids, false);
}

/// [`push_social`], resolving once each of those frames is sent, or its read failed or its sockets closed:
/// for what already runs behind its answer and says when it has told everything (`daily::told`).
pub(crate) async fn push_social_sent(app: &App, ids: &[&str]) {
    for done in app.social.live.owe(ids, true) {
        // An error is the entry dropped: done.
        let _ = done.await;
    }
}

pub fn push_social_after(app: &Arc<App>, ids: Vec<String>, after_ms: i64) {
    let app = Arc::downgrade(app);
    let wait = Duration::from_millis(u64::try_from(after_ms).unwrap_or(0));
    tokio::spawn(async move {
        tokio::time::sleep(wait).await;
        let Some(app) = app.upgrade() else { return };
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        push_social(&app, &ids);
    });
}

fn send_to(app: &App, id: &str, frame: &str) {
    for socket in app.social.live.of(id) {
        socket.send(frame);
    }
}

/// R3214000: a message from `sender` to `recipient` was sent; their sockets are told, nothing of it.
pub fn nudge_chat(app: &App, sender: &str, recipient: &str) {
    send_to(
        app,
        recipient,
        &json!({ "type": "chat", "friendId": sender }).to_string(),
    );
    send_to(
        app,
        sender,
        &json!({ "type": "chat", "friendId": recipient }).to_string(),
    );
}

pub fn nudge_friends(app: &App, ids: &[&str]) {
    let frame = json!({ "type": "friends" }).to_string();
    for id in ids {
        send_to(app, id, &frame);
    }
}

/// R3730000: lobby `code` changed: each of `ids`, its members old and new, is told which lobby, and
/// nothing of it; the tab reads the lobby itself, as its member.
pub fn nudge_lobby(app: &App, ids: &[&str], code: &str) {
    let frame = json!({ "type": "lobby", "code": code }).to_string();
    for id in ids {
        send_to(app, id, &frame);
    }
}

/// R9258000: Battlegrounds lobby `code` changed, as `nudge_lobby` says it of a friend game's.
pub fn nudge_battlegrounds_lobby(app: &App, ids: &[&str], code: &str) {
    let frame = json!({ "type": "battlegroundsLobby", "code": code }).to_string();
    for id in ids {
        send_to(app, id, &frame);
    }
}

pub fn send_battlegrounds_invite(app: &App, to: &str, code: &str, from: &Value) {
    let frame = json!({ "type": "battlegroundsInvite", "code": code, "from": from }).to_string();
    send_to(app, to, &frame);
}

pub fn send_lobby_invite_gone(app: &App, to: &str, code: &str) {
    let frame = json!({ "type": "lobbyInviteGone", "code": code }).to_string();
    send_to(app, to, &frame);
}

/// R5535000, R5604000: the request, challenge or replay share `subject` (of `kind`) was canceled or
/// taken back, so `to`'s held toast is gone; the caller sends `to`'s `social` frame after it.
pub fn send_notification_gone(app: &App, to: &str, kind: NotificationKind, subject: &str) {
    let frame = json!({ "type": "notificationGone", "kind": kind.as_str(), "subject": subject }).to_string();
    send_to(app, to, &frame);
}

pub fn send_lobby_invite(app: &App, to: &str, code: &str, format: &str, from: &Value) {
    let frame = json!({ "type": "lobbyInvite", "code": code, "format": format, "from": from }).to_string();
    send_to(app, to, &frame);
}

pub fn send_notification(app: &App, to: &str, notification: &Value) {
    let frame = json!({ "type": "notification", "notification": notification }).to_string();
    send_to(app, to, &frame);
}

/// Serves a social socket no listener counts.
pub async fn serve(app: &Arc<App>, socket: &Socket, token: Option<String>) -> Option<Arc<LiveSocket>> {
    serve_counted(app, socket, token, None).await
}

/// R3214000: signs the socket in, adds it to its account's sockets, sends `social` and checks its session
/// from then on. `slot` is its connection count (R9577000).
pub(crate) async fn serve_counted(
    app: &Arc<App>,
    socket: &Socket,
    token: Option<String>,
    slot: Option<&mut AddressSlot>,
) -> Option<Arc<LiveSocket>> {
    if !socket.is_open() {
        return None;
    }
    let profile = match authenticate_upgrade(app, token.clone(), SOCIAL_PATH, slot).await {
        Ok(profile) => profile,
        Err(failure) => {
            refuse_for(app, socket, failure);
            return None;
        }
    };
    app.social.live.app.get_or_init(|| Arc::downgrade(app));
    if !app.social.live.try_add(&profile.id, socket) {
        tracing::info!(event = "ws.social.too_many", profileId = %profile.id, limit = SOCIAL_SOCKETS_PER_ACCOUNT);
        app.route_health.answered(SOCKET_METHOD, SOCIAL_PATH);
        refuse(socket, WS_CLOSE.forbidden, TOO_MANY_TABS);
        return None;
    }
    let live = Arc::new(LiveSocket {
        app: Arc::downgrade(app),
        socket: socket.clone(),
        id: profile.id,
        guard: Mutex::new(SeatGuard::default()),
    });
    let heard = Arc::downgrade(&live);
    socket.attach(SocketHandlers {
        message: Box::new(move |text: String| {
            if let Some(live) = heard.upgrade() {
                live.receive(&text);
            }
        }),
        close: Box::new(|| {}),
    });
    if !socket.is_open() {
        return None;
    }
    match social_frame(app, &live.id).await {
        Ok(frame) => socket.send(frame),
        Err(error) => {
            refuse_for(app, socket, UpgradeFailure::Threw(error.message));
            return None;
        }
    }
    app.route_health.answered(SOCKET_METHOD, SOCIAL_PATH);
    watch_session(&live, token.unwrap_or_default());
    Some(live)
}

/// R3214000: every `SOCIAL_SESSION_CHECK_SECONDS` while `live` is open, its session is checked again
/// (`session_holds`); a refusal closes it with its code and words. A check that could not be made is
/// logged and the next one tries again.
fn watch_session(live: &Arc<LiveSocket>, token: String) {
    let live = Arc::downgrade(live);
    let every = Duration::from_secs(u64::try_from(SOCIAL_SESSION_CHECK_SECONDS).unwrap_or(1));
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(every).await;
            let Some(held) = live.upgrade() else { return };
            if !held.socket.is_open() {
                return;
            }
            let Some(app) = held.app.upgrade() else { return };
            match session_holds(&app, &token, &held.id).await {
                Ok(()) => {}
                Err(UpgradeFailure::Refused { code, message }) => {
                    tracing::info!(event = "ws.social.session_ended", profileId = %held.id, code);
                    refuse(&held.socket, code, &message);
                    return;
                }
                Err(UpgradeFailure::Threw(message)) => {
                    tracing::warn!(event = "ws.social.session_check_failed", profileId = %held.id, message = %message);
                }
            }
        }
    });
}

/// R3214000: what the upgrade checked still holds for `id`: `token` verifies (a session the provider
/// ended does not, R194) as `id`'s user, and that profile passes §9.4's gate. Not counted against R109.
async fn session_holds(app: &App, token: &str, id: &str) -> Result<(), UpgradeFailure> {
    let signed_out = || UpgradeFailure::refused(WS_CLOSE.unauthorized, "sign in first");
    let Ok(user) = app.auth.verify(token).await else {
        return Err(signed_out());
    };
    let mut tx = app.db.begin(Some(&user.user_id)).await?;
    let profile = tx.profiles_get_by_user_id(&user.user_id).await?;
    tx.commit().await?;
    let Some(profile) = profile.filter(|profile| profile.id == id) else {
        return Err(signed_out());
    };
    assert_active(&profile).map_err(|error| UpgradeFailure::refused(WS_CLOSE.forbidden, &error.message))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r6023000_open_counts_leave_out_closed_sockets_and_count_the_callers_apart() {
        let live = LiveSockets::default();
        let (mine, _mine_frames) = Socket::channel();
        let (theirs, _theirs_frames) = Socket::channel();
        let (closed, _closed_frames) = Socket::channel();
        assert!(live.try_add("dev", &mine));
        assert!(live.try_add("other", &theirs));
        assert!(live.try_add("other", &closed));
        assert_eq!(live.open_counts("dev"), (3, 1));
        closed.close(None, None);
        assert_eq!(live.open_counts("dev"), (2, 1));
        assert_eq!(live.open_counts("nobody"), (2, 0));
        live.remove("dev", &mine);
        assert_eq!(live.open_counts("dev"), (1, 0));
    }

    #[test]
    fn r9530000_an_account_marked_while_read_is_read_once_more() {
        let mut pushes = Pushes::default();
        let (waiting, mut done) = oneshot::channel();
        assert!(pushes.owe("ana", None), "a reader is started");
        assert!(!pushes.owe("ana", None), "waiting already");
        assert_eq!(pushes.take().as_deref(), Some("ana"));
        assert!(!pushes.owe("ana", Some(waiting)), "its reader reads it again");
        assert!(!pushes.owe("ana", None), "noted already");
        assert!(pushes.read("ana").is_none(), "the overtaken frame is not sent");
        assert_eq!(
            done.try_recv(),
            Err(oneshot::error::TryRecvError::Empty),
            "nor is the waiter woken"
        );
        assert_eq!(pushes.take().as_deref(), Some("ana"));
        assert!(pushes.read("ana").is_some(), "the frame holding every change is");
        assert_eq!(
            done.try_recv(),
            Err(oneshot::error::TryRecvError::Closed),
            "and whoever waited wakes"
        );
        assert_eq!(pushes.take(), None);
        assert_eq!((pushes.owed.len(), pushes.readers), (0, 0));
    }

    #[test]
    fn r9530000_reads_at_once_stay_within_the_limit() {
        let mut pushes = Pushes::default();
        let accounts: Vec<String> = (0..SOCIAL_READS_AT_ONCE + 2)
            .map(|n| format!("account-{n}"))
            .collect();
        let started = accounts.iter().filter(|id| pushes.owe(id, None)).count();
        assert_eq!(started, SOCIAL_READS_AT_ONCE);
        // The first account's read is slow: the other readers go on past it, to the accounts still waiting.
        let taken: Vec<String> = (0..started).filter_map(|_| pushes.take()).collect();
        assert_eq!(taken, accounts[..SOCIAL_READS_AT_ONCE]);
        for (done, next) in [(1, SOCIAL_READS_AT_ONCE), (2, SOCIAL_READS_AT_ONCE + 1)] {
            assert!(pushes.read(&accounts[done]).is_some());
            assert_eq!(pushes.take().as_deref(), Some(accounts[next].as_str()));
        }
        assert_eq!(pushes.readers, SOCIAL_READS_AT_ONCE);
        // With none left waiting a reader ends, and the next account noted starts another.
        assert_eq!(pushes.take(), None);
        assert!(pushes.owe("late", None));
        assert!(!pushes.owe("later", None), "at the limit again");
    }
}
