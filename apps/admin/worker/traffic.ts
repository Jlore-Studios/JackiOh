// #6025: the dev dashboard's Traffic tab. This Worker answers `GET /api/admin/traffic?days=1|7|30`
// itself, from Cloudflare's GraphQL Analytics API, so the read wakes no container. The site sends no
// analytics beacon on purpose (the privacy page promises no third-party trackers), and Cloudflare still
// counts everything that passes through it, which is what this reports.

import { SECURITY_HEADERS, fetchUpstream } from "./headers.ts";

/** The GraphQL endpoint. */
export const ANALYTICS_URL = "https://api.cloudflare.com/client/v4/graphql";

/** #6025: the account both sites bill to (public in `.github/workflows/cf-spend.yml`). */
export const CLOUDFLARE_ACCOUNT_ID = "3c0495fcdd2622a08e1a91b8de248b46";

/** #6955: the stand-in `ZONE_TAG` shipped with. */
export const ZONE_TAG_PLACEHOLDER = "00000000000000000000000000000000";

/**
 * #6025: jackioh.com's zone tag, as the Zone Overview page shows it. A person confirms it before this
 * ships (the issue's Open questions): the tag is not in the repository, and a wrong one answers another
 * zone's numbers.
 */
export const ZONE_TAG: string = ZONE_TAG_PLACEHOLDER;

/** Thirty days is the most `httpRequestsAdaptiveGroups` gives in one query (the issue states 2,592,000 seconds). */
export const PLAN_LIMIT_SECONDS = 2_592_000;

/** A second call inside this many seconds issues no query. */
export const TRAFFIC_CACHE_SECONDS = 900;

/** #7096: when a kept traffic report was stored (epoch ms); kept, never sent on. */
export const TRAFFIC_KEPT_AT_HEADER = "x-jackioh-traffic-kept-at";

const MS_PER_SECOND = 1000;
const SECONDS_PER_HOUR = 3600;
const SECONDS_PER_DAY = 86_400;

/**
 * #6025: the container metrics hold one sample for every this many seconds a container is awake, the
 * same constant as `SAMPLE_SECONDS` in `.github/workflows/cf-spend.yml` (checked against the allocated
 * memory's byte-seconds on 2026-12-09). Awake time is the sample count times this, not the number of
 * five-minute buckets holding a sample and not the allocated-memory sum, both of which the audit
 * weighed and set aside.
 */
export const CONTAINER_SAMPLE_SECONDS = 10;

/**
 * #6025: what one `standard-1` container costs awake for a whole month, in dollars (the same constant
 * as `CONTAINER_DOLLARS_A_MONTH` in `.github/workflows/cf-spend.yml`; `docs/deploy-cloudflare.md`
 * section 6). A day's cost is its awake hours pro-rated: `(hours / 24 / 30) * this`. Not imported:
 * separate deploy units (cf. `SECURITY_HEADERS` in `worker/index.ts`).
 */
export const CONTAINER_DOLLARS_A_MONTH = 27;

/** The container applications both sites run, by the name `wrangler.jsonc` gives each. */
const CONTAINER_APP_NAMES: Readonly<Record<string, string>> = Object.freeze({
  "jackioh-server": "production",
  "jackioh-staging-server": "staging",
});

export type TrafficDays = 1 | 7 | 30;

const DAY_CHOICES: readonly TrafficDays[] = [1, 7, 30];

/** The window a `days` read covers: the last full UTC hour back, so the 30-day span stays whole. */
export function trafficWindow(days: TrafficDays, nowMs: number): { start: Date; end: Date } {
  const endMs = Math.floor(nowMs / (SECONDS_PER_HOUR * MS_PER_SECOND)) * SECONDS_PER_HOUR * MS_PER_SECOND;
  // The 30-day window must not run a second over the plan's limit: it starts 30 days less an hour
  // before the last full hour, so its span is 2,588,400 seconds.
  const spanSeconds = days === 30 ? 30 * SECONDS_PER_DAY - SECONDS_PER_HOUR : days * SECONDS_PER_DAY;
  return { start: new Date(endMs - spanSeconds * MS_PER_SECOND), end: new Date(endMs) };
}

