// The social socket (R3214000): one `/ws/social` per signed-in tab, which the server writes to when the
// tab's challenges, unread counts, chat or friends list change, so the social poll and an open chat's
// poll (`socialPoll.ts`, `ChatPanel.tsx`) send nothing while it is up. A `social` frame is the tab's own
// `GET /api/social` answer; a `chat` frame names the friend a message came from or went to, never its
// words; a `friends` frame says the friends list changed; a `lobby` frame names a private lobby that
// changed and a `lobbyInvite` a friend's invite into one (R3730000, R3730005); a `notification` is a row the server
// just wrote to the tab's notification feed (R4039000). The tab sends only `hello`, which the server answers with a
// `social` frame.
//
// The handshake is `/ws/match`'s: the token as an offered subprotocol (R1379000), never in the
// address. A drop reopens on the match socket's backoff and a woken page probes a quiet socket (R1441);
// a 4401 reopens at once with a renewed token (R1115000), and a refusal waits for another token.
// CLAUDE.md rule 7: nothing here is a rule, and the server sends a tab only what it may read.
// R5476000: a `lobbyInviteGone` frame drops a held lobby invite whose lobby closed or started.
// R5535000: a `notificationGone` frame drops a held notification toast whose request or challenge its sender canceled.
// R5604000: a share its sharer took back drops its toast the same way.

import {
  REFUSAL_CLOSE_CODES,
  UNAUTHORIZED_CLOSE_CODE,
  browserSocket,
  createBackoff,
  createWakeProbe,
  defaultMonotonic,
  defaultTimers,
  letGo,
  pageWake,
  type SocketFactory,
  type SocketLike,
  type Timers,
} from "../game/net.ts";
import { serverSocketUrl } from "../net/api.ts";
import { isFeedNotification, type FeedKind, type FeedNotification } from "../net/notifications.ts";
import type { Challenge, PlayerRef, SocialRead } from "../net/social.ts";
import { socketProtocols } from "../net/socketProtocols.ts";
import { isRecord } from "../wire/json.ts";

/** Must match `crates/server/src/actor/ws_server.rs`'s `SOCIAL_PATH`. */
export const SOCIAL_SOCKET_PATH = "/ws/social";

/** The one frame the tab sends: the server answers it with a `social` frame (R1441's wake probe hears it). */
const HELLO = JSON.stringify({ type: "hello" });

/** What the server pushed, as far as the client reads it. */
export type SocialPush =
  /** The tab's own `GET /api/social` answer; `socialPoll.ts` checks each entry as it checks the read's. */
  | { kind: "social"; read: SocialRead }
  /** A chat message to or from `friendId`: the open conversation with them reads its newest page. */
  | { kind: "chat"; friendId: string }
  /** The friends list changed: an open list reads again. */
  | { kind: "friends" }
  /** R3730000: private lobby `code` changed: an open lobby screen reads it again. */
  | { kind: "lobby"; code: string }
  /** R3730005: a friend invites the tab's account into their lobby, a toast nothing keeps. */
  | { kind: "lobbyInvite"; code: string; format: LobbyFormat; from: PlayerRef }
  /** R5476000: the lobby `code` closed or started, so the held invite for it is gone. */
  | { kind: "lobbyInviteGone"; code: string }
  /** R4039000: a row the server just wrote to the account's notification feed. */
  | { kind: "notification"; notification: FeedNotification }
  /** R5535000: the friend request or daily challenge `subject` was canceled by its sender, so a held toast of it is gone. R5604000: a `replayShared` row's share taken back the same way. */
  | { kind: "notificationGone"; notificationKind: NotificationGoneKind; subject: string };

/** A lobby's format, as `lobbyInvite` names it: a 2v2's too (R3731000). */
export type LobbyFormat = "duel" | "coop" | "2v2";

const LOBBY_FORMATS: readonly string[] = ["duel", "coop", "2v2"] satisfies readonly LobbyFormat[];

function isLobbyFormat(value: unknown): value is LobbyFormat {
  return typeof value === "string" && LOBBY_FORMATS.includes(value);
}

/** R5535000: the feed kinds a `notificationGone` frame names, the ones whose sender can take them back. R5604000: a share's sender can take it back too. */
export type NotificationGoneKind = Extract<FeedKind, "friendRequest" | "dailyChallenge" | "replayShared">;

