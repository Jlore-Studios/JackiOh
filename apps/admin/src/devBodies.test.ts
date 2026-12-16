// @vitest-environment node
// src/api.ts promises the dev tools send apps/web/src/net/api.ts's requests exactly (SPEC §14.10, R1300000).
// forwardedCalls.test.ts holds the paths to the Worker's list; this holds each `/api/dev/*` call's method,
// path and body to the web client's, so a body edited on one side fails here, naming the call, and not as the
// host answering 400 to the dashboard. Both files are read as text: the web's imports browser and WASM modules.

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

const ADMIN_SOURCE = readFileSync(fileURLToPath(new URL("./api.ts", import.meta.url)), "utf8");
const WEB_SOURCE = readFileSync(fileURLToPath(new URL("../../web/src/net/api.ts", import.meta.url)), "utf8");

/** One `/api/dev/*` call: its method, its path (query cut, a `${...}` hole as `x`) and its body text. */
interface DevCall {
  method: string;
  path: string;
  /** The body expression with whitespace collapsed; `""` when the call sends none (a `{}` body is `{}`). */
  body: string;
}

/** The web calls the dashboard does not make, each with why: any other web call with no twin fails. */
const WEB_ONLY: readonly { call: string; why: string }[] = [
  { call: "POST /api/dev/stats-refresh", why: "R5274000: the `/stats` page's Fetch live, not a dashboard tool" },
];

const OPENERS = "([{";
const CLOSERS = ")]}";

/**
 * The expression starting at `from`, up to the first `,` or closing bracket outside any bracket or string,
 * and the index it stopped at.
 */
function readExpr(source: string, from: number): { text: string; end: number } {
  let depth = 0;
  let quote = "";
  let i = from;
  for (; i < source.length; i += 1) {
    const ch = source.charAt(i);
    if (quote !== "") {
      if (ch === "\\") i += 1;
      else if (ch === quote) quote = "";
    } else if (ch === '"' || ch === "'" || ch === "`") {
      quote = ch;
    } else if (OPENERS.includes(ch)) {
      depth += 1;
    } else if (CLOSERS.includes(ch)) {
      if (depth === 0) break;
      depth -= 1;
    } else if (ch === "," && depth === 0) {
      break;
    }
  }
  return { text: source.slice(from, i), end: i };
}

/** Whitespace collapsed and a trailing comma dropped, so a reformatted body still compares equal. */
function tidy(text: string): string {
  return text
    .split(/\s+/)
    .join(" ")
    .replace(/, ([}\])])/g, " $1")
    .trim();
}

