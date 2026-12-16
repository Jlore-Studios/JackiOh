// The dashboard Worker's own static headers (#4297), apart so worker/traffic.ts shares them without an
// import cycle with worker/index.ts.

/** #7697: how long an upstream read may stall before the Worker gives up on it (ms). The value matches the site Worker's `ALERT_TIMEOUT_MS` (`crates/server/src/config.rs:735`): a hang answers the same failure message a refusal does. The admin Worker's `pipeline.test.ts`, `traffic.test.ts` and `index.test.ts` hold it. */
export const UPSTREAM_TIMEOUT_MS = 10_000;

/** #7798: `fetch` with the ten-second read limit. A rejection (a refusal, a hang the limit cut) passes through untouched, or, given `unreachable`, is replaced by the error it builds. */
export async function fetchUpstream(input: string, init?: RequestInit, unreachable?: () => Error): Promise<Response> {
  try {
    return await fetch(input, { ...init, signal: AbortSignal.timeout(UPSTREAM_TIMEOUT_MS) });
  } catch (cause) {
    throw unreachable === undefined ? cause : unreachable();
  }
}

/** #4297: the site Worker's four (apps/edge/src/routing.ts), not its cross-origin pair (#2629): JSON and a 404 need none. `headers.test.ts` holds it. */
export const SECURITY_HEADERS: Readonly<Record<string, string>> = Object.freeze({
  "X-Content-Type-Options": "nosniff",
  "X-Frame-Options": "DENY",
  "Referrer-Policy": "strict-origin-when-cross-origin",
  "Strict-Transport-Security": "max-age=31536000; includeSubDomains",
});
