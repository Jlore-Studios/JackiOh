// SPEC §11 R7887000: every spec file starts with each fixture account's whole R109 minute. The `E2E=1`
// server keeps one limiter for its life, keyed on the account, and a shard runs its specs one after another
// against one server and the same few fixture accounts, so without this a spec met whatever minute the
// specs ahead of it had spent: shard 3 of a widened smoke set spent p1's 300 requests in 19, 41 and 42's
// first page (#7887). `before:spec` (index.ts) calls `resetRateLimits`; within a spec R109 holds as for
// any client, and support/refusals.ts names a spec that spends it.

/** The `E2E=1` server's reset (`POST`, no token); crates/server/tests/api/e2e.rs holds the two to one path. */
export const E2E_RATE_LIMITS_RESET_PATH = "/api/e2e/rate-limits/reset";

/** A bound on one call to a local server, not a rule: past it the reset counts as unanswered. */
const RESET_TIMEOUT_MS = 10_000;

/**
 * Empty the API's R109 windows before a spec file. No server listening (a hotseat-only run, whose specs never
 * call the API) is no error; a server that answers anything but 200 (an `E2E=1` server older than the route,
 * or one outside end-to-end mode) fails the run, since its specs would share the shard's minute again.
 */
export async function resetRateLimits(apiOrigin: string): Promise<void> {
  let response: Response;
  try {
    response = await fetch(`${apiOrigin}${E2E_RATE_LIMITS_RESET_PATH}`, {
      method: "POST",
      signal: AbortSignal.timeout(RESET_TIMEOUT_MS),
    });
  } catch {
    return;
  }
  if (response.status !== 200) {
    throw new Error(
      `R7887000: POST ${apiOrigin}${E2E_RATE_LIMITS_RESET_PATH} answered ${String(response.status)}, so this spec would spend ` +
        "the minute the earlier specs left; run an E2E=1 jackioh-server built from this tree",
    );
  }
}
