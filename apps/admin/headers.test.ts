// @vitest-environment node
// Each build's _headers: a CSP whose only outside host is its Supabase project; no framing, referrer or indexing.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { CONNECT_SRC_PLACEHOLDER, connectSources, filledHeaders } from "./headers.ts";

const ADMIN = dirname(fileURLToPath(import.meta.url));
const TEMPLATE = readFileSync(join(ADMIN, "public/_headers"), "utf8");

/** The value of `name` on the `/*` block's lines. */
function header(text: string, name: string): string | undefined {
  const line = text.split("\n").find((entry) => entry.trim().startsWith(`${name}:`));
  return line?.trim().slice(name.length + 1).trim();
}

function directives(csp: string): Map<string, string[]> {
  return new Map(
    csp.split(";").map((part) => {
      const [name = "", ...sources] = part.trim().split(/\s+/u);
      return [name, sources];
    }),
  );
}

const PRODUCTION = "https://fuzpvmjdejvbjcarypyi.supabase.co";
const STAGING = "https://exmjdaswedxhnzmpzqrq.supabase.co";

describe("connectSources", () => {
  it("names 'self' and the Supabase project's origin, and only 'self' without one", () => {
    expect(connectSources(`${PRODUCTION}/`)).toBe(`'self' ${PRODUCTION}`);
    expect(connectSources(undefined)).toBe("'self'");
    expect(connectSources("")).toBe("'self'");
  });
});

describe("filledHeaders", () => {
  it("refuses a template without the placeholder, and one with a placeholder it does not fill", () => {
    expect(() => filledHeaders("/*\n  X-Frame-Options: DENY\n", PRODUCTION)).toThrow(CONNECT_SRC_PLACEHOLDER);
    expect(() => filledHeaders(`connect-src ${CONNECT_SRC_PLACEHOLDER}; %OTHER%`, PRODUCTION)).toThrow("%OTHER%");
  });
});

describe.each([
  { build: "production", supabase: PRODUCTION },
  { build: "staging", supabase: STAGING },
])("public/_headers, the $build build's", ({ supabase }) => {
  const filled = filledHeaders(TEMPLATE, supabase);
  const csp = directives(header(filled, "Content-Security-Policy") ?? "");

  it("lets the page reach itself and its own Supabase project, and nothing else", () => {
    expect(csp.get("connect-src")).toEqual(["'self'", supabase]);
    expect(filled).not.toContain(CONNECT_SRC_PLACEHOLDER);
  });

  it("runs only its own scripts and styles, with no inline code, plugins or base rewrites", () => {
    expect(csp.get("default-src")).toEqual(["'self'"]);
    expect(csp.get("script-src")).toEqual(["'self'"]);
    expect(csp.get("style-src")).toEqual(["'self'"]);
    expect(csp.get("object-src")).toEqual(["'none'"]);
    expect(csp.get("base-uri")).toEqual(["'none'"]);
    expect(csp.get("form-action")).toEqual(["'self'"]);
    for (const sources of csp.values()) {
      expect(sources).not.toContain("'unsafe-inline'");
      expect(sources).not.toContain("'unsafe-eval'");
      expect(sources).not.toContain("*");
    }
  });

  it("is framed by no one and frames no one", () => {
    expect(csp.get("frame-ancestors")).toEqual(["'none'"]);
    expect(csp.get("frame-src")).toEqual(["'none'"]);
    expect(header(filled, "X-Frame-Options")).toBe("DENY");
  });

  it("sends no referrer and asks not to be indexed", () => {
    expect(header(filled, "Referrer-Policy")).toBe("no-referrer");
    expect(header(filled, "X-Robots-Tag")).toMatch(/^noindex\b/u);
    expect(header(filled, "X-Content-Type-Options")).toBe("nosniff");
  });

  it("#4297 forces HTTPS for a year, like the game site", () => {
    expect(header(filled, "Strict-Transport-Security")).toBe("max-age=31536000; includeSubDomains");
    const game = readFileSync(join(ADMIN, "../web/public/_headers"), "utf8");
    expect(header(filled, "Strict-Transport-Security")).toBe(header(game, "Strict-Transport-Security"));
  });

  it("#4297 holds the dashboard Worker's 404 headers to the game site's _headers file", () => {
    // The Worker's project has no Node types, so its literals are read as text here. They live in
    // worker/headers.ts (#6025), which worker/index.ts re-exports and answers with.
    const source = readFileSync(join(ADMIN, "worker/headers.ts"), "utf8");
    const game = readFileSync(join(ADMIN, "../web/public/_headers"), "utf8");
    for (const name of [
      "X-Content-Type-Options",
      "X-Frame-Options",
      "Referrer-Policy",
      "Strict-Transport-Security",
    ]) {
      const inWorker = new RegExp(`"${name}": "([^"]+)"`, "u").exec(source)?.[1];
      expect(inWorker, name).toBe(header(game, name));
    }
  });

  it("applies to every path the build serves", () => {
    const lines = filled.split("\n");
    const at = lines.findIndex((line) => line.trim().startsWith("Content-Security-Policy:"));
    expect(lines.slice(0, at).reverse().find((line) => line.trim() !== "" && !line.startsWith(" "))).toBe("/*");
  });
});

describe("#4297 the dashboard Worker's static headers against the site Worker's", () => {
  // The two Workers are separate deploy units and the Worker's project has no Node types, so both
  // tables are read as text: the `"Name": "value"` literals inside the `SECURITY_HEADERS` declaration.
  const EDGE_ONLY = ["Cross-Origin-Opener-Policy", "Cross-Origin-Resource-Policy"];
  const UPDATE_TOGETHER =
    "update the comment in apps/admin/worker/headers.ts, this test and the _headers files together";

  function table(file: string): Map<string, string> {
    const source = readFileSync(join(ADMIN, file), "utf8");
    const block = /SECURITY_HEADERS[^=]*=\s*Object\.freeze\(\{([^}]*)\}\)/u.exec(source)?.[1] ?? "";
    const entries = [...block.replace(/^[ \t]*\/\/.*$/gmu, "").matchAll(/"([^"]+)":\s*"([^"]+)"/gu)].map(
      (match): [string, string] => [match[1] ?? "", match[2] ?? ""],
    );
    expect(entries.length, `${file}: no SECURITY_HEADERS literals found`).toBeGreaterThan(0);
    return new Map(entries);
  }

  const dashboard = table("worker/headers.ts");
  const site = table("../edge/src/routing.ts");

  it("is the site Worker's table minus the edge-only pair", () => {
    const shared = [...site.keys()].filter((name) => !EDGE_ONLY.includes(name));
    expect([...dashboard.keys()].sort(), UPDATE_TOGETHER).toEqual(shared.sort());
  });

  it("leaves the edge-only pair to the site Worker", () => {
    for (const name of EDGE_ONLY) {
      expect(site.has(name), `${name} in the site Worker's table`).toBe(true);
      expect(dashboard.has(name), `${name} in the dashboard Worker's table: ${UPDATE_TOGETHER}`).toBe(false);
    }
  });

  it("gives every shared header the same value on both sides", () => {
    for (const [name, value] of dashboard) expect(value, `${name}: ${UPDATE_TOGETHER}`).toBe(site.get(name));
  });
});
