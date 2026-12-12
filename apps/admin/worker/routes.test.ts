// @vitest-environment node
// The dashboard forwards three exact server routes (routes.ts); the site Worker only hands a
// request to the server when isRoutedRequest finds it in SERVER_ROUTE_TABLE (R6003000), so an
// exact entry that drifts from the table becomes the site Worker's 404. This holds the exact
// entries that reach the server to that table.

import { describe, expect, it } from "vitest";

import { isRoutedRequest, matchesRoute } from "../../edge/src/routing.ts";
import { SERVER_ROUTE_TABLE } from "../../edge/src/serverRoutes.ts";
import { AWAKE_PATH, FORWARDED, PIPELINE_PATH, TRAFFIC_PATH, type Forwarded } from "./routes.ts";

/** Every exact entry outside `workerAnswered` that the site Worker's gate refuses, as `"METHOD path"`. */
function unrouted(forwarded: readonly Forwarded[], workerAnswered: readonly string[]): string[] {
  const methods = [...new Set(SERVER_ROUTE_TABLE.map(([method]) => method))];
  return forwarded.flatMap((route) => {
    if ("prefix" in route) return [];
    if (workerAnswered.includes(route.path)) return [];
    const routed =
      route.method === null
        ? methods.some((method) => isRoutedRequest(method, route.path, false))
        : isRoutedRequest(route.method, route.path, false);
    return routed ? [] : [`${route.method ?? "*"} ${route.path}`];
  });
}

describe("the dashboard's exact forwarded routes reach the server", () => {
  it("every exact entry the server answers is on its route table", () => {
    expect(unrouted(FORWARDED, [AWAKE_PATH, TRAFFIC_PATH])).toEqual([]);
  });

  it("the Worker-answered paths are on no server route under any method", () => {
    for (const path of [AWAKE_PATH, PIPELINE_PATH, TRAFFIC_PATH]) {
      expect(
        SERVER_ROUTE_TABLE.some(([, pattern]) => matchesRoute(pattern, path)),
        `${path} is answered by a Worker, not the server`,
      ).toBe(false);
    }
  });

  it("unrouted reports a made-up path and a wrong method, and skips prefixes", () => {
    expect(unrouted([{ method: "GET", path: "/api/walet" }], [])).toEqual(["GET /api/walet"]);
    expect(unrouted([{ method: "POST", path: "/api/wallet" }], [])).toEqual(["POST /api/wallet"]);
    expect(unrouted([{ method: null, path: "/api/wallet" }], [])).toEqual([]);
    expect(unrouted([{ method: null, prefix: "/api/admin/" }], [])).toEqual([]);
  });
});
