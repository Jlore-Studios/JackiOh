// Apart from the Workers runtime so the page's tests read it too (wrangler.test.ts).

/** An exact path or a prefix; `null` method is any. */
export type Forwarded = { method: string | null; path: string } | { method: null; prefix: string };

/**
 * #6022: answered by the site Worker's `Admin` entrypoint from the `Server` object, never the server, so
 * the server cannot check the caller: the Worker checks Cloudflare Access's token before it forwards
 * (access.ts). The site's own copy of the path is apps/edge/src/routing.ts `AWAKE_PATH`.
 */
export const AWAKE_PATH = "/api/admin/awake";

/** What src/api.ts calls. */
export const FORWARDED: readonly Forwarded[] = [
  { method: "GET", path: "/api/auth/me" },
  // #6022: ahead of the prefix that covers it too, to say it is GET alone.
  { method: "GET", path: AWAKE_PATH },
  { method: null, prefix: "/api/admin/" },
  { method: null, prefix: "/api/dev/" },
  { method: "GET", path: "/api/quests" },
  { method: "GET", path: "/api/wallet" },
];

/** `pathname` is a parsed URL's, so dot segments are gone. */
export function forwards(method: string, pathname: string): boolean {
  return FORWARDED.some((route) =>
    "prefix" in route
      ? pathname.startsWith(route.prefix)
      : pathname === route.path && (route.method === null || route.method === method),
  );
}
