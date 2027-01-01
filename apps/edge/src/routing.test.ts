import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { watched } from "./container.fake.ts";
import {
  ADMIN_PREFIX,
  AWAKE_PATH,
  CONTAINER_PORT_HEADER,
  edgeCachedRead,
  isAdminPath,
  isEdgeCachedRead,
  DAILY_NEXT_PATH,
  DAILY_SWEEP_PATH,
  DASHBOARD_SUMMARY_PATH,
  HEALTH_PATH,
  READY_PATH,
  PLAY_RATES_EDGE_FRESH_SECONDS,
  STATS_BROWSER_CONTROL_HEADER,
  STATS_EDGE_FRESH_SECONDS,
  STATS_EDGE_KEEP_SECONDS,
  STATS_KEPT_AT_HEADER,
  KEPT_ROUTES,
  MODULE_CACHE_CONTROL,
  SECURITY_HEADERS,
  SERVER_PORT,
  SERVER_ROUTES,
  SERVER_SECRETS,
  SERVER_VARS,
  PROBE_PATH,
  WORKER_ROUTES,
  containerEnv,
  forServer,
  isKeptPath,
  isModulePath,
  isRoutedRequest,
  isServerPath,
  keptOnlyIfFound,
  matchesRoute,
  nextDueOf,
  notFound,
  precompressedModule,
  settingsFingerprint,
  wakesOf,
  withWake,
  WAKES_KEPT,
  type ServerSettings,
  type Wake,
} from "./routing.ts";
import { SERVER_ROUTE_TABLE } from "./serverRoutes.ts";

describe("isServerPath", () => {
  it("#3727 never forwards the daily sweep's path from the public: only the cron posts it", () => {
    expect(isServerPath(DAILY_SWEEP_PATH)).toBe(false);
  });

  it("sends the API and the sockets to the server", () => {
    for (const path of ["/api/catalog", "/api/decks/abc", "/ws/match", "/ws/duos", "/ws/watch"]) {
      expect(isServerPath(path), path).toBe(true);
    }
  });

  it("leaves the client's screens and files to the assets, the ones that only start alike included", () => {
    for (const path of ["/", "/login", "/watch/abc", "/match/abc", "/apiary", "/wsx", "/api", "/assets/index.js", "/daily/abc"]) {
      expect(isServerPath(path), path).toBe(false);
    }
  });
});

describe("isAdminPath", () => {
  it("takes the dashboard's API, the awake route among it, and nothing that only starts alike", () => {
    for (const path of [AWAKE_PATH, `${ADMIN_PREFIX}me`, "/api/admin/matches/m1", "/api/admin/news/p1"]) {
      expect(isAdminPath(path), path).toBe(true);
    }
    for (const path of ["/api/admin", "/api/administrator", "/api/dev/jlore", "/api/auth/me", "/admin/me", "/api/Admin/me"]) {
      expect(isAdminPath(path), path).toBe(false);
    }
  });
});

describe("R6003000 only a path the server routes is handed on", () => {
  it("R6003000 matches a route as the server's router does: equal segments, a :name any one non-empty segment", () => {
    expect(matchesRoute("/api/catalog", "/api/catalog")).toBe(true);
    expect(matchesRoute("/api/catalog/:version", "/api/catalog/v0.6.9")).toBe(true);
    expect(matchesRoute("/api/catalog/:version", "/api/catalog/")).toBe(false);
    expect(matchesRoute("/api/catalog/:version", "/api/catalog")).toBe(false);
    expect(matchesRoute("/api/catalog/:version", "/api/catalog/v0.6.9/x")).toBe(false);
    expect(matchesRoute("/api/catalog", "/api/catalog/")).toBe(false);
    expect(matchesRoute("/api/catalog", "/api/catalogs")).toBe(false);
  });

  it("R6003000 CLAUDE.md rule 13: the deploys' poll and every socket are on the server's list", () => {
    for (const path of ["/api/catalog", "/ws/match", "/ws/watch", "/ws/social", "/ws/duos"]) {
      expect(SERVER_ROUTE_TABLE, path).toContainEqual(["GET", path]);
    }
  });

  it("R6003000 the list holds only the two prefixes, so the Worker's own calls are routed for nobody outside", () => {
    for (const [, pattern] of SERVER_ROUTE_TABLE) expect(isServerPath(pattern), pattern).toBe(true);
    for (const path of [READY_PATH, HEALTH_PATH, DAILY_SWEEP_PATH, DAILY_NEXT_PATH, DASHBOARD_SUMMARY_PATH]) {
      for (const method of ["GET", "POST", "OPTIONS"]) {
        expect(isRoutedRequest(method, path, false), `${method} ${path}`).toBe(false);
      }
    }
  });

  it("R6416000 hands on every route the server holds, by its method, and a preflight on any of them", () => {
    for (const [method, pattern] of SERVER_ROUTE_TABLE) {
      const path = pattern.replace(/:[^/]+/gu, "x1");
      expect(isRoutedRequest(method, path, false), `${method} ${path}`).toBe(true);
      expect(isRoutedRequest("OPTIONS", path, true), `OPTIONS ${path}`).toBe(true);
      expect(isRoutedRequest("OPTIONS", path, false), `OPTIONS ${path}`).toBe(false);
    }
  });

  it("R6416000 a :name segment decoding to a NUL takes no route, as the server's router refuses it", () => {
    expect(matchesRoute("/api/catalog/:version", "/api/catalog/%00")).toBe(false);
    expect(matchesRoute("/api/stats/cards/:id", "/api/stats/cards/%00")).toBe(false);
    // `%2500` holds no NUL; malformed stays raw, as on the server.
    expect(matchesRoute("/api/catalog/:version", "/api/catalog/%2500")).toBe(true);
    expect(matchesRoute("/api/catalog/:version", "/api/catalog/%E0")).toBe(true);
    expect(matchesRoute("/api/catalog/:version", "/api/catalog/%ZZ")).toBe(true);
  });

  it("R6003000 refuses an unknown path, a method the path does not take, and a scanner's probe under a real prefix", () => {
    for (const path of ["/api/.env", "/api/v1/.env", "/api/staging/.env", "/api/nope", "/api/catalog/", "/ws/nope"]) {
      expect(isRoutedRequest("GET", path, false), path).toBe(false);
    }
    expect(isRoutedRequest("DELETE", "/api/catalog", false)).toBe(false);
    for (const path of ["/api/catalog/.env", "/api/catalog/x.php", "/api/catalog/dump.SQL", "/api/catalog/.git", "/api/stats/cards/a.git"]) {
      expect(isRoutedRequest("GET", path, false), path).toBe(false);
    }
  });

  it("R6003000 refuses a percent-encoded probe under a parameterized route, in either hex case", () => {
    for (const path of [
      "/api/catalog/x%2Ephp",
      "/api/catalog/x%2ephp",
      "/api/catalog/%2Eenv",
      "/api/catalog/%2eenv",
      "/api/catalog/%2E%2E",
      "/api/catalog/%2e%2e",
    ]) {
      expect(isRoutedRequest("GET", path, false), path).toBe(false);
    }
    for (const path of ["/api/rooms/%2E%65nv/join", "/api/rooms/%2e%65nv/join"]) {
      expect(isRoutedRequest("POST", path, false), path).toBe(false);
    }
  });

  it("R6003000 still routes a legit percent-encoded name, decoding once as the server does", () => {
    expect(isRoutedRequest("GET", "/api/catalog/v0%2E10%2E4", false)).toBe(true);
    // `%2500` decodes once to `%00`, which holds no NUL, so it still routes, as on the server.
    expect(isRoutedRequest("GET", "/api/catalog/%2500", false)).toBe(true);
  });

  it("R5160000 refuses a :name decoding to NUL at the edge, the same 404 the server's router gives", () => {
    expect(isRoutedRequest("GET", "/api/catalog/%00", false)).toBe(false);
    expect(isRoutedRequest("POST", "/api/rooms/%00/join", false)).toBe(false);
  });

  it("R6003000 takes a probe by its dotfile or its ending, and never a shipped version's name", () => {
    for (const path of ["/api/.env", "/api/x/.git/config", "/api/a.php", "/api/a.ENV", "/api/b.sql"]) {
      expect(PROBE_PATH.test(path), path).toBe(true);
    }
    for (const path of ["/api/catalog/v0.6.9", "/api/catalog/v0.8.0c", "/api/environment", "/api/sqlite", "/api/a.json"]) {
      expect(PROBE_PATH.test(path), path).toBe(false);
    }
  });
});

