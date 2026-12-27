// The social socket (R3214000): one `/ws/social` per signed-in tab, written to when the tab's challenges,
// unread counts, chat or friends list change, so the social and chat polls send nothing while it is up.
// A `chat` frame names the friend, never the words; `lobby` and `lobbyInvite` (R3730000, R3730005); a
// `notification` is a row just written to the feed (R4039000). The tab sends only `hello`.
// The token rides as an offered subprotocol (R1379000), never in the address. A drop reopens on the match
// socket's backoff and a woken page probes a quiet socket (R1441); a 4401 reopens at once with a renewed
// token (R1115000), and a refusal waits for another token. Rule 7: the server sends a tab only what it may
// read. Take-backs drop a held toast: `lobbyInviteGone` (R5476000), `notificationGone` (R5535000), a share
// (R5604000).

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
import type { Challenge, PlayerRef, SocialRead, SocialRush } from "../net/social.ts";
import { socketProtocols } from "../net/socketProtocols.ts";
import { isRecord } from "../wire/json.ts";

/** Must match `crates/server/src/actor/ws_server.rs`'s `SOCIAL_PATH`. */
export const SOCIAL_SOCKET_PATH = "/ws/social";

/** The server answers with a `social` frame (R1441's wake probe hears it). */
const HELLO = JSON.stringify({ type: "hello" });

export type SocialPush =
  /** The tab's own `GET /api/social` answer; `socialPoll.ts` checks each entry as it checks the read's. */
  | { kind: "social"; read: SocialRead }
  | { kind: "chat"; friendId: string }
  | { kind: "friends" }
  | { kind: "lobby"; code: string }
  | { kind: "lobbyInvite"; code: string; format: InviteFormat; from: PlayerRef }
  | { kind: "lobbyInviteGone"; code: string }
  /** R9258000: a custom lobby of Battlegrounds changed. */
  | { kind: "battlegroundsLobby"; code: string }
  | { kind: "notification"; notification: FeedNotification }
  /** R5535000: `subject` was canceled by its sender, R5604000: or a `replayShared` row's share taken back. */
  | { kind: "notificationGone"; notificationKind: NotificationGoneKind; subject: string };

/** A lobby's format as `lobbyInvite` names it, a 2v2's too (R3731000); `battlegroundsInvite` is a frame of its own. */
export type LobbyFormat = "duel" | "coop" | "2v2";

/** What an invite is to: a private lobby or a custom one of Battlegrounds. */
export type InviteFormat = LobbyFormat | "battlegrounds";

const LOBBY_FORMATS: readonly string[] = ["duel", "coop", "2v2"] satisfies readonly LobbyFormat[];

function isLobbyFormat(value: unknown): value is LobbyFormat {
  return typeof value === "string" && LOBBY_FORMATS.includes(value);
}

/** R5535000: the feed kinds a sender can take back; R5604000: a share's too. */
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
      const { incoming, outgoing, unread, dailyWaiting, notificationsUnread, rush } = parsed;
      if (!Array.isArray(incoming) || !Array.isArray(outgoing) || !isRecord(unread)) return null;
      let read: SocialRead = { incoming: incoming as Challenge[], outgoing: outgoing as Challenge[], unread: unread as Record<string, number> };
      // #3727: the daily games waiting on the player; a frame without it (an older server) says none.
      if (typeof dailyWaiting === "number") read = { ...read, dailyWaiting };
      // R4039000: the feed's unread rows; a frame without it says none.
      if (typeof notificationsUnread === "number") read = { ...read, notificationsUnread };
      // R8359002: a frame without it says no Rush battle.
      if (isRecord(rush)) read = { ...read, rush: rush as SocialRush };
      return { kind: "social", read };
    }
    case "chat":
      return typeof parsed.friendId === "string" ? { kind: "chat", friendId: parsed.friendId } : null;
    case "friends":
      return { kind: "friends" };
    case "lobby":
      return typeof parsed.code === "string" ? { kind: "lobby", code: parsed.code } : null;
    case "battlegroundsLobby":
      return typeof parsed.code === "string" ? { kind: "battlegroundsLobby", code: parsed.code } : null;
    case "lobbyInvite":
    case "battlegroundsInvite": {
      const { code, from } = parsed;
      const format = parsed.type === "battlegroundsInvite" ? "battlegrounds" : parsed.format;
      if (typeof code !== "string" || !(format === "battlegrounds" || isLobbyFormat(format)) || !isRecord(from)) return null;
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
 * Null opens no socket. Off under vitest (`MODE` is `"test"` only there), since some tests stub `WebSocket`
 * and count sockets; a test that drives one installs its own and puts null back. Not set in `test/setup.ts`:
 * a module a setup file imports is cached before a test file's `vi.mock` applies.
 */
let factory: SocketFactory | null = import.meta.env.MODE === "test" ? null : browserSocket;

/** For the next `socialPoll.ts` start, or null to turn the socket off. */
export function setSocialSocketFactory(next: SocketFactory | null): void {
  factory = next;
}

export function socialSocketFactory(): SocketFactory | null {
  return factory;
}

export type SocialSocketOptions = {
  token: () => string | null;
  onPush: (push: SocialPush) => void;
  onLive: (live: boolean) => void;
  /** Test seam. */
  socketFactory?: SocketFactory;
  url?: string;
  /** Test seam. */
  timers?: Timers;
  /** The reconnect jitter's draw (R1441), in [0, 1). */
  random?: () => number;
  /** Test seam for what wakes a page (R1441). */
  wake?: (handler: () => void) => () => void;
  monotonic?: () => number;
  now?: () => number;
};

export type SocialSocket = {
  /** A `social` frame came over the socket open now. */
  live: () => boolean;
  /** Opens a socket unless one is open, a backoff step waits or the token was refused (R1115000); replaces a stale one. */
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
  /** The token `socket` was opened with: its frames are that session's only. */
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

  /** The session moved on: its socket opens again for the new one. */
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
      // Never show a frame for a token the session no longer holds.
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
      // R1115000: a 4401 refuses this token; one renewed meanwhile opens again now.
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
        // A retry only opens one no backoff step (R1441) waits on.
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
