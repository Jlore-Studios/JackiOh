// What the Worker decides without the Workers runtime, so vitest can hold it: which paths are the
// server's, what the server is told about the caller, and which settings reach the container.

import type { ActivityCause } from "./activity.ts";
import { SERVER_ROUTE_TABLE } from "./serverRoutes.ts";

/** The paths the Worker hands to the server; wrangler.jsonc's `assets.run_worker_first` names them, with `KEPT_ROUTES`. */
export const SERVER_ROUTES = ["/api/*", "/ws/*"] as const;

/** `SERVER_ROUTES` as path prefixes. */
const SERVER_PREFIXES = SERVER_ROUTES.map((route) => route.slice(0, -1));

export function isServerPath(pathname: string): boolean {
  return SERVER_PREFIXES.some((prefix) => pathname.startsWith(prefix));
}

/** #6003, R6003000: a scanner's probe for a dotfile or a script, refused even under a `:name` segment. */
export const PROBE_PATH = /\/\.|\.(?:php|env|git|sql)$/iu;

/** R6416000: `decode_segment` as the server reads it: raw on bad encoding. */
function decodeName(raw: string): string {
  try {
    return decodeURIComponent(raw);
  } catch {
    return raw;
  }
}

/** R6003000, R6416000: `match_path` (http.rs): equal segments, `:name` any non-empty one, NUL-decoded none (R5160000). */
export function matchesRoute(pattern: string, pathname: string): boolean {
  const want = pattern.split("/");
  const got = pathname.split("/");
  if (want.length !== got.length) return false;
  return want.every((segment, at) => {
    if (!segment.startsWith(":")) return segment === got[at];
    const raw = got[at];
    if (raw === "" || raw === undefined) return false;
    const decoded = decodeName(raw);
    return !decoded.includes("\u0000");
  });
}

/** R6003000, R6416000, R5160000: a route takes its method, or `OPTIONS` with `Access-Control-Request-Method`, never `PROBE_PATH` nor a decoded NUL; the probe test reads the pathname decoded once, as the server reads it. */
export function isRoutedRequest(method: string, pathname: string, preflight: boolean): boolean {
  const decoded = decodeName(pathname);
  if (decoded.includes("\u0000")) return false;
  if (PROBE_PATH.test(decoded)) return false;
  return SERVER_ROUTE_TABLE.some(
    ([routeMethod, pattern]) =>
      (method === routeMethod || (method === "OPTIONS" && preflight)) && matchesRoute(pattern, pathname),
  );
}

/**
 * #9590: the folders `apps/web/public/_headers` lets a browser keep a year (config.test.ts holds the two
 * alike). Cloudflare's asset Worker puts those headers on every answer under them by path, its 404 among
 * them, and `_headers` cannot ask for a status, so this Worker answers these folders from the `ASSETS`
 * binding and takes the year off a miss (`keptOnlyIfFound`).
 */
export const KEPT_ROUTES = ["/assets/*", "/fonts/*", "/audio/*"] as const;

/** `KEPT_ROUTES` as path prefixes. */
const KEPT_PREFIXES = KEPT_ROUTES.map((route) => route.slice(0, -1));

export function isKeptPath(pathname: string): boolean {
  return KEPT_PREFIXES.some((prefix) => pathname.startsWith(prefix));
}

/** Every path wrangler.jsonc's `assets.run_worker_first` sends here: the server's, and the folders kept a year. */
export const WORKER_ROUTES = [...SERVER_ROUTES, ...KEPT_ROUTES] as const;

/** A held copy still being good (`If-None-Match`): the one answer outside 2xx that is a found file's. */
const NOT_MODIFIED = 304;

/**
 * #9590: a file that was found, or a 304 for a held copy, as `ASSETS` gave it, the very object, so its
 * encoding and ETag stand. Anything else (a 404, and the asset Worker's 405, 307 and 500, which carry
 * the folder's year too) is sent on `no-store`, so the browser asks again once the file is there.
 */
