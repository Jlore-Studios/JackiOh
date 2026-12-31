// One player's socket to one live game, which the 1v1 board (`game/net.ts`), Duos (`duos/socket.ts`) and
// Battlegrounds (`battlegrounds/online.ts`) share: the token as a subprotocol (R1379000), never in the
// address, `hello` on every open, backoff with jitter, the wake probe (R1441), what each close code means,
// and the one action still unanswered. The view, the other frames and what a game sends are each client's
// own. Rule 7: it carries intent and decides nothing.
//
// A 4401 is final only for the token it refused (R1115000). A refusal, a voided game or one past its window (R3694000)
// never reconnects. `online` cuts a waiting retry short (R8942000).

import { MATCH_OVER_CLOSE_CODE, SEAT_TAKEN_CLOSE_CODE } from "@jackioh/server-config";

import { messageOf } from "../net/errors.ts";
import { readSession } from "../net/session.ts";
import { socketProtocols } from "../net/socketProtocols.ts";
import {
  ACTION_UNCONFIRMED_ERROR,
  NOT_CONNECTED_ERROR,
  OPEN,
  REFUSAL_CLOSE_CODES,
  UNAUTHORIZED_CLOSE_CODE,
  VOIDED_CLOSE_CODE,
  browserSocket,
  clearPendingSendOnAck,
  clearPendingSendOnError,
  createBackoff,
  createPendingSend,
  createWakeProbe,
  defaultMonotonic,
  defaultTimers,
  letGo,
  nextNonce,
  pageWake,
  shouldKeepSettledError,
  socketsFull,
  unconfirmedPatch,
  type SocketFactory,
  type SocketLike,
  type SocketsFull,
  type Timers,
} from "./net.ts";

/** `elsewhere` (R3767000): another tab or device took this seat; no reconnect until `connect()` (Play here). */
export type GameConnection = "connecting" | "open" | "reconnecting" | "refused" | "closed" | "elsewhere";

/** What the socket itself writes of a client's snapshot. */
export type SocketState = {
  connection: GameConnection;
  /** R9577001: as `MatchSnapshot`'s. */
  full: SocketsFull | null;
  error: string | null;
  errorCode: string | null;
};

export const INITIAL_SOCKET_STATE: SocketState = { connection: "connecting", full: null, error: null, errorCode: null };

/** The seams a test drives the socket through; each has the browser's own by default. */
export type SocketSeams = {
  /** The bearer for the next open until `setToken` gives one; defaults to the tab's session. */
  token?: () => string | null;
  socketFactory?: SocketFactory;
  /** Clock frames' monotonic reading. */
  monotonic?: () => number;
  /** Epoch ms. */
  now?: () => number;
  timers?: Timers;
  /** Page wakes (R1441); visibility and `online` by default. */
  wake?: (handler: () => void) => () => void;
  /** The reconnect jitter (R1441), a draw in [0, 1). */
  random?: () => number;
};

/** R9575000: the 1v1 client's answer to a 4403 or 4404 before its first view. */
export type JoinRetry = {
  code: number;
  reason: string;
  /** Show the refusal as the connection's final state. */
  showRefused: () => void;
  /** Schedule the next open on the backoff. */
  retry: () => void;
};

export type GameSocketOptions = SocketSeams & {
  url: string;
  /**
   * The game's id under the name its server reads it by. A function is read fresh on every open
   * and probe, so a `hello` carrying the newest token (the 1v1 board's) never sends a stale one.
   */
  hello: Readonly<Record<string, string>> | (() => Readonly<Record<string, string>>);
  /**
   * How one action goes out. The default is today's shape, which Duos and Battlegrounds share:
   * `{type:"action", nonce, ...action}`. The 1v1 board frames `{type:"action", action:{...body, nonce}}`
   * instead (SURFACE §11.3), so it passes its own.
   */
  frameAction?: (nonce: string, action: Readonly<Record<string, unknown>>) => string;
  /**
   * Asked on a 4403 or 4404 only, after the pending action is forgotten, with the two ways to
   * settle it: show the refusal, or schedule a backoff step. Answers whether it took the close over;
   * when it does, the socket patches nothing itself. The 1v1 board asks the account here (R9575000).
   */
  onJoinRefused?: (join: JoinRetry) => boolean;
  /** A text frame of the socket in use. */
  onText: (text: string) => void;
  state: () => SocketState;
  patch: (next: Partial<SocketState>) => void;
  /** Shown when there is no session to open with, and when a refusal gives no reason. */
  words: { signedOut: string; refused: string };
};

