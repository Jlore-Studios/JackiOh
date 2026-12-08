// #6002: what keeps the server's container awake. The container library renews its idle timer on every
// request it proxies, every socket message, every start and, while anything is in flight, every alarm; its
// own count and timer are private (`inflightRequests`, `sleepAfterMs`, @cloudflare/containers 0.3.7). So the
// `Server` object keeps its own count of what it has open with the container (`Activity`), by the class of
// route it came from, and names the cause each time the timer is renewed (`server.activity.renewed`, at most
// once per `ACTIVITY_LOG_EVERY_MS` per cause) and each time it runs out (`server.activity.expired`).

import { DAILY_NEXT_PATH, DAILY_SWEEP_PATH, HEALTH_PATH, READY_PATH } from "./routing.ts";

/**
 * What a request with the container is for: a player's `api` call, a socket by its `/ws/<kind>` route, the
 * crons' `/daily-sweep` and `/readyz` (`cron`), a deploy's `/healthz` (`image-check`), the `/daily-next` ask
 * going to sleep (`next-due`), or `other`. A renewal with nothing open, nor just closed, is `none`: a start,
 * an alarm, or something the library holds that this object does not know of.
 */
export type ActivityCause = "api" | `ws/${string}` | "cron" | "image-check" | "next-due" | "other" | "none";

/** #6002: least time between two `server.activity.renewed` lines of one cause; one a minute keeps the log small. */
export const ACTIVITY_LOG_EVERY_MS = 60_000;

/**
 * #6002: a renewal this soon after the last request closed, with nothing open, is that request's: the
 * library renews when its own count falls to zero, a moment after the answer is read.
 */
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
  private lastClosed: { cause: ActivityCause; at: number } | undefined;
  private readonly loggedAt = new Map<ActivityCause, number>();

  constructor(
    private readonly now: () => number = Date.now,
    private readonly log: ActivityLog = console.log,
  ) {}

  /** A request or socket begins; returns its handle. */
  begin(cause: ActivityCause): number {
    const id = this.nextId++;
    this.open.set(id, { cause, touchedAt: this.now() });
    return id;
  }

  /** Traffic on an open socket: the next renewal is its. */
  touch(id: number): void {
    const open = this.open.get(id);
    if (open !== undefined) open.touchedAt = this.now();
  }

  /** It ended (answer read, cancelled, aborted, socket closed); a second call does nothing. */
  end(id: number): void {
    const open = this.open.get(id);
    if (open === undefined) return;
    this.open.delete(id);
    this.lastClosed = { cause: open.cause, at: this.now() };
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
    if (this.lastClosed !== undefined && this.now() - this.lastClosed.at <= ACTIVITY_JUST_CLOSED_MS) {
      return this.lastClosed.cause;
    }
    return "none";
  }

  /** The library renewed the idle timer: one line, at most once per `ACTIVITY_LOG_EVERY_MS` per cause. */
  renewed(): void {
    const cause = this.cause();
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

/**
 * Relays the library's end of a socket (`inner`) to a new pair whose client end goes to the player, so the
 * object sees the socket's traffic (`onTraffic`) and its close (`onClosed`, once), as the library itself
 * relays the container's socket.
 */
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
 * Counts `answer` open in `activity` until it ends: a socket until it closes, a body until it is read to
 * the end, cancelled or fails, and any request once its client aborts. Returns the answer to hand on.
 */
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
  // A client that hung up never reads the rest; its count is given back now.
  if (signal?.aborted === true) end();
  signal?.addEventListener("abort", end, { once: true });
  if (answer.body === null) {
    end();
    return answer;
  }
  const { readable, writable } = new TransformStream<Uint8Array, Uint8Array>();
  answer.body.pipeTo(writable).then(end, end);
  return new Response(readable, answer);
}