export function keptOnlyIfFound(answer: Response): Response {
  if (answer.ok || answer.status === NOT_MODIFIED) return answer;
  // A fetched response's headers are immutable, so the miss is copied; its status, body and CSP stay.
  const headers = new Headers(answer.headers);
  headers.set("Cache-Control", "no-store");
  return new Response(answer.body, { status: answer.status, statusText: answer.statusText, headers });
}

/**
 * #3183: the engine's WebAssembly module, which the build ships brotli-compressed (scripts/build-wasm.sh)
 * and Vite names `jackioh_wasm_bg.wasm-<hash>.br`, under `/assets/`. Cloudflare serves a stored file with
 * the type of its extension and no `Content-Encoding`, and a `_headers` rule cannot add one (the asset
 * Worker sets it on a response whose body the runtime would then compress again), so this Worker labels it.
 */
const MODULE_PATH = /^\/assets\/.*\.wasm-.*\.br$/u;

export function isModulePath(pathname: string): boolean {
  return MODULE_PATH.test(pathname);
}

/**
 * How a browser may keep the module: a year, as `_headers`' rule for `/assets/*` says of every built file,
 * whose name carries its content's hash (apps/web/public/_headers; config.test.ts holds the two alike).
 */
export const MODULE_CACHE_CONTROL = "public, max-age=31536000, immutable";

/**
 * #3183: the stored `.br` as the browser takes it: the same bytes, with `Content-Encoding: br` and the
 * module's own type, so the browser decodes it as it arrives and `instantiateStreaming` compiles it.
 * `encodeBody: "manual"` tells the runtime the body is encoded already; without it the runtime would
 * compress it to match the header, and the page would get brotli inside brotli. The stored answer's
 * other headers (its ETag, its year-long `Cache-Control`, given if it came without) are kept, and an answer with no file to send
 * (a 304 for a copy the browser holds, a 404) is passed on as it is.
 */
export function precompressedModule(stored: Response): Response {
  if (stored.status !== 200) return stored;
  const headers = new Headers(stored.headers);
  headers.set("Content-Type", "application/wasm");
  headers.set("Content-Encoding", "br");
  if (!headers.has("Cache-Control")) headers.set("Cache-Control", MODULE_CACHE_CONTROL);
  withSecurityHeaders(headers);
  // `manual` is a Workers-runtime-only body hint with no observable accessor, so no unit test here can
  // tell it from any other string. A disable covers only the line after it, so it stands last.
  // Stryker disable next-line StringLiteral: a Workers-only body hint no test can read (above)
  return new Response(stored.body, { status: 200, headers, encodeBody: "manual" });
}

/**
 * #4713, R4691002: the server's read the Worker answers from Cloudflare's cache: a shipped patch's
 * catalog, `GET /api/catalog/<version>`, the same bytes for everybody whatever the request carries
 * (#4011's rule, held by the server's test), which the server marks `public`. Only with no query string,
 * so the cache's key is the path alone. Never `/api/catalog` itself, whose `x-deployed-commit` the
 * deploys' live check polls (CLAUDE.md rule 13), and no other `/api/*` read but the public statistics
 * reads `isStatsRead` names.
 */
export const EDGE_CACHED_READ = /^\/api\/catalog\/[^/]+$/u;

/**
 * #5365, R5365000: the six public statistics reads the Worker answers from the data centre's cache,
 * extending R4691002's catalog rule: `GET /api/stats/cards`, one card's drill-down
 * (`/api/stats/cards/:id`), `games`, `versions`, `play-rates` and `hall-of-fame`, with any query
 * string, since every one of them carries one (`?mode=`, `?face=`, `?patch=`). The cache keys a `GET`
 * on the full URL, so the query string is the key. The players list still matches this pattern but
 * is handled on the catalog branch instead (R6190000 amends R6128000: see `PLAYERS_PATH`). Never
 * `loading`, `player` or `ci`.
 */
export const STATS_CACHED_READ = /^\/api\/stats\/(?:cards(?:\/[^/]+)?|games|versions|play-rates|hall-of-fame|players)$/u;

