// Holds wrangler.jsonc to what the Worker and the server expect of it, in both environments.

import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import JSON5 from "json5";
import { describe, expect, it } from "vitest";

import {
  ADMIN_PREFIX,
  BATTLEGROUNDS_STATS_CACHED_READ,
  EDGE_CACHED_READ,
  PLAY_RATES_EDGE_FRESH_SECONDS,
  STATS_CACHED_READ,
  STATS_EDGE_FRESH_SECONDS,
  STATS_EDGE_KEEP_SECONDS,
  STATS_LOAD_STEPS,
  DAILY_SWEEP_CRON,
  forServer,
  HEALTH_PATH,
  isAdminPath,
  isEdgeCachedRead,
  isKeptPath,
  MODULE_CACHE_CONTROL,
  READY_PATH,
  SECURITY_HEADERS,
  SERVER_SECRETS,
  SERVER_VARS,
  WORKER_ROUTES,
} from "./routing.ts";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../../..");

interface WorkerConfig {
  name: string;
  workers_dev: boolean;
  preview_urls: boolean;
  assets: { directory: string; binding: string; run_worker_first: string[] };
  containers: {
    name: string;
    class_name: string;
    image: string;
    image_build_context: string;
    instance_type: string;
    max_instances: number;
  }[];
  durable_objects: { bindings: { name: string; class_name: string }[] };
  migrations: { tag: string; new_sqlite_classes: string[] }[];
  triggers: { crons: string[] };
  vars: Record<string, string>;
}

const config = JSON5.parse(readFileSync(join(ROOT, "wrangler.jsonc"), "utf8")) as WorkerConfig & {
  env: { staging: WorkerConfig };
};

const ENVIRONMENTS = [
  { label: "production", worker: config, name: "jackioh", origin: "https://jackioh.com" },
  { label: "staging", worker: config.env.staging, name: "jackioh-staging", origin: "https://staging.jackioh.com" },
] as const;

/** Cloudflare's instance types and their memory in MiB, smallest first (Containers, "Limits and Instance
 *  Types"). A custom type and the aliases `dev` and `standard` are not here, so neither passes (#6006). */
const INSTANCE_MEMORY_MIB = {
  lite: 256,
  basic: 1024,
  "standard-1": 4096,
  "standard-2": 6144,
  "standard-3": 8192,
  "standard-4": 12_288,
} as const;
type InstanceType = keyof typeof INSTANCE_MEMORY_MIB;

/** #6006: no site runs a type above this one, what both ran when the issue was written. */
const INSTANCE_CEILING = "standard-1" satisfies InstanceType;

/** #6006: a smaller type is allowed once the measured peak, times this, is under the type's memory. */
const PEAK_HEADROOM = 2;

/** #6006's measure: each site's highest `max.memory` in MiB, from Cloudflare's container metrics, and the
 *  days it covers. Whoever lowers a site's `instance_type` first reads a week that holds deploys, a `/stats`
 *  visit, a ranked game against a ladder bot and the hourly roll-up, and writes its peak here. */
const MEASURED_PEAK_MIB = {
  production: { peak: 3891, from: "2026-12-04", to: "2026-12-08" },
  staging: { peak: 4106, from: "2026-12-04", to: "2026-12-08" },
} as const;

function isInstanceType(type: unknown): type is InstanceType {
  return typeof type === "string" && Object.hasOwn(INSTANCE_MEMORY_MIB, type);
}

/** Whether #6006 lets a site whose measured peak is `peakMib` run `type`: the ceiling always, a smaller
 *  type with the headroom, a larger or unlisted one never. */
function mayRun(type: unknown, peakMib: number): boolean {
  if (!isInstanceType(type)) return false;
  if (type === INSTANCE_CEILING) return true;
  const memory = INSTANCE_MEMORY_MIB[type];
  return memory < INSTANCE_MEMORY_MIB[INSTANCE_CEILING] && peakMib * PEAK_HEADROOM < memory;
}

