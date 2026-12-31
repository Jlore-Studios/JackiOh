// wrangler.jsonc and public/_headers in both environments: static assets, with only `/api/*`, `/ws/*`
// and the folders kept a year (#9590) sent to the Worker, every file under `_headers`' CSP.

import { existsSync, readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import JSON5 from "json5";
import { describe, expect, it } from "vitest";

import { GIS_SCRIPT_URL } from "../auth/googleIdentity.ts";
import { TURNSTILE_SCRIPT_URL } from "../auth/turnstile.ts";
import { ROBLOX_AVATAR_IMAGE_HOST } from "./auth.ts";
import { CONNECT_SRC_PLACEHOLDER, GOOGLE_IDENTITY_SOURCE, connectSources } from "../../static-pages.ts";

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = join(HERE, "../../../..");
const PUBLIC = join(HERE, "../../public");

type Assets = { directory?: string; not_found_handling?: string; run_worker_first?: unknown };
type Environment = { name?: string; workers_dev?: boolean; preview_urls?: boolean; assets?: Assets };
type Wrangler = Environment & { main?: string; env?: Record<string, Environment> };

const wrangler = JSON5.parse<Wrangler>(readFileSync(join(ROOT, "wrangler.jsonc"), "utf8"));

/** Production (top level) and staging, as wrangler deploys each. */
const ENVIRONMENTS: [string, Environment][] = [
  ["production", wrangler],
  ["staging", wrangler.env?.["staging"] ?? {}],
];

/** `WORKER_ROUTES`: the server's routes and #9590's folders kept a year, #3183's module among them. */
const WORKER_ROUTES = ["/api/*", "/ws/*", "/assets/*", "/fonts/*", "/audio/*"];

describe("wrangler.jsonc", () => {
  it("has exactly the two environments, production at the top level and staging", () => {
    expect(Object.keys(wrangler.env ?? {})).toEqual(["staging"]);
    expect(wrangler.name).toBe("jackioh");
    expect(wrangler.env?.["staging"]?.name).toBe("jackioh-staging");
  });

  it("serves the web build as static assets in both environments", () => {
    for (const [name, environment] of ENVIRONMENTS) {
      expect(environment.assets?.directory, name).toBe("./apps/web/dist");
    }
  });

  it("answers an unrouted path with the build's 404.html and a 404 in both environments", () => {
    for (const [name, environment] of ENVIRONMENTS) expect(environment.assets?.not_found_handling, name).toBe("404-page");
  });

  it("runs the Worker first for exactly /api/*, /ws/*, /assets/*, /fonts/* and /audio/* in both environments: every other path is a file, a rewrite or the 404 page", () => {
    expect(wrangler.main).toBe("./apps/edge/src/index.ts");
    for (const [name, environment] of ENVIRONMENTS) expect(environment.assets?.run_worker_first, name).toEqual(WORKER_ROUTES);
  });

  it("serves staging only at staging.jackioh.com, behind Access: no workers.dev or preview address around it", () => {
    const staging = wrangler.env?.["staging"];
    expect(staging?.workers_dev).toBe(false);
    expect(staging?.preview_urls).toBe(false);
  });
});

type ZoneRecord = {
  rulesets: { http_request_dynamic_redirect: { rules: { expression: string; action: string; action_parameters: unknown; enabled: boolean }[] } };
  dns_records: { records: { name: string; type: string; content?: string; proxied: boolean }[] };
  workers_custom_domains: { domains: { hostname: string }[] };
};

describe("infra/cloudflare.json", () => {
  it("#9233 answers www.jackioh.com with a 301 to the same path and query on jackioh.com, and no Worker serves it", () => {
    const zone = JSON.parse(readFileSync(join(ROOT, "infra/cloudflare.json"), "utf8")) as ZoneRecord;
    const www = "www.jackioh.com";
    expect(zone.rulesets.http_request_dynamic_redirect.rules).toEqual([
      expect.objectContaining({
        expression: `(http.host eq "${www}")`,
        action: "redirect",
        action_parameters: {
          from_value: {
            status_code: 301,
            target_url: { expression: 'concat("https://jackioh.com", http.request.uri.path)' },
            preserve_query_string: true,
          },
        },
        enabled: true,
      }),
    ]);
    // The rule runs only for a name whose record is proxied.
    const records = zone.dns_records.records.filter(({ name }) => name === www);
    expect(records).toEqual([expect.objectContaining({ type: "AAAA", content: "100::", proxied: true })]);
    // A Worker on the name would serve a second copy of the site.
    expect(zone.workers_custom_domains.domains.map(({ hostname }) => hostname)).not.toContain(www);
  });
});

type Header = { key: string; value: string };
type HeaderBlock = { path: string; headers: Header[] };

const lines = (text: string): string[] =>
  text
    .split("\n")
    // No `/\s+$/`: it rescans a whitespace run from every position (#4009); `trimEnd` cuts the same.
    .map((line) => line.trimEnd())
    .filter((line) => line.trim() !== "" && !line.trim().startsWith("#"));

function blocks(): HeaderBlock[] {
  const out: HeaderBlock[] = [];
  for (const line of lines(readFileSync(join(PUBLIC, "_headers"), "utf8"))) {
    if (!/^\s/u.test(line)) {
      out.push({ path: line.trim(), headers: [] });
      continue;
    }
    const at = line.indexOf(":");
    out.at(-1)?.headers.push({ key: line.slice(0, at).trim(), value: line.slice(at + 1).trim() });
  }
  return out;
}

const IMMUTABLE: Header[] = [{ key: "Cache-Control", value: "public, max-age=31536000, immutable" }];

/**
 * The CSP, exactly: `wasm-unsafe-eval` for WebAssembly (SURFACE.md §10.3); Google's button (R2983000)
 * needs its script, styles, frames and requests; Cloudflare's check (R10420002, R10423001) its script and frame; Roblox headshots (R3507000) one image host.
 */
const CSP =
  "default-src 'self'; script-src 'self' 'wasm-unsafe-eval' https://accounts.google.com/gsi/client https://challenges.cloudflare.com/turnstile/v0/; worker-src 'self'; " +
  "style-src 'self' 'unsafe-inline' https://accounts.google.com/gsi/; img-src 'self' data: blob: https://tr.rbxcdn.com; media-src 'self' blob:; " +
  "font-src 'self'; frame-src 'self' https://accounts.google.com/gsi/ https://challenges.cloudflare.com; connect-src %CONNECT_SRC%; object-src 'none'; " +
  "base-uri 'self'; form-action 'self'; frame-ancestors 'none'";

function csp(): string {
  return blocks()[0]?.headers.find((header) => header.key === "Content-Security-Policy")?.value ?? "";
}

/** One directive's sources. */
function directive(name: string): string[] {
  const part = csp()
    .split("; ")
    .find((line) => line.startsWith(`${name} `));
  return part?.split(" ").slice(1) ?? [];
}

const TURNSTILE_ORIGIN = "https://challenges.cloudflare.com";
const TURNSTILE_FOLDER = `${TURNSTILE_ORIGIN}/turnstile/v0/`;

describe("public/_headers", () => {
  it("has seven blocks: every path, the fonts, the bundle, the audio, the brand marks, the cursors and the build's version", () => {
    expect(blocks().map((block) => block.path)).toEqual([
      "/*",
      "/fonts/*",
      "/assets/*",
      "/audio/*",
      "/brand/*",
      "/cursors/*",
      "/version.json",
    ]);
  });

  it("sends the security headers on every path, with an enforced CSP", () => {
    const all = blocks().find((block) => block.path === "/*");
    const headers = new Map((all?.headers ?? []).map(({ key, value }) => [key.toLowerCase(), value]));
    expect([...headers.keys()]).toEqual([
      "content-security-policy",
      "x-frame-options",
      "x-content-type-options",
      "referrer-policy",
      "permissions-policy",
      "strict-transport-security",
      "cross-origin-opener-policy",
      "cross-origin-resource-policy",
    ]);
    expect(headers.get("x-frame-options")).toBe("DENY");
    expect(headers.get("x-content-type-options")).toBe("nosniff");
    expect(headers.get("referrer-policy")).toBe("strict-origin-when-cross-origin");
    expect(headers.get("permissions-policy")).toBe("camera=(), microphone=(), geolocation=()");
    // #3485: HSTS pairs with Always Use HTTPS (infra/cloudflare.json); no `preload`, never submitted.
    expect(headers.get("strict-transport-security")).toBe("max-age=31536000; includeSubDomains");
    expect(headers.get("content-security-policy")).toBe(CSP);
    // #2629: Google's sign-in popup needs its opener.
    expect(headers.get("cross-origin-opener-policy")).toBe("same-origin-allow-popups");
    expect(headers.get("cross-origin-resource-policy")).toBe("same-origin");
  });

  it("#2629 security.txt links the disclosure policy and is renewed before it expires", () => {
    const text = readFileSync(join(ROOT, "apps/web/public/.well-known/security.txt"), "utf8");
    const field = (name: string): string | undefined => new RegExp(`^${name}: (.+)$`, "mu").exec(text)?.[1];
    expect(field("Policy")).toBe("https://github.com/Jlore-Studios/JackiOh/security/policy");
    // The Policy URL serves SECURITY.md (V23, #133).
    expect(existsSync(join(ROOT, "SECURITY.md"))).toBe(true);
    // RFC 9116: at most a year ahead; fails a month early.
    const expires = Date.parse(field("Expires") ?? "");
    const day = 24 * 60 * 60 * 1000;
    expect(expires - Date.now()).toBeGreaterThan(30 * day);
    expect(expires - Date.now()).toBeLessThan(366 * day);
  });

  it("leaves the CSP's connect-src to the build, which names its own hosts in it", () => {
    expect(/connect-src ([^;]+)/u.exec(csp())?.[1]).toBe(CONNECT_SRC_PLACEHOLDER);
    // Own origin, Supabase, Google Identity Services (R2983000) and own sockets.
    expect(connectSources("https://jackioh.com", "https://exmjdaswedxhnzmpzqrq.supabase.co")).toBe(
      "'self' https://exmjdaswedxhnzmpzqrq.supabase.co https://accounts.google.com/gsi/ wss://jackioh.com",
    );
    expect(connectSources("https://staging.jackioh.com", "https://exmjdaswedxhnzmpzqrq.supabase.co/")).toBe(
      "'self' https://exmjdaswedxhnzmpzqrq.supabase.co https://accounts.google.com/gsi/ wss://staging.jackioh.com",
    );
    // A build without Supabase (`build:e2e`) never signs in, so its CSP names neither sign-in host.
    // R9324005: a build on Amplify reaches Supabase no more.
    expect(
      connectSources("https://staging.jackioh.com", "https://exmjdaswedxhnzmpzqrq.supabase.co", "https://app.backend.amplify.app/"),
    ).toBe("'self' https://app.backend.amplify.app https://accounts.google.com/gsi/ wss://staging.jackioh.com");
    expect(connectSources("https://staging.jackioh.com", undefined)).toBe("'self' wss://staging.jackioh.com");
    expect(connectSources("https://staging.jackioh.com", "")).toBe("'self' wss://staging.jackioh.com");
  });

  it("R2983000 widens the CSP by Google Identity Services' sources alone, and R3507000 by Roblox's one image host", () => {
    const sources = csp()
      .split(";")
      .flatMap((directive) => directive.trim().split(/\s+/u).slice(1))
      .filter((source) => source.startsWith("https:") && !source.startsWith(TURNSTILE_ORIGIN));
    expect(sources).toEqual([GIS_SCRIPT_URL, GOOGLE_IDENTITY_SOURCE, `https://${ROBLOX_AVATAR_IMAGE_HOST}`, GOOGLE_IDENTITY_SOURCE]);
    expect(directive("script-src")).toEqual(["'self'", "'wasm-unsafe-eval'", GIS_SCRIPT_URL, TURNSTILE_FOLDER]);
    expect(directive("style-src")).toEqual(["'self'", "'unsafe-inline'", GOOGLE_IDENTITY_SOURCE]);
    // R3507000: exactly the one host, never a wildcard or `https:` as a whole.
    expect(directive("img-src")).toEqual(["'self'", "data:", "blob:", "https://tr.rbxcdn.com"]);
    expect(directive("frame-src")).toEqual(["'self'", GOOGLE_IDENTITY_SOURCE, TURNSTILE_ORIGIN]);
    const connect = connectSources("https://jackioh.com", "https://fuzpvmjdejvbjcarypyi.supabase.co").split(" ");
    expect(connect.filter((source) => source.startsWith("https:"))).toEqual([
      "https://fuzpvmjdejvbjcarypyi.supabase.co",
      GOOGLE_IDENTITY_SOURCE,
    ]);
    expect(GIS_SCRIPT_URL).toBe("https://accounts.google.com/gsi/client");
    expect(GOOGLE_IDENTITY_SOURCE).toBe("https://accounts.google.com/gsi/");
  });

  it("R10420002 R10423001 widens the CSP by Turnstile's script and frame alone", () => {
    const named = csp()
      .split("; ")
      .flatMap((part) => part.split(" ").slice(1).map((source) => [part.split(" ")[0], source]))
      .filter(([, source]) => source?.includes("cloudflare"));
    expect(named).toEqual([
      ["script-src", TURNSTILE_FOLDER],
      ["frame-src", TURNSTILE_ORIGIN],
    ]);
    // The script asked for is inside the folder the policy names.
    expect(TURNSTILE_SCRIPT_URL.startsWith(TURNSTILE_FOLDER)).toBe(true);
  });

  it("#5132 lets in no Cloudflare Web Analytics beacon: the privacy page promises no third-party trackers", () => {
    // Cloudflare's beacon injection is turned off (docs/deploy-cloudflare.md 3), never allowed here.
    expect(readFileSync(join(HERE, "../routes/privacy.tsx"), "utf8")).toContain("third-party trackers");
    const policy = `${csp()} ${connectSources("https://jackioh.com", "https://fuzpvmjdejvbjcarypyi.supabase.co")}`;
    expect(policy).not.toMatch(/cloudflareinsights/u);
  });

  it("sends no X-Robots-Tag: staging is behind Access, so no crawler reaches it, and production is meant to be found", () => {
    const keys = blocks().flatMap((block) => block.headers.map((header) => header.key.toLowerCase()));
    expect(keys).not.toContain("x-robots-tag");
  });

  it("lets a browser keep the web fonts a year (#262): their names carry their versions", () => {
    expect(blocks().find((block) => block.path === "/fonts/*")?.headers).toEqual(IMMUTABLE);
    const files = readdirSync(join(PUBLIC, "fonts")).filter((file) => file.endsWith(".woff2"));
    expect(files.length).toBeGreaterThan(0);
    for (const file of files) expect(file, "a versioned name").toMatch(/-\d+\.\d+\.\d+-/u);
  });

  it("lets a browser keep the bundle and the engine's module a year (#778): Vite names every file in /assets/ by its hash", () => {
    expect(blocks().find((block) => block.path === "/assets/*")?.headers).toEqual(IMMUTABLE);
    // Only Vite writes /assets/: nothing in public/ is served there under a name without a hash.
    expect(readdirSync(PUBLIC)).not.toContain("assets");
  });

  it("lets a browser keep voice lines and music a year (#4393): every audio fetch carries its manifest's hash (?v=)", () => {
    expect(blocks().find((block) => block.path === "/audio/*")?.headers).toEqual(IMMUTABLE);
  });

  it("#6059 lets a browser keep the brand marks and the cursors a day, and draw its copy for a week while it fetches the new one", () => {
    // A day, not a year: these names carry no hash, so a changed file must reach a returning visitor.
    const kept: Header[] = [{ key: "Cache-Control", value: "public, max-age=86400, stale-while-revalidate=604800" }];
    for (const folder of ["brand", "cursors"]) {
      expect(blocks().find((block) => block.path === `/${folder}/*`)?.headers, folder).toEqual(kept);
      // Only pictures live there: nothing that must be fresh on every load (`sw.js`, the manifest and
      // `version.json` are at the root, under no rule but `/*` and the last block).
      const files = readdirSync(join(PUBLIC, folder));
      expect(files.length, folder).toBeGreaterThan(0);
      for (const file of files) expect(file, folder).toMatch(/\.svg$/u);
    }
  });

  it("#6059 leaves the service worker, the manifest and the favicon to Cloudflare's default: each is asked for again every time", () => {
    const ruled = blocks()
      .map((block) => block.path)
      .filter((path) => path !== "/*");
    for (const file of ["sw.js", "manifest.webmanifest", "favicon.svg", "robots.txt"]) {
      expect(readdirSync(PUBLIC), file).toContain(file);
      for (const path of ruled) expect(`/${file}`.startsWith(path.replace(/\*$/u, "")), `${path} holds /${file}`).toBe(false);
    }
  });

  it("R4605000 sends /version.json with no-cache so a stale tab sees the next build", () => {
    expect(blocks().find((block) => block.path === "/version.json")?.headers).toEqual([
      { key: "Cache-Control", value: "no-cache" },
    ]);
  });
});

describe("index.html", () => {
  it("asks for the manifest with credentials: without the Access cookie, staging's Access answers it with its login page", () => {
    const html = readFileSync(join(HERE, "../../index.html"), "utf8");
    const manifests = html.match(/<link\b[^>]*\brel="manifest"[^>]*>/gu) ?? [];
    expect(manifests).toHaveLength(1);
    expect(manifests[0]).toContain('crossorigin="use-credentials"');
  });
});