/** `days=1` buckets by hour, `7` and `30` by day: at most 30 points. */
export function trafficBucket(days: TrafficDays): "hour" | "day" {
  return days === 1 ? "hour" : "day";
}

export type TrafficBucket = { start: string; requests: number; visits: number; bytes: number };

export type TrafficStatusClass = { class: string; requests: number };

export type TrafficPath = { path: string; requests: number };

export type TrafficCountry = { country: string; visits: number };

export type TrafficHost = {
  hostname: string;
  buckets: TrafficBucket[];
  statusByClass: TrafficStatusClass[];
  topPaths: TrafficPath[];
  topCountries: TrafficCountry[];
};

export type TrafficWorker = { worker: string; invocations: number; errors: number; api404s: number | null };

export type TrafficContainerDay = { day: string; hours: number; dollars: number };

export type TrafficContainer = { container: string; days: TrafficContainerDay[] };

/** A panel the plan's dimensions did not give: the tab says so instead of showing numbers. */
export type TrafficPanel = "status" | "paths" | "countries" | "workers" | "api404s" | "containers";

/** `GET /api/admin/traffic`'s answer. Mirrors `apps/admin/src/types.ts` `TrafficReport`. */
export type TrafficReport = {
  days: TrafficDays;
  start: string;
  end: string;
  hosts: TrafficHost[];
  workers: TrafficWorker[];
  containers: TrafficContainer[];
  unavailable: TrafficPanel[];
};

function notConfigured(): Response {
  return Response.json(
    {
      error: {
        code: "not_configured",
        message:
          "CF_ANALYTICS_TOKEN is not set on this Worker, so the Traffic tab has no numbers. A person sets it (apps/admin/README.md, Left to a person).",
      },
    },
    { status: 200, headers: { ...SECURITY_HEADERS } },
  );
}

/** #6955: the tag is still the placeholder, so the tab names the fix and sends no query. */
function zoneTagUnconfirmed(): Response {
  return Response.json(
    {
      error: {
        code: "zone_tag_unconfirmed",
        message:
          "The zone tag (ZONE_TAG in apps/admin/worker/traffic.ts) is not confirmed yet, so the Traffic tab sends no query. A person confirms it against the jackioh.com Zone Overview page (apps/admin/README.md, Left to a person).",
      },
    },
    { status: 200, headers: { ...SECURITY_HEADERS } },
  );
}

function badDays(days: string): Response {
  return Response.json(
    { error: { code: "invalid_request", message: `days is one of 1, 7, 30, not ${days}.` } },
    { status: 400, headers: { ...SECURITY_HEADERS } },
  );
}

function upstream(message: string): Response {
  return Response.json(
    { error: { code: "upstream", message } },
    { status: 502, headers: { ...SECURITY_HEADERS } },
  );
}

function isDays(value: string): value is `${TrafficDays}` {
  return (DAY_CHOICES as readonly number[]).includes(Number(value)) && String(Number(value)) === value;
}

type GraphNode = { count?: unknown; dimensions?: Record<string, unknown>; sum?: Record<string, unknown>; uniq?: Record<string, unknown> };

function nodes(value: unknown): GraphNode[] {
  return Array.isArray(value) ? (value as GraphNode[]) : [];
}

function numberOf(value: unknown): number {
  return typeof value === "number" && Number.isFinite(value) ? value : 0;
}

function textOf(value: unknown): string | null {
  return typeof value === "string" && value !== "" ? value : null;
}

function statusClass(status: unknown): string {
  if (typeof status !== "number" || !Number.isFinite(status)) return "other";
  if (status >= 200 && status < 300) return "2xx";
  if (status >= 300 && status < 400) return "3xx";
  if (status >= 400 && status < 500) return "4xx";
  if (status >= 500 && status < 600) return "5xx";
  return "other";
}