describe("#6006 the instance type a measured peak allows", () => {
  it("allows standard-1 whatever the peak, and nothing above it or off Cloudflare's list", () => {
    for (const peak of [0, MEASURED_PEAK_MIB.staging.peak]) {
      expect(mayRun("standard-1", peak)).toBe(true);
      for (const type of ["standard-2", "standard-3", "standard-4", "standard", "dev", "", undefined, { memory_mib: 8192 }]) {
        expect(mayRun(type, peak), JSON.stringify(type)).toBe(false);
      }
    }
  });

  it("allows a smaller type only when the peak is under half its memory", () => {
    expect(mayRun("basic", 511)).toBe(true);
    expect(mayRun("basic", 512)).toBe(false);
    expect(mayRun("lite", 127)).toBe(true);
    expect(mayRun("lite", 128)).toBe(false);
  });

  it("allows neither site a smaller type on the peaks measured so far", () => {
    for (const { peak } of Object.values(MEASURED_PEAK_MIB)) {
      expect(mayRun("basic", peak)).toBe(false);
      expect(mayRun("lite", peak)).toBe(false);
    }
  });
});

describe.each(ENVIRONMENTS)("wrangler.jsonc, $label", ({ label, worker, name, origin }) => {
  it("is its own Worker, serving the web build", () => {
    expect(worker.name).toBe(name);
    expect(worker.assets.directory).toBe("./apps/web/dist");
  });

  it("runs the Worker for the server's paths and the folders kept a year alone", () => {
    expect(worker.assets.run_worker_first).toEqual([...WORKER_ROUTES]);
  });

  it("#9590 lists no worker-first rule that another makes redundant, which wrangler refuses to deploy", () => {
    const rules = worker.assets.run_worker_first;
    for (const rule of rules) {
      // As wrangler's `validateStaticRoutingRules` reads them: a rule ending in `*` covers every other that
      // starts with what stands before it.
      const covering = rules.filter((other) => other !== rule && other.endsWith("*") && rule.startsWith(other.slice(0, -1)));
      expect(covering, rule).toEqual([]);
    }
    expect(new Set(rules).size).toBe(rules.length);
  });

  it("#9590 the Worker answers every path public/_headers lets a browser keep a year", () => {
    const headers = readFileSync(join(ROOT, "apps/web/public/_headers"), "utf8");
    // Each `Cache-Control` line belongs to the rule path written above it.
    const kept: string[] = [];
    let rule = "";
    for (const line of headers.split("\n")) {
      if (line.startsWith("/")) rule = line.trim();
      else if (line.trim().startsWith("Cache-Control:") && line.includes("immutable")) kept.push(rule);
    }
    expect(kept.length).toBeGreaterThan(0);
    for (const path of kept) {
      const probe = path.replace(/\*$/u, "x");
      expect(isKeptPath(probe), path).toBe(true);
      expect(worker.assets.run_worker_first, path).toContain(path);
    }
  });

  it("#3183 binds the web build's files as ASSETS, which the Worker serves the module from", () => {
    expect(worker.assets.binding).toBe("ASSETS");
  });

  it("runs exactly one container, of the server's image, behind the Server object", () => {
    expect(worker.containers).toHaveLength(1);
    const [container] = worker.containers;
    expect(container?.max_instances).toBe(1);
    expect(container?.class_name).toBe("Server");
    expect(existsSync(join(ROOT, container?.image ?? ""))).toBe(true);
    expect(container?.image_build_context).toBe(".");
    expect(worker.durable_objects.bindings).toEqual([{ name: "SERVER", class_name: "Server" }]);
    expect(worker.migrations).toEqual([{ tag: "v1", new_sqlite_classes: ["Server"] }]);
    // CLAUDE.md rule 13: the daily wake-up stays; #3727 adds the daily games' hourly sweep.
    expect(worker.triggers.crons).toEqual(["23 14 * * *", DAILY_SWEEP_CRON]);
  });

  it("#6006 runs the server on an instance type Cloudflare lists, never one above standard-1", () => {
    const type: unknown = worker.containers[0]?.instance_type;
    expect(isInstanceType(type), JSON.stringify(type)).toBe(true);
    expect(INSTANCE_MEMORY_MIB[type as InstanceType]).toBeLessThanOrEqual(INSTANCE_MEMORY_MIB[INSTANCE_CEILING]);
  });

  it("#6006 runs a type below standard-1 only once the site's measured peak is under half that type's memory", () => {
    // On `basic` (1/4 vCPU, 1 GiB) both servers were killed under the card statistics' load (exit 137;
    // deploy-staging run 46141283000), and the measured peaks still stand near standard-1's 4 GiB.
    expect(mayRun(worker.containers[0]?.instance_type, MEASURED_PEAK_MIB[label].peak), `${label}: record the week's peak in MEASURED_PEAK_MIB before lowering`).toBe(true);
  });

  it("holds the server's settings that are not secrets, its own origin among them, and no secret", () => {
    expect(Object.keys(worker.vars).sort()).toEqual([...SERVER_VARS].sort());
    expect(worker.vars.PUBLIC_ORIGINS).toBe(origin);
    for (const secret of SERVER_SECRETS) expect(worker.vars).not.toHaveProperty(secret);
  });

  it("R9324007 copies Supabase's data only as a site moves, so no later start can copy over what was played", () => {
    if (worker.vars.DATABASE_KIND !== "amplify") expect(worker.vars.COPY_SUPABASE_DATA).toBe("");
  });

  it("#9323 runs the server on Amplify, its database and its sign-in one backend's", () => {
    const { DATABASE_KIND, AMPLIFY_DATABASE_URL, AMPLIFY_BACKEND_URL, AMPLIFY_BACKEND_PUBLISHABLE_KEY } = worker.vars;
    expect(DATABASE_KIND).toBe("amplify");
    const database = new URL(AMPLIFY_DATABASE_URL ?? "");
    expect(database.password).toBe("");
    // #9324: accounts and the rows that name them are one backend's.
    expect(new URL(AMPLIFY_BACKEND_URL ?? "").host).toBe(database.hostname.replace(".db.", ".backend."));
    // The key in a public file is the public one. A JWT's middle part says which it is.
    const claims = Buffer.from((AMPLIFY_BACKEND_PUBLISHABLE_KEY ?? "").split(".")[1] ?? "", "base64url").toString();
    expect(claims).toContain("publishable");
  });

  // Production's players have not moved to the Jlore Studios login, and its key is not in place there.
  it("R10222000 R10222007 only staging signs in through the Jlore Studios login, its server and its pages alike", () => {
    const { JLORE_LOGIN_URL, JLORE_ID_DOMAIN, JLORE_MOVE_PLAYERS } = worker.vars;
    expect(JLORE_LOGIN_URL).toBe(label === "production" ? "" : "https://account-staging.jlorestudios.com");
    // Staging's have moved, and a start that still asked the login to import them would fail once it stops.
    // Production's are only listed: with `yes` here its server would not start.
    expect(JLORE_MOVE_PLAYERS).toBe(label === "production" ? "list https://account.jlorestudios.com" : "");
    expect(JLORE_ID_DOMAIN).toBe(label === "production" ? "id.jlorestudios.com" : "id-staging.jlorestudios.com");
    const page = readFileSync(join(ROOT, `apps/web/.env.${label}`), "utf8");
    expect(page).toContain(`\nVITE_JLORE_LOGIN_URL=${JLORE_LOGIN_URL}\nVITE_JLORE_ID_DOMAIN=${JLORE_ID_DOMAIN}\n`);
  });

  it("#8149 keeps each site on a backend of its own", () => {
    const backends = ENVIRONMENTS.map(({ worker: site }) => site.vars.AMPLIFY_BACKEND_URL);
    expect(new Set(backends).size).toBe(ENVIRONMENTS.length);
  });

  it("R9249050 R10449000 opens Battlegrounds on staging and in production", () => {
    expect(worker.vars.BATTLEGROUNDS).toBe("on");
  });

  it("R10417000 opens guest play on staging and keeps it off in production", () => {
    expect(worker.vars.GUEST_PLAY).toBe(label === "production" ? "off" : "on");
  });

  // Without its key a site makes no new account active (R10423001), so an empty one never ships.
  it("R10423001 each site names its own Turnstile key", () => {
    expect(worker.vars.TURNSTILE_SITE_KEY).toMatch(/^0x4[\w-]+$/u);
    const keys = ENVIRONMENTS.map(({ worker: site }) => site.vars.TURNSTILE_SITE_KEY);
    expect(new Set(keys).size).toBe(ENVIRONMENTS.length);
  });

  it("R10375003 opens Jlore Jlards on staging and keeps it closed in production", () => {
    expect(worker.vars.JLARDS).toBe(label === "production" ? "off" : "on");
  });

  // #4005 (R190): more trusted hops would hand the rate limits' key back to the caller's header.
  it("trusts exactly as many X-Forwarded-For entries as the Worker writes", () => {
    const spoofed = new Request(`${origin}/api/catalog`, {
      headers: { "X-Forwarded-For": "203.0.113.9, 198.51.100.1", "CF-Connecting-IP": "192.0.2.7" },
    });
    const written = forServer(spoofed).headers.get("X-Forwarded-For")?.split(",") ?? [];
    expect(worker.vars.TRUSTED_PROXY_HOPS).toBe(String(written.length));
  });

  // #3999: a preview address would reach the server at an address of its own.
  it("has no preview address", () => {
    expect(worker.preview_urls).toBe(false);
  });
});