const NOTIFICATION_GONE_KINDS: readonly string[] = ["friendRequest", "dailyChallenge", "replayShared"] satisfies readonly NotificationGoneKind[];

function isNotificationGoneKind(value: unknown): value is NotificationGoneKind {
  return typeof value === "string" && NOTIFICATION_GONE_KINDS.includes(value);
}

/** One text frame, or null for anything this client does not read (an error frame, junk). */
export function parseSocialPush(data: unknown): SocialPush | null {
  if (typeof data !== "string") return null;
  let parsed: unknown;
  try {
    parsed = JSON.parse(data);
  } catch {
    return null;
  }
  if (!isRecord(parsed)) return null;
  switch (parsed.type) {
    case "social": {
      const { incoming, outgoing, unread, dailyWaiting, notificationsUnread } = parsed;
      if (!Array.isArray(incoming) || !Array.isArray(outgoing) || !isRecord(unread)) return null;
      let read: SocialRead = { incoming: incoming as Challenge[], outgoing: outgoing as Challenge[], unread: unread as Record<string, number> };
      // #3727: the daily games waiting on the player; a frame without it (an older server) says none.
      if (typeof dailyWaiting === "number") read = { ...read, dailyWaiting };
      // R4039000: the feed's unread rows; a frame without it says none.
      if (typeof notificationsUnread === "number") read = { ...read, notificationsUnread };
      return { kind: "social", read };
    }
    case "chat":
      return typeof parsed.friendId === "string" ? { kind: "chat", friendId: parsed.friendId } : null;
    case "friends":
      return { kind: "friends" };
    case "lobby":
      return typeof parsed.code === "string" ? { kind: "lobby", code: parsed.code } : null;
    case "lobbyInvite": {
      const { code, format, from } = parsed;
      if (typeof code !== "string" || !isLobbyFormat(format) || !isRecord(from)) return null;
      if (typeof from.profileId !== "string" || typeof from.username !== "string") return null;
      return { kind: "lobbyInvite", code, format, from: { profileId: from.profileId, username: from.username } };
    }
    case "lobbyInviteGone":
      return typeof parsed.code === "string" ? { kind: "lobbyInviteGone", code: parsed.code } : null;
    case "notification":
      return isFeedNotification(parsed.notification) ? { kind: "notification", notification: parsed.notification } : null;
    case "notificationGone": {
      const { kind, subject } = parsed;
      if (!isNotificationGoneKind(kind) || typeof subject !== "string") return null;
      return { kind: "notificationGone", notificationKind: kind, subject };
    }
    default:
      return null;
  }
}

/**
 * The factory the tab's social socket is opened with; null opens none. It starts off under vitest
 * (`MODE` is `"test"` only there, as `main.tsx` says), since some tests stub `WebSocket` and count the
 * sockets a page opens; a test that drives the socket installs its own and puts null back. Not set in
 * `test/setup.ts`: a module a setup file imports is cached before a test file's `vi.mock` applies, so
 * this module's imports (`cards/cosmetics.ts` through `game/net.ts`) would never see a mocked one.
 */
let factory: SocketFactory | null = import.meta.env.MODE === "test" ? null : browserSocket;

/** Sets the factory the next `socialPoll.ts` start opens its socket with, or turns the socket off (null). */
export function setSocialSocketFactory(next: SocketFactory | null): void {
  factory = next;
}

export function socialSocketFactory(): SocketFactory | null {
  return factory;
}

export type SocialSocketOptions = {
  /** The bearer for each open: the tab's session, read again every time. */
  token: () => string | null;
  onPush: (push: SocialPush) => void;
  /** The socket turned live (its first `social` frame) or stopped being (it dropped or was replaced). */
  onLive: (live: boolean) => void;
  /** Test seam. Defaults to the browser's `WebSocket`. */
  socketFactory?: SocketFactory;
  url?: string;
  /** Test seam. Defaults to `setTimeout` / `clearTimeout`. */
  timers?: Timers;
  /** The reconnect jitter's draw (R1441), in [0, 1). */
  random?: () => number;
  /** Test seam for what wakes a page (R1441), returning its unlisten. */
  wake?: (handler: () => void) => () => void;
  monotonic?: () => number;
  now?: () => number;
};

