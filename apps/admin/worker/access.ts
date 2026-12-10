// #6022: this Worker's check of Access's RS256 token for `AWAKE_PATH`, which the server never sees:
// signature, issuer, audience (`ACCESS_AUD`) and times.

/** The Zero Trust team (docs/deploy-cloudflare.md). */
export const ACCESS_TEAM = "https://jackioh.cloudflareaccess.com";

/** The team's JWK set. */
export const ACCESS_CERTS_URL = `${ACCESS_TEAM}/cdn-cgi/access/certs`;

/** Access's token header. */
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

/** True only for an in-date token Access signed for `audience`; never throws. */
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

/** The team's keys, fresh on every check. */
export async function fetchAccessCerts(): Promise<unknown> {
  const answer = await fetch(ACCESS_CERTS_URL);
  if (!answer.ok) throw new Error(`Access's keys answered ${String(answer.status)}`);
  return answer.json();
}
