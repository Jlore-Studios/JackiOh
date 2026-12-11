// Apart from the Workers runtime so the page's tests read it too (wrangler.test.ts).

/** An exact path or a prefix; `null` method is any. */
export type Forwarded = { method: string | null; path: string } | { method: null; prefix: string };

/** #6022: the server never sees it, so access.ts checks the caller (apps/edge's `AWAKE_PATH`). */
export const AWAKE_PATH = "/api/admin/awake";

/** #6028: the Worker answers it itself, from GitHub and the data branch, and never forwards it (`forwards` says no, though `/api/admin/` is a prefix). */
export const PIPELINE_PATH = "/api/admin/pipeline";
/** #6025: the traffic report, answered by this Worker itself so it wakes no container. */
export const TRAFFIC_PATH = "/api/admin/traffic";

/** What src/api.ts calls. */
export const FORWARDED: readonly Forwarded[] = [
  { method: "GET", path: "/api/auth/me" },
  // #6022: GET alone, ahead of its prefix.
  { method: "GET", path: AWAKE_PATH },
  // #6025: GET alone, ahead of its prefix, for the same reason.
  { method: "GET", path: TRAFFIC_PATH },
  { method: null, prefix: "/api/admin/" },
  { method: null, prefix: "/api/dev/" },
  { method: "GET", path: "/api/quests" },
  { method: "GET", path: "/api/wallet" },
];

/** `pathname` is a parsed URL's, so dot segments are gone. */
export function forwards(method: string, pathname: string): boolean {
  if (pathname === PIPELINE_PATH) return false;
  return FORWARDED.some((route) =>
    "prefix" in route
      ? pathname.startsWith(route.prefix)
      : pathname === route.path && (route.method === null || route.method === method),
  );
}