function unquote(text: string): string {
  return text.trim().replace(/^["'`]|["'`]$/g, "");
}

function skipSpace(source: string, from: number): number {
  let i = from;
  while (/\s/.test(source.charAt(i))) i += 1;
  return i;
}

/** The path as `forwardedCalls.test.ts` normalises it: the query cut, each `${...}` hole the segment `x`. */
function normalisePath(raw: string): string {
  return raw.split("?")[0]?.replace(/\$\{[^}]*\}/g, "x") ?? "";
}

/** Every `/api/dev/` literal in `source`, with the text after its closing quote. */
function* literals(source: string): Generator<{ path: string; after: number }> {
  const literal = /(["`])(\/api\/dev\/(?:(?!\1)[^\n])*)\1/g;
  for (const match of source.matchAll(literal)) {
    yield { path: normalisePath(match[2] ?? ""), after: match.index + match[0].length };
  }
}

/** The dashboard's form: `call<T>(path, "METHOD", BODY)`; no method is a GET, and no third argument no body. */
function scanAdminCalls(source: string): DevCall[] {
  const calls: DevCall[] = [];
  for (const { path, after } of literals(source)) {
    let i = skipSpace(source, after);
    let method = "GET";
    let body = "";
    if (source.charAt(i) === ",") {
      const second = readExpr(source, skipSpace(source, i + 1));
      method = unquote(second.text);
      i = second.end;
      if (source.charAt(i) === ",") {
        body = tidy(readExpr(source, skipSpace(source, i + 1)).text);
      }
    }
    calls.push({ method, path, body });
  }
  return calls;
}

/**
 * The web client's form: `apiRequest<T>(path, { method: "METHOD", token, body: BODY })`. `token` is the
 * session, not a body; no `method` key is a GET.
 */
function scanWebCalls(source: string): DevCall[] {
  const calls: DevCall[] = [];
  for (const { path, after } of literals(source)) {
    let method = "GET";
    let body = "";
    const i = skipSpace(source, after);
    if (source.charAt(i) === "," && source.charAt(skipSpace(source, i + 1)) === "{") {
      const open = skipSpace(source, i + 1);
      const inner = readObjectBody(source, open + 1);
      for (const entry of inner) {
        const key = /^(\w+)\s*(?::([\s\S]*))?$/.exec(entry.trim());
        if (key?.[1] === "method") method = unquote(key[2] ?? "");
        else if (key?.[1] === "body") body = tidy(key[2] ?? "");
      }
    }
    calls.push({ method, path, body });
  }
  return calls;
}

/** The comma-separated entries of the object whose `{` is just before `from`. */
function readObjectBody(source: string, from: number): string[] {
  const entries: string[] = [];
  let i = from;
  for (;;) {
    const entry = readExpr(source, i);
    if (entry.text.trim() !== "") entries.push(entry.text);
    if (source.charAt(entry.end) !== ",") return entries;
    i = entry.end + 1;
  }
}

function describeCall(call: DevCall): string {
  return `${call.method} ${call.path} with ${call.body === "" ? "no body" : `body ${call.body}`}`;
}

/** Every dashboard call the web client does not make the same way, as the sentence naming it. */
function adminDrift(admin: readonly DevCall[], web: readonly DevCall[]): string[] {
  return admin.flatMap((call) => {
    const samePath = web.filter((other) => other.path === call.path);
    const sameCall = samePath.filter((other) => other.method === call.method);
    if (sameCall.some((other) => other.body === call.body)) return [];
    const webSide = (list: readonly DevCall[]): string => list.map(describeCall).join(" | ");
    if (samePath.length === 0) {
      return [`the dashboard calls ${describeCall(call)}, which the web client does not call`];
    }
    if (sameCall.length === 0) {
      return [`the dashboard calls ${describeCall(call)}, but the web client calls ${webSide(samePath)}`];
    }
    return [`the dashboard calls ${describeCall(call)}, but the web client calls ${webSide(sameCall)}`];
  });
}

/** Every web call neither the dashboard mirrors nor `WEB_ONLY` lists, as the sentence naming it. */
function webUnmirrored(
  web: readonly DevCall[],
  admin: readonly DevCall[],
  webOnly: readonly { call: string; why: string }[],
): string[] {
  return web.flatMap((call) => {
    const key = `${call.method} ${call.path}`;
    if (admin.some((other) => other.method === call.method && other.path === call.path)) return [];
    if (webOnly.some((entry) => entry.call === key)) return [];
    return [
      `the web client calls ${describeCall(call)}, which the dashboard does not: mirror it in apps/admin/src/api.ts or add "${key}" to WEB_ONLY in apps/admin/src/devBodies.test.ts`,
    ];
  });
}

/** Every `WEB_ONLY` entry the web client no longer has, or the dashboard now mirrors. */
function staleWebOnly(
  web: readonly DevCall[],
  admin: readonly DevCall[],
  webOnly: readonly { call: string; why: string }[],
): string[] {
  const keyOf = (call: DevCall): string => `${call.method} ${call.path}`;
  return webOnly.flatMap(({ call }) => {
    if (!web.some((other) => keyOf(other) === call)) return [`WEB_ONLY lists "${call}", which the web client no longer calls`];
    if (admin.some((other) => keyOf(other) === call)) return [`WEB_ONLY lists "${call}", which the dashboard now makes too: drop the entry`];
    return [];
  });
}

describe("the dashboard's dev calls send the web client's bodies (SPEC §14.10, R1300000)", () => {
  const admin = scanAdminCalls(ADMIN_SOURCE);
  const web = scanWebCalls(WEB_SOURCE);

  it("every dashboard /api/dev call matches the web client's method, path and body", () => {
    expect(adminDrift(admin, web)).toEqual([]);
  });

  it("every web /api/dev call is mirrored by the dashboard or listed as web-only", () => {
    expect(webUnmirrored(web, admin, WEB_ONLY)).toEqual([]);
    expect(staleWebOnly(web, admin, WEB_ONLY)).toEqual([]);
  });

  it("the scan found the eight dashboard and nine web dev calls", () => {
    const eight = [
      "POST /api/dev/xp { setId, xp }",
      "POST /api/dev/jlore { jlore }",
      "POST /api/dev/fill {}",
      "POST /api/dev/cosmetics {}",
      "POST /api/dev/clear/x {}",
      "POST /api/dev/bar/x {}",
      "POST /api/dev/quests {}",
      "POST /api/dev/quests/x/complete {}",
    ];
    const show = (calls: readonly DevCall[]): string[] =>
      calls.map((call) => `${call.method} ${call.path} ${call.body}`);
    expect(show(admin)).toEqual(eight);
    expect(show(web)).toEqual([...eight, "POST /api/dev/stats-refresh {}"]);
  });

  describe("the scanners and the drift reports", () => {
    const adminSource = [
      'wallet: () => call<W>("/api/wallet"),',
      'giveXp: (setId: S, xp: number) => call<X>("/api/dev/xp", "POST", { setId, xp }),',
      'fill: () => call<F>("/api/dev/fill", "POST", {}),',
      "clear: (part: P) => call<C>(`/api/dev/clear/${part}?q=1`, \"POST\", {}),",
      "peek: () => call<P>(\"/api/dev/peek\"),",
      "done: (id: string) =>",
      "  call<D>(",
      "    `/api/dev/quests/${encodeURIComponent(id)}/complete`,",
      '    "POST",',
      "    {},",
      "  ),",
    ].join("\n");
    const webSource = [
      'export function a() { return apiRequest<X>("/api/dev/xp", { method: "POST", token, body: { setId, xp } }); }',
      'export function b() { return apiRequest<F>("/api/dev/fill", { method: "POST", token, body: {} }); }',
      "export function c() { return apiRequest<C>(`/api/dev/clear/${part}`, { method: \"POST\", token, body: {} }); }",
      'export function d() { return apiRequest<P>("/api/dev/peek", { token }); }',
      "export function e() {",
      "  return apiRequest<D>(`/api/dev/quests/${encodeURIComponent(id)}/complete`, {",
      '    method: "POST",',
      "    token,",
      "    body: {},",
      "  });",
      "}",
      "/** `POST /api/dev/not-a-call` in a comment. */",
    ].join("\n");

    it("the scanners read methods, paths and bodies in both forms, multi-line included", () => {
      const admin = scanAdminCalls(adminSource);
      expect(admin).toEqual([
        { method: "POST", path: "/api/dev/xp", body: "{ setId, xp }" },
        { method: "POST", path: "/api/dev/fill", body: "{}" },
        { method: "POST", path: "/api/dev/clear/x", body: "{}" },
        { method: "GET", path: "/api/dev/peek", body: "" },
        { method: "POST", path: "/api/dev/quests/x/complete", body: "{}" },
      ]);
      expect(scanWebCalls(webSource)).toEqual(admin);
    });

    it("matching sources report no drift", () => {
      expect(adminDrift(scanAdminCalls(adminSource), scanWebCalls(webSource))).toEqual([]);
    });

    it("a drifted method, path or body is reported naming the call", () => {
      const web = scanWebCalls(webSource);
      const drifted = (from: string, to: string): string[] =>
        adminDrift(scanAdminCalls(adminSource.replace(from, to)), web);
      expect(drifted('"/api/dev/fill", "POST"', '"/api/dev/fill", "PUT"')).toEqual([
        "the dashboard calls PUT /api/dev/fill with body {}, but the web client calls POST /api/dev/fill with body {}",
      ]);
      expect(drifted('"/api/dev/fill"', '"/api/dev/fills"')).toEqual([
        "the dashboard calls POST /api/dev/fills with body {}, which the web client does not call",
      ]);
      expect(drifted("{ setId, xp }", "{ setId, amount: xp }")).toEqual([
        "the dashboard calls POST /api/dev/xp with body { setId, amount: xp }, but the web client calls POST /api/dev/xp with body { setId, xp }",
      ]);
      expect(drifted('"/api/dev/fill", "POST", {}', '"/api/dev/fill", "POST"')).toEqual([
        "the dashboard calls POST /api/dev/fill with no body, but the web client calls POST /api/dev/fill with body {}",
      ]);
      expect(drifted('"/api/dev/peek"', '"/api/dev/peek", "POST", {}')).toHaveLength(1);
    });

    it("a body edited on the web side is reported too", () => {
      const web = scanWebCalls(webSource.replace("body: { setId, xp }", "body: { setId, xp, extra: 1 }"));
      expect(adminDrift(scanAdminCalls(adminSource), web)).toEqual([
        "the dashboard calls POST /api/dev/xp with body { setId, xp }, but the web client calls POST /api/dev/xp with body { setId, xp, extra: 1 }",
      ]);
    });

    it("a call with no twin is reported on either side", () => {
      const admin = scanAdminCalls(adminSource);
      const web = scanWebCalls(webSource);
      const extraWeb = [...web, { method: "POST", path: "/api/dev/new", body: "{}" }];
      expect(webUnmirrored(extraWeb, admin, [])).toEqual([
        'the web client calls POST /api/dev/new with body {}, which the dashboard does not: mirror it in apps/admin/src/api.ts or add "POST /api/dev/new" to WEB_ONLY in apps/admin/src/devBodies.test.ts',
      ]);
      expect(webUnmirrored(extraWeb, admin, [{ call: "POST /api/dev/new", why: "test" }])).toEqual([]);
      expect(staleWebOnly(web, admin, [{ call: "POST /api/dev/new", why: "test" }])).toEqual([
        'WEB_ONLY lists "POST /api/dev/new", which the web client no longer calls',
      ]);
      expect(staleWebOnly(web, admin, [{ call: "POST /api/dev/fill", why: "test" }])).toEqual([
        'WEB_ONLY lists "POST /api/dev/fill", which the dashboard now makes too: drop the entry',
      ]);
      expect(adminDrift([...admin, { method: "POST", path: "/api/dev/gone", body: "{}" }], web)).toEqual([
        "the dashboard calls POST /api/dev/gone with body {}, which the web client does not call",
      ]);
    });
  });
});