describe("forServer", () => {
  it("R190: replaces what the caller wrote in X-Forwarded-For with the address Cloudflare saw", () => {
    const request = new Request("https://jackioh.com/api/queue", {
      method: "POST",
      headers: { "X-Forwarded-For": "203.0.113.9, 198.51.100.1", "CF-Connecting-IP": "192.0.2.7" },
      body: "{}",
    });
    const forwarded = forServer(request);
    expect(forwarded.headers.get("X-Forwarded-For")).toBe("192.0.2.7");
    expect(forwarded.method).toBe("POST");
    expect(forwarded.url).toBe("https://jackioh.com/api/queue");
  });

  it("R190: sends no X-Forwarded-For when Cloudflare named no address, so the server keys on its peer", () => {
    const request = new Request("https://jackioh.com/api/catalog", { headers: { "X-Forwarded-For": "203.0.113.9" } });
    expect(forServer(request).headers.has("X-Forwarded-For")).toBe(false);
  });

  it("keeps a WebSocket upgrade's headers", () => {
    const request = new Request("https://jackioh.com/ws/match", {
      headers: { Upgrade: "websocket", "Sec-WebSocket-Protocol": "jackioh.v1", Origin: "https://jackioh.com" },
    });
    const forwarded = forServer(request);
    expect(forwarded.headers.get("Upgrade")).toBe("websocket");
    expect(forwarded.headers.get("Sec-WebSocket-Protocol")).toBe("jackioh.v1");
    expect(forwarded.headers.get("Origin")).toBe("https://jackioh.com");
  });

  it("forServer ignores hostile headers (#4015)", () => {
    const headers = new Headers({ "X-Forwarded-For": "evil", "CF-Connecting-IP": "192.0.2.7" });
    headers.append("__proto__", "x");
    const forwarded = forServer(new Request("https://jackioh.com/api/queue", { headers }));
    expect(forwarded.headers.get("X-Forwarded-For")).toBe("192.0.2.7");
    expect(forwarded.headers.get("__proto__")).toBe("x");
    expect(({} as Record<string, unknown>)["polluted"]).toBeUndefined();
  });

  it("drops a caller's container port header, in any case, so the library keeps its default port", () => {
    for (const name of [CONTAINER_PORT_HEADER, "CF-Container-Target-Port"]) {
      const request = new Request("https://jackioh.com/api/catalog", {
        headers: { [name]: "9229", "CF-Connecting-IP": "192.0.2.7", Authorization: "Bearer t" },
      });
      const forwarded = forServer(request);
      expect(forwarded.headers.has(CONTAINER_PORT_HEADER), name).toBe(false);
      expect(forwarded.headers.get("Authorization"), name).toBe("Bearer t");
      expect(forwarded.headers.get("X-Forwarded-For"), name).toBe("192.0.2.7");
    }
  });

  it("names the header the installed containers library reads for its port", () => {
    const entry = createRequire(import.meta.url).resolve("@cloudflare/containers");
    const library = readFileSync(join(dirname(entry), "lib", "container.js"), "utf8");
    expect(library).toContain(`request.headers.get('${CONTAINER_PORT_HEADER}')`);
  });

  it("containerEnv drops hostile settings keys (#4015)", () => {
    const settings = JSON.parse('{"__proto__":{"polluted":true},"PUBLIC_ORIGINS":"https://jackioh.com"}');
    const vars = containerEnv(settings);
    expect(vars.PUBLIC_ORIGINS).toBe("https://jackioh.com");
    expect(Object.hasOwn(vars, "__proto__")).toBe(false);
    expect(({} as Record<string, unknown>)["polluted"]).toBeUndefined();
  });
});