describe("wrangler.jsonc, staging behind Access", () => {
  it("has no workers.dev or preview address, which would be a way around Access", () => {
    expect(config.env.staging.workers_dev).toBe(false);
    expect(config.env.staging.preview_urls).toBe(false);
  });

  it("names its container apart from production's", () => {
    expect(config.env.staging.containers[0]?.name).not.toBe(config.containers[0]?.name);
  });
});

describe("the server's probes the Worker calls", () => {
  // scripts/ci-scope.sh runs the web job, which runs these, for crates/server/src/app.rs.
  const routes = readFileSync(join(ROOT, "crates/server/src/app.rs"), "utf8");

  it.each([HEALTH_PATH, READY_PATH])("the server routes %s, unauthenticated", (path) => {
    expect(routes).toContain(`("GET", "${path}", AuthLevel::None,`);
  });
});

describe("R9312000 R7089000 the dev dashboard stays gone", () => {
  it("R9312000 R7089000 has no app, no address, no Access application and no deploy", () => {
    expect(existsSync(join(ROOT, "apps/admin"))).toBe(false);
    for (const file of [
      "infra/cloudflare.json",
      "pnpm-workspace.yaml",
      ".github/workflows/deploy-staging.yml",
      ".github/workflows/promote-production.yml",
    ]) {
      expect(readFileSync(join(ROOT, file), "utf8"), file).not.toMatch(/apps\/admin|jackioh-admin|admin(-staging)?\.jackioh\.com/);
    }
  });

  it("R9312000 answers its API 404 on the site: no Worker binds the entrypoint that would", () => {
    expect(isAdminPath(`${ADMIN_PREFIX}me`)).toBe(true);
    const wrangler = readFileSync(join(ROOT, "wrangler.jsonc"), "utf8");
    expect(wrangler).not.toMatch(/"entrypoint"/);
  });
});

