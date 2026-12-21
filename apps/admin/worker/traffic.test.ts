// @vitest-environment node
// #6025: `GET /api/admin/traffic` answers Cloudflare's analytics itself, never forwards, caches
// fifteen minutes, and refuses without Access's token or without its own analytics token.

import { afterEach, beforeAll, describe, expect, it, vi, type Mock } from "vitest";

import { ACCESS_CERTS_URL, ACCESS_TEAM, ACCESS_TOKEN_HEADER, forgetAccessCerts } from "./access.ts";
import { UPSTREAM_TIMEOUT_MS } from "./headers.ts";
import worker, { type Env } from "./index.ts";
import {
  ANALYTICS_URL,
  CLOUDFLARE_ACCOUNT_ID,
  CONTAINER_DOLLARS_A_MONTH,
  PLAN_LIMIT_SECONDS,
  TRAFFIC_CACHE_SECONDS,
  TRAFFIC_KEPT_AT_HEADER,
  trafficResponse,
  trafficWindow,
  ZONE_TAG_PLACEHOLDER,
  type TrafficReport,
} from "./traffic.ts";
import { TRAFFIC_PATH } from "./routes.ts";

const ORIGIN = "https://admin.jackioh.com";
const AUD = "aud-tag-of-the-dashboard";
const KID = "key-1";
/** A Tuesday noon UTC: the window math lands on whole hours. */
const NOW_S = 1_800_000_000;
const NOW_MS = NOW_S * 1000;
const RS256 = { name: "RSASSA-PKCS1-v1_5", hash: "SHA-256" } as const;

let signer: CryptoKeyPair;
let certs: { keys: JsonWebKey[] };

const generate = async (): Promise<CryptoKeyPair> =>
  (await crypto.subtle.generateKey(
    { ...RS256, modulusLength: 2048, publicExponent: new Uint8Array([1, 0, 1]) },
    true,
    ["sign", "verify"],
  )) as CryptoKeyPair;

beforeAll(async () => {
  signer = await generate();
  const jwk = (await crypto.subtle.exportKey("jwk", signer.publicKey)) as JsonWebKey;
  certs = { keys: [{ ...jwk, kid: KID } as JsonWebKey] };
});

