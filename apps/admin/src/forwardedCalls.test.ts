// @vitest-environment node
// The dashboard reaches the server through its own Worker, which forwards only what routes.ts lists and
// answers 404 to the rest. This reads every `/api/...` call src/api.ts makes and holds it to that list, so a
// new dashboard call with no entry fails here, naming the entry to add, not as a "no such route" on the host.

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { AWAKE_PATH, PIPELINE_PATH, TRAFFIC_PATH, forwards } from "../worker/routes.ts";

const API_SOURCE = readFileSync(fileURLToPath(new URL("./api.ts", import.meta.url)), "utf8");

/**
 * Every `/api/...` string or template literal in `source`, as `"METHOD path"`: the method is the quoted one
 * right after the literal (`call(path, "POST", body)`, the next line included), else GET; the query is cut and
 * a `${...}` hole stands as the segment `x`.
 */
function scanCalls(source: string): string[] {
  const literal = /(["`])(\/api\/[a-z](?:(?!\1)[^\n])*)\1(?:\s*,\s*"(GET|POST|PUT|DELETE)")?/g;
  const calls = new Set<string>();
  for (const [, , raw, method] of source.matchAll(literal)) {
    const path = (raw ?? "").split("?")[0]?.replace(/\$\{[^}]*\}/g, "x") ?? "";
    calls.add(`${method ?? "GET"} ${path}`);
  }
  return [...calls];
}

/** Every scanned call outside `refused` that `forwards` turns away, as the sentence naming the entry to add. */
function unforwarded(calls: readonly string[], refused: readonly string[]): string[] {
  return calls.flatMap((call) => {
    const [method = "", path = ""] = call.split(" ");
    if (refused.includes(path) || forwards(method, path)) return [];
    return [
      `${call} is not forwarded: add { method: "${method}", path: "${path}" } to FORWARDED in apps/admin/worker/routes.ts`,
    ];
  });
}

describe("every call the dashboard makes has a forward entry", () => {
  const calls = scanCalls(API_SOURCE);

  it("every call api.ts makes is forwarded or intentionally refused", () => {
    expect(unforwarded(calls, [PIPELINE_PATH, AWAKE_PATH, TRAFFIC_PATH])).toEqual([]);
  });

  it("the scan found the calls api.ts makes", () => {
    for (const call of [
      "GET /api/wallet",
      "GET /api/quests",
      "GET /api/admin/traffic",
      "PUT /api/admin/rating",
      "POST /api/dev/clear/x",
      "DELETE /api/admin/news/x",
      "GET /api/admin/audit",
    ]) {
      expect(calls, call).toContain(call);
    }
  });

  it("the pipeline path is called by api.ts and refused under every method", () => {
    expect(calls).toContain(`GET ${PIPELINE_PATH}`);
    for (const method of ["GET", "POST", "PUT", "DELETE"]) {
      expect(forwards(method, PIPELINE_PATH), method).toBe(false);
    }
  });

  it("the awake and traffic paths are called by api.ts and refused under every method (#7616)", () => {
    for (const path of [AWAKE_PATH, TRAFFIC_PATH]) {
      expect(calls).toContain(`GET ${path}`);
      for (const method of ["GET", "POST", "PUT", "DELETE"]) {
        expect(forwards(method, path), `${method} ${path}`).toBe(false);
      }
    }
  });

  it("the call scanner pairs methods and strips queries and template holes", () => {
    const source = [
      'a: () => call<A>("/api/wallet"),',
      "b: (id: string) => call<B>(`/api/admin/news/${encodeURIComponent(id)}`, \"DELETE\"),",
      "c: (d: number) => call<C>(`/api/admin/traffic?days=${String(d)}`),",
      "d: (q: string) => call<D>(q === \"\" ? \"/api/admin/audit\" : `/api/admin/audit?${q}`),",
      "e: (id: string) =>",
      "  call<E>(",
      "    `/api/dev/quests/${id}/complete`,",
      '    "POST",',
      "    {},",
      "  ),",
      'const notACall = "/not/api/x";',
    ].join("\n");
    expect(scanCalls(source).sort()).toEqual([
      "DELETE /api/admin/news/x",
      "GET /api/admin/audit",
      "GET /api/admin/traffic",
      "GET /api/wallet",
      "POST /api/dev/quests/x/complete",
    ]);
  });

  it("an uncovered call is reported with the entry to add", () => {
    expect(unforwarded(["GET /api/collection"], [])).toEqual([
      'GET /api/collection is not forwarded: add { method: "GET", path: "/api/collection" } to FORWARDED in apps/admin/worker/routes.ts',
    ]);
    expect(unforwarded(["POST /api/wallet"], [])).toHaveLength(1);
    expect(unforwarded(["POST /api/admin/x", "PUT /api/dev/y/z", "GET /api/quests"], [])).toEqual([]);
    expect(unforwarded([`GET ${PIPELINE_PATH}`], [])).toHaveLength(1);
  });
});
