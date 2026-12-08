// The Worker in front of the site and its game server (wrangler.jsonc, apps/edge/README.md).
// `run_worker_first` sends only `/api/*`, `/ws/*` and the engine's brotli module here. Of the first two, a
// request the server routes (#6003, R6003000) goes to one container (crates/server) via the `Server`
// Durable Object, which sleeps it after `SLEEP_AFTER` idle; an open WebSocket counts as in flight; any
// other is answered 404 here. #3183: the module is served with its stored `Content-Encoding`.
// #3618: a server that cannot start, or that `/readyz` cannot reach, cannot tell people itself, so the
// Worker alerts (alerts.ts), at most hourly, from `ctx.waitUntil`. #6022: the `Admin` entrypoint, which only
// the dev dashboard's Worker binds, also answers `AWAKE_PATH` from the object, without waking the server.

import { Container } from "@cloudflare/containers";
import { WorkerEntrypoint } from "cloudflare:workers";

import { ALERT_WINDOW_MS, canTell, tell } from "./alerts.ts";
import { Activity, CLOUDFLARE_SOCKETS, activityCause, track, type SocketRuntime } from "./activity.ts";
import {
  AWAKE_PATH,
  DAILY_NEXT_PATH,
  DAILY_SWEEP_CRON,
  DAILY_SWEEP_PATH,
  HEALTH_PATH,
  READY_PATH,
  SERVER_PORT,
  containerEnv,
  edgeCachedRead,
  flushRefused,
  forServer,
  isEdgeCachedRead,
  isModulePath,
  isRoutedRequest,
  isServerPath,
  newRefusedTally,
  nextDueOf,
  notFound,
  noteRefused,
  precompressedModule,
  settingsFingerprint,
  wakesOf,
  withSecurityHeaders,
  withWake,
  type AwakeReport,
  type ServerSettings,
  type Wake,
} from "./routing.ts";

/** Idle time before the server is stopped; the next request restarts it. */
const SLEEP_AFTER = "5m";

/**
 * How long a request waits for a sleeping server to listen. The library's 20 s was outrun by a busy wake
 * (a 500 mid-boot). Under the client's `API_REQUEST_TIMEOUT_SECONDS`, so the client hears this answer.
 */
export const START_WAIT_MS = 60_000;

/** #3618: storage key for when people were last told the server was unreachable (epoch ms); prefixed to avoid the library's keys. */
export const TOLD_AT_KEY = "jackioh:server.unreachable:toldAt";

/** #4118: storage key for the `settingsFingerprint` the container last started with; never logged or sent. */
export const SETTINGS_FINGERPRINT_KEY = "jackioh:server.settings:fingerprint";

/**
 * R4691000: storage key for when a daily sweep is next due, as the server said going to sleep:
 * `{ at: <epoch ms> | null }`. Deleted on every start, so only a sleeping server's answer is kept.
 */
export const DAILY_NEXT_DUE_KEY = "jackioh:daily.sweep:nextDueAt";

/** R4691000: timeout for the `/daily-next` ask at sleep; past it, nothing is kept. */
export const DAILY_NEXT_TIMEOUT_MS = 5_000;

/** #6022: storage key for the last `WAKES_KEPT` starts and stops (`Wake[]`, newest first): two writes a wake. */
export const WAKES_KEY = "jackioh:server.wakes";

/**
 * #6022: the library's own idle deadline (epoch ms) and in-flight count. Private in its types
 * (@cloudflare/containers 0.3.7, `sleepAfterMs`, `inflightRequests`) but the only true source of either:
 * an open socket holds a request in flight until it closes. A version that renames them reads as null.
 */
interface LibraryClock {
  sleepAfterMs?: unknown;
  inflightRequests?: unknown;
}

