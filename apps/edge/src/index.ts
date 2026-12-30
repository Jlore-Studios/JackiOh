// The Worker in front of the site and its game server (wrangler.jsonc, apps/edge/README.md).
// `run_worker_first` sends only `/api/*`, `/ws/*` and the folders a browser keeps a year here. A routed
// request (R6003000) goes to one container via the `Server` Durable Object, which sleeps it after
// `SLEEP_AFTER` idle. #9590: a file in those folders is served from `ASSETS`, a missing one `no-store`.
// #3183: the engine's brotli module is served with its stored `Content-Encoding`.
// #3618: a server that cannot start, or that `/readyz` cannot reach, cannot tell people itself, so the
// Worker alerts (alerts.ts), at most hourly, from `ctx.waitUntil`.

import { Container } from "@cloudflare/containers";
import { WorkerEntrypoint } from "cloudflare:workers";

import { COUNTRY_PATH } from "../../web/src/net/countryPath.ts";
import { ALERT_WINDOW_MS } from "./alertConstants.ts";
import { canTell, tell } from "./alerts.ts";
import { Activity, CLOUDFLARE_SOCKETS, activityCause, isPersonCause, track, type ActivityCause, type SocketRuntime } from "./activity.ts";
import { countryAnswer } from "./country.ts";
import { ROBLOX_PROFILE_PATH, answersRobloxProfile, robloxProfile } from "./roblox.ts";
import {
  ART_PREFIX,
  artFile,
  AWAKE_PATH,
  DAILY_NEXT_PATH,
  DAILY_SWEEP_CRON,
  DAILY_SWEEP_PATH,
  DASHBOARD_SUMMARY_PATH,
  HEALTH_PATH,
  READY_PATH,
  SERVER_PORT,
  containerEnv,
  edgeCachedRead,
  endBody,
  forServer,
  isAdminPath,
  isEdgeCachedRead,
  isKeptPath,
  isLoadingCheck,
  isModulePath,
  isRoutedRequest,
  isSummary,
  keptOnlyIfFound,
  loadingCheck,
  nextDueOf,
  notFound,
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
export const SLEEP_AFTER = "2m";

/**
 * How long a request waits for a sleeping server to listen. The library's 20 s was outrun by a busy wake
 * (a 500 mid-boot). Under the client's `API_REQUEST_TIMEOUT_SECONDS`, so the client hears this answer.
 */
export const START_WAIT_MS = 60_000;

/** #3618: storage key for when people were last told the server was unreachable (epoch ms); prefixed to avoid the library's keys. */
export const TOLD_AT_KEY = "jackioh:server.unreachable:toldAt";

/** #6323: when the runtime last stopped the container for a rollout (epoch ms); the old object writes it. */
export const ROLLOUT_AT_KEY = "jackioh:server.rollout:at";

/** #6323: how long after a rollout a failed start tells nobody; staging's gaps ran to 3 min 40 s. */
export const ROLLOUT_GRACE_MS = 5 * 60_000;

const ROLLOUT_SIGNAL = "new version rollout";

/** #4118: storage key for the `settingsFingerprint` the container last started with; never logged or sent. */
export const SETTINGS_FINGERPRINT_KEY = "jackioh:server.settings:fingerprint";

/**
 * R4691000: storage key for when a daily sweep is next due, as the server said going to sleep:
 * `{ at: <epoch ms> | null }`. Deleted on every start, so only a sleeping server's answer is kept.
 */
export const DAILY_NEXT_DUE_KEY = "jackioh:daily.sweep:nextDueAt";

/** R4691000: timeout for the `/daily-next` ask at sleep; past it, nothing is kept. */
export const DAILY_NEXT_TIMEOUT_MS = 5_000;

/** R9833000: storage key for the server's newest summary, as JSON text; a start leaves it be. */
export const SUMMARY_KEY = "jackioh:dashboard.summary";

/** R9833000: timeout for the summary's ask; past it, the last one stays. */
export const SUMMARY_TIMEOUT_MS = 10_000;

/** #6022: the kept wakes. */
export const WAKES_KEY = "jackioh:server.wakes";

/** #6022: the library's private idle deadline and in-flight count (0.3.7), read and never written; null if renamed. */
interface LibraryClock {
  sleepAfterMs?: unknown;
  inflightRequests?: unknown;
}

function finiteOrNull(value: unknown): number | null {
  // Number.isFinite never converts its argument: true only for a finite number, which the cast names.
  return Number.isFinite(value) ? (value as number) : null;
}

/**
 * #6076: one call the object makes to its own container for itself: a `request` through its own `fetch` (the
 * image check and the start wait first), or a `path` straight to the container, bounded by `timeoutMs`.
 */
type Ask = { request: Request } | { path: string; timeoutMs: number };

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
  /** R10195000: the card art's bucket. Unset until the bucket exists: a binding to a missing one fails the deploy. */
  ART?: R2Bucket;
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
  /** #6022: memory only. */
  private lastRequestAt: number | null = null;
  /** #3618: `TOLD_AT_KEY`'s value once loaded. */
  private toldAt = Number.NEGATIVE_INFINITY;
  private toldAtLoad: Promise<void> | undefined;
  /** #6002: what is open with the container, by cause. */
  private readonly activity = new Activity(undefined, undefined, (cause) => {
    // #9919: past the override's skip, which reads what is still open: the refresh alone.
    super.renewActivityTimeout();
    this.activity.renewed(cause);
  });
  /** #9892: a `fetch` call's explicit cause, read by `containerFetch` when the library forwards the same request. */
  private readonly fetchCauses = new WeakMap<Request, ActivityCause>();
  /** #6002: a test hands in a fake pair. */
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

  /** #6022: every stop joins the wakes. */
  override async onStop(): Promise<void> {
    await this.rememberWake("stop");
  }

  /** #6022: never rejects. */
  private async rememberWake(kind: Wake["kind"]): Promise<void> {
    try {
      const wakes = await this.ctx.storage.get(WAKES_KEY);
      await this.ctx.storage.put(WAKES_KEY, withWake(wakes, { kind, at: Date.now() }));
    } catch (error) {
      console.warn("server.wake_unwritten", error);
    }
  }

  /** #6022: from this object alone, never the container (the `Admin` entrypoint's RPC). */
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

  /** R4691000: going to sleep, asks the server when a sweep is next due and keeps a readable answer; R9833000: its summary too. */
  override async onActivityExpired(): Promise<void> {
    this.activity.expired();
    if (this.ctx.container?.running) {
      const since = Date.now();
      await this.rememberNextDue();
      await this.rememberSummary();
      // R8413000: each ask is a container round-trip, so a person may have arrived during it; the library's stop
      // would cut them off. The kept answer stays (as on #7765's path) and the sleep starts over.
      if (this.activity.personArrivedSince(since)) {
        this.renewActivityTimeout();
        return;
      }
    }
    await super.onActivityExpired();
  }

  private async rememberNextDue(): Promise<void> {
    try {
      const said = await this.ask({ path: DAILY_NEXT_PATH, timeoutMs: DAILY_NEXT_TIMEOUT_MS }, async (answer) =>
        answer.ok ? { body: (await answer.json()) as unknown } : answer.status,
      );
      if (typeof said === "number") {
        console.warn("server.daily_next_failed", said);
        return;
      }
      const at = nextDueOf(said.body);
      if (at === undefined) {
        console.warn("server.daily_next_unreadable");
        return;
      }
      await this.ctx.storage.put(DAILY_NEXT_DUE_KEY, { at });
    } catch (error) {
      console.warn("server.daily_next_failed", error);
    }
  }

  /** R9833000: keeps the server's newest summary; an unreadable answer leaves the last one. Never rejects. */
  private async rememberSummary(): Promise<void> {
    try {
      const said = await this.ask({ path: DASHBOARD_SUMMARY_PATH, timeoutMs: SUMMARY_TIMEOUT_MS }, async (answer) =>
        answer.ok ? answer.text() : answer.status,
      );
      if (typeof said === "number" || !isSummary(JSON.parse(said))) {
        console.warn("server.summary_unreadable", typeof said === "number" ? said : "shape");
        return;
      }
      await this.ctx.storage.put(SUMMARY_KEY, said);
    } catch (error) {
      console.warn("server.summary_failed", error);
    }
  }

  /** R9833000: the kept summary, or null before the first; from this object alone, never the container. */
  async keptSummary(): Promise<string | null> {
    return (await this.ctx.storage.get<string>(SUMMARY_KEY)) ?? null;
  }

  /**
   * #6076: the one way the object asks its own container something for itself, not for a client. The library
   * counts a request in flight, which holds the idle timer, until its answer's body has been piped through
   * to a reader, so the body is always ended here: read by `take`, else cancelled. `take` returns what the
   * caller keeps. index.test.ts fails on a `containerFetch(` or a `this.fetch(` anywhere else.
   */
  private async ask<T>(to: Ask, take: (answer: Response) => T | Promise<T>, cause?: ActivityCause): Promise<T> {
    const answer =
      "request" in to
        ? await this.fetch(to.request, cause)
        : await this.containerFetch(
            `http://container${to.path}`,
            { signal: AbortSignal.timeout(to.timeoutMs) },
            SERVER_PORT,
            cause,
          );
    try {
      return await take(answer);
    } finally {
      await endBody(answer);
    }
  }

  /** #6002: counts every container request open by cause until it ends (activity.ts `track`). */
  override async containerFetch(
    requestOrUrl: Request | string | URL,
    portOrInit?: number | RequestInit,
    portParam?: number,
    cause?: ActivityCause,
  ): Promise<Response> {
    const url = requestOrUrl instanceof Request ? requestOrUrl.url : String(requestOrUrl);
    const signal =
      requestOrUrl instanceof Request
        ? requestOrUrl.signal
        : typeof portOrInit === "object"
          ? (portOrInit.signal ?? null)
          : null;
    // #9892: the Worker's own refresh arrives with its cause through `fetch`'s map; an explicit cause
    // wins, else inbound derivation stands.
    const explicit = cause ?? (requestOrUrl instanceof Request ? this.fetchCauses.get(requestOrUrl) : undefined);
    if (requestOrUrl instanceof Request) this.fetchCauses.delete(requestOrUrl);
    const id = this.activity.begin(explicit ?? activityCause(new URL(url).pathname));
    let answer: Response;
    try {
      answer = await super.containerFetch(requestOrUrl, portOrInit, portParam);
    } catch (error) {
      this.activity.end(id);
      throw error;
    }
    return track(this.activity, id, signal, answer, this.sockets);
  }

  /**
   * #6002: each renewal names its cause. #9919: the Worker's own refresh leaves the idle deadline where it was.
   * One already run out (or unreadable) is renewed all the same: the library's alarm renews while anything is in
   * flight and next wakes at the deadline, so a past one would fire it over and over until the refresh ends.
   */
  override renewActivityTimeout(): void {
    const deadline = finiteOrNull((this as unknown as LibraryClock).sleepAfterMs);
    if (this.activity.onlyRefresh() && deadline !== null && deadline > Date.now()) return;
    super.renewActivityTimeout();
    this.activity.renewed();
  }

  /**
   * R4691000: the hourly cron's daily sweep. A sleeping server with nothing due yet is left asleep (null);
   * otherwise resolves the sweep's status. Public: the cron calls it over Durable Object RPC.
   * #7765: a wake only this sweep caused goes back to sleep once the sweep answers, keeping the next due
   * time first, rather than waiting out `SLEEP_AFTER`; a request or socket in between keeps it up.
   */
  async sweepDaily(): Promise<number | null> {
    const running = this.ctx.container?.running ?? false;
    if (!running) {
      const at = await this.keptNextDue();
      // A time still to come, or nothing due until a request (null); none kept (undefined) wakes it.
      if (typeof at === "number" ? at > Date.now() : at === null) {
        console.log("server.daily_sweep.asleep", at);
        return null;
      }
    }
    const since = Date.now();
    const sweep = new Request(`http://container${DAILY_SWEEP_PATH}`, { method: "POST" });
    const status = await this.ask({ request: sweep }, (swept) => swept.status);
    if (!running && this.ctx.container?.running === true && !this.activity.personSince(since)) {
      // An explicit stop bypasses the expiry that keeps the next due time, so keep it first; the sweep's
      // own status is the answer whatever the keep or the stop does.
      await this.rememberNextDue();
      await this.rememberSummary();
      // #7765: each keep is a container round-trip, so a person may have arrived during it; check again
      // immediately before stopping, or a request in between would still be stopped.
      if (this.ctx.container?.running === true && !this.activity.personSince(since)) {
        try {
          await this.stop();
        } catch (error) {
          console.warn("server.daily_sweep_stop_failed", error);
        }
      }
    } else {
      // R9833000: here as well as at sleep, so a server that stays up all day is counted hourly.
      await this.rememberSummary();
    }
    return status;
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
   * #6005, R6005000: the answer only if the container runs; never wakes it. #6076: read to its end here, so
   * the library's count is back whatever the Worker keeps of it.
   */
  async fetchIfAwake(request: Request, cause?: ActivityCause): Promise<Response | undefined> {
    if (!this.ctx.container?.running) return undefined;
    return this.ask(
      { request },
      async (answer) => {
        const bytes = await answer.arrayBuffer();
        return new Response(bytes.byteLength === 0 ? null : bytes, answer);
      },
      cause,
    );
  }

  override async fetch(request: Request, cause?: ActivityCause): Promise<Response> {
    // #9892: only a person's visit stamps the last request; inbound derivation stands when absent.
    const resolved = cause ?? activityCause(new URL(request.url).pathname);
    if (isPersonCause(resolved)) this.lastRequestAt = Date.now();
    // #8166: held before the first await, so the sweep does not stop the container under it.
    // `pending` itself holds nothing for a non-person cause.
    if (cause !== undefined) this.fetchCauses.set(request, cause);
    const waiting = this.activity.pending(resolved);
    try {
      await this.ensureImageChecked();
      await this.awaitStart(request.signal);
      return await super.fetch(request);
    } finally {
      this.activity.settled(waiting);
      this.fetchCauses.delete(request);
    }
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

  /** #6323: notes a rollout's stop, then the library's handling. */
  override async onError(error: unknown): Promise<unknown> {
    if (String(error).toLowerCase().includes(ROLLOUT_SIGNAL)) {
      try {
        await this.ctx.storage.put(ROLLOUT_AT_KEY, Date.now());
      } catch (unwritten) {
        console.warn("server.rollout_unwritten", unwritten);
      }
    }
    return super.onError(error);
  }

  /** #6323: unreadable counts as no rollout. */
  private async inRollout(now: number): Promise<boolean> {
    try {
      const at = await this.ctx.storage.get<number>(ROLLOUT_AT_KEY);
      return at !== undefined && now - at < ROLLOUT_GRACE_MS;
    } catch (error) {
      console.warn("server.rollout_unreadable", error);
      return false;
    }
  }

  /** #3618: at most once per `ALERT_WINDOW_MS`, #6323: none in a rollout's grace. Public for the cron's RPC; never rejects. */
  async tellUnreachable(fields: Record<string, string>): Promise<void> {
    try {
      if (!canTell(this.env)) return;
      const now = Date.now();
      if (await this.inRollout(now)) {
        console.warn("server.alert_held", { cause: fields.cause ?? "unknown", reason: "rollout" });
        return;
      }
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
      const health = await this.ask({ path: HEALTH_PATH, timeoutMs: IMAGE_CHECK_TIMEOUT_MS }, (answer) =>
        answer.ok ? { commit: answer.headers.get("x-deployed-commit") } : answer.status,
      );
      // `containerFetch` answers a failed fetch with a 500/503/429 instead of rejecting: a failed check, not an old image.
      if (typeof health === "number") {
        console.warn("server.image_check_failed", health);
        return false;
      }
      running = health.commit;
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

function server(env: Env): DurableObjectStub<Server> {
  return env.SERVER.get(env.SERVER.idFromName(INSTANCE), { locationHint: "enam" });
}

/** #4297: with the static headers. */
function ownAnswer(body: string, status: number): Response {
  const headers = new Headers();
  withSecurityHeaders(headers);
  headers.set("Cache-Control", "no-store");
  return new Response(body, { status, headers });
}

/** The dashboard's API (`ADMIN_PREFIX`, `AWAKE_PATH` among it) only `viaAdmin`. */
async function handle(request: Request, env: Env, ctx: ExecutionContext, viaAdmin: boolean): Promise<Response> {
  const { pathname } = new URL(request.url);
  // #9590: the web build's files, never the server's; a miss is kept by no browser.
  if (isKeptPath(pathname)) {
    const file = keptOnlyIfFound(await env.ASSETS.fetch(request));
    return isModulePath(pathname) ? precompressedModule(file) : file;
  }
  if (pathname.startsWith(ART_PREFIX)) return artFile(request.method, pathname.slice(ART_PREFIX.length), env.ART);
  // Only through the dashboard's binding, behind Cloudflare Access; the public hostnames start nothing for it.
  if (!viaAdmin && isAdminPath(pathname)) return notFound();
  // #6022: no server route, so before the gate.
  if (pathname === AWAKE_PATH) {
    if (request.method !== "GET") {
      const refusal = ownAnswer("Method not allowed", 405);
      refusal.headers.set("Allow", "GET");
      return refusal;
    }
    const answer = Response.json(await server(env).awake());
    answer.headers.set("Cache-Control", "no-store");
    withSecurityHeaders(answer.headers);
    return answer;
  }
  // R9600000: the visitor's country, from the Worker alone.
  if (pathname === COUNTRY_PATH) return countryAnswer(request);
  // R9324004: no server route either, and wakes nothing.
  if (pathname === ROBLOX_PROFILE_PATH && answersRobloxProfile(env)) {
    const answered = robloxProfile(request, env);
    // A caller who hangs up would otherwise stop it before its refusal counts, or its place is given back.
    ctx.waitUntil(answered);
    return answered;
  }
  // #6003, R6003000, R6416000: an unrouted path starts no container; only a preflight `OPTIONS` passes.
  if (!isRoutedRequest(request.method, pathname, request.headers.has("Access-Control-Request-Method")))
    return notFound();
  // R6165000: wakes nothing.
  if (isLoadingCheck(request)) return loadingCheck(() => server(env).fetchIfAwake(forServer(request)));
  // R4691002 (catalog) and R5365000 (statistics) from this data centre's cache.
  if (isEdgeCachedRead(request)) {
    return edgeCachedRead(
      request,
      caches.default,
      () => server(env).fetch(forServer(request)),
      (promise) => {
        ctx.waitUntil(promise);
      },
      {
        commit: env.DEPLOYED_COMMIT,
        loadIfAwake: (cause) => server(env).fetchIfAwake(forServer(request), cause),
      },
    );
  }
  return server(env).fetch(forServer(request));
}

/** #6022: only another Worker's binding reaches a named entrypoint, and none binds this one now (R9312000); it adds the dashboard's API (`ADMIN_PREFIX`), `AWAKE_PATH` among it. */
export class Admin extends WorkerEntrypoint<Env> {
  override fetch(request: Request): Promise<Response> {
    return handle(request, this.env, this.ctx, true);
  }
}

/**
 * R9833000: the studio's staff dashboard, a Worker of its own on this account, binds this entrypoint and may
 * ask it this one thing: the server's counts by day, which name nobody. Starts and asks no container.
 */
export class Dashboard extends WorkerEntrypoint<Env> {
  /** The server's `/dashboard-summary` answer as JSON text, or null before the first. */
  async summary(): Promise<string | null> {
    return await server(this.env).keptSummary();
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
      // #6076: only the status is read, so the body is ended and no request stays counted in flight.
      await endBody(ready);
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
