// The dev dashboard's Worker (#3074, apps/admin/README.md). Only `/api/*` reaches it: the dashboard's
// routes (routes.ts) go to the site's Worker via the `SITE` binding, and every other path is a 404, so
// admin.jackioh.com reaches nothing else of the server. Cloudflare Access guards the hostname, and the
// server checks the token, `DEV_PROFILE_IDS` and (when strict) aal2 on every route. #6022: this Worker checks
// Access's token for `AWAKE_PATH`, which never reaches the server (access.ts).

import { ACCESS_TOKEN_HEADER, accessVerified, fetchAccessCerts } from "./access.ts";
import { SECURITY_HEADERS } from "./headers.ts";
import { AWAKE_PATH, forwards, TRAFFIC_PATH } from "./routes.ts";
import { trafficResponse } from "./traffic.ts";

export { forwards } from "./routes.ts";
export { SECURITY_HEADERS } from "./headers.ts";

export interface Env {
  /** wrangler.jsonc `services`. */
  SITE: Fetcher;
  /** #6022: the Access application's AUD tag (a secret). */
  ACCESS_AUD?: string;
  /** #6025: Cloudflare's API token (Account Analytics: Read, Zone Analytics: Read), a secret. */
  CF_ANALYTICS_TOKEN?: string;
}

/** crates/server/src/api/http.rs's error shape. */
export function notFound(): Response {
  return Response.json(
    { error: { code: "not_found", message: "The dev dashboard has no such route." } },
    { status: 404, headers: { ...SECURITY_HEADERS } },
  );
}

/** #6022: no valid Access token, or no `ACCESS_AUD`. */
export function refused(configured: boolean): Response {
  const message = configured
    ? "Cloudflare Access did not vouch for this request. Reload the page to sign in to Access again."
    : "This Worker has no ACCESS_AUD set, so it cannot check Cloudflare Access's token.";
  return Response.json({ error: { code: "forbidden", message } }, { status: 403, headers: { ...SECURITY_HEADERS } });
}

/** #6022 and #6025: these routes never reach the server, so this Worker checks Access's token itself. */
async function accessRefused(request: Request, env: Env): Promise<Response | null> {
  const token = request.headers.get(ACCESS_TOKEN_HEADER);
  if (await accessVerified(token, env.ACCESS_AUD, Date.now(), fetchAccessCerts)) return null;
  return refused(env.ACCESS_AUD !== undefined && env.ACCESS_AUD !== "");
}

export default {
  async fetch(request, env): Promise<Response> {
    const { pathname } = new URL(request.url);
    if (!forwards(request.method, pathname)) return notFound();
    if (pathname === AWAKE_PATH) {
      return (await accessRefused(request, env)) ?? env.SITE.fetch(request);
    }
    // #6025: answered here, from Cloudflare's analytics; never forwarded, so it wakes no container.
    if (pathname === TRAFFIC_PATH && request.method === "GET") {
      return (await accessRefused(request, env)) ?? trafficResponse(request, env);
    }
    return env.SITE.fetch(request);
  },
} satisfies ExportedHandler<Env>;