describe("containerEnv", () => {
  it("passes the server's settings, the deployed commit, its port and production's NODE_ENV", () => {
    const vars = containerEnv({
      PUBLIC_ORIGINS: "https://jackioh.com",
      SUPABASE_URL: "https://example.supabase.co",
      TRUSTED_PROXY_HOPS: "1",
      LADDER_BOTS: "on",
      BATTLEGROUNDS: "off",
      JLARDS: "off",
      SUPABASE_SECRET_KEY: "secret",
      DATABASE_URL: "postgresql://example",
      CODE_PEPPER: "pepper",
      DEPLOYED_COMMIT: "0123456789abcdef0123456789abcdef01234567",
    });
    expect(vars).toEqual({
      NODE_ENV: "production",
      PORT: String(SERVER_PORT),
      PUBLIC_ORIGINS: "https://jackioh.com",
      SUPABASE_URL: "https://example.supabase.co",
      TRUSTED_PROXY_HOPS: "1",
      LADDER_BOTS: "on",
      BATTLEGROUNDS: "off",
      JLARDS: "off",
      SUPABASE_SECRET_KEY: "secret",
      DATABASE_URL: "postgresql://example",
      CODE_PEPPER: "pepper",
      DEPLOYED_COMMIT: "0123456789abcdef0123456789abcdef01234567",
    });
  });

  it("#3595 hands the container the alert email's key and addresses", () => {
    const vars = containerEnv({ ALERT_RESEND_API_KEY: "re_key", ALERT_EMAILS: "a@example.com,b@example.com" });
    expect(vars.ALERT_RESEND_API_KEY).toBe("re_key");
    expect(vars.ALERT_EMAILS).toBe("a@example.com,b@example.com");
  });

  it("#3727 hands the container the daily games' mail key and VAPID pair", () => {
    const vars = containerEnv({ PLAYER_RESEND_API_KEY: "re_player", VAPID_PRIVATE_KEY: "priv", VAPID_PUBLIC_KEY: "pub" });
    expect(vars.PLAYER_RESEND_API_KEY).toBe("re_player");
    expect(vars.VAPID_PRIVATE_KEY).toBe("priv");
    expect(vars.VAPID_PUBLIC_KEY).toBe("pub");
  });

  it("#5717 hands the container the key a game's seed is sealed under, and a rotation's old keys", () => {
    const vars = containerEnv({ ENGINE_SECRET_KEY: "current", ENGINE_SECRET_KEYS_OLD: "old-1,old-2" });
    expect(vars.ENGINE_SECRET_KEY).toBe("current");
    expect(vars.ENGINE_SECRET_KEYS_OLD).toBe("old-1,old-2");
  });

  it("#9580 hands the container the database pool's size", () => {
    expect(containerEnv({ DATABASE_POOL_MAX: "25" }).DATABASE_POOL_MAX).toBe("25");
  });

  it("#6821 hands the container a custom JWKS address and issues repo", () => {
    const vars = containerEnv({
      SUPABASE_JWKS_URL: "https://example.supabase.co/auth/v1/.well-known/jwks.json",
      GITHUB_ISSUES_REPO: "Example/Reports",
    });
    expect(vars.SUPABASE_JWKS_URL).toBe("https://example.supabase.co/auth/v1/.well-known/jwks.json");
    expect(vars.GITHUB_ISSUES_REPO).toBe("Example/Reports");
  });

  it("leaves out an optional secret that is unset or empty, and anything that is not a server setting", () => {
    const settings = { CREATE_ISSUES_TOKEN: "", SERVER: "a binding" } as Parameters<typeof containerEnv>[0];
    expect(Object.keys(containerEnv(settings)).sort()).toEqual(["NODE_ENV", "PORT"]);
  });
});

describe("#3183 the engine's brotli-compressed module", () => {
  it("is the Worker's for Vite's name of a brotli'd WebAssembly module alone", () => {
    for (const path of ["/assets/jackioh_wasm_bg.wasm-BIXTgzSO.br", "/assets/jackioh_wasm_bg.wasm-a_b-C.br"]) {
      expect(isModulePath(path), path).toBe(true);
    }
    for (const path of ["/assets/jackioh_wasm_bg-abc.wasm", "/assets/index-abc.js", "/assets/x.br", "/jackioh_wasm_bg.wasm-abc.br", "/api/x.wasm-a.br"]) {
      expect(isModulePath(path), path).toBe(false);
    }
  });

  it("matches what wrangler.jsonc routes: the Worker's routes are the server's and the folders kept a year", () => {
    expect(WORKER_ROUTES).toEqual([...SERVER_ROUTES, ...KEPT_ROUTES]);
    expect(KEPT_ROUTES).toEqual(["/assets/*", "/fonts/*", "/audio/*"]);
  });

  it("serves the stored bytes as they are, labelled brotli and WebAssembly, its other headers kept", async () => {
    const stored = new Response(new Uint8Array([0x1b, 0x2a, 0x00]), {
      headers: { "Content-Type": "application/octet-stream", ETag: '"v1"', "Cache-Control": "public, max-age=31536000, immutable" },
    });
    const served = precompressedModule(stored);
    expect(served.status).toBe(200);
    expect(served.headers.get("Content-Type")).toBe("application/wasm");
    expect(served.headers.get("Content-Encoding")).toBe("br");
    expect(served.headers.get("ETag")).toBe('"v1"');
    expect(served.headers.get("Cache-Control")).toBe("public, max-age=31536000, immutable");
    expect([...new Uint8Array(await served.arrayBuffer())]).toEqual([0x1b, 0x2a, 0x00]);
  });

  it("passes on an answer with no file to send: a 304 for a held copy, and a 404", () => {
    for (const status of [304, 404]) {
      const stored = new Response(null, { status });
      expect(precompressedModule(stored)).toBe(stored);
    }
  });

  it("adds the year-long Cache-Control when the stored answer lacks one", () => {
    const stored = new Response(new Uint8Array([0x1b]), {
      headers: { "Content-Type": "application/octet-stream", ETag: '"v1"' },
    });
    const served = precompressedModule(stored);
    expect(served.headers.get("Cache-Control")).toBe("public, max-age=31536000, immutable");
    expect(MODULE_CACHE_CONTROL).toBe("public, max-age=31536000, immutable");
    expect(served.headers.get("Content-Type")).toBe("application/wasm");
    expect(served.headers.get("Content-Encoding")).toBe("br");
  });

  it("keeps a stored Cache-Control it did not write", () => {
    const stored = new Response(new Uint8Array([0x1b]), {
      headers: { "Content-Type": "application/octet-stream", "Cache-Control": "public, max-age=60" },
    });
    expect(precompressedModule(stored).headers.get("Cache-Control")).toBe("public, max-age=60");
  });

  it("#4297 sets the static security headers on the served module", async () => {
    const stored = new Response(new Uint8Array([0x1b, 0x2a, 0x00]), {
      headers: { "Content-Type": "application/octet-stream", ETag: '"v1"' },
    });
    const served = precompressedModule(stored);
    expect(served.headers.get("X-Content-Type-Options")).toBe("nosniff");
    expect(served.headers.get("X-Frame-Options")).toBe("DENY");
    expect(served.headers.get("Referrer-Policy")).toBe("strict-origin-when-cross-origin");
    expect(served.headers.get("Strict-Transport-Security")).toBe("max-age=31536000; includeSubDomains");
    expect(served.headers.get("Content-Type")).toBe("application/wasm");
    expect(served.headers.get("Content-Encoding")).toBe("br");
    expect([...new Uint8Array(await served.arrayBuffer())]).toEqual([0x1b, 0x2a, 0x00]);
  });
});

describe("notFound", () => {
  it("#9781 the Worker's own 404 says no-store beside the security headers", async () => {
    const answer = notFound();
    expect(answer.status).toBe(404);
    expect(await answer.text()).toBe("Not found");
    expect(answer.headers.get("Cache-Control")).toBe("no-store");
    for (const [name, value] of Object.entries(SECURITY_HEADERS)) expect(answer.headers.get(name), name).toBe(value);
  });
});