export type GameSocket = {
  connect: () => void;
  close: () => void;
  /** R1115000: the gate's token for the next handshake; after a 4401, a token other than the refused one opens one more socket. */
  setToken: (token: string) => void;
  /** The socket to send on, or null while there is none. */
  live: () => SocketLike | null;
  /** Sends one action with a nonce of its own, or says why it could not. */
  sendAction: (action: Readonly<Record<string, unknown>>) => void;
  /** The server sent a view: what that changes of the state. */
  viewed: () => Partial<SocketState>;
  acked: (nonce: string) => void;
  refused: (error: { code: string; message: string; nonce?: string }) => void;
};

function sessionToken(): string | null {
  return readSession()?.accessToken ?? null;
}

export function createGameSocket(options: GameSocketOptions): GameSocket {
  const factory = options.socketFactory ?? browserSocket;
  const monotonic = options.monotonic ?? defaultMonotonic;
  const now = options.now ?? (() => Date.now());
  const timers = options.timers ?? defaultTimers;
  const wake = options.wake ?? pageWake;
  const random = options.random ?? Math.random;
  const tokenOf = options.token ?? sessionToken;
  const { patch, state } = options;
  const helloOf = typeof options.hello === "function" ? options.hello : () => options.hello;
  const helloText = (): string => JSON.stringify({ type: "hello", ...helloOf() });
  const frameAction =
    options.frameAction ?? ((nonce, action) => JSON.stringify({ type: "action", nonce, ...action }));

  let socket: SocketLike | null = null;
  let stopped = false;
  const backoff = createBackoff(open, () => stopped, timers, random);
  /**
   * R1441: the page woke. A socket may die unreported (network change, sleep) while the browser answers the
   * server's pings unseen, so one not heard from lately is asked for `hello` (§9.5) and replaced if nothing
   * comes within `WAKE_PROBE_MS`; a healthy one answers, so a tab switch never flashes a grace.
   * R9561000: an action that hears nothing for `WAKE_PROBE_MS` is checked the same way, the page awake or not.
   */
  const wakeProbe = createWakeProbe({
    socket: () => socket,
    sendProbe: (current) => current.send(helloText()),
    replace: (current) => replace(current),
    disabled: () => stopped,
    timers,
    monotonic,
    now,
    wake,
    // R8942000: cuts a waiting step short; no settled state leaves one waiting.
    networkBack: backoff.retryNow,
  });
  /** Set on a new socket; its first view proves the server answered (§9.5, §13), so an earlier error is stale. */
  let awaitingFirstView = false;
  /** R6914000: the nonce of the last action sent that no ack or error frame has answered; null when none. */
  const pending = createPendingSend();
  /** R1115000: the token `setToken` last gave; every open carries it. */
  let given: string | null = null;
  /** R1115000: the token a 4401 refused while the client stays refused for it; null otherwise. */
  let refusedToken: string | null = null;

  function open(): void {
    if (stopped || socket !== null) return;
    const token = given ?? tokenOf();
    if (token === null) {
      patch({ connection: "refused", error: options.words.signedOut, errorCode: "forbidden" });
      return;
    }
    let created: SocketLike;
    try {
      created = factory(options.url, socketProtocols(token));
    } catch (cause) {
      patch({ connection: "reconnecting", error: messageOf(cause), errorCode: "transport" });
      backoff.schedule();
      return;
    }
    socket = created;
    // R1115000: a refusal is its handshake's; a socket opened since (Reconnect) is answered afresh.
    refusedToken = null;
    awaitingFirstView = true;
    wakeProbe.hear();
    if (state().connection !== "reconnecting") patch({ connection: "connecting" });

    created.onopen = () => {
      if (socket !== created) return;
      wakeProbe.hear();
      patch({ connection: "open" });
      try {
        created.send(helloText());
      } catch {
        // Gone between `onopen` and here; `onclose` is about to run.
      }
    };
    created.onmessage = (event) => {
      if (socket !== created) return;
      wakeProbe.hear();
      wakeProbe.cancel();
      if (typeof event.data === "string") options.onText(event.data);
    };
    created.onerror = () => {};
    created.onclose = (event) => {
      if (socket !== created) return;
      socket = null;
      wakeProbe.cancel();
      const full = socketsFull(event.code);
      if (full !== state().full) patch({ full });
      // R3694000: a finished game past its window is closed for good, as a voided one is (R679).
      if (stopped || event.code === VOIDED_CLOSE_CODE || event.code === MATCH_OVER_CLOSE_CODE) {
        pending.unanswered = null;
        patch({ connection: "closed" });
        return;
      }
      // R3767000: another tab or device holds the seat: no backoff.
      if (event.code === SEAT_TAKEN_CLOSE_CODE) {
        pending.unanswered = null;
        patch({ connection: "elsewhere" });
        return;
      }
      if (REFUSAL_CLOSE_CODES.includes(event.code)) {
        // R1115000: a 4401 refuses the token, not the game; a renewed token opens one more socket (now or at `setToken`).
        // R6914000: a refused handshake forgets the pending action, whichever token opens next.
        pending.unanswered = null;
        if (event.code === UNAUTHORIZED_CLOSE_CODE && given !== null && given !== token) {
          open();
          return;
        }
        if (event.code !== UNAUTHORIZED_CLOSE_CODE && options.onJoinRefused !== undefined) {
          const showRefused = (): void => {
            refusedToken = null;
            patch({
              connection: "refused",
              error: event.reason.length > 0 ? event.reason : options.words.refused,
              errorCode: "forbidden",
            });
          };
          const retry = (): void => {
            backoff.schedule();
          };
          if (options.onJoinRefused({ code: event.code, reason: event.reason, showRefused, retry })) return;
        }
        refusedToken = event.code === UNAUTHORIZED_CLOSE_CODE ? token : null;
        patch({
          connection: "refused",
          error: event.reason.length > 0 ? event.reason : options.words.refused,
          errorCode: "forbidden",
        });
        return;
      }
      // R6914000: a drop with an action unanswered says it may not have gone through.
      patch({ connection: "reconnecting", ...unconfirmedPatch(pending) });
      backoff.schedule();
    };
  }

  /** R1441: lets go of `stale` and opens its successor, which sends `hello` as any new socket does. */
  function replace(stale: SocketLike): void {
    socket = null;
    letGo(stale, "replaced", () => {
      wakeProbe.cancel();
      patch({ connection: "reconnecting", ...unconfirmedPatch(pending) });
      open();
    });
  }

  function live(): SocketLike | null {
    const current = socket;
    return current !== null && current.readyState === OPEN ? current : null;
  }

  return {
    live,
    connect: () => {
      stopped = false;
      backoff.cancel();
      wakeProbe.listen();
      open();
    },
    sendAction: (action) => {
      const current = live();
      if (current === null) {
        // R6914000: a move still unanswered, or the warning a drop made of one, outlives a tap made while
        // down: the first move may have landed, and the warning stays until an answer or a live send.
        if (pending.unanswered !== null || state().error === ACTION_UNCONFIRMED_ERROR) return;
        // R9862000: a settled refusal or a taken seat keeps its own wording; a tap there writes nothing.
        const shown = state();
        if (shouldKeepSettledError(shown.connection, shown.errorCode)) return;
        // An intent formed against an older view is not replayed later.
        patch({ error: NOT_CONNECTED_ERROR, errorCode: "offline" });
        return;
      }
      const nonce = nextNonce();
      pending.unanswered = null;
      patch({ error: null, errorCode: null });
      try {
        current.send(frameAction(nonce, action));
        // R6914000: remembered until an ack or an error frame answers it.
        pending.unanswered = nonce;
        wakeProbe.expectAnswer();
      } catch {
        patch({ error: ACTION_UNCONFIRMED_ERROR, errorCode: "transport" });
      }
    },
    viewed: () => {
      const fresh = awaitingFirstView;
      awaitingFirstView = false;
      // R4250000: only a delivered view resets the backoff; a socket refused after the upgrade climbs the steps.
      // The device's `online` alone also starts it over (R8942000).
      if (fresh) backoff.reset();
      // A new socket's first view clears an earlier error. R6914000: but not the may-not-have-gone-through one while
      // it is still the line, which only an answer or a send clears.
      const clears = fresh && state().error !== ACTION_UNCONFIRMED_ERROR;
      return { full: null, ...(clears ? { error: null, errorCode: null } : {}) };
    },
    acked: (nonce) => {
      // The patch stays unconditional: an ack clears the refusal on screen even with nothing pending.
      clearPendingSendOnAck(pending, nonce);
      patch({ error: null, errorCode: null });
    },
    refused: ({ code, message, nonce }) => {
      // The message shows either way.
      clearPendingSendOnError(pending, nonce);
      patch({ error: message, errorCode: code });
    },
    close: () => {
      stopped = true;
      // R6914000: a deliberate close leaves no action pending to report on a later connection.
      pending.unanswered = null;
      backoff.cancel();
      wakeProbe.dispose();
      const current = socket;
      socket = null;
      if (current !== null) letGo(current, "leaving the match");
      patch({ connection: "closed" });
    },
    setToken: (next) => {
      given = next;
      if (refusedToken === null || next === refusedToken) return;
      refusedToken = null;
      // The renewal opens now, so the refusal's line goes now; the next view would clear it too.
      patch({ error: null, errorCode: null });
      open();
    },
  };
}
