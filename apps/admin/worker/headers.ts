// The dashboard Worker's own static headers (#4297), apart so worker/traffic.ts shares them without an
// import cycle with worker/index.ts.

/**
 * #4297: the static headers the dashboard Worker's own answers carry (its JSON routes and its 404). Not
 * imported from apps/edge/src/routing.ts `SECURITY_HEADERS`, since they are separate deploy units, and
 * not equal to it either: the four here are the site Worker's four, character for character, each
 * pinned to the `/*` block of `apps/web/public/_headers` by `apps/admin/headers.test.ts`. The site
 * Worker adds `Cross-Origin-Opener-Policy` and `Cross-Origin-Resource-Policy` (#2629), the isolation of
 * its static files from other sites' windows and pages; this Worker answers only JSON and a 404, where
 * they do not apply, and the dashboard's pages get their own cross-origin opener policy from
 * `apps/admin/public/_headers`. That file is a stricter set (`Referrer-Policy: no-referrer`, a CSP, a
 * `Permissions-Policy`, `X-Robots-Tag`) which this table does not copy.
 *
 * `apps/admin/headers.test.ts` holds the relationship: this table is the site Worker's minus that
 * edge-only pair, shared values identical. A header gained, lost or reworded on either side fails it
 * until this comment and the `_headers` files change together.
 */
export const SECURITY_HEADERS: Readonly<Record<string, string>> = Object.freeze({
  "X-Content-Type-Options": "nosniff",
  "X-Frame-Options": "DENY",
  "Referrer-Policy": "strict-origin-when-cross-origin",
  "Strict-Transport-Security": "max-age=31536000; includeSubDomains",
});