/** R10707000: the public Battlegrounds statistics, kept as the card statistics are; no other Battlegrounds read. */
export const BATTLEGROUNDS_STATS_CACHED_READ = /^\/api\/battlegrounds\/stats$/u;

/** The public statistics reads, cached whatever their query string. */
function isStatsRead(pathname: string): boolean {
  return STATS_CACHED_READ.test(pathname) || BATTLEGROUNDS_STATS_CACHED_READ.test(pathname);
}

export function isEdgeCachedRead(request: Request): boolean {
  if (request.method !== "GET") return false;
  // #5365, R5365000: a dev account's answer differs (R4677000), and one signed-in reader must never
  // be served another's, so a request carrying the session (`Authorization: Bearer …`) is never cached.
  if (request.headers.has("Authorization")) return false;
  const url = new URL(request.url);
  if (isStatsRead(url.pathname)) return true;
  return url.search === "" && EDGE_CACHED_READ.test(url.pathname);
}

/** R6165000: `/stats`' loading check. */
export const STATS_LOADING_PATH = "/api/stats/loading";

/** The server's `LOAD_STEPS` (config.test.ts). */
export const STATS_LOAD_STEPS = 3;

export function isLoadingCheck(request: Request): boolean {
  return request.method === "GET" && new URL(request.url).pathname === STATS_LOADING_PATH;
}

/** #6165, R6165000: an awake server's answer, else what one just started would say; wakes nothing. */
export async function loadingCheck(loadIfAwake: () => Promise<Response | undefined>): Promise<Response> {
  const awake = await loadIfAwake();
  if (awake !== undefined) return awake;
  const answer = Response.json({
    loading: false,
    step: 0,
    steps: STATS_LOAD_STEPS,
    elapsedMs: 0,
    expectedMs: null,
    loadedAgoMs: null,
  });
  answer.headers.set("Cache-Control", "no-store");
  withSecurityHeaders(answer.headers);
  return answer;
}

/** The slice of the Workers Cache API (the data centre's default cache) `edgeCachedRead` uses. */
export interface EdgeCache {
  match(request: Request): Promise<Response | undefined>;
  put(request: Request, response: Response): Promise<void>;
}

/** #6005, R6005000: the edge copy's lifetime, the server's `CARD_STATS_CACHE_TTL_SECONDS` (config.test.ts). */
export const STATS_EDGE_FRESH_SECONDS = 21_600;

/** #6005: the play rates' edge lifetime, the server's `PLAY_RATES_REFRESH_SECONDS` (config.test.ts). */
export const PLAY_RATES_EDGE_FRESH_SECONDS = 3_600;

/** The one public statistics read the server keeps `PLAY_RATES_EDGE_FRESH_SECONDS`. */
const PLAY_RATES_PATH = "/api/stats/play-rates";

/** R6190000: the one public statistics read the server keeps a minute (`PLAYER_STATS_CACHE_TTL_SECONDS`). */
const PLAYERS_PATH = "/api/stats/players";

/** #6005: how long the cache holds a copy, stale or not; a deploy starts fresh (`statsKey`). */
export const STATS_EDGE_KEEP_SECONDS = 31_536_000;

/** #6005: on a kept statistics copy, when it was kept (epoch ms); never sent on. */
export const STATS_KEPT_AT_HEADER = "x-jackioh-kept-at";

/** #6005: on a kept statistics copy, the server's own `Cache-Control`, which the browser gets back; never sent on. */
export const STATS_BROWSER_CONTROL_HEADER = "x-jackioh-browser-cache-control";

const MS_PER_SECOND = 1000;

/** What `edgeCachedRead` needs for a public statistics read beyond the catalog's (#6005, R6005000). */
export interface StatsEdge {
  /** `DEPLOYED_COMMIT`, which keys every copy. */
  commit: string | undefined;
  /**
   * #9892: the server's answer if awake, else undefined. The stale branch passes the Worker's own
   * refresh cause, so the refresh never counts as a person's visit.
   */
  loadIfAwake: (cause: ActivityCause) => Promise<Response | undefined>;
}