describe("#9590 a missing file is not kept a year", () => {
  it("#9590 the Worker answers the three folders kept a year, and no path beside them", () => {
    for (const path of ["/assets/index-abc.js", "/assets/", "/fonts/a-5.0.0-b.woff2", "/audio/music/x.mp3"]) {
      expect(isKeptPath(path), path).toBe(true);
    }
    for (const path of ["/assets", "/fontsx/a", "/brand/x.svg", "/api/assets/x", "/", "/version.json"]) {
      expect(isKeptPath(path), path).toBe(false);
    }
  });

  it("#9590 only a found file or a 304 keeps its Cache-Control", async () => {
    const year = "public, max-age=31536000, immutable";
    for (const status of [200, 304]) {
      const found = new Response(null, { status, headers: { "Cache-Control": year } });
      expect(keptOnlyIfFound(found), String(status)).toBe(found);
    }
    for (const status of [307, 404, 405, 500]) {
      const miss = new Response("gone", {
        status,
        headers: { "Cache-Control": year, "Content-Security-Policy": "default-src 'self'" },
      });
      const sent = keptOnlyIfFound(miss);
      expect(sent.status, String(status)).toBe(status);
      expect(sent.headers.get("Cache-Control"), String(status)).toBe("no-store");
      expect(sent.headers.get("Content-Security-Policy"), String(status)).toBe("default-src 'self'");
      expect(await sent.text(), String(status)).toBe("gone");
    }
  });
});

describe("#4118 settingsFingerprint", () => {
  /** Every setting the container gets, each with a value of its own. */
  const FULL: Record<string, string> = Object.fromEntries(
    [...SERVER_VARS, ...SERVER_SECRETS, "DEPLOYED_COMMIT"].map((name) => [name, `v-${name}`]),
  );

  it("is a 64-character lowercase hex SHA-256 of the sorted environment", async () => {
    const empty = await settingsFingerprint({});

    expect(empty).toMatch(/^[0-9a-f]{64}$/u);
    // The SHA-256 of [["NODE_ENV","production"],["PORT","8080"]], which `containerEnv({})` holds.
    expect(empty).toBe("c7c3f81364c145d758b33b174b0b165477042b321fe624abcdb8fb86a42faeb5");
  });

  it("gives the same digest for the same settings in another key order", async () => {
    const reversed = Object.fromEntries(Object.entries(FULL).reverse());

    expect(Object.keys(reversed)).not.toEqual(Object.keys(FULL));
    expect(await settingsFingerprint(reversed)).toBe(await settingsFingerprint(FULL));
  });

  it("changes when any one setting changes, or is taken away", async () => {
    const base = await settingsFingerprint(FULL);
    const digests = [base];

    for (const name of Object.keys(FULL)) {
      const changed = await settingsFingerprint({ ...FULL, [name]: "changed" });
      const { [name]: _taken, ...without } = FULL;
      const removed = await settingsFingerprint(without);
      expect(changed, `${name} changed`).not.toBe(base);
      expect(removed, `${name} removed`).not.toBe(base);
      digests.push(changed, removed);
    }

    // No two of them meet: a setting is told from every other.
    expect(new Set(digests).size).toBe(digests.length);
  });

  it("reads an empty setting as unset, and ignores what is not a server setting", async () => {
    const other = { CREATE_ISSUES_TOKEN: "", SERVER: "a binding" } as ServerSettings;

    expect(await settingsFingerprint(other)).toBe(await settingsFingerprint({}));
  });
});