describe("#4011 nothing in front caches /api/*", () => {
  it("caches nothing in wrangler.jsonc", () => {
    const wrangler = readFileSync(join(ROOT, "wrangler.jsonc"), "utf8");
    expect(wrangler).not.toMatch(/cache/i);
  });

  it("caches nothing in infra/cloudflare.json", () => {
    const record = readFileSync(join(ROOT, "infra/cloudflare.json"), "utf8");
    expect(record).not.toMatch(/cache/i);
  });

  it("R4691002 R5365000 call the Cache API only for a shipped patch's catalog and the public stats reads, through edgeCachedRead", () => {
    const index = readFileSync(join(ROOT, "apps/edge/src/index.ts"), "utf8");
    const routing = readFileSync(join(ROOT, "apps/edge/src/routing.ts"), "utf8");
    // #4011: one call site, which hands `caches.default` to the helper behind `isEdgeCachedRead`.
    expect(index.match(/\bcaches\b/g)).toHaveLength(1);
    expect(index).toMatch(/if \(isEdgeCachedRead\(request\)\) \{\s+return edgeCachedRead\(\s+request,\s+caches\.default,/u);
    expect(routing).not.toMatch(/\bcaches\b/);
    // #4713: the catalog read it may keep is a versioned catalog, never /api/catalog or anything else.
    expect(EDGE_CACHED_READ.source).toBe(String.raw`^\/api\/catalog\/[^/]+$`);
    // #5365, #6128: the stats reads it may keep are the six public ones and the players list (R6128000),
    // never loading, player or ci.
    expect(STATS_CACHED_READ.source).toBe(
      String.raw`^\/api\/stats\/(?:cards(?:\/[^/]+)?|games|versions|play-rates|hall-of-fame|players)$`,
    );
    expect(`${index}\n${routing}`).not.toMatch(/cacheTtl|cacheEverything/i);
  });

  it("#6755, R5365000 holds every public stats GET to the edge cache or an exclusion", () => {
    const appRs = readFileSync(join(ROOT, "crates/server/src/app.rs"), "utf8");
    const publicStats: string[] = [];
    for (const match of appRs.matchAll(/\(\s*"GET",\s*"(\/api\/stats\/[^"]+)",\s*AuthLevel::None,/gu)) {
      const route = match[1];
      if (route !== undefined) publicStats.push(route);
    }
    expect(publicStats.length).toBeGreaterThan(0);
    const UNCACHED_STATS = ["/api/stats/loading"];
    for (const route of publicStats) {
      if (UNCACHED_STATS.includes(route)) continue;
      const probe = route.replace(/:[^/]+/gu, "x");
      expect(isEdgeCachedRead(new Request(`https://jackioh.com${probe}?mode=all`)), route).toBe(true);
    }
    const group = STATS_CACHED_READ.source.replace(/^.*?\(\?:/u, "").replace(/\)\$$/u, "");
    const alternatives = group.split("|");
    expect(alternatives.length).toBeGreaterThan(0);
    for (const alternative of alternatives) {
      if (alternative.includes("(?:")) {
        expect(alternative, "grouped alternative").toBe(String.raw`cards(?:\/[^/]+)?`);
        for (const route of ["/api/stats/cards", "/api/stats/cards/:id"]) {
          expect(publicStats, alternative).toContain(route);
        }
        continue;
      }
      expect(publicStats, alternative).toContain(`/api/stats/${alternative}`);
    }
    for (const path of ["/api/stats/loading", "/api/stats/loading?patch=v0.6.9"]) {
      expect(isEdgeCachedRead(new Request(`https://jackioh.com${path}`)), path).toBe(false);
    }
    const authedStats: string[] = [];
    for (const match of appRs.matchAll(/\(\s*"GET",\s*"(\/api\/stats\/[^"]+)",\s*AuthLevel::(?!None\b)\w+,/gu)) {
      const route = match[1];
      if (route !== undefined) authedStats.push(route);
    }
    expect(authedStats).toContain("/api/stats/player");
    for (const route of authedStats) {
      const probe = route.replace(/:[^/]+/gu, "x");
      expect(isEdgeCachedRead(new Request(`https://jackioh.com${probe}`)), route).toBe(false);
      const authed = new Request(`https://jackioh.com${probe}`, { headers: { Authorization: "Bearer [REDACTED]" } });
      expect(isEdgeCachedRead(authed), route).toBe(false);
    }
  });

  it("R10707000 holds the Battlegrounds read the edge keeps to a route the server answers anyone", () => {
    expect(BATTLEGROUNDS_STATS_CACHED_READ.source).toBe(String.raw`^\/api\/battlegrounds\/stats$`);
    const appRs = readFileSync(join(ROOT, "crates/server/src/app.rs"), "utf8");
    expect(appRs).toMatch(/\(\s*"GET",\s*"\/api\/battlegrounds\/stats",\s*AuthLevel::None,/u);
    const others: string[] = [];
    for (const match of appRs.matchAll(/\(\s*"GET",\s*"(\/api\/battlegrounds\/[^"]+)",/gu)) {
      const route = match[1];
      if (route !== undefined && route !== "/api/battlegrounds/stats") others.push(route);
    }
    expect(others).toContain("/api/battlegrounds/me/stats");
    for (const route of others) {
      const probe = route.replace(/:[^/]+/gu, "x");
      expect(isEdgeCachedRead(new Request(`https://jackioh.com${probe}`)), route).toBe(false);
    }
  });

  it("R6005000 holds the statistics' edge lifetimes to how long the server keeps them", () => {
    const config = readFileSync(join(ROOT, "crates/server/src/config.rs"), "utf8");
    const seconds = (name: string): number =>
      Number(new RegExp(`pub const ${name}: i64 = ([0-9_]+);`, "u").exec(config)?.[1]?.replaceAll("_", ""));
    expect(STATS_EDGE_FRESH_SECONDS).toBe(seconds("CARD_STATS_CACHE_TTL_SECONDS"));
    expect(PLAY_RATES_EDGE_FRESH_SECONDS).toBe(seconds("PLAY_RATES_REFRESH_SECONDS"));
    // The browser's own lifetime stays the shorter, and the cache holds a copy past both.
    expect(seconds("CARD_STATS_MAX_AGE_SECONDS")).toBeLessThan(STATS_EDGE_FRESH_SECONDS);
    expect(STATS_EDGE_KEEP_SECONDS).toBeGreaterThan(STATS_EDGE_FRESH_SECONDS);
  });

  it("R6165000 answers a sleeping server's loading check with the server's own step count", () => {
    const stats = readFileSync(join(ROOT, "crates/server/src/api/stats.rs"), "utf8");
    expect(stats).toContain("const LOAD_STEPS: u32 = LoadStep::Snapshot as u32;");
    expect(STATS_LOAD_STEPS).toBe(Number(/\bSnapshot = (\d+),/u.exec(stats)?.[1]));
  });

  it("gives /api/* no rule in public/_headers", () => {
    const headers = readFileSync(join(ROOT, "apps/web/public/_headers"), "utf8");
    expect(headers).not.toMatch(/^\/api/m);
  });
});

describe("#3183 the module's cache rule", () => {
  // The Worker adds this rule should the binding's answer lack it.
  it("is the one public/_headers gives /assets/*", () => {
    const headers = readFileSync(join(ROOT, "apps/web/public/_headers"), "utf8");
    const rule = /^\/assets\/\*\n\s+Cache-Control: (.+)$/mu.exec(headers)?.[1];
    expect(rule).toBe(MODULE_CACHE_CONTROL);
  });
});

describe("#4297 the Worker's security headers", () => {
  it("is exactly the six static headers, no CSP and no Permissions-Policy", () => {
    expect(Object.keys(SECURITY_HEADERS).sort()).toEqual([
      "Cross-Origin-Opener-Policy",
      "Cross-Origin-Resource-Policy",
      "Referrer-Policy",
      "Strict-Transport-Security",
      "X-Content-Type-Options",
      "X-Frame-Options",
    ]);
  });

  it("matches the /* block of public/_headers value for value", () => {
    const headers = readFileSync(join(ROOT, "apps/web/public/_headers"), "utf8");
    const lines = headers.split("\n");
    // The other blocks hold only `Cache-Control`, so a line scan reads the `/*` block alone.
    const value = (name: string): string | undefined =>
      lines
        .find((line) => line.trim().startsWith(`${name}:`))
        ?.trim()
        .slice(name.length + 1)
        .trim();
    for (const [name, expected] of Object.entries(SECURITY_HEADERS)) {
      expect(value(name), name).toBe(expected);
    }
  });
});