/** A sleeping server and commit-less keys. */
const NO_STATS_EDGE: StatsEdge = { commit: undefined, loadIfAwake: () => Promise.resolve(undefined) };

/** #6005: the full URL under the deployed commit. */
export function statsKey(url: URL, commit: string | undefined): Request {
  return new Request(`${url.origin}/${encodeURIComponent(commit ?? "none")}${url.pathname}${url.search}`);
}

/** Whether the server marked an answer for keeping: a 200 marked `public` (a 404, or `no-store`, never). */
function keepable(answer: Response): boolean {
  // Stryker disable next-line StringLiteral: the ?? "" stands in only for a missing Cache-Control, and any stand-in without the word public keeps nothing, as "" does.
  return answer.status === 200 && /\bpublic\b/u.test(answer.headers.get("Cache-Control") ?? "");
}

/** Keeps `promise`'s write through `waitUntil`; a cache that fails is passed by. */
function keepIn(waitUntil: (promise: Promise<unknown>) => void, promise: Promise<void>): void {
  waitUntil(
    promise.catch((error: unknown) => {
      console.warn("edge.cache_unwritten", error);
    }),
  );
}

/**
 * #6076: ends an answer nobody reads on: nothing to do once it was read (or has no body), else cancels it,
 * which fails the library's pipe and gives its in-flight count back. Never rejects.
 */
export async function endBody(answer: Response): Promise<void> {
  if (answer.body === null || answer.bodyUsed) return;
  try {
    await answer.body.cancel();
  } catch (error) {
    console.warn("server.body_unended", error);
  }
}

/** #6005: the kept copy, with its time and the browser's `Cache-Control`. */
function statsCopy(answer: Response, now: number): Response {
  const headers = new Headers(answer.headers);
  headers.set(STATS_BROWSER_CONTROL_HEADER, answer.headers.get("Cache-Control") ?? "");
  headers.set(STATS_KEPT_AT_HEADER, String(now));
  headers.set("Cache-Control", `public, max-age=${STATS_EDGE_KEEP_SECONDS}`);
  return new Response(answer.body, { status: answer.status, headers });
}

/** #6005: a kept copy without the edge's marks. */
function forBrowser(kept: Response): Response {
  const headers = new Headers(kept.headers);
  headers.set("Cache-Control", kept.headers.get(STATS_BROWSER_CONTROL_HEADER) ?? "");
  headers.delete(STATS_BROWSER_CONTROL_HEADER);
  headers.delete(STATS_KEPT_AT_HEADER);
  return new Response(kept.body, { status: kept.status, headers });
}

/** R6990000: a stale copy's control, its `max-age` capped at the edge freshness left; no kept-at time or `max-age` gives 0. */
function staleBrowserControl(kept: Response, pathname: string, now: number): string {
  const lifetime = pathname === PLAY_RATES_PATH ? PLAY_RATES_EDGE_FRESH_SECONDS : STATS_EDGE_FRESH_SECONDS;
  const keptAt = Number(kept.headers.get(STATS_KEPT_AT_HEADER));
  const ageMs = Number.isFinite(keptAt) && keptAt > 0 ? now - keptAt : Number.POSITIVE_INFINITY;
  const remaining = Math.max(0, Math.floor(lifetime - ageMs / MS_PER_SECOND));
  const stored = kept.headers.get(STATS_BROWSER_CONTROL_HEADER) ?? "";
  const serverMaxAge = /max-age=(\d+)/u.exec(stored)?.[1];
  if (serverMaxAge === undefined) return "max-age=0";
  return stored.replace(/max-age=\d+/u, `max-age=${Math.min(Number(serverMaxAge), remaining)}`);
}