describe("R4691002 a shipped patch's catalog from the edge's cache", () => {
  const SNAPSHOT = "https://jackioh.com/api/catalog/v0.6.9";
  const KEPT = "public, max-age=86400";

  /**
   * A cache over a Map, keyed by URL, as `caches.default` keys a GET, and holding each answer for its
   * `Cache-Control` max-age as the data centre's does (#6005).
   */
  function mapCache() {
    const held = new Map<string, Response>();
    const until = new Map<string, number>();
    return {
      held,
      match: vi.fn((request: Request) =>
        Promise.resolve(Date.now() < (until.get(request.url) ?? Infinity) ? held.get(request.url)?.clone() : undefined),
      ),
      put: vi.fn((request: Request, response: Response) => {
        held.set(request.url, response);
        const maxAge = /max-age=(\d+)/u.exec(response.headers.get("Cache-Control") ?? "")?.[1];
        if (maxAge !== undefined) until.set(request.url, Date.now() + Number(maxAge) * 1000);
        return Promise.resolve();
      }),
    };
  }

  it("R4691002 names only a GET of a versioned catalog, never the live one", () => {
    expect(isEdgeCachedRead(new Request(SNAPSHOT))).toBe(true);
    expect(isEdgeCachedRead(new Request("https://jackioh.com/api/catalog"))).toBe(false);
    expect(isEdgeCachedRead(new Request("https://jackioh.com/api/catalog/"))).toBe(false);
    expect(isEdgeCachedRead(new Request("https://jackioh.com/api/catalog/v1/x"))).toBe(false);
    expect(isEdgeCachedRead(new Request(SNAPSHOT, { method: "POST" }))).toBe(false);
    expect(isEdgeCachedRead(new Request(`${SNAPSHOT}?poison=1`))).toBe(false);
  });

  it("R5365000 names the six public stats reads with any query string, never the excluded three", () => {
    for (const path of [
      "/api/stats/cards?mode=all&face=all",
      "/api/stats/cards/x?patch=v0.6.9",
      "/api/stats/games?patch=v0.6.9",
      "/api/stats/versions?pilot=&mode=&scope=",
      "/api/stats/play-rates",
      "/api/stats/hall-of-fame?mode=all",
    ]) {
      expect(isEdgeCachedRead(new Request(`https://jackioh.com${path}`)), path).toBe(true);
    }
    for (const path of [
      "/api/stats/loading",
      "/api/stats/loading?patch=v0.6.9",
      "/api/stats/player",
      "/api/stats/player?x=1",
      "/api/stats/cards/x/y",
      "/api/stats",
    ]) {
      expect(isEdgeCachedRead(new Request(`https://jackioh.com${path}`)), path).toBe(false);
    }
    for (const path of ["/api/stats/cards?mode=all", "/api/stats/play-rates", "https://jackioh.com/api/catalog/v0.6.9"]) {
      const authed = new Request(path.startsWith("https") ? path : `https://jackioh.com${path}`, {
        headers: { Authorization: "Bearer dev-token" },
      });
      expect(isEdgeCachedRead(authed), path).toBe(false);
    }
    expect(isEdgeCachedRead(new Request("https://jackioh.com/api/stats/cards?mode=all", { method: "POST" }))).toBe(
      false,
    );
    // The catalog rule is unchanged: queryless alone.
    expect(isEdgeCachedRead(new Request("https://jackioh.com/api/catalog/v0.6.9"))).toBe(true);
    expect(isEdgeCachedRead(new Request("https://jackioh.com/api/catalog/v0.6.9?poison=1"))).toBe(false);
  });

  it("R6128000 names the public players list with any query string, and never with Authorization nor the caller's own statistics", () => {
    for (const path of ["/api/stats/players", "/api/stats/players?search=ann&page=2"]) {
      expect(isEdgeCachedRead(new Request(`https://jackioh.com${path}`)), path).toBe(true);
      const authed = new Request(`https://jackioh.com${path}`, { headers: { Authorization: "Bearer a-token" } });
      expect(isEdgeCachedRead(authed), path).toBe(false);
    }
    for (const path of ["/api/stats/player", "/api/stats/players/x", "/api/stats/playersx"]) {
      expect(isEdgeCachedRead(new Request(`https://jackioh.com${path}`)), path).toBe(false);
    }
    expect(isEdgeCachedRead(new Request("https://jackioh.com/api/stats/players", { method: "POST" }))).toBe(false);
  });

  it("R5365000 answers a repeated public stats read with a query string from the cache", async () => {
    const cache = mapCache();
    const load = vi.fn(() => Promise.resolve(new Response("{\"cards\":[]}", { headers: { "Cache-Control": KEPT } })));
    const pending: Promise<unknown>[] = [];
    const waitUntil = (promise: Promise<unknown>) => {
      pending.push(promise);
    };

    const url = "https://jackioh.com/api/stats/cards?mode=all&face=all";
    const first = await edgeCachedRead(new Request(url), cache, load, waitUntil);
    await Promise.all(pending);
    const second = await edgeCachedRead(new Request(url), cache, load, waitUntil);

    expect(load).toHaveBeenCalledOnce();
    expect(await first.text()).toBe("{\"cards\":[]}");
    expect(await second.text()).toBe("{\"cards\":[]}");
  });

  describe("#6005 the edge's own lifetime", () => {
    const CARDS = "https://jackioh.com/api/stats/cards?mode=all&face=all";
    const BROWSER = "public, max-age=300";
    const HOUR_MS = 3_600_000;
    const START = Date.UTC(2026, 11, 8, 12);

    beforeEach(() => {
      vi.useFakeTimers({ toFake: ["Date"] });
      vi.setSystemTime(START);
    });

    afterEach(() => {
      vi.useRealTimers();
    });

    /** Reads `url` once and settles what it kept. */
    async function read(
      cache: ReturnType<typeof mapCache>,
      url: string,
      load: () => Promise<Response>,
      loadIfAwake: () => Promise<Response | undefined>,
      commit = "abc123",
    ): Promise<Response> {
      const pending: Promise<unknown>[] = [];
      const answer = await edgeCachedRead(
        new Request(url),
        cache,
        load,
        (promise) => {
          pending.push(promise);
        },
        { commit, loadIfAwake },
      );
      await Promise.all(pending);
      return answer;
    }

    function figures(body: string, control = BROWSER) {
      return vi.fn(() => Promise.resolve(new Response(body, { headers: { "Cache-Control": control } })));
    }

    it("R6005000 keeps a stats copy fresh at the edge for the server's six hours, the browser's Cache-Control unchanged", async () => {
      const cache = mapCache();
      const load = figures("first");
      const loadIfAwake = vi.fn(() => Promise.resolve<Response | undefined>(new Response("unreached")));

      const first = await read(cache, CARDS, load, loadIfAwake);
      expect(first.headers.get("Cache-Control")).toBe(BROWSER);
      // The data centre holds its copy a year; the browser's lifetime rides along on it.
      const [kept] = [...cache.held.values()];
      expect(kept?.headers.get("Cache-Control")).toBe(`public, max-age=${STATS_EDGE_KEEP_SECONDS}`);
      expect(kept?.headers.get(STATS_BROWSER_CONTROL_HEADER)).toBe(BROWSER);
      expect(kept?.headers.get(STATS_KEPT_AT_HEADER)).toBe(String(START));

      vi.setSystemTime(START + STATS_EDGE_FRESH_SECONDS * 1000 - 1);
      const later = await read(cache, CARDS, load, loadIfAwake);

      expect(load).toHaveBeenCalledOnce();
      expect(loadIfAwake).not.toHaveBeenCalled();
      expect(await later.text()).toBe("first");
      expect(later.headers.get("Cache-Control")).toBe(BROWSER);
      expect(later.headers.has(STATS_BROWSER_CONTROL_HEADER)).toBe(false);
      expect(later.headers.has(STATS_KEPT_AT_HEADER)).toBe(false);
    });

    it("R6190000 amends R6128000: a kept players copy carries the server's Cache-Control unchanged, with no kept-at stamp and no commit key", async () => {
      const cache = mapCache();
      const url = "https://jackioh.com/api/stats/players?search=ann&page=2";
      const load = figures("[]", "public, max-age=60");
      const loadIfAwake = vi.fn(() => Promise.resolve<Response | undefined>(undefined));

      const first = await read(cache, url, load, loadIfAwake);
      expect(first.headers.get("Cache-Control")).toBe("public, max-age=60");
      // Kept under its own full URL with the server's headers alone: no year-long copy, no edge marks.
      expect([...cache.held.keys()]).toEqual([url]);
      const [kept] = [...cache.held.values()];
      expect(kept?.headers.get("Cache-Control")).toBe("public, max-age=60");
      expect(kept?.headers.has(STATS_KEPT_AT_HEADER)).toBe(false);
      expect(kept?.headers.has(STATS_BROWSER_CONTROL_HEADER)).toBe(false);

      // No commit key: a new deploy shares the minute-old copy.
      const other = figures("unreached", "public, max-age=60");
      const second = await read(cache, url, other, loadIfAwake, "other-commit");
      expect(other).not.toHaveBeenCalled();
      expect(await second.text()).toBe("[]");
      expect(second.headers.get("Cache-Control")).toBe("public, max-age=60");
    });

    it("R6005000 answers from a stale stats copy, however old, and wakes no sleeping server to refresh it", async () => {
      const cache = mapCache();
      const load = figures("first");
      const loadIfAwake = vi.fn(() => Promise.resolve<Response | undefined>(undefined));

      await read(cache, CARDS, load, loadIfAwake);
      vi.setSystemTime(START + STATS_EDGE_FRESH_SECONDS * 1000);
      const stale = await read(cache, CARDS, load, loadIfAwake);
      vi.setSystemTime(START + 30 * 24 * HOUR_MS);
      const older = await read(cache, CARDS, load, loadIfAwake);

      expect(load).toHaveBeenCalledOnce();
      expect(loadIfAwake).toHaveBeenCalledTimes(2);
      expect(await stale.text()).toBe("first");
      expect(await older.text()).toBe("first");
      // R6990000: the edge freshness left is spent.
      expect(stale.headers.get("Cache-Control")).toBe("public, max-age=0");
      expect(older.headers.get("Cache-Control")).toBe("public, max-age=0");
      expect(cache.put).toHaveBeenCalledOnce();
    });

    it("R6005000 refreshes a stale stats copy behind its answer from a server already awake", async () => {
      const cache = mapCache();
      const load = figures("first");
      const loadIfAwake = vi.fn(() =>
        Promise.resolve<Response | undefined>(new Response("second", { headers: { "Cache-Control": BROWSER } })),
      );

      await read(cache, CARDS, load, loadIfAwake);
      vi.setSystemTime(START + 7 * HOUR_MS);
      const stale = await read(cache, CARDS, load, loadIfAwake);
      const refreshed = await read(cache, CARDS, load, loadIfAwake);

      expect(await stale.text()).toBe("first");
      expect(await refreshed.text()).toBe("second");
      expect(load).toHaveBeenCalledOnce();
      // The refreshed copy is fresh again, so the third read asked nothing.
      expect(loadIfAwake).toHaveBeenCalledOnce();
    });

    it("#9892 a stale stats copy refreshes under the Worker's own cause", async () => {
      const cache = mapCache();
      const load = figures("first");
      const loadIfAwake = vi.fn(() =>
        Promise.resolve<Response | undefined>(new Response("second", { headers: { "Cache-Control": BROWSER } })),
      );

      await read(cache, CARDS, load, loadIfAwake);
      vi.setSystemTime(START + 7 * HOUR_MS);
      const stale = await read(cache, CARDS, load, loadIfAwake);

      // The stale copy answers at once while the refresh carries the Worker's own cause.
      expect(await stale.text()).toBe("first");
      expect(load).toHaveBeenCalledOnce();
      expect(loadIfAwake).toHaveBeenCalledOnce();
      expect(loadIfAwake).toHaveBeenCalledWith("refresh");

      // The refreshed copy is kept fresh, so the third read asks nothing.
      const refreshed = await read(cache, CARDS, load, loadIfAwake);
      expect(await refreshed.text()).toBe("second");
      expect(loadIfAwake).toHaveBeenCalledOnce();
    });

    it("R6005000 keeps no refresh the server did not mark public, and cancels the answer it does not keep (#6076)", async () => {
      const cache = mapCache();
      const unkept = [
        watched("{}", { headers: { "Cache-Control": "no-store" } }),
        watched("down", { status: 503, headers: { "Cache-Control": BROWSER } }),
      ];
      const loadIfAwake = vi.fn(() => Promise.resolve<Response | undefined>(unkept[loadIfAwake.mock.calls.length - 1]?.answer));

      await read(cache, CARDS, figures("first"), loadIfAwake);
      vi.setSystemTime(START + 7 * HOUR_MS);
      await read(cache, CARDS, figures("unreached"), loadIfAwake);
      await read(cache, CARDS, figures("unreached"), loadIfAwake);

      expect(cache.put).toHaveBeenCalledOnce();
      expect(unkept.map((answer) => answer.ended())).toEqual(["cancelled", "cancelled"]);
    });

    it("R6005000 holds the play rates fresh at the edge for their hour alone", async () => {
      const cache = mapCache();
      const url = "https://jackioh.com/api/stats/play-rates";
      const loadIfAwake = vi.fn(() => Promise.resolve<Response | undefined>(undefined));

      await read(cache, url, figures("rates", "public, max-age=3600"), loadIfAwake);
      vi.setSystemTime(START + PLAY_RATES_EDGE_FRESH_SECONDS * 1000 - 1);
      await read(cache, url, figures("unreached"), loadIfAwake);
      expect(loadIfAwake).not.toHaveBeenCalled();
      vi.setSystemTime(START + PLAY_RATES_EDGE_FRESH_SECONDS * 1000);
      await read(cache, url, figures("unreached"), loadIfAwake);
      expect(loadIfAwake).toHaveBeenCalledOnce();
    });

    it("R6005000 keys every stats copy by the deployed commit, so a deploy's first read reaches the new server", async () => {
      const cache = mapCache();
      const loadIfAwake = vi.fn(() => Promise.resolve<Response | undefined>(undefined));

      await read(cache, CARDS, figures("old"), loadIfAwake, "old-commit");
      const load = figures("new");
      const answer = await read(cache, CARDS, load, loadIfAwake, "new-commit");

      expect(load).toHaveBeenCalledOnce();
      expect(await answer.text()).toBe("new");
      expect([...cache.held.keys()]).toEqual([
        "https://jackioh.com/old-commit/api/stats/cards?mode=all&face=all",
        "https://jackioh.com/new-commit/api/stats/cards?mode=all&face=all",
      ]);
    });

    it("R6005000 counts a copy with no readable time stale", async () => {
      const cache = mapCache();
      cache.held.set(
        "https://jackioh.com/abc123/api/stats/cards?mode=all&face=all",
        new Response("unmarked", { headers: { [STATS_BROWSER_CONTROL_HEADER]: BROWSER } }),
      );
      const loadIfAwake = vi.fn(() => Promise.resolve<Response | undefined>(undefined));

      const answer = await read(cache, CARDS, figures("unreached"), loadIfAwake);

      expect(await answer.text()).toBe("unmarked");
      expect(loadIfAwake).toHaveBeenCalledOnce();
    });

    it("R6990000 amends R6005000: a stale card-stats copy answers max-age below 300, shrinking with age, and 0 past the edge lifetime", async () => {
      const cache = mapCache();
      const loadIfAwake = vi.fn(() => Promise.resolve<Response | undefined>(undefined));

      await read(cache, CARDS, figures("first"), loadIfAwake);
      expect(loadIfAwake).not.toHaveBeenCalled();

      vi.setSystemTime(START + 7 * HOUR_MS);
      const stale = await read(cache, CARDS, figures("unreached"), loadIfAwake);
      expect(await stale.text()).toBe("first");
      expect(stale.headers.get("Cache-Control")).toBe("public, max-age=0");

      vi.setSystemTime(START + 30 * 24 * HOUR_MS);
      const older = await read(cache, CARDS, figures("unreached"), loadIfAwake);
      expect(await older.text()).toBe("first");
      expect(older.headers.get("Cache-Control")).toBe("public, max-age=0");
      expect(loadIfAwake).toHaveBeenCalledTimes(2);
    });

    it("R6990000 amends R6005000: a stale play-rates copy answers a capped max-age, never a fresh 3600", async () => {
      const cache = mapCache();
      const url = "https://jackioh.com/api/stats/play-rates";
      const loadIfAwake = vi.fn(() => Promise.resolve<Response | undefined>(undefined));

      await read(cache, url, figures("rates", "public, max-age=3600"), loadIfAwake);

      vi.setSystemTime(START + PLAY_RATES_EDGE_FRESH_SECONDS * 1000 - 1);
      const fresh = await read(cache, url, figures("unreached"), loadIfAwake);
      expect(await fresh.text()).toBe("rates");
      expect(fresh.headers.get("Cache-Control")).toBe("public, max-age=3600");
      expect(loadIfAwake).not.toHaveBeenCalled();

      vi.setSystemTime(START + PLAY_RATES_EDGE_FRESH_SECONDS * 1000 + HOUR_MS);
      const stale = await read(cache, url, figures("unreached"), loadIfAwake);
      expect(await stale.text()).toBe("rates");
      expect(stale.headers.get("Cache-Control")).toBe("public, max-age=0");
      expect(loadIfAwake).toHaveBeenCalledOnce();
    });

    it("R6990000 amends R6005000: a stale copy of unknown age or unknown browser lifetime answers max-age=0", async () => {
      const loadIfAwake = vi.fn(() => Promise.resolve<Response | undefined>(undefined));

      const timeless = mapCache();
      timeless.held.set(
        "https://jackioh.com/abc123/api/stats/cards?mode=all&face=all",
        new Response("unmarked", { headers: { [STATS_BROWSER_CONTROL_HEADER]: BROWSER } }),
      );
      const timelessAnswer = await read(timeless, CARDS, figures("unreached"), loadIfAwake);
      expect(await timelessAnswer.text()).toBe("unmarked");
      expect(timelessAnswer.headers.get("Cache-Control")).toBe("public, max-age=0");

      const ageless = mapCache();
      ageless.held.set(
        "https://jackioh.com/abc123/api/stats/games?patch=v0.6.9",
        new Response("unmarked", {
          headers: { [STATS_BROWSER_CONTROL_HEADER]: "public", [STATS_KEPT_AT_HEADER]: String(START) },
        }),
      );
      vi.setSystemTime(START + 7 * HOUR_MS);
      const agelessAnswer = await read(
        ageless,
        "https://jackioh.com/api/stats/games?patch=v0.6.9",
        figures("unreached"),
        loadIfAwake,
      );
      expect(await agelessAnswer.text()).toBe("unmarked");
      expect(agelessAnswer.headers.get("Cache-Control")).toBe("max-age=0");
      expect(loadIfAwake).toHaveBeenCalledTimes(2);
    });
  });

  it("R5365000 never reads or keeps when Authorization is present", async () => {
    const cache = mapCache();
    const load = vi.fn(() => Promise.resolve(new Response("{\"cards\":[]}", { headers: { "Cache-Control": KEPT } })));
    const pending: Promise<unknown>[] = [];
    const waitUntil = (promise: Promise<unknown>) => {
      pending.push(promise);
    };

    const authed = () => new Request("https://jackioh.com/api/stats/cards?mode=all", { headers: { Authorization: "Bearer dev-token" } });
    await edgeCachedRead(authed(), cache, load, waitUntil);
    await edgeCachedRead(authed(), cache, load, waitUntil);
    await Promise.all(pending);

    expect(load).toHaveBeenCalledTimes(2);
    expect(cache.match).not.toHaveBeenCalled();
    expect(cache.put).not.toHaveBeenCalled();
  });

  it("R5365000 keeps no stats answer the server did not mark public", async () => {
    for (const answer of [
      new Response("nope", { status: 404 }),
      new Response("{}", { headers: { "Cache-Control": "no-store" } }),
      new Response("{}"),
    ]) {
      const cache = mapCache();
      await edgeCachedRead(
        new Request("https://jackioh.com/api/stats/games?patch=v0.6.9"),
        cache,
        () => Promise.resolve(answer),
        () => undefined,
      );
      expect(cache.put).not.toHaveBeenCalled();
    }
  });

  describe("R10707000 the public Battlegrounds statistics", () => {
    const BATTLEGROUNDS = "https://jackioh.com/api/battlegrounds/stats";
    const PATCH = `${BATTLEGROUNDS}?patch=v0.6.9`;
    const BROWSER = "public, max-age=300";
    const HOUR_MS = 3_600_000;
    const START = Date.UTC(2026, 11, 8, 12);

    beforeEach(() => {
      vi.useFakeTimers({ toFake: ["Date"] });
      vi.setSystemTime(START);
    });

    afterEach(() => {
      vi.useRealTimers();
    });

    const asleep = () => Promise.resolve<Response | undefined>(undefined);

    /** Reads `request` once and settles what it kept. */
    async function read(
      cache: ReturnType<typeof mapCache>,
      request: string | Request,
      load: () => Promise<Response>,
      loadIfAwake: () => Promise<Response | undefined> = asleep,
      commit = "abc123",
    ): Promise<Response> {
      const pending: Promise<unknown>[] = [];
      const answer = await edgeCachedRead(
        new Request(request),
        cache,
        load,
        (promise) => {
          pending.push(promise);
        },
        { commit, loadIfAwake },
      );
      await Promise.all(pending);
      return answer;
    }

    function totals(body: string) {
      return vi.fn(() => Promise.resolve(new Response(body, { headers: { "Cache-Control": BROWSER } })));
    }

    it("R10707000 names the public Battlegrounds statistics with any query string, and no other Battlegrounds read", () => {
      for (const url of [BATTLEGROUNDS, PATCH, `${BATTLEGROUNDS}?patch=`]) {
        expect(isEdgeCachedRead(new Request(url)), url).toBe(true);
        expect(isEdgeCachedRead(new Request(url, { method: "POST" })), url).toBe(false);
        expect(isEdgeCachedRead(new Request(url, { headers: { Authorization: "Bearer a-token" } })), url).toBe(false);
      }
      for (const path of [
        "/api/battlegrounds/me/stats",
        "/api/battlegrounds/leaderboard",
        "/api/battlegrounds/constants",
        "/api/battlegrounds/games/x",
        "/api/battlegrounds/stats/x",
        "/api/battlegrounds/statsx",
        "/x/api/battlegrounds/stats",
      ]) {
        expect(isEdgeCachedRead(new Request(`https://jackioh.com${path}`)), path).toBe(false);
      }
    });

    it("R10707000 keeps a Battlegrounds statistics copy fresh for the server's six hours, the browser's Cache-Control unchanged", async () => {
      const cache = mapCache();
      const load = totals("first");
      const loadIfAwake = vi.fn(asleep);

      await read(cache, PATCH, load, loadIfAwake);
      vi.setSystemTime(START + STATS_EDGE_FRESH_SECONDS * 1000 - 1);
      const later = await read(cache, PATCH, load, loadIfAwake);

      expect(load).toHaveBeenCalledOnce();
      expect(loadIfAwake).not.toHaveBeenCalled();
      expect(await later.text()).toBe("first");
      expect(later.headers.get("Cache-Control")).toBe(BROWSER);
      expect(later.headers.has(STATS_BROWSER_CONTROL_HEADER)).toBe(false);
      expect(later.headers.has(STATS_KEPT_AT_HEADER)).toBe(false);
    });

    it("R10707000 answers from a stale Battlegrounds copy with max-age 0 and wakes no sleeping server", async () => {
      const cache = mapCache();
      const load = totals("first");
      const loadIfAwake = vi.fn(asleep);

      await read(cache, PATCH, load, loadIfAwake);
      vi.setSystemTime(START + STATS_EDGE_FRESH_SECONDS * 1000);
      const stale = await read(cache, PATCH, load, loadIfAwake);
      vi.setSystemTime(START + 30 * 24 * HOUR_MS);
      const older = await read(cache, PATCH, load, loadIfAwake);

      expect(load).toHaveBeenCalledOnce();
      expect(loadIfAwake).toHaveBeenCalledTimes(2);
      expect(await stale.text()).toBe("first");
      expect(await older.text()).toBe("first");
      expect(stale.headers.get("Cache-Control")).toBe("public, max-age=0");
      expect(older.headers.get("Cache-Control")).toBe("public, max-age=0");
    });

    it("R10707000 refreshes a stale Battlegrounds copy only from an awake server, under the refresh cause", async () => {
      const cache = mapCache();
      const load = totals("first");
      const loadIfAwake = vi.fn(() =>
        Promise.resolve<Response | undefined>(new Response("second", { headers: { "Cache-Control": BROWSER } })),
      );

      await read(cache, PATCH, load, loadIfAwake);
      vi.setSystemTime(START + 7 * HOUR_MS);
      const stale = await read(cache, PATCH, load, loadIfAwake);
      const refreshed = await read(cache, PATCH, load, loadIfAwake);

      expect(await stale.text()).toBe("first");
      expect(await refreshed.text()).toBe("second");
      expect(load).toHaveBeenCalledOnce();
      expect(loadIfAwake).toHaveBeenCalledOnce();
      expect(loadIfAwake).toHaveBeenCalledWith("refresh");
    });

    it("R10707000 keys a Battlegrounds copy by commit and patch", async () => {
      const cache = mapCache();

      await read(cache, PATCH, totals("a"), asleep, "old-commit");
      await read(cache, `${BATTLEGROUNDS}?patch=v0.6.8`, totals("b"), asleep, "old-commit");
      const deployed = await read(cache, PATCH, totals("c"), asleep, "new-commit");

      expect(await deployed.text()).toBe("c");
      expect([...cache.held.keys()]).toEqual([
        "https://jackioh.com/old-commit/api/battlegrounds/stats?patch=v0.6.9",
        "https://jackioh.com/old-commit/api/battlegrounds/stats?patch=v0.6.8",
        "https://jackioh.com/new-commit/api/battlegrounds/stats?patch=v0.6.9",
      ]);
    });

    it("R10707000 neither reads nor keeps with Authorization, and keeps no 400, 404 or no-store answer", async () => {
      const authed = mapCache();
      const load = totals("mine");
      const request = new Request(PATCH, { headers: { Authorization: "Bearer dev-token" } });
      await read(authed, request, load);
      await read(authed, request, load);
      expect(load).toHaveBeenCalledTimes(2);
      expect(authed.match).not.toHaveBeenCalled();
      expect(authed.put).not.toHaveBeenCalled();

      for (const answer of [
        new Response("bad patch", { status: 400, headers: { "Cache-Control": BROWSER } }),
        new Response("closed", { status: 404 }),
        new Response("{}", { headers: { "Cache-Control": "no-store" } }),
        new Response("{}"),
      ]) {
        const cache = mapCache();
        await read(cache, PATCH, () => Promise.resolve(answer));
        expect(cache.put).not.toHaveBeenCalled();
      }
    });
  });

  it("R4691002 keeps a public answer, and the next read never reaches the server", async () => {
    const cache = mapCache();
    const load = vi.fn(() => Promise.resolve(new Response("{\"defs\":{}}", { headers: { "Cache-Control": KEPT } })));
    const pending: Promise<unknown>[] = [];
    const waitUntil = (promise: Promise<unknown>) => {
      pending.push(promise);
    };

    const first = await edgeCachedRead(new Request(SNAPSHOT), cache, load, waitUntil);
    await Promise.all(pending);
    const second = await edgeCachedRead(new Request(SNAPSHOT), cache, load, waitUntil);

    expect(load).toHaveBeenCalledOnce();
    expect(await first.text()).toBe("{\"defs\":{}}");
    expect(await second.text()).toBe("{\"defs\":{}}");
  });

  it("R4691002 keeps no answer the server did not mark public", async () => {
    for (const answer of [
      new Response("nope", { status: 404 }),
      new Response("{}", { headers: { "Cache-Control": "no-store" } }),
      new Response("{}"),
    ]) {
      const cache = mapCache();
      await edgeCachedRead(new Request(SNAPSHOT), cache, () => Promise.resolve(answer), () => undefined);
      expect(cache.put).not.toHaveBeenCalled();
    }
  });

  it("R4691002 keeps no failed answer, even one marked public", async () => {
    const cache = mapCache();
    await edgeCachedRead(
      new Request(SNAPSHOT),
      cache,
      () => Promise.resolve(new Response("nope", { status: 404, headers: { "Cache-Control": KEPT } })),
      () => undefined,
    );
    expect(cache.put).not.toHaveBeenCalled();
  });

  it("R4691002 a cache that fails is passed by", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);
    try {
      const unreadable = new Error("match down");
      const unwritten = new Error("put down");
      const cache = {
        match: vi.fn(() => Promise.reject(unreadable)),
        put: vi.fn(() => Promise.reject(unwritten)),
      };
      const pending: Promise<unknown>[] = [];
      const answer = await edgeCachedRead(
        new Request(SNAPSHOT),
        cache,
        () => Promise.resolve(new Response("{}", { headers: { "Cache-Control": KEPT } })),
        (promise) => {
          pending.push(promise);
        },
      );
      await Promise.all(pending);
      expect(answer.status).toBe(200);
      expect(warn.mock.calls).toEqual([
        ["edge.cache_unreadable", unreadable],
        ["edge.cache_unwritten", unwritten],
      ]);
    } finally {
      warn.mockRestore();
    }
  });
});

