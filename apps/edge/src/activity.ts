// #6002: what keeps the container awake. The library's count is private, so the `Server` object keeps its
// own by route class (`Activity`) and logs each renewal's cause and each expiry.

import { DAILY_NEXT_PATH, DAILY_SWEEP_PATH, DASHBOARD_SUMMARY_PATH, HEALTH_PATH, READY_PATH } from "./routing.ts";

/** A request's route class; `none` is a renewal with nothing open nor just closed. */
export type ActivityCause = "api" | `ws/${string}` | "cron" | "image-check" | "next-due" | "summary" | "refresh" | "other" | "none";

/** #9892: the Worker's own stale-stats refresh, never a person's visit. */
export const REFRESH_CAUSE: ActivityCause = "refresh";

/** #9892: whether a cause counts as a person's visit. */
export function isPersonCause(cause: ActivityCause): boolean {
  return cause === "api" || cause.startsWith("ws/");
}

/** #6002: least time between two renewal lines of one cause. */
export const ACTIVITY_LOG_EVERY_MS = 60_000;

/** #6002: a renewal this soon after the last close, with nothing open, is that request's. */
export const ACTIVITY_JUST_CLOSED_MS = 1_000;

/** WebSocket close codes no close frame may carry (1005 none received, 1006 abnormal), and the one sent instead. */
const CLOSE_NO_STATUS = 1005;
const CLOSE_ABNORMAL = 1006;
const CLOSE_NORMAL = 1000;
/** Internal error: a relay that cannot forward a frame closes the socket with it, as the library does. */
const CLOSE_RELAY_FAILED = 1011;

/** The class of a path the object hands the container. */
export function activityCause(pathname: string): ActivityCause {
  if (pathname.startsWith("/api/")) return "api";
  const socket = /^\/ws\/([a-z]+)/u.exec(pathname);
  if (socket?.[1] !== undefined) return `ws/${socket[1]}`;
  if (pathname === DAILY_SWEEP_PATH || pathname === READY_PATH) return "cron";
  if (pathname === HEALTH_PATH) return "image-check";
  if (pathname === DAILY_NEXT_PATH) return "next-due";
  if (pathname === DASHBOARD_SUMMARY_PATH) return "summary";
  return "other";
}

interface Open {
  cause: ActivityCause;
  touchedAt: number;
}

export type ActivityLog = (event: string, fields: Record<string, unknown>) => void;

/** #6002: the object's own count of what it has open with the container, and the log of each renewal's cause. */
export class Activity {
  private readonly open = new Map<number, Open>();
  private nextId = 0;
  /** #8166: person requests still waiting on the boot. */
  private readonly waiting = new Set<number>();
  private lastClosed: { cause: ActivityCause; at: number } | undefined;
  private readonly loggedAt = new Map<ActivityCause, number>();
  /** #7765: the last time a person's request or socket began, moved or ended; null when none has. */
  private lastPersonAt: number | null = null;

  constructor(
    private readonly now: () => number = Date.now,
    private readonly log: ActivityLog = console.log,
    /** #9919: told when anything else ends and leaves only the refresh open, so the timer is renewed for it. */
    private readonly outlived: (cause: ActivityCause) => void = () => undefined,
  ) {}

  /** A request or socket begins; returns its handle. */
  begin(cause: ActivityCause): number {
    const id = this.nextId++;
    this.open.set(id, { cause, touchedAt: this.now() });
    this.notePerson(cause);
    return id;
  }

  /** Traffic on an open socket: the next renewal is its. */
  touch(id: number): void {
    const open = this.open.get(id);
    if (open === undefined) return;
    open.touchedAt = this.now();
    this.notePerson(open.cause);
  }

  /** It ended (answer read, cancelled, aborted, socket closed); a second call does nothing. */
  end(id: number): void {
    const open = this.open.get(id);
    if (open === undefined) return;
    this.open.delete(id);
    this.notePerson(open.cause);
    this.lastClosed = { cause: open.cause, at: this.now() };
    if (open.cause !== REFRESH_CAUSE && this.onlyRefreshOpen()) this.outlived(open.cause);
  }

  /** #8166: holds a person's request waiting on the boot; undefined for any other cause. */
  pending(cause: ActivityCause): number | undefined {
    if (!Activity.isPerson(cause)) return undefined;
    const id = this.nextId++;
    this.waiting.add(id);
    this.notePerson(cause);
    return id;
  }

