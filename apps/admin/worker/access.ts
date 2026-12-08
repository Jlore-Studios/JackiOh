// #6022: the Worker's own check of Cloudflare Access's token, for the one route the server cannot check
// itself: `AWAKE_PATH`, which the site's Worker answers without waking the server, so the server's third
// lock (apps/admin/README.md, Three locks) never runs on it. Access signs each request it lets through with
// an RS256 token (`Cf-Access-Jwt-Assertion`); this checks its signature against the team's published keys,
// its issuer, its audience (the application's AUD tag, the `ACCESS_AUD` secret) and its times.

/** The Zero Trust team both dashboards' Access applications belong to (docs/deploy-cloudflare.md). */
export const ACCESS_TEAM = "https://jackioh.cloudflareaccess.com";

/** Where the team publishes the keys it signs with, as a JWK set. */
export const ACCESS_CERTS_URL = `${ACCESS_TEAM}/cdn-cgi/access/certs`;

/** The header Access puts its token in on every request it lets through. */
export const ACCESS_TOKEN_HEADER = "Cf-Access-Jwt-Assertion";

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
 * True only for a token Access signed for `audience` that is in date now (`nowMs`). `certs` reads the
 * team's JWK set. Anything missing, malformed or unreachable is false, never a throw.
 */
export async function accessVerified(
  token: string | null,
  audience: string | undefined,
  nowMs: number,
  certs: () => Promise<unknown>,
): Promise<boolean> {
  if (token === null || audience === undefined || audience === "") return false;
  try {
    const parts = token.split(".");
    if (parts.length !== 3) return false;
    const [head, body, signature] = parts as [string, string, string];
    const header = claims(head);
    if (header["alg"] !== "RS256" || typeof header["kid"] !== "string") return false;
    const set = (await certs()) as { keys?: unknown };
    const keys = Array.isArray(set.keys) ? (set.keys as JsonWebKey[]) : [];
    const jwk = keys.find((key) => (key as { kid?: unknown }).kid === header["kid"]);
    if (jwk === undefined) return false;
    const key = await crypto.subtle.importKey("jwk", jwk, RS256, false, ["verify"]);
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
  } catch {
    return false;
  }
}

/** The team's keys, fresh on every check: the route is a dev's poll, not a player's. */
export async function fetchAccessCerts(): Promise<unknown> {
  const answer = await fetch(ACCESS_CERTS_URL);
  if (!answer.ok) throw new Error(`Access's keys answered ${String(answer.status)}`);
  return answer.json();
}