function bucketStarts(days: TrafficDays, start: Date, end: Date): string[] {
  if (trafficBucket(days) === "hour") {
    const starts: string[] = [];
    for (let at = start.getTime(); at < end.getTime(); at += SECONDS_PER_HOUR * MS_PER_SECOND)
      starts.push(new Date(at).toISOString());
    return starts;
  }
  // #6560: day slots are the UTC calendar days the window touches, oldest first, labelled
  // YYYY-MM-DD. The window starts at the last full hour, so the first and last days are partial.
  const starts: string[] = [];
  let at = Date.UTC(start.getUTCFullYear(), start.getUTCMonth(), start.getUTCDate());
  while (at < end.getTime()) {
    starts.push(new Date(at).toISOString().slice(0, 10));
    at += SECONDS_PER_DAY * MS_PER_SECOND;
  }
  return starts;
}

/** One GraphQL query: the zone's series split by hostname, each Worker, each container's samples. */
export function trafficQuery(bucket: "hour" | "day"): string {
  const bucketDimension = bucket === "hour" ? "datetimeHour" : "datetimeDay";
  return `query Traffic($zoneTag: String!, $accountTag: String!, $start: Time!, $end: Time!, $from: Date!, $to: Date!) {
  viewer {
    zones(filter: { zoneTag: $zoneTag }) {
      series: httpRequestsAdaptiveGroups(limit: 10000, filter: { datetime_geq: $start, datetime_lt: $end }) {
        count
        dimensions { ${bucketDimension} clientRequestHTTPHost }
        sum { bytes }
        uniq { uniques }
      }
      byStatus: httpRequestsAdaptiveGroups(limit: 1000, filter: { datetime_geq: $start, datetime_lt: $end }) {
        count
        dimensions { clientRequestHTTPHost edgeResponseStatus }
      }
      byPath: httpRequestsAdaptiveGroups(limit: 1000, filter: { datetime_geq: $start, datetime_lt: $end }) {
        count
        dimensions { clientRequestHTTPHost clientRequestPath }
      }
      byCountry: httpRequestsAdaptiveGroups(limit: 1000, filter: { datetime_geq: $start, datetime_lt: $end }) {
        count
        dimensions { clientRequestHTTPHost clientCountryName }
        uniq { uniques }
      }
      api404: httpRequestsAdaptiveGroups(limit: 1000, filter: { datetime_geq: $start, datetime_lt: $end, edgeResponseStatus: 404 }) {
        count
        dimensions { clientRequestHTTPHost clientRequestPath }
      }
    }
    accounts(filter: { accountTag: $accountTag }) {
      workers: workersInvocationsAdaptiveGroups(limit: 1000, filter: { datetime_geq: $start, datetime_lt: $end }) {
        sum { requests errors }
        dimensions { scriptName }
      }
      containers: containersMetricsAdaptiveGroups(limit: 1000, filter: { date_geq: $from, date_leq: $to }) {
        count
        dimensions { date applicationId }
      }
    }
  }
}`;
}

type ZoneAnswer = {
  series?: unknown;
  byStatus?: unknown;
  byPath?: unknown;
  byCountry?: unknown;
  api404?: unknown;
};

type AccountAnswer = {
  workers?: unknown;
  containers?: unknown;
};

function hostnamesOf(zone: ZoneAnswer): string[] {
  const names = new Set<string>();
  for (const node of nodes(zone.series)) {
    const host = textOf(node.dimensions?.["clientRequestHTTPHost"]);
    if (host !== null) names.add(host);
  }
  for (const field of [zone.byStatus, zone.byPath, zone.byCountry, zone.api404] as unknown[]) {
    for (const node of nodes(field)) {
      const host = textOf((node as GraphNode).dimensions?.["clientRequestHTTPHost"]);
      if (host !== null) names.add(host);
    }
  }
  return [...names].sort();
}