function finiteOrNull(value: unknown): number | null {
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

/** The one instance every request reaches: the server holds every live match in memory. */
const INSTANCE = "main";

/** `Response.ok`'s range: the sweep's status comes back over RPC as a number. */
const HTTP_OK_FIRST = 200;
const HTTP_OK_LAST = 299;

/** Drain time for a server on an older image (its `SHUTDOWN_DRAIN_SECONDS` is 20) before it is killed. */
const RETIRE_WAIT_MS = 30_000;
const RETIRE_POLL_MS = 500;
/** Least time between two failed image checks. */
export const IMAGE_CHECK_RETRY_MS = 10_000;
/** Timeout for the image check's `/healthz` fetch. */
export const IMAGE_CHECK_TIMEOUT_MS = 5_000;

export interface Env extends ServerSettings {
  SERVER: DurableObjectNamespace<Server>;
  /** The web build's files (wrangler.jsonc `assets.binding`). */
  ASSETS: Fetcher;
}

export class Server extends Container<Env> {
  override defaultPort = SERVER_PORT;
  override sleepAfter = SLEEP_AFTER;
  override envVars = containerEnv(this.env);

  /** A deploy restarts this object, so the first request after one checks the running image. */
  private imageVerified = false;
  private imageCheck: Promise<void> | undefined;
  /** When the last check began; -Infinity before the first. */
  private imageCheckedAt = Number.NEGATIVE_INFINITY;
  /** #6022: when this object last handed the container a request; memory only, so a restart forgets it. */
  private lastRequestAt: number | null = null;
  /** #3618: `TOLD_AT_KEY`'s value once loaded. */
  private toldAt = Number.NEGATIVE_INFINITY;
  private toldAtLoad: Promise<void> | undefined;
  /** #6002: what this object has open with the container, by cause; memory only, as the library's own count is. */
  private readonly activity = new Activity();
  /** #6002: the runtime's sockets; a test hands in a fake pair. */
  protected sockets: SocketRuntime = CLOUDFLARE_SOCKETS;

  /**
   * R4691000: a start forgets the next due time; only the server says it, going to sleep. A server stopped
   * any other way (retire, crash) leaves none, and the hourly cron wakes it.
   */
  override async onStart(): Promise<void> {
    try {
      await this.ctx.storage.delete(DAILY_NEXT_DUE_KEY);
    } catch (error) {
      console.warn("server.daily_next_unforgotten", error);
    }
    await this.rememberWake("start");
  }

  /** #6022: every stop (sleep, retire, crash) joins the wakes. */
  override async onStop(): Promise<void> {
    await this.rememberWake("stop");
  }

  /** #6022: a failed write loses one row of history, nothing else; never rejects. */
  private async rememberWake(kind: Wake["kind"]): Promise<void> {
    try {
      const wakes = await this.ctx.storage.get(WAKES_KEY);
      await this.ctx.storage.put(WAKES_KEY, withWake(wakes, { kind, at: Date.now() }));
    } catch (error) {
      console.warn("server.wake_unwritten", error);
    }
  }

  /**
   * #6022: whether the server is awake, from this object alone: never `containerFetch`, never a start.
   * Public: the `Admin` entrypoint calls it over Durable Object RPC.
   */
  async awake(): Promise<AwakeReport> {
    const running = this.ctx.container?.running ?? false;
    let wakes: Wake[] = [];
    try {
      wakes = wakesOf(await this.ctx.storage.get(WAKES_KEY));
    } catch (error) {
      console.warn("server.wakes_unreadable", error);
    }
    const clock = this as unknown as LibraryClock;
    const inFlight = running ? finiteOrNull(clock.inflightRequests) : null;
    const lastStart = wakes.find((wake) => wake.kind === "start");
    return {
      running,
      startedAt: running ? (lastStart?.at ?? null) : null,
      lastRequestAt: this.lastRequestAt,
      sleepsAt: running && inFlight === 0 ? finiteOrNull(clock.sleepAfterMs) : null,
      inFlight,
      deployedCommit: this.env.DEPLOYED_COMMIT ?? null,
      wakes,
    };
  }

  /** R4691000: going to sleep, asks the server when a sweep is next due and keeps a readable answer. */
  override async onActivityExpired(): Promise<void> {
    // #6002: what closed last, and anything still open, before the stop.
    this.activity.expired();
    if (this.ctx.container?.running) await this.rememberNextDue();
    await super.onActivityExpired();
  }

  private async rememberNextDue(): Promise<void> {
    try {
      const answer = await this.containerFetch(
        `http://container${DAILY_NEXT_PATH}`,
        { signal: AbortSignal.timeout(DAILY_NEXT_TIMEOUT_MS) },
        SERVER_PORT,
      );
      if (!answer.ok) {
        console.warn("server.daily_next_failed", answer.status);
        return;
      }
      const at = nextDueOf(await answer.json());
      if (at === undefined) {
        console.warn("server.daily_next_unreadable");
        return;
      }
      await this.ctx.storage.put(DAILY_NEXT_DUE_KEY, { at });
    } catch (error) {
      console.warn("server.daily_next_failed", error);
    }
  }

  /**
   * #6002: every request with the container (a player's, a cron's, the image check, the `/daily-next` ask)
   * passes here, so the object counts it open by its route's class until its answer is read, cancelled or
   * aborted, or its socket closes (activity.ts `track`).
   */
  override async containerFetch(
    requestOrUrl: Request | string | URL,
    portOrInit?: number | RequestInit,
    portParam?: number,
  ): Promise<Response> {
    const url = requestOrUrl instanceof Request ? requestOrUrl.url : String(requestOrUrl);
    const signal =
      requestOrUrl instanceof Request
        ? requestOrUrl.signal
        : typeof portOrInit === "object"
          ? (portOrInit.signal ?? null)
          : null;
    const id = this.activity.begin(activityCause(new URL(url).pathname));
    let answer: Response;
    try {
      answer = await super.containerFetch(requestOrUrl, portOrInit, portParam);
    } catch (error) {
      this.activity.end(id);
      throw error;
    }
    return track(this.activity, id, signal, answer, this.sockets);
  }

  /** #6002: each renewal of the idle timer names its cause (`server.activity.renewed`, rate-limited). */
  override renewActivityTimeout(): void {
    super.renewActivityTimeout();
    this.activity.renewed();
  }

  /**
   * R4691000: the hourly cron's daily sweep. A sleeping server with nothing due yet is left asleep (null);
   * otherwise resolves the sweep's status. Public: the cron calls it over Durable Object RPC.
   */
  async sweepDaily(): Promise<number | null> {
    if (!this.ctx.container?.running) {
      const at = await this.keptNextDue();
      if (at !== undefined && (at === null || at > Date.now())) {
        console.log("server.daily_sweep.asleep", at);
        return null;
      }
    }
    const swept = await this.fetch(new Request(`http://container${DAILY_SWEEP_PATH}`, { method: "POST" }));
    return swept.status;
  }

  /** R4691000: undefined when none is kept or it cannot be read. */
  private async keptNextDue(): Promise<number | null | undefined> {
    try {
      const kept = await this.ctx.storage.get<{ at: number | null }>(DAILY_NEXT_DUE_KEY);
      return kept?.at;
    } catch (error) {
      console.warn("server.daily_next_unreadable", error);
      return undefined;
    }
  }

  /**
   * #6005, R5365000: the server's answer to a stale public statistics copy's refresh, only when its container
   * already runs; a sleeping one is left asleep (undefined). Public: the Worker calls it over RPC.
   */
  async fetchIfAwake(request: Request): Promise<Response | undefined> {
    if (!this.ctx.container?.running) return undefined;
    return this.fetch(request);
  }

  override async fetch(request: Request): Promise<Response> {
    this.lastRequestAt = Date.now();
    await this.ensureImageChecked();
    await this.awaitStart(request.signal);
    return super.fetch(request);
  }

  /** A request inside the retry interval of a failed check goes on unchecked. */
  private async ensureImageChecked(): Promise<void> {
    if (this.imageVerified) return;
    if (this.imageCheck === undefined) {
      if (Date.now() - this.imageCheckedAt < IMAGE_CHECK_RETRY_MS) return;
      this.imageCheckedAt = Date.now();
      // `retireOlderImage` never rejects, so this always runs and clears the check.
      this.imageCheck = this.retireOlderImage().then((settled) => {
        this.imageVerified = settled;
        this.imageCheck = undefined;
      });
    }
    await this.imageCheck;
  }

  /**
   * A server that never listens is left to `super.fetch`, which retries and answers the failure. #3618:
   * people are told from `ctx.waitUntil`, unless the client hung up (no fault of the server's).
   */
  private async awaitStart(signal: AbortSignal): Promise<void> {
    if (this.ctx.container?.running && (await this.getState()).status === "healthy") return;
    try {
      await this.startAndWaitForPorts({
        ports: SERVER_PORT,
        cancellationOptions: { abort: signal, portReadyTimeoutMS: START_WAIT_MS },
      });
    } catch (error) {
      console.warn("server.start_failed", error);
      if (!signal.aborted) {
        const message = error instanceof Error ? error.message : String(error);
        this.ctx.waitUntil(this.tellUnreachable({ cause: "start", message }));
      }
    }
  }

  /** #3618: at most once per `ALERT_WINDOW_MS`. Public for the cron's RPC; never rejects. */
  async tellUnreachable(fields: Record<string, string>): Promise<void> {
    try {
      if (!canTell(this.env)) return;
      const now = Date.now();
      if (!(await this.claimNotice(now))) return;
      await tell(this.env, { fields, at: now });
    } catch (error) {
      console.error("server.alert_failed", error);
    }
  }

  /**
   * Stored too, so a restarted object knows. The in-memory claim precedes the write's await: requests on
   * one failing boot fail together, and two must not both read the old time.
   */
  private async claimNotice(now: number): Promise<boolean> {
    // A failing storage is no reason to tell nobody: unread counts as never told; unwritten costs a repeat.
    this.toldAtLoad ??= this.ctx.storage.get<number>(TOLD_AT_KEY).then(
      (at) => {
        this.toldAt = at ?? Number.NEGATIVE_INFINITY;
      },
      (error: unknown) => {
        console.warn("server.alert_state_unreadable", error);
      },
    );
    await this.toldAtLoad;
    if (now - this.toldAt < ALERT_WINDOW_MS) return false;
    this.toldAt = now;
    try {
      await this.ctx.storage.put(TOLD_AT_KEY, now);
    } catch (error) {
      console.warn("server.alert_state_unwritten", error);
    }
    return true;
  }

  /**
   * A container keeps its image across a deploy, so a server older than the deploy (`/healthz`'s
   * `x-deployed-commit`) is stopped (SIGTERM: it drains, and live matches rebuild from seed and log,
   * SPEC §9.5). #4118: likewise when its settings fingerprint (`SETTINGS_FINGERPRINT_KEY`; absent counts
   * as changed) differs, since a redeploy after a secret change names the same commit. Resolves true once
   * settled, false when a later request should ask again; never rejects.
   */
  private async retireOlderImage(): Promise<boolean> {
    if (!this.ctx.container?.running) {
      // The next start takes these settings.
      await this.rememberSettings();
      return true;
    }
    let running: string | null;
    try {
      const health = await this.containerFetch(
        `http://container${HEALTH_PATH}`,
        { signal: AbortSignal.timeout(IMAGE_CHECK_TIMEOUT_MS) },
        SERVER_PORT,
      );
      // `containerFetch` answers a failed fetch with a 500/503/429 instead of rejecting: a failed check, not an old image.
      if (!health.ok) {
        console.warn("server.image_check_failed", health.status);
        return false;
      }
      running = health.headers.get("x-deployed-commit");
    } catch (error) {
      // Left to the request that follows, which reports it.
      console.warn("server.image_check_failed", error);
      return false;
    }
    if (running === (this.env.DEPLOYED_COMMIT ?? null)) {
      try {
        const started = await this.ctx.storage.get<string>(SETTINGS_FINGERPRINT_KEY);
        if (started === (await settingsFingerprint(this.env))) return true;
      } catch (error) {
        // A storage fault is no reason to restart a live site.
        console.warn("server.settings_unreadable", error);
        return false;
      }
      // No setting name or digest: the logs are not for secrets.
      console.warn("server.settings_changed");
    }
    try {
      await this.stop("SIGTERM");
      const deadline = Date.now() + RETIRE_WAIT_MS;
      while (this.ctx.container.running && Date.now() < deadline) {
        await new Promise((resolve) => setTimeout(resolve, RETIRE_POLL_MS));
      }
      if (this.ctx.container.running) await this.destroy();
    } catch (error) {
      console.warn("server.retire_failed", error);
      return false;
    }
    await this.rememberSettings();
    return true;
  }

  /** #4118: a failed write costs at most one more restart later; never rejects. */
  private async rememberSettings(): Promise<void> {
    try {
      await this.ctx.storage.put(SETTINGS_FINGERPRINT_KEY, await settingsFingerprint(this.env));
    } catch (error) {
      console.warn("server.settings_unwritten", error);
    }
  }
}

/** R6003000: this isolate's count of the requests it refused, logged once an hour (`flushRefused`). */
const refused = newRefusedTally();

function server(env: Env): DurableObjectStub<Server> {
  return env.SERVER.get(env.SERVER.idFromName(INSTANCE), { locationHint: "enam" });
}

/** #4297: the Worker's own answers carry the static headers themselves. */
function ownAnswer(body: string, status: number): Response {
  const headers = new Headers();
  withSecurityHeaders(headers);
  return new Response(body, { status, headers });
}

/**
 * #6022: `AWAKE_PATH` is answered only when `viaAdmin` (the `Admin` entrypoint, which only the dev
 * dashboard's Worker binds), from the object and never the container; the public hostnames answer it 404.
 */
async function handle(request: Request, env: Env, ctx: ExecutionContext, viaAdmin: boolean): Promise<Response> {
  const { pathname } = new URL(request.url);
  const now = Date.now();
  flushRefused(refused, now);
  if (isModulePath(pathname)) return precompressedModule(await env.ASSETS.fetch(request));
  // #6022: answered before #6003's gate, since the server does not route it: through the binding only.
  if (pathname === AWAKE_PATH) {
    if (!viaAdmin) return notFound();
    if (request.method !== "GET") return ownAnswer("Method not allowed", 405);
    const answer = Response.json(await server(env).awake());
    answer.headers.set("Cache-Control", "no-store");
    return answer;
  }
  // #4297: the Worker's own 404 carries the static headers itself.
  if (!isServerPath(pathname)) return notFound();
  // #6003, R6003000: a path the server does not route (a scanner's probe) is answered here, before the
  // Durable Object is touched, so it starts no container.
  if (!isRoutedRequest(request.method, pathname)) {
    noteRefused(refused, now);
    return notFound();
  }
  // #4713, R4691002: a shipped patch's catalog comes from this data centre's cache, and so do the public
  // statistics (#5365, #6005, R5365000), refreshed only from a server already awake.
  if (isEdgeCachedRead(request)) {
    return edgeCachedRead(
      request,
      caches.default,
      () => server(env).fetch(forServer(request)),
      (promise) => {
        ctx.waitUntil(promise);
      },
      { commit: env.DEPLOYED_COMMIT, loadIfAwake: () => server(env).fetchIfAwake(forServer(request)) },
    );
  }
  return server(env).fetch(forServer(request));
}

/**
 * #6022: the entrypoint the dev dashboard's Worker binds (apps/admin/wrangler.jsonc `entrypoint`). A named
 * entrypoint has no public address, so only a service binding reaches it: it answers as the public one
 * does, and `AWAKE_PATH` besides.
 */
export class Admin extends WorkerEntrypoint<Env> {
  override fetch(request: Request): Promise<Response> {
    return handle(request, this.env, this.ctx, true);
  }
}

export default {
  fetch(request, env, ctx): Promise<Response> {
    return handle(request, env, ctx, false);
  },

  /**
   * The daily cron wakes the server so its loops run and Supabase sees the project in use. #3618: a failed
   * `/readyz` is told to people before the run fails.
   */
  async scheduled(controller, env, ctx): Promise<void> {
    flushRefused(refused, Date.now());
    // #3727: the hourly cron runs the daily games' sweep. R4691000: may leave a sleeping server asleep.
    if (controller.cron === DAILY_SWEEP_CRON) {
      const status = await server(env).sweepDaily();
      if (status !== null && (status < HTTP_OK_FIRST || status > HTTP_OK_LAST)) {
        throw new Error(`the server's ${DAILY_SWEEP_PATH} answered ${status}`);
      }
      return;
    }
    const stub = server(env);
    let failure: string | undefined;
    try {
      const ready = await stub.fetch(new Request(`http://container${READY_PATH}`));
      if (!ready.ok) failure = `the server's ${READY_PATH} answered ${ready.status}`;
    } catch (error) {
      failure = `the server's ${READY_PATH} failed: ${error instanceof Error ? error.message : String(error)}`;
    }
    if (failure !== undefined) {
      // A failed start already told (`awaitStart`); the object's window holds this repeat.
      ctx.waitUntil(stub.tellUnreachable({ cause: "readyz", message: failure }));
      throw new Error(failure);
    }
  },
} satisfies ExportedHandler<Env>;