  /** #8166: the pending request reached the container or failed. */
  settled(id: number | undefined): void {
    if (id === undefined || !this.waiting.delete(id)) return;
    this.lastPersonAt = this.now();
  }

  /** #7765: a person's request or socket is what a sweep-only wake must not have seen. */
  private static isPerson(cause: ActivityCause): boolean {
    return isPersonCause(cause);
  }

  /** #7765: remembers when a person's request or socket was last here. */
  private notePerson(cause: ActivityCause): void {
    if (Activity.isPerson(cause)) this.lastPersonAt = this.now();
  }

  /**
   * #7765: whether a person's request or socket is open or waiting now, or began, moved or ended since `at`. The
   * sweep's own `cron` cause and the object's own `image-check`/`next-due`/`summary`/`refresh` asks never
   * count, so a wake only the sweep caused reads false.
   */
  personSince(at: number): boolean {
    if (this.personArrivedSince(at)) return true;
    for (const { cause } of this.open.values()) {
      if (Activity.isPerson(cause)) return true;
    }
    return false;
  }

  /**
   * #8413: the arrivals half of `personSince`: whether a person's request or socket began, moved or ended at or
   * after `at`, or one is waiting on the boot. An entry opened earlier and still open does not count, so an
   * entry the library no longer counts cannot hold the server awake for good.
   */
  personArrivedSince(at: number): boolean {
    if (this.waiting.size > 0) return true;
    return this.lastPersonAt !== null && this.lastPersonAt >= at;
  }

  /** How many are open. */
  get size(): number {
    return this.open.size;
  }

  /** The open ones by cause. */
  causes(): Record<string, number> {
    const counts: Record<string, number> = {};
    for (const { cause } of this.open.values()) counts[cause] = (counts[cause] ?? 0) + 1;
    return counts;
  }

  /** The renewal's cause: the open one touched last, else the one that just closed, else `none`. */
  cause(): ActivityCause {
    let latest: Open | undefined;
    for (const open of this.open.values()) {
      if (latest === undefined || open.touchedAt >= latest.touchedAt) latest = open;
    }
    if (latest !== undefined) return latest.cause;
    return this.justClosed() ?? "none";
  }

  /** The last one to close, if it closed within `ACTIVITY_JUST_CLOSED_MS`. */
  private justClosed(): ActivityCause | undefined {
    if (this.lastClosed === undefined || this.now() - this.lastClosed.at > ACTIVITY_JUST_CLOSED_MS) return undefined;
    return this.lastClosed.cause;
  }

  private onlyRefreshOpen(): boolean {
    return this.open.size > 0 && [...this.open.values()].every(({ cause }) => cause === REFRESH_CAUSE);
  }

  /**
   * #9919: whether only the Worker's own refresh asks for a renewal: nobody waits on the boot, and every open
   * entry is a `refresh`, or none is open and the one just closed was. Never `cause()`, which names one entry
   * of several.
   */
  onlyRefresh(): boolean {
    if (this.waiting.size > 0) return false;
    return this.open.size > 0 ? this.onlyRefreshOpen() : this.justClosed() === REFRESH_CAUSE;
  }

  /** The idle timer was renewed: one line, at most once per `ACTIVITY_LOG_EVERY_MS` per cause. */
  renewed(cause: ActivityCause = this.cause()): void {
    const at = this.now();
    const last = this.loggedAt.get(cause);
    if (last !== undefined && at - last < ACTIVITY_LOG_EVERY_MS) return;
    this.loggedAt.set(cause, at);
    this.log("server.activity.renewed", { cause, open: this.size, causes: this.causes() });
  }

  /** The idle timer ran out: what closed last, how long ago, and anything this object still holds. */
  expired(): void {
    const quietMs = this.lastClosed === undefined ? null : this.now() - this.lastClosed.at;
    this.log("server.activity.expired", {
      last: this.lastClosed?.cause ?? "none",
      quietSeconds: quietMs === null ? null : Math.round(quietMs / 1_000),
      open: this.size,
      causes: this.causes(),
    });
  }
}

/** What `track` needs to answer a socket: the runtime's pair and a `Response` that carries one. */
export interface SocketRuntime {
  pair: () => [WebSocket, WebSocket];
  answer: (status: number, webSocket: WebSocket, headers: Headers) => Response;
}

/** Cloudflare's own `WebSocketPair` and 101 answer. */
export const CLOUDFLARE_SOCKETS: SocketRuntime = {
  pair: () => {
    const [client, server] = Object.values(new WebSocketPair());
    if (client === undefined || server === undefined) throw new Error("WebSocketPair gave no pair");
    return [client, server];
  },
  answer: (status, webSocket, headers) => new Response(null, { status, webSocket, headers }),
};

