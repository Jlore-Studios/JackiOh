// #6022: this Worker's check of Access's RS256 token for `AWAKE_PATH`, which the server never sees:
// signature, issuer, audience (`ACCESS_AUD`) and times. #6691: the team's keys are held a few
// minutes, so every visit does not download them again.

/** The Zero Trust team (docs/deploy-cloudflare.md). */
export const ACCESS_TEAM = "https://jackioh.cloudflareaccess.com";

/** The team's JWK set. */
export const ACCESS_CERTS_URL = `${ACCESS_TEAM}/cdn-cgi/access/certs`;

/** Access's token header. */
export const ACCESS_TOKEN_HEADER = "Cf-Access-Jwt-Assertion";

/** #6691: one download of the team's keys serves this many seconds of checks. */
export const ACCESS_CERTS_TTL_SECONDS = 300;

const MS_PER_SECOND = 1000;

const RS256 = { name: "RSASSA-PKCS1-v1_5", hash: "SHA-256" } as const;

function decoded(part: string): Uint8Array {
  const base64 = part.replace(/-/gu, "+").replace(/_/gu, "/");
  return Uint8Array.from(atob(base64.padEnd(Math.ceil(base64.length / 4) * 4, "=")), (char) => char.charCodeAt(0));
}

function claims(part: string): Record<string, unknown> {
  const value = JSON.parse(new TextDecoder().decode(decoded(part))) as unknown;
  if (typeof value !== "object" || value === null) throw new Error("not an object");
  return value as Record<string, unknown>;
}

/**
 * #6691: `token`'s check against one download of the team's keys. `null` when no key names the
 * token's `kid`: the held set may predate a rotation, so the caller downloads once more and
 * retries this lookup alone. Any other outcome is final: a new key set cannot fix it.
 */
async function verifiedAgainst(
  set: unknown,
  kid: string,
  head: string,
  body: string,
  signature: string,
  nowMs: number,
  audience: string,
): Promise<boolean | null> {
  const keys = (set as { keys?: unknown }).keys;
  const found = (Array.isArray(keys) ? (keys as JsonWebKey[]) : []).find(
    (key) => (key as { kid?: unknown }).kid === kid,
  );
  if (found === undefined) return null;
  const key = await crypto.subtle.importKey("jwk", found, RS256, false, ["verify"]);
  const signed = new TextEncoder().encode(`${head}.${body}`);
  if (!(await crypto.subtle.verify(RS256, key, decoded(signature), signed))) return false;
  const payload = claims(body);
  const now = nowMs / MS_PER_SECOND;
  const aud = payload["aud"];
  const audiences = Array.isArray(aud) ? aud : [aud];
  return (
    payload["iss"] === ACCESS_TEAM &&
    audiences.includes(audience) &&
    typeof payload["exp"] === "number" &&
    payload["exp"] > now &&
    (payload["nbf"] === undefined || (typeof payload["nbf"] === "number" && payload["nbf"] <= now))
  );
}

/** True only for an in-date token Access signed for `audience`; never throws. */
export async function accessVerified(
  token: string | null,
  audience: string | undefined,
  nowMs: number,
  certs: (refresh?: boolean) => Promise<unknown>,
): Promise<boolean> {
  if (token === null || audience === undefined || audience === "") return false;
  try {
    const parts = token.split(".");
    if (parts.length !== 3) return false;
    const [head, body, signature] = parts as [string, string, string];
    const header = claims(head);
    if (header["alg"] !== "RS256" || typeof header["kid"] !== "string") return false;
    const tried = await verifiedAgainst(await certs(), header["kid"], head, body, signature, nowMs, audience);
    if (tried !== null) return tried;
    const again = await certs(true).catch((): null => null);
    if (again === null) return false;
    return (await verifiedAgainst(again, header["kid"], head, body, signature, nowMs, audience)) ?? false;
  } catch {
    return false;
  }
}

/** #6691: the last download and when it started, so checks inside the TTL share one fetch. */
let held: { at: number; certs: Promise<unknown> } | null = null;

/** For the tests: forget the held keys. */
export function forgetAccessCerts(): void {
  held = null;
}

/**
 * #6691: the team's keys, downloaded at most once per `ACCESS_CERTS_TTL_SECONDS`; checks that
 * arrive together share the one in-flight fetch. Past the TTL the next check downloads again: when
 * that download fails with an entry still held, the check verifies against the held entry instead
 * (a short outage of the key service does not lock admins out mid-visit), and when nothing was
 * ever downloaded the failure stands and the check refuses.
 */
export async function cachedAccessCerts(nowMs: number = Date.now(), refresh = false): Promise<unknown> {
  if (!refresh && held !== null && nowMs - held.at < ACCESS_CERTS_TTL_SECONDS * MS_PER_SECOND) return held.certs;
  const warm = held;
  const fresh = fetchAccessCerts();
  held = { at: nowMs, certs: fresh };
  try {
    return await fresh;
  } catch (error) {
    if (warm !== null) {
      try {
        const value = await warm.certs;
        held = warm;
        return value;
      } catch {
        // The held entry failed too, so there is nothing to verify against.
      }
    }
    held = null;
    throw error;
  }
}

/** The team's keys, one download; most checks share `cachedAccessCerts` instead. */
export async function fetchAccessCerts(): Promise<unknown> {
  const answer = await fetch(ACCESS_CERTS_URL);
  if (!answer.ok) throw new Error(`Access's keys answered ${String(answer.status)}`);
  return answer.json();
}
