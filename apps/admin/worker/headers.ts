// The dashboard Worker's own static headers (#4297), apart so worker/traffic.ts shares them without an
// import cycle with worker/index.ts.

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
