// The dashboard Worker's own static headers (#4297), apart so worker/traffic.ts shares them without an
// import cycle with worker/index.ts.

/** #4297: the site Worker's four (apps/edge/src/routing.ts), not its cross-origin pair (#2629): JSON and a 404 need none. `headers.test.ts` holds it. */
export const SECURITY_HEADERS: Readonly<Record<string, string>> = Object.freeze({
  "X-Content-Type-Options": "nosniff",
  "X-Frame-Options": "DENY",
  "Referrer-Policy": "strict-origin-when-cross-origin",
  "Strict-Transport-Security": "max-age=31536000; includeSubDomains",
});
