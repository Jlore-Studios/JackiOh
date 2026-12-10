// The dev dashboard's Worker (#3074, apps/admin/README.md). Only `/api/*` reaches it: the dashboard's
// routes (routes.ts) go to the site's Worker via the `SITE` binding, and every other path is a 404, so
// admin.jackioh.com reaches nothing else of the server. Cloudflare Access guards the hostname, and the
// server checks the token, `DEV_PROFILE_IDS` and (when strict) aal2 on every route. #6022: this Worker checks
// Access's token for `AWAKE_PATH`, which never reaches the server (access.ts). #6028: it answers `PIPELINE_PATH` itself,
// with the same check, from GitHub and the data branch (pipeline.ts), and never calls `SITE`, so no container wakes.

import { ACCESS_TOKEN_HEADER, accessVerified, fetchAccessCerts } from "./access.ts";
import { pipelineAnswer } from "./pipeline.ts";
import { AWAKE_PATH, PIPELINE_PATH, forwards } from "./routes.ts";

export { forwards } from "./routes.ts";

export interface Env {
  /** wrangler.jsonc `services`. */
  SITE: Fetcher;
  /** #6022: the Access application's AUD tag (a secret). */
  ACCESS_AUD?: string;
  /** #6028: a fine-grained token, read-only (Contents, Actions and Issues) on this repository (a secret). */
  GITHUB_READ_TOKEN?: string;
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

/** #6022: no valid Access token, or no `ACCESS_AUD`. */
export function refused(configured: boolean): Response {
  const message = configured
    ? "Cloudflare Access did not vouch for this request. Reload the page to sign in to Access again."
    : "This Worker has no ACCESS_AUD set, so it cannot check Cloudflare Access's token.";
  return Response.json({ error: { code: "forbidden", message } }, { status: 403, headers: { ...SECURITY_HEADERS } });
}

/** #6022: a 403 unless Access signed this request's token for `ACCESS_AUD`. */
async function notVouched(request: Request, env: Env): Promise<Response | null> {
  const token = request.headers.get(ACCESS_TOKEN_HEADER);
  if (await accessVerified(token, env.ACCESS_AUD, Date.now(), fetchAccessCerts)) return null;
  return refused(env.ACCESS_AUD !== undefined && env.ACCESS_AUD !== "");
}

/** #6028: no method but GET, and Access's token as for the awake route; the answer is held by this Worker, not by a browser or a proxy. */
async function pipeline(request: Request, env: Env): Promise<Response> {
  if (request.method !== "GET") {
    return Response.json(
      { error: { code: "method_not_allowed", message: "The pipeline is read with GET." } },
      { status: 405, headers: { ...SECURITY_HEADERS, Allow: "GET" } },
    );
  }
  const refusal = await notVouched(request, env);
  if (refusal !== null) return refusal;
  return Response.json(await pipelineAnswer(env), { headers: { ...SECURITY_HEADERS, "Cache-Control": "no-store" } });
}

export default {
  async fetch(request, env): Promise<Response> {
    const { pathname } = new URL(request.url);
    // Ahead of the `/api/admin/` prefix, which would forward it.
    if (pathname === PIPELINE_PATH) return pipeline(request, env);
    if (!forwards(request.method, pathname)) return notFound();
    if (pathname === AWAKE_PATH) {
      const refusal = await notVouched(request, env);
      if (refusal !== null) return refusal;
    }
    return env.SITE.fetch(request);
  },
} satisfies ExportedHandler<Env>;