/** #6005: younger than its edge lifetime; no readable time is stale. */
function isFresh(kept: Response, pathname: string, now: number): boolean {
  const keptAt = Number(kept.headers.get(STATS_KEPT_AT_HEADER));
  const lifetime = pathname === PLAY_RATES_PATH ? PLAY_RATES_EDGE_FRESH_SECONDS : STATS_EDGE_FRESH_SECONDS;
  return Number.isFinite(keptAt) && keptAt > 0 && now - keptAt < lifetime * MS_PER_SECOND;
}

/** `cache.match`, with a cache that fails read as one that holds nothing. */
async function matchIn(cache: EdgeCache, key: Request): Promise<Response | undefined> {
  try {
    return await cache.match(key);
  } catch (error) {
    console.warn("edge.cache_unreadable", error);
    return undefined;
  }
}

/**
 * #4713, R4691002, #5365, R5365000: a read `isEdgeCachedRead` names, from `cache` when this data
 * centre holds it, so it never reaches the server; else from `load` (the server), kept through
 * `waitUntil` when the server marked it `public` (a 404, or the live catalog's `no-store`, is never
 * kept). A request carrying `Authorization` is never read from the cache and never kept: a dev
 * account's answer differs (R4677000), and one signed-in reader must never be served another's. A
 * cache that fails is passed by: the server answers as it would with no cache.
 *
 * #6005, R6005000: a statistics copy is fresh as long as the server keeps it; a stale one answers and is refreshed
 * only from an awake server (`loadIfAwake`). R6190000 (amends R6128000): `GET /api/stats/players`
 * takes the catalog path above instead: looked up and kept under its own full URL with the server's
 * own `Cache-Control`, which the data centre expires by itself.
 */
export async function edgeCachedRead(
  request: Request,
  cache: EdgeCache,
  load: () => Promise<Response>,
  waitUntil: (promise: Promise<unknown>) => void,
  stats: StatsEdge = NO_STATS_EDGE,
): Promise<Response> {
  // #5365, R5365000: fail closed — an authed request bypasses the cache both ways (above).
  if (request.headers.has("Authorization")) return load();
  const url = new URL(request.url);
  // R6190000 (amends R6128000): the players list rides the catalog branch, not the
  // statistics one: looked up and kept under its own full URL with the server's own
  // Cache-Control, which the data centre expires by itself. No kept-at stamp, no
  // year-long copy, no stale answer while the server sleeps.
  if (url.pathname === PLAYERS_PATH) {
    const kept = await matchIn(cache, request);
    if (kept !== undefined) return kept;
    const answer = await load();
    if (keepable(answer)) keepIn(waitUntil, cache.put(request, answer.clone()));
    return answer;
  }
  if (!isStatsRead(url.pathname)) {
    const kept = await matchIn(cache, request);
    if (kept !== undefined) return kept;
    const answer = await load();
    if (keepable(answer)) keepIn(waitUntil, cache.put(request, answer.clone()));
    return answer;
  }
  const key = statsKey(url, stats.commit);
  const kept = await matchIn(cache, key);
  if (kept !== undefined) {
    if (!isFresh(kept, url.pathname, Date.now())) {
      keepIn(
        waitUntil,
        // #9892: the Worker's own refresh cause, never a person's visit.
        stats.loadIfAwake("refresh").then(async (answer) => {
          if (answer === undefined) return;
          if (keepable(answer)) await cache.put(key, statsCopy(answer, Date.now()));
          // #6076: an answer it does not keep is ended, never dropped unread.
          else await endBody(answer);
        }),
      );
      const stale = forBrowser(kept);
      stale.headers.set("Cache-Control", staleBrowserControl(kept, url.pathname, Date.now()));
      return stale;
    }
    return forBrowser(kept);
  }
  const answer = await load();
  if (keepable(answer)) keepIn(waitUntil, cache.put(key, statsCopy(answer.clone(), Date.now())));
  return answer;
}

/**
 * The header `@cloudflare/containers` (0.3.7, `Container.fetch`) reads to pick the container port a request
 * goes to, in place of `defaultPort`; its own `switchPort` sets it. Only the Worker chooses the port.
 */
export const CONTAINER_PORT_HEADER = "cf-container-target-port";