export type SocialSocket = {
  /** Whether a `social` frame has come over the socket open now. */
  live: () => boolean;
  /**
   * Opens a socket when none is open and no drop's backoff step waits, unless the session's token is the
   * one last refused (R1115000), and replaces one opened with a token the session no longer holds.
   */
  retry: () => void;
  /** Lets go of the socket for good; `onLive` is not called. */
  close: () => void;
};

export function openSocialSocket(options: SocialSocketOptions): SocialSocket {
  const {
    token,
    onPush,
    onLive,
    socketFactory = browserSocket,
    url = serverSocketUrl(SOCIAL_SOCKET_PATH),
    timers = defaultTimers,
    random = Math.random,
    wake = pageWake,
    monotonic = defaultMonotonic,
    now = () => Date.now(),
  } = options;

  let socket: SocketLike | null = null;
  /** The token `socket` was opened with: its frames are that session's, and no other's. */
  let openedWith: string | null = null;
  let disposed = false;
  let live = false;
  /** The token a refusal closed the socket for; nothing opens again until the session holds another. */
  let refusedToken: string | null = null;
  /** A drop's backoff step waits: nothing but that step (or a page's wake probe) opens the next socket. */
  let waiting = false;

  const backoff = createBackoff(open, () => disposed, timers, random);
  function scheduleReopen(): void {
    waiting = true;
    backoff.schedule();
  }
  /** R1441: a woken page asks a quiet socket for its read, and replaces it if nothing answers. */
  const probe = createWakeProbe({
    socket: () => socket,
    sendProbe: (current) => {
      current.send(HELLO);
    },
    replace: (stale) => {
      socket = null;
      setLive(false);
      letGo(stale, "no answer", open);
    },
    disabled: () => disposed,
    timers,
    monotonic,
    now,
    wake,
  });

  function setLive(next: boolean): void {
    if (next === live) return;
    live = next;
    if (!disposed) onLive(next);
  }

  /** The session moved on (renewed, signed out, another account): its socket opens again for the new one. */
  function replace(stale: SocketLike): void {
    socket = null;
    probe.cancel();
    letGo(stale, "session changed");
    setLive(false);
    open();
  }

  function open(): void {
    backoff.cancel();
    waiting = false;
    if (disposed || socket !== null) return;
    const bearer = token();
    if (bearer === null || bearer === refusedToken) return;
    refusedToken = null;
    let created: SocketLike;
    try {
      created = socketFactory(url, socketProtocols(bearer));
    } catch {
      scheduleReopen();
      return;
    }
    socket = created;
    openedWith = bearer;
    probe.hear();
    created.onopen = () => {
      if (socket === created) probe.hear();
    };
    created.onmessage = (event) => {
      if (socket !== created) return;
      // A frame for a token the session no longer holds is never shown (an account switched under it).
      if (token() !== bearer) {
        replace(created);
        return;
      }
      probe.hear();
      probe.cancel();
      const push = parseSocialPush(event.data);
      if (push === null) return;
      if (push.kind === "social") {
        backoff.reset();
        setLive(true);
      }
      onPush(push);
    };
    created.onerror = () => {};
    created.onclose = (event) => {
      if (socket !== created) return;
      socket = null;
      probe.cancel();
      // What comes next is settled before `onLive(false)`, whose poll asks this socket to `retry`: the
      // drop's backoff must already wait then, or the retry would reopen at once (R1441).
      if (!disposed) afterClose(event.code, bearer);
      setLive(false);
    };
  }

  function afterClose(code: number, bearer: string): void {
    if (code === UNAUTHORIZED_CLOSE_CODE) {
      // R1115000: a 4401 refuses this handshake's token. One renewed meanwhile opens again now.
      const renewed = token();
      if (renewed !== null && renewed !== bearer) {
        open();
        return;
      }
    }
    if (REFUSAL_CLOSE_CODES.includes(code)) {
      refusedToken = bearer;
      return;
    }
    scheduleReopen();
  }

  probe.listen();
  open();

  return {
    live: () => live,
    retry: () => {
      if (disposed) return;
      if (socket === null) {
        // A drop's backoff opens the next one on its step (R1441); a retry only opens one nothing waits on.
        if (!waiting) open();
      } else if (token() !== openedWith) replace(socket);
    },
    close: () => {
      disposed = true;
      live = false;
      backoff.cancel();
      probe.dispose();
      const current = socket;
      socket = null;
      if (current !== null) letGo(current, "leaving");
    },
  };
}