function buildReport(days: TrafficDays, start: Date, end: Date, zone: ZoneAnswer, account: AccountAnswer): TrafficReport {
  const bucket = trafficBucket(days);
  const dimension = bucket === "hour" ? "datetimeHour" : "datetimeDay";
  const starts = bucketStarts(days, start, end);
  const unavailable: TrafficPanel[] = [];

  const seriesNodes = nodes(zone.series);
  const statusNodes = nodes(zone.byStatus);
  const pathNodes = nodes(zone.byPath);
  const countryNodes = nodes(zone.byCountry);
  const api404Nodes = nodes(zone.api404);
  const workerNodes = nodes(account.workers);
  const containerNodes = nodes(account.containers);

  if (zone.series === undefined) unavailable.push("status", "paths", "countries");
  else {
    if (zone.byStatus === undefined) unavailable.push("status");
    if (zone.byPath === undefined) unavailable.push("paths");
    if (zone.byCountry === undefined) unavailable.push("countries");
  }
  if (zone.api404 === undefined) unavailable.push("api404s");
  const workersAvailable = account.workers !== undefined;
  if (!workersAvailable) unavailable.push("workers");
  const containersAvailable = account.containers !== undefined;
  if (!containersAvailable) unavailable.push("containers");

  const hosts: TrafficHost[] = hostnamesOf(zone).map((hostname) => {
    const buckets: TrafficBucket[] = starts.map((bucketStart) => {
      const node = seriesNodes.find((candidate) => {
        if (textOf(candidate.dimensions?.["clientRequestHTTPHost"]) !== hostname) return false;
        const raw = textOf(candidate.dimensions?.[dimension]);
        if (raw === null) return false;
        // #6560: Cloudflare's text is not this Worker's own `toISOString`, so days match by
        // date text (as the containers panel already does) and hours by instant. A row whose
        // time falls in no slot matches nothing and is ignored, as today.
        return bucket === "hour" ? Date.parse(raw) === Date.parse(bucketStart) : raw.slice(0, 10) === bucketStart;
      });
      return {
        start: bucketStart,
        requests: numberOf(node?.count),
        visits: numberOf(node?.uniq?.["uniques"]),
        bytes: numberOf(node?.sum?.["bytes"]),
      };
    });

    const classes = new Map<string, number>();
    for (const node of statusNodes) {
      if (textOf(node.dimensions?.["clientRequestHTTPHost"]) !== hostname) continue;
      const name = statusClass(node.dimensions?.["edgeResponseStatus"]);
      classes.set(name, (classes.get(name) ?? 0) + numberOf(node.count));
    }
    const statusByClass: TrafficStatusClass[] = [...classes.entries()]
      .map(([className, requests]) => ({ class: className, requests }))
      .sort((a, b) => b.requests - a.requests);

    const paths = new Map<string, number>();
    for (const node of pathNodes) {
      if (textOf(node.dimensions?.["clientRequestHTTPHost"]) !== hostname) continue;
      const path = textOf(node.dimensions?.["clientRequestPath"]);
      if (path !== null) paths.set(path, (paths.get(path) ?? 0) + numberOf(node.count));
    }
    const topPaths: TrafficPath[] = [...paths.entries()]
      .map(([path, requests]) => ({ path, requests }))
      .sort((a, b) => b.requests - a.requests)
      .slice(0, 10);

    const countries = new Map<string, number>();
    for (const node of countryNodes) {
      if (textOf(node.dimensions?.["clientRequestHTTPHost"]) !== hostname) continue;
      const country = textOf(node.dimensions?.["clientCountryName"]);
      if (country !== null) countries.set(country, (countries.get(country) ?? 0) + numberOf(node.uniq?.["uniques"]));
    }
    const topCountries: TrafficCountry[] = [...countries.entries()]
      .map(([country, visits]) => ({ country, visits }))
      .sort((a, b) => b.visits - a.visits)
      .slice(0, 10);

    return { hostname, buckets, statusByClass, topPaths, topCountries };
  });

  // The 404s answered under `/api/` per hostname (#6003): the plan's dimensions may not give them,
  // and then the tab says so instead of showing numbers. Never fails the whole answer for this panel.
  const api404ByHost = new Map<string, number>();
  for (const node of api404Nodes) {
    const host = textOf(node.dimensions?.["clientRequestHTTPHost"]);
    const path = textOf(node.dimensions?.["clientRequestPath"]);
    if (host === null || path === null || !path.startsWith("/api/")) continue;
    api404ByHost.set(host, (api404ByHost.get(host) ?? 0) + numberOf(node.count));
  }

  // Each Worker answers its own hostname's share: `jackioh` serves jackioh.com and
  // `jackioh-staging` serves the staging hostname, which the zone holds beside both dashboards'.
  const workers: TrafficWorker[] = ["jackioh", "jackioh-staging"].map((worker) => {
    const node = workerNodes.find((candidate) => textOf(candidate.dimensions?.["scriptName"]) === worker);
    const hostname = worker === "jackioh" ? "jackioh.com" : "staging.jackioh.com";
    return {
      worker,
      invocations: numberOf(node?.sum?.["requests"]),
      errors: numberOf(node?.sum?.["errors"]),
      api404s: zone.api404 === undefined ? null : (api404ByHost.get(hostname) ?? 0),
    };
  });

  const daysOf = (day: string): string => day.slice(0, 10);
  const containerDays = new Map<string, Map<string, number>>();
  for (const node of containerNodes) {
    const name = textOf(node.dimensions?.["applicationId"]);
    const day = textOf(node.dimensions?.["date"]);
    if (name === null || day === null) continue;
    const label = CONTAINER_APP_NAMES[name] ?? name;
    const perDay = containerDays.get(label) ?? new Map<string, number>();
    perDay.set(daysOf(day), (perDay.get(daysOf(day)) ?? 0) + numberOf(node.count));
    containerDays.set(label, perDay);
  }
  const containers: TrafficContainer[] = [...containerDays.entries()]
    .map(([container, perDay]) => ({
      container,
      days: [...perDay.entries()]
        .map(([day, samples]) => {
          // cf-spend's method: one sample per CONTAINER_SAMPLE_SECONDS awake, to one decimal.
          const hours = Math.round(((samples * CONTAINER_SAMPLE_SECONDS) / 3600) * 10) / 10;
          return { day, hours, dollars: Math.round(((hours / 24 / 30) * CONTAINER_DOLLARS_A_MONTH + Number.EPSILON) * 100) / 100 };
        })
        .sort((a, b) => (a.day < b.day ? -1 : 1)),
    }))
    .sort((a, b) => (a.container < b.container ? -1 : 1));

  return { days, start: start.toISOString(), end: end.toISOString(), hosts, workers, containers, unavailable };
}