/**
 * The request as the server sees it. R190: the per-IP limits read the `X-Forwarded-For` entry
 * `TRUSTED_PROXY_HOPS` places from the right, so the Worker replaces whatever the caller wrote with
 * the one address Cloudflare saw (`CF-Connecting-IP`), and `TRUSTED_PROXY_HOPS` is 1. A caller's
 * `CONTAINER_PORT_HEADER` is dropped, so every request reaches the server's own port (`SERVER_PORT`).
 */
export function forServer(request: Request): Request {
  const headers = new Headers(request.headers);
  headers.delete(CONTAINER_PORT_HEADER);
  const caller = request.headers.get("CF-Connecting-IP");
  if (caller === null) headers.delete("X-Forwarded-For");
  else headers.set("X-Forwarded-For", caller);
  return new Request(request, { headers });
}

/** The port the server listens on in the container (its `PORT`). */
export const SERVER_PORT = 8080;

/**
 * #4297: the static security headers the Worker's own answers carry, copied character-for-character
 * from the `/*` block of `apps/web/public/_headers`. The Worker sets them because those answers may
 * carry none of their own: `precompressedModule` builds the module's answer and `notFound` the
 * Worker's own 404. `Content-Security-Policy` is excluded: its `connect-src` is a per-build
 * `%CONNECT_SRC%` placeholder `static-pages.ts` fills, which the edge cannot reproduce, and a
 * hardcoded CSP would drift or break hosts.
 */
export const SECURITY_HEADERS: Readonly<Record<string, string>> = Object.freeze({
  "X-Content-Type-Options": "nosniff",
  "X-Frame-Options": "DENY",
  "Referrer-Policy": "strict-origin-when-cross-origin",
  "Strict-Transport-Security": "max-age=31536000; includeSubDomains",
  // #2629: the static files' isolation from other sites' windows and pages.
  "Cross-Origin-Opener-Policy": "same-origin-allow-popups",
  "Cross-Origin-Resource-Policy": "same-origin",
});

/** #4297: sets `SECURITY_HEADERS` on a Worker-synthesized answer's headers. */
export function withSecurityHeaders(headers: Headers): void {
  for (const [name, value] of Object.entries(SECURITY_HEADERS)) headers.set(name, value);
}

/**
 * The dev dashboard's API, `AWAKE_PATH` among it: answered only through the `Admin` entrypoint, which no
 * Worker binds since the dashboard went (R9312000). The public entrypoint answers it 404 on every hostname, starting nothing. `/api/dev/*` is not under it: the
 * web's Dev tools call those routes on the site itself.
 */
export const ADMIN_PREFIX = "/api/admin/";

export function isAdminPath(pathname: string): boolean {
  return pathname.startsWith(ADMIN_PREFIX);
}

/** #6022: answered by the `Server` object, never the container, through the `Admin` entrypoint only. */
export const AWAKE_PATH = "/api/admin/awake";

/** #6022: a start or stop (epoch ms). */
export interface Wake {
  kind: "start" | "stop";
  at: number;
}

/** #6022: the awake answer; no player data. */
export interface AwakeReport {
  running: boolean;
  startedAt: number | null;
  /** Memory only. */
  lastRequestAt: number | null;
  /** The idle deadline, while nothing is in flight. */
  sleepsAt: number | null;
  /** The library's count; null asleep or unreadable. */
  inFlight: number | null;
  deployedCommit: string | null;
  wakes: Wake[];
}

/** #6022: wakes kept. */
export const WAKES_KEPT = 20;

function isWake(value: unknown): value is Wake {
  if (typeof value !== "object" || value === null) return false;
  const { kind, at } = value as { kind?: unknown; at?: unknown };
  return (kind === "start" || kind === "stop") && Number.isFinite(at);
}

/** #6022: the valid stored wakes, newest first. */
export function wakesOf(stored: unknown): Wake[] {
  return Array.isArray(stored) ? stored.filter(isWake).slice(0, WAKES_KEPT) : [];
}

