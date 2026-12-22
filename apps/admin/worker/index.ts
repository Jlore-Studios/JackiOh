// The dev dashboard's Worker (#3074, apps/admin/README.md). Only `/api/*` reaches it: the dashboard's
// routes (routes.ts) go to the site's Worker via the `SITE` binding, and every other path is a 404, so
// admin.jackioh.com reaches nothing else of the server. Cloudflare Access guards the hostname, and the
// server checks the token, `DEV_PROFILE_IDS` and (when strict) aal2 on every route. #6022: this Worker checks
// Access's token for `AWAKE_PATH`, which never reaches the server (access.ts). #6028: it answers `PIPELINE_PATH` itself,
// with the same check, from GitHub and the data branch (pipeline.ts), and never calls `SITE`, so no container wakes.
// #7616: `AWAKE_PATH`, `PIPELINE_PATH` and `TRAFFIC_PATH` are GET alone: any other method is a 405 from this Worker,
// ahead of Access's check, and never reaches `SITE`.

import { ACCESS_TOKEN_HEADER, accessVerified, cachedAccessCerts } from "./access.ts";
import { SECURITY_HEADERS } from "./headers.ts";
import { pipelineAnswer } from "./pipeline.ts";
import { AWAKE_PATH, PIPELINE_PATH, forwards, TRAFFIC_PATH } from "./routes.ts";
import { trafficResponse } from "./traffic.ts";

export { forwards } from "./routes.ts";
export { SECURITY_HEADERS } from "./headers.ts";

export interface Env {
  /** wrangler.jsonc `services`. */
  SITE: Fetcher;
  /** #6022: the Access application's AUD tag (a secret). */
  ACCESS_AUD?: string;
  /** #6028: a fine-grained token, read-only (Contents, Actions and Issues) on this repository (a secret). */
  GITHUB_READ_TOKEN?: string;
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
  const now = Date.now();
  if (await accessVerified(token, env.ACCESS_AUD, now, (refresh = false) => cachedAccessCerts(now, refresh)))
    return null;
  return refused(env.ACCESS_AUD !== undefined && env.ACCESS_AUD !== "");
}
/** #6028 and #7616: a Worker-answered route is read with GET alone; the refusal is the same for each, whatever Access says. */
function methodNotAllowed(message: string): Response {
  return Response.json(
    { error: { code: "method_not_allowed", message } },
    { status: 405, headers: { ...SECURITY_HEADERS, Allow: "GET" } },
  );
}

/** #6028: no method but GET, and Access's token as for the awake route; the answer is held by this Worker, not by a browser or a proxy. */
async function pipeline(request: Request, env: Env): Promise<Response> {
  if (request.method !== "GET") return methodNotAllowed("The pipeline is read with GET.");
  const refusal = await accessRefused(request, env);
  if (refusal !== null) return refusal;
  return Response.json(await pipelineAnswer(env), { headers: { ...SECURITY_HEADERS, "Cache-Control": "no-store" } });
}

export default {
  async fetch(request, env, ctx): Promise<Response> {
    const { pathname } = new URL(request.url);
    // Ahead of the `/api/admin/` prefix, which would forward it.
    if (pathname === PIPELINE_PATH) return pipeline(request, env);
    // #7616: a wrong method is refused here, ahead of `forwards` (the prefix would hand it on) and of Access's check.
    if (pathname === AWAKE_PATH || pathname === TRAFFIC_PATH) {
      if (request.method !== "GET") {
        return methodNotAllowed(pathname === AWAKE_PATH ? "The awake report is read with GET." : "The traffic report is read with GET.");
      }
      // #6025: traffic is answered here, from Cloudflare's analytics; never forwarded, so it wakes no container.
      if (pathname === TRAFFIC_PATH) return (await accessRefused(request, env)) ?? trafficResponse(request, env, ctx);
      return (await accessRefused(request, env)) ?? env.SITE.fetch(request);
    }
    if (!forwards(request.method, pathname)) return notFound();
    return env.SITE.fetch(request);
  },
} satisfies ExportedHandler<Env>;