/**
 * #7096: the cache key is the canonical URL with only the validated `days` set. A stray
 * extra in the address (`?days=7&_=…`) is ignored for logic, so it shares the day-range's
 * entry instead of firing another upstream query. Origin and pathname stay, so the 1/7/30
 * reports never share an entry.
 */
function trafficCacheKey(requestUrl: string, days: TrafficDays): string {
  const url = new URL(requestUrl);
  url.search = "";
  url.searchParams.set("days", String(days));
  return url.toString();
}

/**
 * #7096: serves a kept report with only its remaining freshness, so a copy kept T seconds
 * ago answers at most `TRAFFIC_CACHE_SECONDS - T` (rounded down, never up). The edge still
 * expires the entry itself by the stored `max-age=900`. A copy without the stamp (kept
 * before this shipped) counts as fully aged: served once with `max-age=0`, then it expires.
 */
async function serveKept(kept: Response): Promise<Response> {
  const keptAt = Number(kept.headers.get(TRAFFIC_KEPT_AT_HEADER));
  const ageSeconds =
    Number.isFinite(keptAt) && keptAt > 0 ? Math.ceil((Date.now() - keptAt) / MS_PER_SECOND) : TRAFFIC_CACHE_SECONDS;
  const remaining = Math.min(TRAFFIC_CACHE_SECONDS, Math.max(0, TRAFFIC_CACHE_SECONDS - ageSeconds));
  const headers = new Headers(SECURITY_HEADERS);
  const contentType = kept.headers.get("Content-Type");
  if (contentType !== null) headers.set("Content-Type", contentType);
  headers.set("Cache-Control", `public, max-age=${String(remaining)}`);
  return new Response(await kept.clone().arrayBuffer(), { status: kept.status, headers });
}