/** #6022: `wake` first. */
export function withWake(stored: unknown, wake: Wake): Wake[] {
  return [wake, ...wakesOf(stored)].slice(0, WAKES_KEPT);
}

/** #4297, R6003000: the Worker's own 404. */
export function notFound(): Response {
  const headers = new Headers();
  withSecurityHeaders(headers);
  headers.set("Cache-Control", "no-store");
  return new Response("Not found", { status: 404, headers });
}

/** The server's probes (crates/server/src/api/health.rs): the image check reads liveness's `x-deployed-commit`, the daily cron asks for readiness. */
export const HEALTH_PATH = "/healthz";
export const READY_PATH = "/readyz";

/**
 * #3727: the daily games' sweep (crates/server/src/daily/notify.rs): ends the games whose move ran out
 * and sends the "your move" emails and pushes while nobody else wakes the server. Hourly, beside the
 * daily wake-up's cron, and posted to a path outside `/api` and `/ws`, which `isRoutedRequest` never
 * forwards from the public.
 */
export const DAILY_SWEEP_CRON = "7 * * * *";
export const DAILY_SWEEP_PATH = "/daily-sweep";

/**
 * R4691000: what the Worker asks the server as it goes to sleep: when a daily sweep next has something
 * due (crates/server's `daily::notify::next_due`), as `{ "nextDueAt": <epoch ms> | null }`. Outside `/api`
 * and `/ws`, as the sweep's path is.
 */
export const DAILY_NEXT_PATH = "/daily-next";

/**
 * R4691000: `/daily-next`'s time out of its answer: a number, null (nothing due until a request changes
 * what is stored), or undefined for an answer that says neither, which is kept as no answer.
 */
export function nextDueOf(body: unknown): number | null | undefined {
  if (typeof body !== "object" || body === null || !("nextDueAt" in body)) return undefined;
  const at = body.nextDueAt;
  if (at === null) return null;
  return Number.isFinite(at) ? (at as number) : undefined;
}

/**
 * R9833000: what the Worker asks the server as it goes to sleep and after each sweep: its counts by day and
 * how many people have accounts (crates/server's `admin::daily::summary_route`), kept for the studio's
 * staff dashboard. Outside `/api` and `/ws`, as the sweep's path is.
 */
export const DASHBOARD_SUMMARY_PATH = "/dashboard-summary";

/** R9833000: whether `body` is a summary worth keeping over the last one. */
export function isSummary(body: unknown): boolean {
  if (typeof body !== "object" || body === null) return false;
  const { asOf, accounts, rows } = body as { asOf?: unknown; accounts?: unknown; rows?: unknown };
  return Number.isFinite(asOf) && typeof accounts === "object" && accounts !== null && Array.isArray(rows);
}

/** The server's settings that wrangler.jsonc's `vars` hold, one set per environment. */
export const SERVER_VARS = [
  "PUBLIC_ORIGINS",
  "SUPABASE_URL",
  "SUPABASE_JWKS_URL",
  "TRUSTED_PROXY_HOPS",
  "LADDER_BOTS",
  // R9249050
  "BATTLEGROUNDS",
  // R10417000: device accounts, and the public key of the Turnstile widget a visitor passes to get one.
  "GUEST_PLAY",
  "TURNSTILE_SITE_KEY",
  // R10375003
  "JLARDS",
  "GITHUB_ISSUES_REPO",
  "DEV_STRICT",
  // R8150003 (#8150): the site's development statistics files; empty sends nothing.
  "DEV_TOTALS_URL",
  // #9323: the database the server is on; empty is Supabase, and the rest are Amplify's.
  "DATABASE_KIND",
  "AMPLIFY_DATABASE_URL",
  "AWS_REGION",
  // #9324: where Amplify checks a sign-in, and the public key each call carries.
  "AMPLIFY_BACKEND_URL",
  "AMPLIFY_BACKEND_PUBLISHABLE_KEY",
  // R10222000: the Jlore Studios login's address, empty until this site uses it, and the domain of its stand-in
  // addresses.
  "JLORE_LOGIN_URL",
  "JLORE_ID_DOMAIN",
  // R10222007: `yes` moves every player to that login at the server's boot; empty moves nobody.
  "JLORE_MOVE_PLAYERS",
  // R9324007: names the copy of Supabase's data the server makes at its boot; empty makes none.
  "COPY_SUPABASE_DATA",
] as const;

