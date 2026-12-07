// The dev dashboard's Worker (#3074, apps/admin/README.md). Only `/api/*` reaches it: the dashboard's
// routes (routes.ts) go to the site's Worker via the `SITE` binding, and every other path is a 404, so
// admin.jackioh.com reaches nothing else of the server. Cloudflare Access guards the hostname, and the
// server checks the token, `DEV_PROFILE_IDS` and (when strict) aal2 on every route.

import { forwards } from "./routes.ts";

export { forwards } from "./routes.ts";

export interface Env {
  /** wrangler.jsonc `services`. */
  SITE: Fetcher;
}

/**
 * #4297: equal to apps/edge/src/routing.ts `SECURITY_HEADERS` (the test pins both to `_headers`); not
 * imported, since they are separate deploy units.
 */
export const SECURITY_HEADERS: Readonly<Record<string, string>> = Object.freeze({
  "X-Content-Type-Options": "nosniff",
  "X-Frame-Options": "DENY",
  "Referrer-Policy": "strict-origin-when-cross-origin",
  "Strict-Transport-Security": "max-age=31536000; includeSubDomains",
});

/** crates/server/src/api/http.rs's error shape. */
export function notFound(): Response {
  return Response.json(
    { error: { code: "not_found", message: "The dev dashboard has no such route." } },
    { status: 404, headers: { ...SECURITY_HEADERS } },
  );
}

export default {
  async fetch(request, env): Promise<Response> {
    const { pathname } = new URL(request.url);
    if (!forwards(request.method, pathname)) return notFound();
    return env.SITE.fetch(request);
  },
} satisfies ExportedHandler<Env>;
