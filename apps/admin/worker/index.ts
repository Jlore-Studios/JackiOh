// The dev dashboard's Worker (#3074, apps/admin/README.md). Only `/api/*` reaches it: the dashboard's
// routes (routes.ts) go to the site's Worker via the `SITE` binding, and every other path is a 404, so
// admin.jackioh.com reaches nothing else of the server. Cloudflare Access guards the hostname, and the
// server checks the token, `DEV_PROFILE_IDS` and (when strict) aal2 on every route. #6022: `AWAKE_PATH` never
// reaches the server, so this Worker checks Access's token itself before it forwards that one (access.ts).

import { ACCESS_TOKEN_HEADER, accessVerified, fetchAccessCerts } from "./access.ts";
import { AWAKE_PATH, forwards } from "./routes.ts";

export { forwards } from "./routes.ts";

export interface Env {
  /** wrangler.jsonc `services`. */
  SITE: Fetcher;
  /** #6022: the Access application's AUD tag, a `wrangler secret` per environment (README.md, Left to a person). */
  ACCESS_AUD?: string;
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

/** #6022: a request Access did not vouch for, or one this Worker cannot check (no `ACCESS_AUD`). */
export function refused(configured: boolean): Response {
  const message = configured
    ? "Cloudflare Access did not vouch for this request. Reload the page to sign in to Access again."
    : "This Worker has no ACCESS_AUD set, so it cannot check Cloudflare Access's token.";
  return Response.json({ error: { code: "forbidden", message } }, { status: 403, headers: { ...SECURITY_HEADERS } });
}

export default {
  async fetch(request, env): Promise<Response> {
    const { pathname } = new URL(request.url);
    if (!forwards(request.method, pathname)) return notFound();
    if (pathname === AWAKE_PATH) {
      const token = request.headers.get(ACCESS_TOKEN_HEADER);
      if (!(await accessVerified(token, env.ACCESS_AUD, Date.now(), fetchAccessCerts))) {
        return refused(env.ACCESS_AUD !== undefined && env.ACCESS_AUD !== "");
      }
    }
    return env.SITE.fetch(request);
  },
} satisfies ExportedHandler<Env>;