/** #8665: best-effort, so a write that rejects or throws costs the next load one query and never fails this answer. */
async function keepReport(cache: Cache, key: string, copy: Response): Promise<void> {
  try {
    await cache.put(key, copy);
  } catch (error) {
    console.warn("admin.traffic_cache_unwritten", error);
  }
}

/**
 * Answers `request` (`GET /api/admin/traffic?days=…`): the cached report, or one GraphQL query's.
 * The Access check already ran in `worker/index.ts`, as #6022's does.
 */
export async function trafficResponse(
  request: Request,
  env: { CF_ANALYTICS_TOKEN?: string },
  ctx: Pick<ExecutionContext, "waitUntil">,
  zoneTag: string = ZONE_TAG,
): Promise<Response> {
  const daysParam = new URL(request.url).searchParams.get("days") ?? "7";
  if (!isDays(daysParam)) return badDays(daysParam);
  const days = Number(daysParam) as TrafficDays;
  if (env.CF_ANALYTICS_TOKEN === undefined || env.CF_ANALYTICS_TOKEN === "") return notConfigured();
  if (zoneTag === ZONE_TAG_PLACEHOLDER) return zoneTagUnconfirmed();

  const cache = caches.default;
  const key = trafficCacheKey(request.url, days);
  const cached = await cache.match(key);
  if (cached) return serveKept(cached);

  const { start, end } = trafficWindow(days, Date.now());
  const bucket = trafficBucket(days);
  const dayOf = (date: Date): string => date.toISOString().slice(0, 10);
  let answer: Response;
  try {
    answer = await fetchUpstream(ANALYTICS_URL, {
      method: "POST",
      headers: { authorization: `Bearer ${env.CF_ANALYTICS_TOKEN}`, "content-type": "application/json" },
      body: JSON.stringify({
        query: trafficQuery(bucket),
        variables: {
          zoneTag,
          accountTag: CLOUDFLARE_ACCOUNT_ID,
          start: start.toISOString(),
          end: end.toISOString(),
          from: dayOf(start),
          to: dayOf(end),
        },
      }),
    });
  } catch {
    return upstream("Cloudflare's analytics could not be reached. Check the connection, then try again.");
  }
  let parsed: unknown;
  try {
    parsed = await answer.json();
  } catch {
    return upstream(`Cloudflare's analytics answered ${String(answer.status)}, unreadably.`);
  }
  const viewer = (parsed as { data?: { viewer?: { zones?: unknown[]; accounts?: unknown[] } } }).data?.viewer;
  if (!answer.ok || viewer === undefined || viewer === null) {
    const errors = (parsed as { errors?: unknown }).errors;
    return upstream(
      `Cloudflare's analytics answered ${String(answer.status)}${errors === undefined ? "" : `: ${JSON.stringify(errors).slice(0, 200)}`}.`,
    );
  }
  const [zone] = viewer.zones ?? [];
  const [account] = viewer.accounts ?? [];
  if (zone === undefined || zone === null || account === undefined || account === null) {
    return upstream("Cloudflare's analytics answered without the zone or the account.");
  }
  const report = buildReport(days, start, end, zone as ZoneAnswer, account as AccountAnswer);
  const stored = Response.json(report, {
    headers: {
      ...SECURITY_HEADERS,
      "Cache-Control": `public, max-age=${String(TRAFFIC_CACHE_SECONDS)}`,
      [TRAFFIC_KEPT_AT_HEADER]: String(Date.now()),
    },
  });
  // Successful answers only: a missing token or a failed query retries on the next refresh.
  // #8665: the copy kept for the next load is written after the answer goes out, not before it, as the site Worker's `keepIn` does.
  ctx.waitUntil(keepReport(cache, key, stored.clone()));
  return serveKept(stored);
}