function closeQuietly(socket: WebSocket, code: number, reason: string): void {
  try {
    socket.close(code === CLOSE_NO_STATUS || code === CLOSE_ABNORMAL ? CLOSE_NORMAL : code, reason);
  } catch {
    // Already closed: nothing left to tell it.
  }
}

/** Relays the library's socket end through a new pair, to see its traffic and its close. */
export function relaySocket(
  inner: WebSocket,
  runtime: SocketRuntime,
  onTraffic: () => void,
  onClosed: () => void,
): WebSocket {
  const [outer, edge] = runtime.pair();
  let settled = false;
  const settle = (): void => {
    if (settled) return;
    settled = true;
    onClosed();
  };
  inner.accept();
  edge.accept();
  const forward = (from: WebSocket, to: WebSocket): void => {
    from.addEventListener("message", (event: MessageEvent) => {
      onTraffic();
      try {
        to.send(event.data as string | ArrayBuffer);
      } catch {
        closeQuietly(from, CLOSE_RELAY_FAILED, "relay failed");
      }
    });
    from.addEventListener("close", (event: CloseEvent) => {
      settle();
      closeQuietly(to, event.code, event.reason);
    });
    from.addEventListener("error", () => {
      settle();
      closeQuietly(to, CLOSE_RELAY_FAILED, "socket error");
    });
  };
  forward(edge, inner);
  forward(inner, edge);
  return outer;
}

/**
 * #10000: the longest an answer waits for its reader to ask for the next piece. The object is not always
 * told that a client hung up: the answer is then neither read on nor cancelled, and the library's count of
 * it would keep the server, and the database behind it, awake until the next restart.
 */
export const ANSWER_STALL_MS = 60_000;

/**
 * #10000: `body`, piece by piece as its reader asks, calling `end` once it is over: read to its end, failed,
 * cancelled, its client gone, or unread for `ANSWER_STALL_MS`. The last three cancel `body` too, which gives
 * the library's own count back. The wait runs only between asks, so a slow server is never a stall.
 */
function untilUnread(
  body: ReadableStream<Uint8Array>,
  signal: AbortSignal | null,
  end: () => void,
): ReadableStream<Uint8Array> {
  const reader = body.getReader();
  let stall: ReturnType<typeof setTimeout> | undefined;
  let over = false;
  let giveUp = (_why: string): void => undefined;
  const hangUp = (): void => {
    giveUp("the client hung up");
  };
  const wait = (): void => {
    stall = setTimeout(() => {
      giveUp("the answer was left unread");
    }, ANSWER_STALL_MS);
  };
  const settle = (): void => {
    over = true;
    clearTimeout(stall);
    signal?.removeEventListener("abort", hangUp);
    end();
  };
  return new ReadableStream<Uint8Array>(
    {
      start(controller) {
        giveUp = (why) => {
          const reason = new Error(why);
          settle();
          controller.error(reason);
          // A body that has already failed gave its count back itself.
          reader.cancel(reason).catch(() => undefined);
        };
        if (signal?.aborted === true) {
          hangUp();
          return;
        }
        signal?.addEventListener("abort", hangUp, { once: true });
        wait();
      },
      async pull(controller) {
        clearTimeout(stall);
        try {
          const { done, value } = await reader.read();
          if (over) return;
          if (done) {
            settle();
            controller.close();
            return;
          }
          controller.enqueue(value);
          wait();
        } catch (error) {
          settle();
          throw error;
        }
      },
      async cancel(reason) {
        settle();
        await reader.cancel(reason);
      },
    },
    // Nothing is read ahead: an ask is the reader's own.
    { highWaterMark: 0 },
  );
}

/** Counts `answer` open until its socket closes or its body is over (`untilUnread`). */
export function track(
  activity: Activity,
  id: number,
  signal: AbortSignal | null,
  answer: Response,
  runtime: SocketRuntime,
): Response {
  const end = (): void => {
    activity.end(id);
  };
  const socket = (answer as { webSocket?: WebSocket | null }).webSocket ?? null;
  if (socket !== null) {
    const outer = relaySocket(
      socket,
      runtime,
      () => {
        activity.touch(id);
      },
      end,
    );
    return runtime.answer(answer.status, outer, answer.headers);
  }
  if (answer.body === null) {
    end();
    return answer;
  }
  return new Response(untilUnread(answer.body, signal, end), answer);
}