afterEach(() => {
  forgetAccessCerts();
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

const base64url = (bytes: Uint8Array): string =>
  btoa(String.fromCharCode(...bytes))
    .replace(/\+/gu, "-")
    .replace(/\//gu, "_")
    .replace(/=/gu, "");
const part = (value: unknown): string => base64url(new TextEncoder().encode(JSON.stringify(value)));

async function token(): Promise<string> {
  const head = part({ alg: "RS256", kid: KID, typ: "JWT" });
  const body = part({ iss: ACCESS_TEAM, aud: [AUD], exp: NOW_S + 60, nbf: NOW_S - 60 });
  const signature = await crypto.subtle.sign(RS256, signer.privateKey, new TextEncoder().encode(`${head}.${body}`));
  return `${head}.${body}.${base64url(new Uint8Array(signature))}`;
}

/**
 * NOW_MS is 2027-01-15T08:00:00Z, so the 7-day window [2027-01-08T08:00, 2027-01-15T08:00)
 * touches these UTC calendar days, oldest first. Written as literals on purpose: the fakes
 * below must use Cloudflare's shapes, never this Worker's own `toISOString` of its window.
 */
const DAYS_7 = [
  "2027-01-08",
  "2027-01-09",
  "2027-01-10",
  "2027-01-11",
  "2027-01-12",
  "2027-01-13",
  "2027-01-14",
  "2027-01-15",
];

/** One canned GraphQL answer: two hostnames, two workers, two containers. */
function canned(): unknown {
  const series = (bucket: string, host: string, count: number, uniques: number, bytes: number): unknown => ({
    count,
    dimensions: { datetimeDay: bucket, clientRequestHTTPHost: host },
    sum: { bytes },
    uniq: { uniques },
  });
  return {
    data: {
      viewer: {
        zones: [
          {
            series: [
              // Cloudflare's shapes: a bare date and midnight without milliseconds.
              series("2027-01-08", "jackioh.com", 100, 40, 50_000),
              series("2027-01-08T00:00:00Z", "staging.jackioh.com", 10, 5, 1000),
              series("2027-01-09T00:00:00Z", "jackioh.com", 50, 25, 20_000),
            ],
            byStatus: [
              { count: 120, dimensions: { clientRequestHTTPHost: "jackioh.com", edgeResponseStatus: 200 } },
              { count: 5, dimensions: { clientRequestHTTPHost: "jackioh.com", edgeResponseStatus: 404 } },
              { count: 1, dimensions: { clientRequestHTTPHost: "jackioh.com", edgeResponseStatus: 500 } },
              { count: 9, dimensions: { clientRequestHTTPHost: "staging.jackioh.com", edgeResponseStatus: 200 } },
            ],
            byPath: [
              { count: 80, dimensions: { clientRequestHTTPHost: "jackioh.com", clientRequestPath: "/" } },
              { count: 20, dimensions: { clientRequestHTTPHost: "jackioh.com", clientRequestPath: "/api/catalog" } },
              { count: 5, dimensions: { clientRequestHTTPHost: "jackioh.com", clientRequestPath: "/api/nope" } },
              { count: 9, dimensions: { clientRequestHTTPHost: "staging.jackioh.com", clientRequestPath: "/" } },
            ],
            byCountry: [
              {
                count: 90,
                dimensions: { clientRequestHTTPHost: "jackioh.com", clientCountryName: "United States" },
                uniq: { uniques: 30 },
              },
              {
                count: 30,
                dimensions: { clientRequestHTTPHost: "jackioh.com", clientCountryName: "Germany" },
                uniq: { uniques: 10 },
              },
              {
                count: 8,
                dimensions: { clientRequestHTTPHost: "staging.jackioh.com", clientCountryName: "United States" },
                uniq: { uniques: 4 },
              },
            ],
            api404: [
              { count: 4, dimensions: { clientRequestHTTPHost: "jackioh.com", clientRequestPath: "/api/nope" } },
              { count: 7, dimensions: { clientRequestHTTPHost: "jackioh.com", clientRequestPath: "/other" } },
              {
                count: 2,
                dimensions: { clientRequestHTTPHost: "staging.jackioh.com", clientRequestPath: "/api/missing" },
              },
            ],
          },
        ],
        accounts: [
          {
            workers: [
              { sum: { requests: 1053, errors: 3 }, dimensions: { scriptName: "jackioh" } },
              { sum: { requests: 200, errors: 0 }, dimensions: { scriptName: "jackioh-staging" } },
            ],
            containers: [
              // 3276 samples of ten seconds: 9.1 awake hours; 5076: 14.1.
              { count: 3276, dimensions: { date: "2027-01-14", applicationId: "jackioh-server" } },
              { count: 5076, dimensions: { date: "2027-01-14", applicationId: "jackioh-staging-server" } },
            ],
          },
        ],
      },
    },
  };
}

/** #8665: the context the last `harness()` made; `pending` holds each promise handed to `waitUntil`. */
let context: { waitUntil: Mock<(work: Promise<unknown>) => void>; pending: Promise<unknown>[] };

/** The cache's `put` the last `harness()` stubbed in. */
const cachePut = (): ReturnType<typeof vi.fn> => (caches as unknown as { default: { put: ReturnType<typeof vi.fn> } }).default.put;

function harness(graphql: unknown = canned()): {
  env: Env;
  site: ReturnType<typeof vi.fn>;
  analytics: ReturnType<typeof vi.fn>;
} {
  const pending: Promise<unknown>[] = [];
  context = { waitUntil: vi.fn((work: Promise<unknown>): void => void pending.push(work)), pending };
  vi.useFakeTimers({ now: NOW_MS, toFake: ["Date"] });
  const site = vi.fn((_request: Request) => Promise.resolve(new Response("from the site", { status: 200 })));
  const analytics = vi.fn((_url: string, _init: RequestInit) => Promise.resolve(Response.json(graphql)));
  const fetch = vi.fn((url: string, init?: RequestInit) => {
    if (url === ACCESS_CERTS_URL) return Promise.resolve(Response.json(certs));
    if (url === ANALYTICS_URL) return analytics(url, init ?? {});
    return Promise.resolve(new Response(null, { status: 404 }));
  });
  vi.stubGlobal("fetch", fetch);
  const store = new Map<string, Response>();
  vi.stubGlobal("caches", {
    default: {
      match: vi.fn((key: string) => Promise.resolve(store.get(key) ?? null)),
      put: vi.fn((key: string, response: Response) => {
        store.set(key, response);
        return Promise.resolve();
      }),
    },
  });
  return { env: { SITE: { fetch: site } as unknown as Fetcher, ACCESS_AUD: AUD, CF_ANALYTICS_TOKEN: "analytics-token" }, site, analytics };
}

const traffic = (env: Env, query = "?days=7", headers: Record<string, string> = {}): Promise<Response> =>
  worker.fetch(new Request(`${ORIGIN}${TRAFFIC_PATH}${query}`, { method: "GET", headers }) as never, env, context as never);

const authed = async (): Promise<Record<string, string>> => ({ [ACCESS_TOKEN_HEADER]: await token() });

/** #6955: not the placeholder, so the query is sent. */
const CONFIRMED_TAG = "0123456789abcdef0123456789abcdef";

/** `trafficResponse` with a confirmed tag. */
const confirmed = (env: Env, query = "?days=7"): Promise<Response> =>
  trafficResponse(new Request(`${ORIGIN}${TRAFFIC_PATH}${query}`, { method: "GET" }), env, context, CONFIRMED_TAG);

async function reportOf(answer: Response): Promise<TrafficReport> {
  expect(answer.status).toBe(200);
  return (await answer.json()) as TrafficReport;
}

describe("#6025 the traffic route answers Cloudflare's analytics", () => {
  it("returns each series split by hostname, from one GraphQL answer", async () => {
    const { env, site, analytics } = harness();
    const report = await reportOf(await confirmed(env, "?days=7"));

    expect(analytics).toHaveBeenCalledTimes(1);
    expect(site).not.toHaveBeenCalled();
    expect(report.days).toBe(7);
    expect(report.unavailable).toEqual([]);

    const window = trafficWindow(7, NOW_MS);
    expect(report.start).toBe(window.start.toISOString());
    expect(report.end).toBe(window.end.toISOString());

    expect(report.hosts.map((host) => host.hostname)).toEqual(["jackioh.com", "staging.jackioh.com"]);
    const [production, staging] = report.hosts;
    expect(production?.buckets).toHaveLength(8);
    expect(production?.buckets[0]).toEqual({ start: "2027-01-08", requests: 100, visits: 40, bytes: 50_000 });
    expect(production?.buckets[1]).toEqual({ start: "2027-01-09", requests: 50, visits: 25, bytes: 20_000 });
    // A bucket with no sample reads zero.
    expect(production?.buckets[2]).toEqual({ start: "2027-01-10", requests: 0, visits: 0, bytes: 0 });
    expect(staging?.buckets[0]).toEqual({ start: "2027-01-08", requests: 10, visits: 5, bytes: 1000 });

    expect(production?.statusByClass).toContainEqual({ class: "2xx", requests: 120 });
    expect(production?.statusByClass).toContainEqual({ class: "4xx", requests: 5 });
    expect(production?.statusByClass).toContainEqual({ class: "5xx", requests: 1 });
    expect(staging?.statusByClass).toEqual([{ class: "2xx", requests: 9 }]);

    expect(production?.topPaths[0]).toEqual({ path: "/", requests: 80 });
    expect(production?.topPaths).toHaveLength(3);
    expect(production?.topCountries).toEqual([
      { country: "United States", visits: 30 },
      { country: "Germany", visits: 10 },
    ]);

    // Only paths under `/api/` count: `/other`'s seven 404s are not this Worker's.
    expect(report.workers).toEqual([
      { worker: "jackioh", invocations: 1053, errors: 3, api404s: 4 },
      { worker: "jackioh-staging", invocations: 200, errors: 0, api404s: 2 },
    ]);

    expect(report.containers).toEqual([
      { container: "production", days: [{ day: "2027-01-14", hours: 9.1, dollars: 0.34 }] },
      { container: "staging", days: [{ day: "2027-01-14", hours: 14.1, dollars: 0.53 }] },
    ]);
    expect(CONTAINER_DOLLARS_A_MONTH).toBe(27);
  });

  it("never forwards to SITE", async () => {
    const { env, site } = harness();
    const answer = await traffic(env, "?days=1", await authed());
    expect(answer.status).toBe(200);
    expect(site).not.toHaveBeenCalled();
  });

  it("caches fifteen minutes: a second call issues no query", async () => {
    const { env, analytics } = harness();
    expect((await reportOf(await confirmed(env))).hosts).toHaveLength(2);
    expect((await reportOf(await confirmed(env))).hosts).toHaveLength(2);
    expect(analytics).toHaveBeenCalledTimes(1);
    expect(TRAFFIC_CACHE_SECONDS).toBe(900);
  });

  it("#8665 an uncached load returns the report without waiting on the cache write", async () => {
    const { env } = harness();
    const awaited = await (await confirmed(env)).text();

    const second = harness();
    let release: () => void = () => undefined;
    cachePut().mockImplementationOnce(() => new Promise<void>((resolve) => void (release = resolve)));
    const answer = await confirmed(second.env);
    // The write is still pending, and the answer is out.
    expect(context.waitUntil).toHaveBeenCalledTimes(1);
    expect(await answer.text()).toBe(awaited);
    release();
    await Promise.all(context.pending);
  });

  it("#8665 the write is handed to waitUntil and the next load is served from it", async () => {
    const { env, analytics } = harness();
    await reportOf(await confirmed(env));
    expect(context.waitUntil).toHaveBeenCalledTimes(1);
    await Promise.all(context.pending);
    expect(cachePut()).toHaveBeenCalledTimes(1);
    expect((await reportOf(await confirmed(env))).hosts).toHaveLength(2);
    expect(analytics).toHaveBeenCalledTimes(1);
    // A cache hit writes nothing.
    expect(context.waitUntil).toHaveBeenCalledTimes(1);
  });

  it.each([
    ["rejects", () => Promise.reject(new Error("cache full"))],
    [
      "throws synchronously",
      () => {
        throw new Error("cache gone");
      },
    ],
  ])("#8665 a cache write that %s never fails the response", async (_name, put) => {
    const { env, analytics } = harness();
    const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);
    cachePut().mockImplementationOnce(put);
    const report = await reportOf(await confirmed(env));
    expect(report.hosts).toHaveLength(2);
    await expect(Promise.all(context.pending)).resolves.toBeDefined();
    expect(warn).toHaveBeenCalledWith("admin.traffic_cache_unwritten", expect.any(Error));
    warn.mockRestore();
    // Nothing was kept, so the next load asks again, as on any cache miss.
    await reportOf(await confirmed(env));
    expect(analytics).toHaveBeenCalledTimes(2);
  });

  it("queries the account and the zone, within the plan's limit", async () => {
    const { env, analytics } = harness();
    await confirmed(env, "?days=30");
    expect(analytics).toHaveBeenCalledTimes(1);
    const [, init] = analytics.mock.calls[0] as [string, RequestInit];
    const body = JSON.parse(String(init.body)) as { query: string; variables: Record<string, string> };
    expect(body.variables["accountTag"]).toBe(CLOUDFLARE_ACCOUNT_ID);
    expect(body.variables["zoneTag"]).toBe(CONFIRMED_TAG);
    const span = (Date.parse(body.variables["end"] as string) - Date.parse(body.variables["start"] as string)) / 1000;
    expect(span).toBeLessThanOrEqual(PLAN_LIMIT_SECONDS);
    expect(span).toBe(30 * 86_400 - 3600);
    expect(body.query).toContain("datetimeDay");
  });

  it("buckets one day by the hour", async () => {
    const { env, analytics } = harness();
    const report = await reportOf(await confirmed(env, "?days=1"));
    expect(report.hosts[0]?.buckets).toHaveLength(24);
    const [, init] = analytics.mock.calls[0] as [string, RequestInit];
    const sent = JSON.parse(String(init.body)) as { query: string };
    expect(sent.query).toContain("datetimeHour");
  });

  it("matches datetimeDay rows by calendar date in either Cloudflare shape", async () => {
    const { env } = harness();
    const report = await reportOf(await confirmed(env, "?days=7"));
    const production = report.hosts.find((host) => host.hostname === "jackioh.com");
    // The bare date and the midnight form land on their days; the rest stays zero.
    expect(production?.buckets.filter((bucket) => bucket.requests > 0)).toEqual([
      { start: "2027-01-08", requests: 100, visits: 40, bytes: 50_000 },
      { start: "2027-01-09", requests: 50, visits: 25, bytes: 20_000 },
    ]);
    expect(production?.buckets.filter((bucket) => bucket.requests === 0)).toHaveLength(6);
  });

  it("matches datetimeHour rows by instant without milliseconds", async () => {
    const hour = (value: string, count: number): unknown => ({
      count,
      dimensions: { datetimeHour: value, clientRequestHTTPHost: "jackioh.com" },
      sum: { bytes: count * 10 },
      uniq: { uniques: count },
    });
    const answer = {
      data: {
        viewer: {
          zones: [
            {
              series: [
                // No milliseconds, unlike the Worker's own `toISOString`.
                hour("2027-01-14T15:00:00Z", 42),
                // Outside the 1-day window: ignored.
                hour("2027-01-13T15:00:00Z", 999),
              ],
              byStatus: [],
              byPath: [],
              byCountry: [],
              api404: [],
            },
          ],
          accounts: [{ workers: [], containers: [] }],
        },
      },
    };
    const { env } = harness(answer);
    const report = await reportOf(await confirmed(env, "?days=1"));
    const production = report.hosts.find((host) => host.hostname === "jackioh.com");
    // The 1-day window is [2027-01-14T08:00, 2027-01-15T08:00): 15:00 is the eighth slot.
    expect(production?.buckets).toHaveLength(24);
    expect(production?.buckets[7]).toEqual({
      start: "2027-01-14T15:00:00.000Z",
      requests: 42,
      visits: 42,
      bytes: 420,
    });
    expect(production?.buckets.filter((bucket) => bucket.requests > 0)).toHaveLength(1);
  });

  it("labels day slots as the UTC days the window touches", async () => {
    const answer = {
      data: {
        viewer: {
          zones: [
            {
              series: [
                {
                  count: 999,
                  dimensions: { datetimeDay: "2026-12-01", clientRequestHTTPHost: "jackioh.com" },
                  sum: { bytes: 1 },
                  uniq: { uniques: 1 },
                },
              ],
              byStatus: [],
              byPath: [],
              byCountry: [],
              api404: [],
            },
          ],
          accounts: [{ workers: [], containers: [] }],
        },
      },
    };
    const { env } = harness(answer);
    const report = await reportOf(await confirmed(env, "?days=7"));
    const production = report.hosts.find((host) => host.hostname === "jackioh.com");
    expect(production?.buckets.map((bucket) => bucket.start)).toEqual(DAYS_7);
    // A row outside every slot changes nothing.
    expect(production?.buckets.every((bucket) => bucket.requests === 0)).toBe(true);
  });

  it("answers 400 for a days it does not know, and forwards nothing", async () => {
    const { env, site, analytics } = harness();
    const answer = await traffic(env, "?days=90", await authed());
    expect(answer.status).toBe(400);
    expect((await answer.json()) as unknown).toMatchObject({ error: { code: "invalid_request" } });
    expect(site).not.toHaveBeenCalled();
    expect(analytics).not.toHaveBeenCalled();
  });

  it("without CF_ANALYTICS_TOKEN it answers not configured, and issues no query", async () => {
    const { env, site, analytics } = harness();
    delete env.CF_ANALYTICS_TOKEN;
    const answer = await traffic(env, "?days=7", await authed());
    expect(answer.status).toBe(200);
    expect((await answer.json()) as unknown).toMatchObject({ error: { code: "not_configured" } });
    expect(site).not.toHaveBeenCalled();
    expect(analytics).not.toHaveBeenCalled();
  });

  it("with no token and the placeholder tag, the token's answer comes first", async () => {
    const { env, analytics } = harness();
    delete env.CF_ANALYTICS_TOKEN;
    const answer = await trafficResponse(
      new Request(`${ORIGIN}${TRAFFIC_PATH}?days=7`, { method: "GET" }),
      env,
      context,
      ZONE_TAG_PLACEHOLDER,
    );
    expect((await answer.json()) as unknown).toMatchObject({ error: { code: "not_configured" } });
    expect(analytics).not.toHaveBeenCalled();
  });

  it("#6955 while the zone tag is the placeholder it says so, and issues no query", async () => {
    const { env, site, analytics } = harness();
    const request = new Request(`${ORIGIN}${TRAFFIC_PATH}?days=7`, { method: "GET" });
    const answer = await trafficResponse(request, env, context, ZONE_TAG_PLACEHOLDER);
    expect(answer.status).toBe(200);
    const body = (await answer.json()) as { error: { code: string; message: string } };
    expect(body.error.code).toBe("zone_tag_unconfirmed");
    expect(body.error.message).toContain("not confirmed yet");
    expect(body.error.message).toContain("apps/admin/README.md");
    expect(analytics).not.toHaveBeenCalled();
    expect(site).not.toHaveBeenCalled();
    const cache = (globalThis as unknown as { caches: { default: { match: unknown; put: unknown } } }).caches.default;
    expect(cache.match).not.toHaveBeenCalled();
    expect(cache.put).not.toHaveBeenCalled();
  });

  it("without a valid Access token it is refused 403, before any query", async () => {
    const { env, site, analytics } = harness();
    for (const headers of [{}, { [ACCESS_TOKEN_HEADER]: "not-a-token" }] as Record<string, string>[]) {
      const answer = await traffic(env, "?days=7", headers);
      expect(answer.status).toBe(403);
      expect(((await answer.json()) as { error: { code: string } }).error.code).toBe("forbidden");
    }
    expect(site).not.toHaveBeenCalled();
    expect(analytics).not.toHaveBeenCalled();
  });

  it("says which panels the plan did not give instead of failing them", async () => {
    const { env } = harness({ data: { viewer: { zones: [{ series: [] }], accounts: [{ workers: [] }] } } });
    const report = await reportOf(await confirmed(env, "?days=7"));
    expect(report.hosts).toEqual([]);
    expect(report.unavailable).toEqual(expect.arrayContaining(["status", "paths", "countries", "api404s", "containers"]));
    expect(report.workers).toEqual([
      { worker: "jackioh", invocations: 0, errors: 0, api404s: null },
      { worker: "jackioh-staging", invocations: 0, errors: 0, api404s: null },
    ]);
  });

  it("answers 502 when Cloudflare's analytics fails, and forwards nothing", async () => {
    const { env, site, analytics } = harness();
    analytics.mockImplementationOnce(() => Promise.resolve(new Response("down", { status: 503 })));
    const answer = await confirmed(env, "?days=7");
    expect(answer.status).toBe(502);
    expect(((await answer.json()) as { error: { code: string } }).error.code).toBe("upstream");
    expect(site).not.toHaveBeenCalled();
  });

  it("#7697 bounds the analytics read with the shared timeout, and answers an abort as upstream", async () => {
    const { env, site, analytics } = harness();
    const timeout = vi.spyOn(AbortSignal, "timeout");
    try {
      analytics.mockRejectedValueOnce(new DOMException("The operation was aborted.", "TimeoutError"));
      const answer = await confirmed(env, "?days=7");
      expect(answer.status).toBe(502);
      expect(((await answer.json()) as { error: { code: string } }).error.code).toBe("upstream");
      expect(site).not.toHaveBeenCalled();
      expect(timeout).toHaveBeenCalledTimes(1);
      expect(timeout).toHaveBeenCalledWith(UPSTREAM_TIMEOUT_MS);
      expect(UPSTREAM_TIMEOUT_MS).toBe(10_000);
      const [, init] = analytics.mock.calls[0] as [string, RequestInit];
      expect(init.signal).toBeInstanceOf(AbortSignal);
    } finally {
      timeout.mockRestore();
    }
  });

  it("#7096 shares one cached report across extra query params in either order", async () => {
    const pairs = [
      ["?days=7", "?days=7&utm_source=x"],
      ["?days=7&utm_source=x", "?days=7"],
    ] as const;
    for (const [first, second] of pairs) {
      const { env, analytics } = harness();
      const firstText = await (await confirmed(env, first)).text();
      expect((await confirmed(env, first)).headers.get("Cache-Control")).toBe(
        `public, max-age=${String(TRAFFIC_CACHE_SECONDS)}`,
      );
      const secondText = await (await confirmed(env, second)).text();
      expect(analytics).toHaveBeenCalledTimes(1);
      expect(secondText).toBe(firstText);
    }
  });

  it("#7096 keeps each days value apart and still refuses unknown days", async () => {
    const { env, analytics } = harness();
    const bodies = new Set<string>();
    for (const query of ["?days=1", "?days=7", "?days=30"] as const) {
      const answer = await confirmed(env, query);
      expect(answer.status).toBe(200);
      bodies.add(await answer.text());
    }
    expect(analytics).toHaveBeenCalledTimes(3);
    expect(bodies.size).toBe(3);

    const cache = (globalThis as unknown as { caches: { default: { match: unknown; put: ReturnType<typeof vi.fn> } } })
      .caches.default;
    const putsBefore = (cache.put as ReturnType<typeof vi.fn>).mock.calls.length;
    const refused = await confirmed(env, "?days=9");
    expect(refused.status).toBe(400);
    expect((await refused.json()) as unknown).toEqual({
      error: { code: "invalid_request", message: "days is one of 1, 7, 30, not 9." },
    });
    expect(analytics).toHaveBeenCalledTimes(3);
    expect((cache.put as ReturnType<typeof vi.fn>).mock.calls.length).toBe(putsBefore);
  });

  it("#7096 answers a kept copy with only its remaining freshness", async () => {
    const { env, analytics } = harness();
    const first = await (await confirmed(env, "?days=7")).text();
    for (const ahead of [100, 800]) {
      vi.setSystemTime(NOW_MS + ahead * 1000);
      const answer = await confirmed(env, "?days=7");
      expect(answer.status).toBe(200);
      expect(answer.headers.get("Cache-Control")).toBe(`public, max-age=${String(TRAFFIC_CACHE_SECONDS - ahead)}`);
      expect(answer.headers.get(TRAFFIC_KEPT_AT_HEADER)).toBeNull();
      expect(await answer.text()).toBe(first);
    }
    expect(analytics).toHaveBeenCalledTimes(1);
  });

  it("#7096 serves a copy kept before the stamp without browser caching", async () => {
    const { env, analytics } = harness();
    const first = await (await confirmed(env, "?days=7")).text();
    const stubs = (
      globalThis as unknown as {
        caches: {
          default: { match: (key: string) => Promise<Response | null>; put: (key: string, answer: Response) => Promise<void> };
        };
      }
    ).caches.default;
    const key = `${ORIGIN}${TRAFFIC_PATH}?days=7`;
    const kept = (await stubs.match(key)) as Response;
    const headers = new Headers(kept.headers);
    headers.delete(TRAFFIC_KEPT_AT_HEADER);
    await stubs.put(key, new Response(await kept.arrayBuffer(), { status: kept.status, headers }));
    const answer = await confirmed(env, "?days=7");
    expect(answer.status).toBe(200);
    expect(answer.headers.get("Cache-Control")).toBe("public, max-age=0");
    expect(await answer.text()).toBe(first);
    expect(analytics).toHaveBeenCalledTimes(1);
  });
});