describe("R4691000 nextDueOf", () => {
  it("R4691000 reads a finite time or null, and anything else as no answer", () => {
    expect(nextDueOf({ nextDueAt: 1_700_000_000_000 })).toBe(1_700_000_000_000);
    expect(nextDueOf({ nextDueAt: null })).toBeNull();
    const bodies: unknown[] = [
      null,
      "soon",
      5,
      {},
      [],
      { nextDueAt: "soon" },
      { nextDueAt: "5" },
      { nextDueAt: Number.NaN },
      { nextDueAt: Number.POSITIVE_INFINITY },
      JSON.parse('{"nextDueAt":1e999}'),
    ];
    for (const [at, body] of bodies.entries()) {
      expect(nextDueOf(body), `body ${at}: ${String(body)}`).toBeUndefined();
    }
  });
});

describe("#6022 the wakes kept", () => {
  const wakes = (count: number): Wake[] => Array.from({ length: count }, (_, at) => ({ kind: at % 2 === 0 ? "start" : "stop", at }));

  it("#6022 reads at most WAKES_KEPT of what is stored, the first ones, and passes over what is no wake", () => {
    expect(wakesOf(wakes(WAKES_KEPT + 3))).toEqual(wakes(WAKES_KEPT));
    const [start] = wakes(1);
    expect(wakesOf([undefined, null, 4, "start", { kind: "nap", at: 1 }, { kind: "stop", at: "3" }, { kind: "stop", at: Number.NaN }, start])).toEqual([start]);
  });

  it("#6022 puts the new wake first and drops the oldest past WAKES_KEPT", () => {
    const wake: Wake = { kind: "start", at: 1_000 };
    expect(withWake(wakes(WAKES_KEPT), wake)).toEqual([wake, ...wakes(WAKES_KEPT - 1)]);
    expect(withWake(undefined, wake)).toEqual([wake]);
  });
});