/** The server's secrets, set with `wrangler secret put` (apps/edge/README.md); the first three are required. */
export const SERVER_SECRETS = [
  "SUPABASE_SECRET_KEY",
  // R9324008: the accounts the copy of Supabase's data keeps, by their secret IDs.
  "COPY_KEEP_ACCOUNTS",
  // #5724: the HS256 secret Supabase signs sign-in tokens with, the key that holds if every curve is broken.
  "SUPABASE_JWT_SECRET",
  "DATABASE_URL",
  // #9580: the most connections the server's Postgres pool holds. Optional, and no secret: kept with
  // them so a change needs no commit.
  "DATABASE_POOL_MAX",
  "CODE_PEPPER",
  "CREATE_ISSUES_TOKEN",
  "DEV_PROFILE_IDS",
  // #3595: an alert's email (crates/server/src/alerts.rs): a sending-only Resend key and the addresses.
  "ALERT_RESEND_API_KEY",
  "ALERT_EMAILS",
  // #3727: the daily games' "your move" email (a Resend key of its own) and Web Push (the VAPID pair,
  // whose public half `GET /api/daily/settings` gives the browser). Each channel is off while unset.
  "PLAYER_RESEND_API_KEY",
  "VAPID_PRIVATE_KEY",
  "VAPID_PUBLIC_KEY",
  // #5717: the key seeds are sealed under (required), and a rotation's old keys.
  "ENGINE_SECRET_KEY",
  "ENGINE_SECRET_KEYS_OLD",
  // R10417002: checks the Turnstile widget's tokens. Unset, no device account is made.
  "TURNSTILE_SECRET_KEY",
  // #9323: the key a server on Amplify asks for its database password with. Unset on Supabase.
  "AWS_ACCESS_KEY_ID",
  "AWS_SECRET_ACCESS_KEY",
  // R10222000: what the Jlore Studios login and this server sign their messages with.
  "JLORE_MESSAGE_KEY",
] as const;

export type ServerSetting = (typeof SERVER_VARS)[number] | (typeof SERVER_SECRETS)[number];

/** What the Worker's `env` holds for the container: the settings, and the commit the deploy named (`--var DEPLOYED_COMMIT:<sha>`). */
export type ServerSettings = Partial<Record<ServerSetting | "DEPLOYED_COMMIT", string>>;

/**
 * The container's environment: every setting the Worker holds, the commit the server reports in
 * `x-deployed-commit`, its port, and `NODE_ENV`, which keeps `E2E=1` refused (src/env.rs).
 */
export function containerEnv(settings: ServerSettings): Record<string, string> {
  const vars: Record<string, string> = { NODE_ENV: "production", PORT: String(SERVER_PORT) };
  for (const name of [...SERVER_VARS, ...SERVER_SECRETS, "DEPLOYED_COMMIT"] as const) {
    const value = settings[name];
    if (value !== undefined && value !== "") vars[name] = value;
  }
  return vars;
}

/**
 * #4118: the lowercase hex SHA-256 of `containerEnv(settings)` as JSON with its names in order, so the same
 * settings in any key order give the same digest, and a change to any one of them, the commit among them,
 * changes it. The Worker keeps it in the object's storage to tell a running server that started on other
 * settings from one that started on these (index.ts). It is a digest of secrets: never log or send it.
 */
export async function settingsFingerprint(settings: ServerSettings): Promise<string> {
  const env = containerEnv(settings);
  const entries = Object.keys(env)
    .sort()
    .map((name) => [name, env[name]]);
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(JSON.stringify(entries)));
  return Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, "0")).join("");
}
